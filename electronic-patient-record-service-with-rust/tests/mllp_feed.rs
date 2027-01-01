//! DB-gated: the MLLP listener end to end over a real TCP socket and a real database. A message is
//! read, matched, applied or refused, audited, and answered with `AA`, `AE` or `AR`.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main mllp_feed:: -- --ignored --test-threads=1
//! ```

use electronic_patient_record::adt_feed::{KeptAnswer, control_digest};
use electronic_patient_record::death::{Actor, Answer, Occurred, Status, Step};
use electronic_patient_record::death_store;
use electronic_patient_record::mllp::{self, CR, Config, FS, VT};
use electronic_patient_record::patients_store::{self, Search};
use sqlx::{AssertSqlSafe, PgPool, Row};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The agent every listener here runs as.
const FEED_AGENT: &str = "mllp:test-feed";

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    // A pool of ONE connection, like the development default: code that holds a transaction and
    // then asks the pool for another connection hangs here instead of passing by luck.
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&url)
        .await
        .expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

/// A well-mixed number, different on every call and every run. (The clock alone is no good: it
/// ticks in whole microseconds, so a remainder taken from it takes only a few distinct values.)
fn mixed() -> u64 {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut z = u64::try_from(nanos & u128::from(u64::MAX)).unwrap()
        ^ COUNTER
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A name that no other test run has used and that is not close to one either: the duplicate rule
/// (rightly) treats look-alike names with the same birth date as one person, and a test database
/// fills up over many runs. Random-looking letters first, then the label.
fn tag(label: &str) -> String {
    let mut letters = String::from("Zz");
    for _ in 0..12 {
        letters.push(char::from(b'a' + u8::try_from(mixed() % 26).unwrap()));
    }
    format!("{letters}{label}")
}

/// A birth date no other test is given, as HL7 v2 writes one, so look-alike test patients are not (rightly) taken for one
/// person by the duplicate rule.
fn dob() -> String {
    crate::birth_dates::unshared().replace('-', "")
}

/// `19800314` as `1980-03-14`.
fn iso(d: &str) -> String {
    format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..])
}

async fn start(db: &PgPool, tweak: impl FnOnce(&mut Config)) -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = Config::local(addr);
    config.agent = "mllp:test-feed".into();
    tweak(&mut config);
    tokio::spawn(mllp::serve(listener, db.clone(), config));
    addr
}

/// The given name `adt` uses for a family name.
fn given_of(family: &str) -> String {
    let given: String = family.chars().skip(2).take(6).collect();
    if given.is_empty() {
        "Ann".into()
    } else {
        given
    }
}

fn adt(event: &str, control: &str, mrn: &str, family: &str, dob: &str, extra_pid: &str) -> String {
    // The given name follows the family name, so two test people share neither: the same given
    // name, sex and birth date alone is (rightly) a possible duplicate, and a test database fills
    // up over many runs.
    let given = given_of(family);
    format!(
        "MSH|^~\\&|REG|CLINIC|EPR|HOSP|20261021090000||ADT^{event}^ADT_A05|{control}|P|2.5\rEVN|{event}|20261021090000\rPID|1||{mrn}^^^LOCAL||{family}^{given}||{dob}|F{extra_pid}\r"
    )
}

/// Read one framed answer.
async fn read_ack<S: tokio::io::AsyncRead + Unpin>(stream: &mut S) -> Option<String> {
    let mut got = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut byte)).await {
            Ok(Ok(1)) => {
                got.push(byte[0]);
                if got.len() >= 2 && got[got.len() - 2] == FS && got[got.len() - 1] == CR {
                    let text = String::from_utf8(got[1..got.len() - 2].to_vec()).unwrap();
                    return Some(text);
                }
            }
            _ => return None,
        }
    }
}

async fn send<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(
    stream: &mut S,
    message: &str,
) -> Option<String> {
    stream
        .write_all(&mllp::frame(message.as_bytes()))
        .await
        .unwrap();
    read_ack(stream).await
}

fn code(ack: &str) -> &str {
    ack.split('\r')
        .find(|s| s.starts_with("MSA|"))
        .and_then(|s| s.split('|').nth(1))
        .unwrap_or("?")
}

async fn by_mrn(db: &PgPool, mrn: &str) -> Vec<patients_store::Stored> {
    patients_store::search(
        db,
        &Search {
            identifier: Some(format!("urn:hl7v2:LOCAL|{mrn}")),
            ..Search::default()
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_new_patient_is_created_a_repeat_changes_nothing_and_a_correction_is_a_new_version() {
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Feed"), dob());
    let mut s = TcpStream::connect(addr).await.unwrap();

    let ack = send(&mut s, &adt("A28", "M1", &mrn, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert!(ack.contains("MSA|AA|M1"), "{ack}");
    let made = by_mrn(&db, &mrn).await;
    assert_eq!(made.len(), 1);
    assert_eq!(
        (made[0].version, made[0].author.as_str()),
        (1, "mllp:test-feed")
    );

    // The same message again: acknowledged, nothing written.
    let again = send(&mut s, &adt("A28", "M2", &mrn, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&again), "AA");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, 1);

    // A correction to the name and a phone number: version 2; the birth date and sex are kept.
    let fixed = adt("A08", "M3", &mrn, &family, &d, "|||||01632 960001");
    let ack = send(
        &mut s,
        &fixed.replace(&format!("^{}|", given_of(&family)), "^Annie|"),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let now = by_mrn(&db, &mrn).await;
    assert_eq!(now[0].version, 2);
    assert_eq!(now[0].patient.names[0].given, ["Annie"]);
    assert_eq!(now[0].patient.birth_date.as_deref(), Some(iso(&d).as_str()));

    // The audit trail: who (the configured agent), from where, what happened; no message content.
    let rows = sqlx::query(
        "SELECT action::text AS a, outcome, agent, network_address, detail::text AS d
             FROM audit_events WHERE lower(patient_ref) = $1 ORDER BY id",
    )
    .bind(format!("patient/{}", made[0].id))
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(rows.len(), 3);
    for r in &rows {
        assert_eq!(r.try_get::<String, _>("agent").unwrap(), "mllp:test-feed");
        assert_eq!(
            r.try_get::<String, _>("network_address").unwrap(),
            "127.0.0.1"
        );
        let d: String = r.try_get("d").unwrap();
        assert!(
            !d.contains(&family) && !d.contains("960001") && !d.contains(&iso(&d)),
            "{d}"
        );
    }
    let results: Vec<String> = rows
        .iter()
        .map(|r| r.try_get::<String, _>("d").unwrap())
        .collect();
    assert!(
        results[0].contains("created")
            && results[1].contains("unchanged")
            && results[2].contains("updated")
    );
}

/// AC-5, H-021: a name part the message leaves out is kept; one it may mean to take away waits for a person.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_name_with_a_part_left_out_keeps_what_is_held_or_waits_for_a_person() {
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, other, d) = (tag("mrn"), tag("Quartz"), tag("Opal"), dob());
    let given = given_of(&family);
    let mut s = TcpStream::connect(addr).await.unwrap();
    let name = |pid5: &str| {
        adt("A31", &tag("C"), &mrn, &family, &d, "")
            .replace(&format!("|{family}^{given}|"), &format!("|{pid5}|"))
    };
    let both = [given.as_str(), "Marie"];
    // The PID-5 sent, the answer, and then the version, family and given names on record.
    for (pid5, answer, version, held_family, held) in [
        (format!("{family}^{given}^Marie"), "AA", 1, &family, both),
        // Left out: kept, and a message with nothing new writes no version.
        (family.clone(), "AA", 1, &family, both),
        (format!("{family}^{given}"), "AA", 1, &family, both),
        (
            format!("{family}^{given}^Marie~{family}"),
            "AA",
            1,
            &family,
            both,
        ),
        // Another family name and no given name, or HL7's explicit "clear this" (""): a person decides.
        (other.clone(), "AR", 1, &family, both),
        (format!("{family}^\"\""), "AR", 1, &family, both),
        (format!("{family}^{given}^\"\""), "AR", 1, &family, both),
        ("\"\"".into(), "AR", 1, &family, both),
        // Said in full: corrected.
        (format!("{other}^{given}"), "AA", 2, &other, both),
        (
            format!("{other}^Annie^Rose"),
            "AA",
            3,
            &other,
            ["Annie", "Rose"],
        ),
    ] {
        let ack = send(&mut s, &name(&pid5)).await.unwrap();
        assert_eq!(code(&ack), answer, "{pid5}: {ack}");
        let now = by_mrn(&db, &mrn).await;
        assert_eq!(now[0].version, version, "{pid5}");
        assert_eq!(now[0].patient.names.len(), 1, "{pid5}");
        assert_eq!(
            now[0].patient.names[0].family.as_ref(),
            Some(held_family),
            "{pid5}"
        );
        assert_eq!(now[0].patient.names[0].given, held, "{pid5}");
    }
    // MN-5: James Robert, known as Robert. A message with only the name he goes by takes nothing away, and the rest of
    // it is applied. One that gives another name and leaves one out waits for a person.
    let (mrn, family, d) = (tag("mrn"), tag("Agate"), dob());
    let given = given_of(&family);
    let message = |given_sent: &str| {
        adt("A31", &tag("C"), &mrn, &family, &d, "").replace(
            &format!("|{family}^{given}|"),
            &format!("|{family}^{given_sent}|"),
        )
    };
    let _ = send(&mut s, &message(&format!("{given}^Robert")))
        .await
        .unwrap();
    for (sent, answer) in [
        ("Robert", "AA"),
        ("ROBERT", "AA"),
        ("Bob", "AR"),
        ("Robert", "AA"),
    ] {
        let ack = send(&mut s, &message(sent)).await.unwrap();
        assert_eq!(code(&ack), answer, "{sent}: {ack}");
        let now = by_mrn(&db, &mrn).await;
        assert_eq!(now[0].version, 1, "{sent}: nothing is written");
        assert_eq!(
            now[0].patient.names[0].given,
            [given.as_str(), "Robert"],
            "{sent}"
        );
    }
    let left_out: Vec<bool> = sqlx::query_scalar(
        "SELECT (detail->>'given_name_left_out')::boolean FROM audit_events WHERE patient_ref = $1 AND resource_ref = 'Patient/hl7' ORDER BY id",
    )
    .bind(format!("Patient/{}", by_mrn(&db, &mrn).await[0].id))
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(left_out, [false, true, true, true], "the audit row says so");
    // MN-6: a middle initial is acknowledged without shortening the stored name or writing a version.
    for (sent, expected, version) in [
        ("R", "Robert", 1),
        ("r.", "Robert", 1),
        ("Özlem", "Özlem", 2),
        ("O", "Özlem", 2),
        ("O\u{308}.", "Özlem", 2),
    ] {
        let ack = send(&mut s, &message(&format!("{given}^{sent}")))
            .await
            .unwrap();
        assert_eq!(code(&ack), "AA", "{ack}");
        let now = by_mrn(&db, &mrn).await;
        assert_eq!(now[0].version, version, "{sent}");
        assert_eq!(now[0].patient.names[0].given, [given.as_str(), expected]);
    }
    // A new patient whose sender writes "" for a middle name has none, and not one called "".
    let (mrn, family, d) = (tag("mrn"), tag("Beryl"), dob());
    let first = adt("A28", "N1", &mrn, &family, &d, "");
    let given = given_of(&family);
    let ack = send(
        &mut s,
        &first.replace(&format!("^{given}|"), &format!("^{given}^\"\"|")),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].patient.names[0].given, [given]);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn conflicts_duplicates_unsupported_and_invalid_messages_are_refused_and_change_nothing() {
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Hold"), dob());
    let other_dob = dob();
    let mut s = TcpStream::connect(addr).await.unwrap();
    assert_eq!(
        code(
            &send(&mut s, &adt("A28", "C1", &mrn, &family, &d, ""))
                .await
                .unwrap()
        ),
        "AA"
    );

    // A different birth date for a known number is for a person to correct.
    let ack = send(&mut s, &adt("A08", "C2", &mrn, &family, &other_dob, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AR");
    assert!(ack.contains("birth date"), "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, 1);

    // The same person under a new number is refused rather than registered twice.
    let other = tag("mrn");
    let ack = send(&mut s, &adt("A28", "C3", &other, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AR");
    assert!(ack.contains("may be the same person"), "{ack}");
    assert!(by_mrn(&db, &other).await.is_empty());

    // A death is stored as a report, holds contact and leaves the identity record alone (BV-2, H-046).
    let death = format!("{}20261104", "|".repeat(21));
    let patient_id = by_mrn(&db, &mrn).await[0].id.clone();
    let ack = send(&mut s, &adt("A08", "C7", &mrn, &family, &d, &death))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, 1);
    let told = death_store::answer(&db, &patient_id).await.unwrap();
    assert!(told.holds_contact());
    assert!(matches!(
        told,
        Answer::Asserted {
            confirmed: false,
            ..
        }
    ));
    let reports = death_store::list(&db, &patient_id).await.unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(
        reports[0].assertion.reported_by,
        Actor::Feed(FEED_AGENT.into())
    );
    assert_eq!(reports[0].author, FEED_AGENT);

    // A source repeats PID-29 on every later message: that adds nothing.
    let ack = send(&mut s, &adt("A08", "C8", &mrn, &family, &d, &death))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(death_store::list(&db, &patient_id).await.unwrap().len(), 1);

    // A date that cannot be stored still reports a death, with no date.
    let future = format!("{}29991231", "|".repeat(21));
    let ack = send(&mut s, &adt("A08", "C9", &mrn, &family, &d, &future))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let reports = death_store::list(&db, &patient_id).await.unwrap();
    assert_eq!(reports.len(), 2);
    // It says which it was: a date in the future was read, and is not one "that could not be read" (AD-8).
    assert_eq!(
        reports[0].assertion.occurred,
        Occurred::NotKnown {
            reason: "the message gave a date in the future".into()
        }
    );

    // Once a person withdraws a report, the same report waits for a person rather than coming back.
    let by = Actor::Person("clinician-1".into());
    for r in &reports {
        let step = Step {
            to: Status::WithdrawnInError,
            by: by.clone(),
            reason: "the wrong record".into(),
        };
        death_store::advance(&db, &patient_id, &r.id, r.version, &step)
            .await
            .unwrap();
    }
    assert!(
        !death_store::answer(&db, &patient_id)
            .await
            .unwrap()
            .holds_contact()
    );
    let ack = send(&mut s, &adt("A08", "C10", &mrn, &family, &d, &death))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AR");
    assert!(ack.contains("withdrew as an error"), "{ack}");
    assert!(ack.contains("reports a death"), "{ack}");
    assert!(
        !death_store::answer(&db, &patient_id)
            .await
            .unwrap()
            .holds_contact()
    );

    // A later, different date from the same feed is a new report.
    let other_date = format!("{}20261105", "|".repeat(21));
    let ack = send(&mut s, &adt("A08", "C11", &mrn, &family, &d, &other_date))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert!(
        death_store::answer(&db, &patient_id)
            .await
            .unwrap()
            .holds_contact()
    );

    // A death for nobody on record waits for a person: it does not register them.
    let unknown = tag("mrn");
    let unknown_family = tag("Nobody");
    let ack = send(
        &mut s,
        &adt("A28", "C12", &unknown, &unknown_family, &dob(), &death),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AR");
    assert!(ack.contains("reports a death"), "{ack}");
    assert!(by_mrn(&db, &unknown).await.is_empty());

    // A message type this adapter does not handle is rejected, and so is one with no usable patient: both are kept
    // for a person, so both are `AR` (IH-1).
    let oru =
        adt("A28", "C4", &tag("m"), &family, &d, "").replace("ADT^A28^ADT_A05", "ORU^R01^ORU_R01");
    assert_eq!(code(&send(&mut s, &oru).await.unwrap()), "AR");
    let nameless = adt("A28", "C5", &tag("m"), "", &d, "");
    assert_eq!(code(&send(&mut s, &nameless).await.unwrap()), "AR");
    let bad_number = adt("A28", "C6", &tag("m"), &tag("Bad"), &d, "")
        .replace("PID|1||", "PID|1||9434765910^^^NHS^NH~");
    assert_eq!(code(&send(&mut s, &bad_number).await.unwrap()), "AR");

    // Every refusal is in the trail with outcome 4 and no content.
    let refused = sqlx::query("SELECT count(*) AS n FROM audit_events
             WHERE agent = 'mllp:test-feed' AND outcome = 4 AND detail->>'control_id' = ANY($1::text[])")
.bind(["C2", "C3", "C4", "C5", "C6"].map(|c| control_digest(FEED_AGENT, c)).to_vec())
.fetch_optional(&db)
        .await
        .unwrap()
        .unwrap();
    assert!(refused.try_get::<i64, _>("n").unwrap() >= 5);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn pipelined_messages_are_answered_in_order_and_bad_streams_are_closed() {
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (m1, m2) = (tag("p1"), tag("p2"));
    let both = [
        mllp::frame(adt("A28", "P1", &m1, &tag("Pipe"), &dob(), "").as_bytes()),
        mllp::frame(adt("A28", "P2", &m2, &tag("Pipe"), &dob(), "").as_bytes()),
    ]
    .concat();
    s.write_all(&both).await.unwrap();
    let (a1, a2) = (
        read_ack(&mut s).await.unwrap(),
        read_ack(&mut s).await.unwrap(),
    );
    assert!(
        a1.contains("MSA|AA|P1") && a2.contains("MSA|AA|P2"),
        "{a1} / {a2}"
    );

    // Not MLLP: closed without an answer.
    let mut junk = TcpStream::connect(addr).await.unwrap();
    junk.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    assert_eq!(read_ack(&mut junk).await, None);
    // A frame that is not HL7: closed.
    let mut text = TcpStream::connect(addr).await.unwrap();
    text.write_all(&mllp::frame(b"hello, not a message"))
        .await
        .unwrap();
    assert_eq!(read_ack(&mut text).await, None);
    // Not UTF-8: closed.
    let mut bin = TcpStream::connect(addr).await.unwrap();
    bin.write_all(&mllp::frame(&[0xFF, 0xFE, 0xFD]))
        .await
        .unwrap();
    assert_eq!(read_ack(&mut bin).await, None);
    // The listener is still serving.
    let mut again = TcpStream::connect(addr).await.unwrap();
    let ack = send(
        &mut again,
        &adt("A28", "P3", &tag("p3"), &tag("Pipe"), &dob(), ""),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA");
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_connection_limit_and_the_idle_timeout_hold() {
    let db = db().await;
    let addr = start(&db, |c| {
        c.max_connections = 1;
        c.idle = Duration::from_secs(1);
    })
    .await;
    // One connection is served; a second is closed at once while the first is open.
    let mut first = TcpStream::connect(addr).await.unwrap();
    let ack = send(
        &mut first,
        &adt("A28", "L1", &tag("l"), &tag("Limit"), &dob(), ""),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA");
    let mut second = TcpStream::connect(addr).await.unwrap();
    let _ = second
        .write_all(&mllp::frame(
            adt("A28", "L2", &tag("l"), &tag("Limit"), &dob(), "").as_bytes(),
        ))
        .await;
    assert_eq!(
        read_ack(&mut second).await,
        None,
        "the second connection must not be served"
    );
    // The first goes quiet and is closed by the idle timeout, freeing the slot.
    let mut one = [0u8; 1];
    let closed = tokio::time::timeout(Duration::from_secs(5), first.read(&mut one)).await;
    assert!(matches!(closed, Ok(Ok(0)) | Ok(Err(_))), "{closed:?}");
    let mut third = TcpStream::connect(addr).await.unwrap();
    let ack = send(
        &mut third,
        &adt("A28", "L3", &tag("l"), &tag("Limit"), &dob(), ""),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA");
    let _ = VT; // framing constants are exercised by the helpers
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refused_message_waits_in_the_queue_until_a_person_closes_it_once() {
    use electronic_patient_record::feed_queue::{self as queue, Outcome};
    use electronic_patient_record::patients_store::StoreError;
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Queue"), dob());
    let waiting = queue::count_open(&db).await.unwrap();
    let mut s = TcpStream::connect(addr).await.unwrap();
    let first_control = tag("A");
    let first = send(&mut s, &adt("A28", &first_control, &mrn, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&first), "AA", "{first}");
    // A different birth date is refused, and so is a type the feed does not handle.
    let control = tag("Q");
    let refused = adt("A08", &control, &mrn, &family, &dob(), "");
    assert_eq!(code(&send(&mut s, &refused).await.unwrap()), "AR");
    let oru_control = tag("R");
    let oru = adt("A28", &oru_control, &tag("m"), &family, &d, "")
        .replace("ADT^A28^ADT_A05", "ORU^R01^ORU_R01");
    assert_eq!(code(&send(&mut s, &oru).await.unwrap()), "AR");
    // The listing is capped and oldest-first, and a test database holds many old entries, so find
    // these by control id in the table.
    let id_of = |control: String| {
        let db = db.clone();
        async move {
            sqlx::query("SELECT refusal_id::text AS id FROM feed_refusals WHERE control_id = $1")
                .bind(control_digest(FEED_AGENT, &control))
                .fetch_optional(&db)
                .await
                .unwrap()
                .map(|r| r.try_get::<String, _>("id").unwrap())
        }
    };
    // An accepted message is not queued.
    assert_eq!(id_of(first_control).await, None);
    let id = id_of(control.clone())
        .await
        .expect("the refused message is queued");
    let oru_id = id_of(oru_control.clone()).await.expect("so is the other");

    assert_eq!(queue::count_open(&db).await.unwrap(), waiting + 2);
    // A listing carries no message text.
    for e in queue::list_open(&db).await.unwrap().rows {
        assert_eq!(e.message, None);
        assert!(e.resolution.is_none());
    }
    let entry = queue::get(&db, &id).await.unwrap();
    assert_eq!(
        (entry.kind.as_str(), entry.event.as_str()),
        ("conflict", "A08")
    );
    assert!(entry.reasons.iter().any(|r| r.contains("birth date")));
    assert_eq!(entry.agent, "mllp:test-feed");
    // The queue keeps the control id only as a fingerprint (IH-3); the message text has the real one.
    assert_eq!(entry.control_id, control_digest(FEED_AGENT, &control));
    assert_ne!(entry.control_id, control);
    assert_eq!(queue::get(&db, &oru_id).await.unwrap().kind, "unsupported");

    // One entry shows the message as received.
    let full = queue::get(&db, &entry.id).await.unwrap();
    assert_eq!(full.message.as_deref(), Some(refused.as_str()));
    assert_eq!(full.resolution, None);
    assert_eq!(
        queue::get(&db, "not-a-uuid").await,
        Err(StoreError::NotFound)
    );

    // Closing needs a reason, happens once, and takes it off the open list.
    assert!(matches!(
        queue::resolve(&db, &entry.id, "admin", Outcome::Handled, "  ").await,
        Err(StoreError::BadQuery(_))
    ));
    let closed = queue::resolve(
        &db,
        &entry.id,
        "admin",
        Outcome::Handled,
        "corrected by hand",
    )
    .await
    .unwrap();
    let r = closed.resolution.unwrap();
    assert_eq!(
        (r.resolved_by.as_str(), r.outcome.as_str()),
        ("admin", "handled")
    );
    assert!(matches!(
        queue::resolve(&db, &entry.id, "other", Outcome::Dismissed, "again").await,
        Err(StoreError::Conflict { .. })
    ));
    assert_eq!(queue::count_open(&db).await.unwrap(), waiting + 1);
    let still_open = sqlx::query(
        "SELECT count(*) AS n FROM feed_refusals f
             LEFT JOIN feed_refusal_resolutions r USING (refusal_id)
             WHERE r.refusal_id IS NULL AND f.refusal_id::text = $1",
    )
    .bind(entry.id.clone())
    .fetch_optional(&db)
    .await
    .unwrap()
    .unwrap();
    assert_eq!(still_open.try_get::<i64, _>("n").unwrap(), 0);
    // The closed one is still readable, with who closed it.
    assert_eq!(
        queue::get(&db, &entry.id)
            .await
            .unwrap()
            .resolution
            .unwrap()
            .resolved_by,
        "admin"
    );

    // Nothing in either table can be changed or removed.
    for sql in [
        format!(
            "UPDATE feed_refusals SET kind = 'conflict' WHERE refusal_id = '{}'",
            entry.id
        ),
        format!(
            "DELETE FROM feed_refusals WHERE refusal_id = '{}'",
            entry.id
        ),
        format!(
            "DELETE FROM feed_refusal_resolutions WHERE refusal_id = '{}'",
            entry.id
        ),
        "TRUNCATE feed_refusals CASCADE".to_string(),
    ] {
        let e = sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&db)
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("append-only"), "{sql}: {e}");
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refusal_list_longer_than_the_list_limit_says_it_was_cut_short() {
    // PR-1 (hazard H-044): oldest first and capped, so the newest refusal is the one hidden. Done in a
    // transaction that is rolled back, so the shared test database stays as it was.
    use electronic_patient_record::feed_queue::{self as queue, Kind, New};
    let db = db().await;
    let mut txn = db.begin().await.unwrap();
    let mut open = queue::count_open(&mut *txn).await.unwrap();
    while open < i64::try_from(queue::LIST_LIMIT).unwrap() + 1 {
        // A distinct control id each time: the same message again would be a resend, which adds no row (IH-1).
        let control = format!("c{open}");
        queue::record(
            &mut *txn,
            New {
                agent: "clinic-feed",
                peer: None,
                event: "A01",
                control_id: &control,
                kind: Kind::Unsupported,
                reasons: &[],
                message: "MSH|^~\\&|",
            },
        )
        .await
        .unwrap();
        open += 1;
    }
    let page = queue::list_open(&mut *txn).await.unwrap();
    assert_eq!(page.len() as u64, queue::LIST_LIMIT);
    assert!(
        page.more,
        "{open} are open but the list does not say it is cut"
    );
    txn.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_kept_refusal_is_answered_ar_and_a_resend_adds_no_row() {
    // IH-1: a sender that resends a refused message gets the same answer each time, and the work queue keeps one entry.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Resend"), dob());
    let mut s = TcpStream::connect(addr).await.unwrap();
    assert_eq!(
        code(
            &send(&mut s, &adt("A28", &tag("K"), &mrn, &family, &d, ""))
                .await
                .unwrap()
        ),
        "AA"
    );
    let control = tag("K");
    let refused = adt("A08", &control, &mrn, &family, &dob(), "");
    let mut answers = Vec::new();
    for _ in 0..3 {
        answers.push(send(&mut s, &refused).await.unwrap());
    }
    for ack in &answers {
        assert_eq!(code(ack), "AR", "{ack}");
        assert!(
            ack.contains("kept for review by a person; do not resend"),
            "{ack}"
        );
        assert!(ack.contains("birth date"), "{ack}");
    }
    let rows = |control: String| {
        let db = db.clone();
        async move {
            sqlx::query("SELECT count(*) AS n FROM feed_refusals WHERE control_id = $1")
                .bind(control_digest(FEED_AGENT, &control))
                .fetch_one(&db)
                .await
                .unwrap()
                .try_get::<i64, _>("n")
                .unwrap()
        }
    };
    assert_eq!(
        rows(control.clone()).await,
        1,
        "three sends, one queue entry"
    );
    // Each answer is counted by feed, event and answer, with nothing from the message (IH-9).
    let counted = |text: &str| {
        text.lines()
            .find(|l| {
                l.starts_with(
                    r#"epr_feed_messages_total{sender="mllp:test-feed",event="A08",answer="AR"}"#,
                )
            })
            .and_then(|l| l.rsplit(' ').next())
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(0)
    };
    assert!(counted(&electronic_patient_record::metrics::render().unwrap()) >= 3);

    // The same control id with different text is a different message, and is kept on its own.
    let changed = adt("A08", &control, &mrn, &family, &dob(), "");
    assert_eq!(code(&send(&mut s, &changed).await.unwrap()), "AR");
    assert_eq!(rows(control.clone()).await, 2);

    // Once a person closes the entry, a resend is new work.
    let id: String = sqlx::query(
        "SELECT refusal_id::text AS id FROM feed_refusals WHERE control_id = $1 AND message = $2",
    )
    .bind(control_digest(FEED_AGENT, &control))
    .bind(&refused)
    .fetch_one(&db)
    .await
    .unwrap()
    .try_get("id")
    .unwrap();
    electronic_patient_record::feed_queue::resolve(
        &db,
        &id,
        "admin",
        electronic_patient_record::feed_queue::Outcome::Dismissed,
        "seen",
    )
    .await
    .unwrap();
    assert_eq!(code(&send(&mut s, &refused).await.unwrap()), "AR");
    assert_eq!(rows(control).await, 3);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_with_no_version_is_kept_answered_ar_and_creates_no_patient() {
    // hl7 0.6 refuses a message with no MSH-12 (it was read as v2.5). It is refused before anything is stored, kept for a
    // person, and answered `AR` like any kept refusal, though the HL7 layer cannot build the reply from it.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Unversioned"), dob());
    let control = tag("V");
    let message = adt("A28", &control, &mrn, &family, &d, "").replace("|P|2.5\r", "|P|\r");
    assert!(message.contains(&format!("|{control}|P|\r")), "{message}");
    let mut s = TcpStream::connect(addr).await.unwrap();
    let ack = send(&mut s, &message).await.unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert!(ack.contains(&format!("MSA|AR|{control}|")), "{ack}");
    assert!(ack.contains("MSH-12"), "{ack}");
    assert!(by_mrn(&db, &mrn).await.is_empty(), "no patient is created");
    let kept: i64 = sqlx::query("SELECT count(*) AS n FROM feed_refusals WHERE control_id = $1")
        .bind(control_digest(FEED_AGENT, &control))
        .fetch_one(&db)
        .await
        .unwrap()
        .try_get("n")
        .unwrap();
    assert_eq!(kept, 1);
    // The same message with its version is applied.
    let versioned = adt("A28", &tag("V"), &mrn, &family, &d, "");
    assert_eq!(code(&send(&mut s, &versioned).await.unwrap()), "AA");
    assert_eq!(by_mrn(&db, &mrn).await.len(), 1);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_sender_that_needs_ae_for_kept_refusals_can_have_it_but_a_type_not_handled_stays_ar() {
    let db = db().await;
    let addr = start(&db, |c| c.kept_answer = KeptAnswer::Error).await;
    let (mrn, family, d) = (tag("mrn"), tag("Kept"), dob());
    let mut s = TcpStream::connect(addr).await.unwrap();
    assert_eq!(
        code(
            &send(&mut s, &adt("A28", &tag("E"), &mrn, &family, &d, ""))
                .await
                .unwrap()
        ),
        "AA"
    );
    let ack = send(&mut s, &adt("A08", &tag("E"), &mrn, &family, &dob(), ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AE", "{ack}");
    assert!(ack.contains("kept for review by a person"), "{ack}");
    let oru = adt("A28", &tag("E"), &tag("m"), &family, &d, "")
        .replace("ADT^A28^ADT_A05", "ORU^R01^ORU_R01");
    assert_eq!(code(&send(&mut s, &oru).await.unwrap()), "AR");
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_update_that_would_give_a_merged_person_a_second_national_number_waits_for_a_person() {
    // CQ-46: refused for good and kept, not answered as a passing failure that the sender repeats.
    use electronic_patient_record::{links, patients_store};
    use electronic_patient_record_matcher::{Identifier, NATIONAL_NUMBER_SYSTEM};
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Merged"), dob());
    let mut s = TcpStream::connect(addr).await.unwrap();
    let ack = send(&mut s, &adt("A28", &tag("M"), &mrn, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let found = patients_store::search(
        &db,
        &patients_store::Search {
            family: Some(family.clone()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let survivor = found.first().expect("registered").clone();

    // A second record of the same person, holding a national number, merged into the first.
    let seed: u32 = std::process::id() % 1_000_000;
    let mut numbers = (0..)
        .map(|i: u32| format!("{:09}", 700_000_000 + seed * 100 + i))
        .filter_map(|nine| {
            (0..10)
                .map(|c| format!("{nine}{c}"))
                .find(|n| electronic_patient_record_matcher::is_valid_national_number(n))
        });
    let (held, sent) = (numbers.next().unwrap(), numbers.next().unwrap());
    let mut other = survivor.patient.clone();
    other.id = None;
    other.identifiers = vec![Identifier {
        system: NATIONAL_NUMBER_SYSTEM.into(),
        value: held,
    }];
    let source = patients_store::create(&db, "t", None, &other)
        .await
        .unwrap()
        .id;
    let mut tx = db.begin().await.unwrap();
    links::merge(&mut *tx, &survivor.id, &source, "admin", "same person")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let update = adt("A08", &tag("M"), &mrn, &family, &d, "")
        .replace("PID|1||", &format!("PID|1||{sent}^^^NHS^NH~"));
    let ack = send(&mut s, &update).await.unwrap();
    assert_ne!(code(&ack), "AA", "{ack}");
    assert!(ack.contains("kept for review by a person"), "{ack}");
    assert!(!ack.contains("temporary failure"), "{ack}");
    assert!(!ack.contains(&sent), "{ack}");
    let now = patients_store::current(&db, &survivor.id).await.unwrap();
    assert_eq!(now.version, survivor.version, "nothing changed");
}

#[tokio::test]
async fn a_refusal_that_cannot_be_kept_is_answered_ae_so_the_sender_tries_again() {
    // No database: nothing can be read or kept, so a resend is exactly what is wanted.
    let db = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(200))
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let oru = adt("A28", "T1", "m1", "Nobody", "19800314", "")
        .replace("ADT^A28^ADT_A05", "ORU^R01^ORU_R01");
    let ack = send(&mut s, &oru).await.unwrap();
    assert_eq!(
        code(&ack),
        "AR",
        "a type not handled is AR even when it cannot be kept: {ack}"
    );
    assert!(!ack.contains("kept for review"), "{ack}");
    let ack = send(&mut s, &adt("A28", "T2", "m2", "Nobody", "19800314", ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AE", "{ack}");
    assert!(!ack.contains("kept for review"), "{ack}");
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_plain_control_id_is_kept_only_in_the_stored_message() {
    // IH-3: a sender that builds MSH-10 from a patient's number must not have it copied into the audit trail, the
    // queue's columns or the record's version history. Only the stored message text, under the queue's access rule,
    // holds it, and the acknowledgement echoes it to the sender.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Plain"), dob());
    let accepted = format!("{}-9434765919", tag("P"));
    let refused = format!("{}-9434765919", tag("P"));
    let mut s = TcpStream::connect(addr).await.unwrap();
    let ack = send(&mut s, &adt("A28", &accepted, &mrn, &family, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert!(
        ack.contains(&format!("MSA|AA|{accepted}")),
        "the sender's own id is echoed: {ack}"
    );
    let message = adt("A08", &refused, &mrn, &family, &dob(), "");
    assert_eq!(code(&send(&mut s, &message).await.unwrap()), "AR");

    let count = |sql: &'static str, needle: String| {
        let db = db.clone();
        async move {
            sqlx::query(AssertSqlSafe(sql))
                .bind(format!("%{needle}%"))
                .fetch_one(&db)
                .await
                .unwrap()
                .try_get::<i64, _>("n")
                .unwrap()
        }
    };
    for plain in [&accepted, &refused] {
        assert_eq!(
            count(
                "SELECT count(*) AS n FROM audit_events WHERE detail::text LIKE $1",
                plain.clone()
            )
            .await,
            0,
            "an audit row holds {plain}"
        );
        assert_eq!(
            count(
                "SELECT count(*) AS n FROM patient_versions WHERE reason LIKE $1",
                plain.clone()
            )
            .await,
            0,
            "a version reason holds {plain}"
        );
        assert_eq!(
            count(
                "SELECT count(*) AS n FROM feed_refusals WHERE control_id LIKE $1 OR reasons::text LIKE $1",
                plain.clone()
            )
            .await,
            0,
            "a queue column holds {plain}"
        );
    }
    // The fingerprint is what joins them.
    assert_eq!(
        count(
            "SELECT count(*) AS n FROM audit_events WHERE detail::text LIKE $1",
            control_digest(FEED_AGENT, &accepted)
        )
        .await,
        1
    );
    assert_eq!(
        count(
            "SELECT count(*) AS n FROM feed_refusals WHERE message LIKE $1",
            refused.clone()
        )
        .await,
        1,
        "the stored message keeps the text as received"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn no_message_value_reaches_an_audit_row_the_queue_a_version_reason_a_metric_or_a_log_line() {
    // IH-4, end to end on the real path: the marker in names, address, phone and other fields, in a message that is
    // applied, one that is refused and kept, and one of a type not handled. The patient record itself holds the
    // names it was given, and the stored message holds the text; nothing else may.
    use electronic_patient_record::adt_feed::{self, FeedIdentity};
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);
    impl Write for Lines {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let db = db().await;
    let marker = tag("QzMark");
    let who = FeedIdentity {
        agent: FEED_AGENT.into(),
        peer: Some("127.0.0.1".into()),
        peer_certificate: None,
        kept_answer: KeptAnswer::Reject,
        processing_id: None,
        rules: Default::default(),
    };
    let mrn = tag("mrn");
    let pid = |dob: &str| {
        format!(
            "PID|1||{mrn}^^^LOCAL||{marker}^{marker}||{dob}|{marker}|||{marker} St^^{marker}^^{marker}||{marker}|{marker}||||{marker}"
        )
    };
    let msh = |event: &str, structure: &str, control: &str| {
        format!(
            "MSH|^~\\&|REG|CLINIC|EPR|HOSP|20261117090000||ADT^{event}^{structure}|{control}|P|2.5\rEVN|{event}|20261117090000"
        )
    };
    // This run's own birth date, and another day of it for the conflict: markers share their start and end, so with a
    // fixed date the duplicate check rightly takes an earlier run's patient for this one.
    let born = dob();
    let other = format!(
        "{}{}",
        &born[..6],
        if &born[6..] == "01" { "02" } else { "01" }
    );
    let applied = format!("{}\r{}", msh("A28", "ADT_A05", &tag("V")), pid(&born));
    let refused = format!("{}\r{}", msh("A08", "ADT_A05", &tag("V")), pid(&other));
    // An impossible day in digits, which is read and then refused (AD-32): it was quoted back.
    let impossible = format!("{}\r{}", msh("A08", "ADT_A05", &tag("V")), pid("19809999"));
    let unsupported = format!(
        "{}\r{}",
        msh("R01", "ORU_R01", &tag("V")).replace("ADT^R01", "ORU^R01"),
        pid(&born)
    );
    let before = electronic_patient_record::metrics::render().unwrap();
    let mut acks = Vec::new();
    for text in [&applied, &refused, &unsupported, &impossible] {
        acks.push(
            adt_feed::process(&db, text, &who, "ACK1", "20261117090001")
                .await
                .unwrap(),
        );
    }
    assert!(acks[0].contains("MSA|AA|"), "{}", acks[0]);
    assert!(acks[1].contains("MSA|AR|"), "{}", acks[1]);

    for ack in &acks {
        assert!(!ack.contains(&marker), "an acknowledgement: {ack}");
        assert!(!ack.contains("9999") && !ack.contains("99-99"), "{ack}");
    }
    let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(
        logged.contains("ADT message applied"),
        "the capture works: {logged}"
    );
    assert!(!logged.contains(&marker), "a log line: {logged}");
    assert!(
        !electronic_patient_record::metrics::render()
            .unwrap()
            .contains(&marker)
    );
    assert!(!before.contains(&marker));
    let found = |sql: &'static str| {
        let db = db.clone();
        let needle = format!("%{marker}%");
        async move {
            sqlx::query(AssertSqlSafe(sql))
                .bind(needle)
                .fetch_one(&db)
                .await
                .unwrap()
                .try_get::<i64, _>("n")
                .unwrap()
        }
    };
    assert_eq!(found("SELECT count(*) AS n FROM audit_events WHERE detail::text LIKE $1 OR coalesce(network_address, '') LIKE $1").await, 0, "an audit row");
    assert_eq!(
        found("SELECT count(*) AS n FROM patient_versions WHERE coalesce(reason, '') LIKE $1")
            .await,
        0,
        "a version reason"
    );
    assert_eq!(
        found("SELECT count(*) AS n FROM feed_refusals WHERE reasons::text LIKE $1 OR control_id LIKE $1 OR event LIKE $1").await,
        0,
        "a queue column other than the message"
    );
    assert_eq!(
        found("SELECT count(*) AS n FROM feed_refusals WHERE message LIKE $1").await,
        3,
        "the three kept messages hold it"
    );
    assert_eq!(
        found("SELECT count(*) AS n FROM feed_refusals WHERE message LIKE $1 AND reasons::text LIKE '%1980-99%'").await,
        0,
        "a birth date in the reasons"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_late_update_does_not_undo_a_newer_one() {
    // IH-5: per feed and patient, an update older than the newest one applied waits for a person. The order is the
    // event time (EVN-2), or the message time (MSH-7) when there is none.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let (mrn, family, d) = (tag("mrn"), tag("Late"), dob());
    let at = |m: String, t: &str| m.replace("20261021090000", t);
    let phone = |n: &str| format!("|||||{n}");
    let mut s = TcpStream::connect(addr).await.unwrap();
    let ack = send(
        &mut s,
        &at(
            adt("A28", &tag("L"), &mrn, &family, &d, ""),
            "20261117090000",
        ),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    // A newer update applies.
    let ack = send(
        &mut s,
        &at(
            adt("A08", &tag("L"), &mrn, &family, &d, &phone("01632960003")),
            "20261117110000",
        ),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let version = by_mrn(&db, &mrn).await[0].version;
    assert_eq!(version, 2);

    // One sent at 10:00, arriving after the 11:00 one, is kept for a person and changes nothing.
    let late_control = tag("L");
    let late = at(
        adt(
            "A08",
            &late_control,
            &mrn,
            &family,
            &d,
            &phone("01632960002"),
        ),
        "20261117100000",
    );
    let ack = send(&mut s, &late).await.unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert!(
        ack.contains("older than one this feed has already applied"),
        "{ack}"
    );
    // The answer's own MSH-7 is the time now, which can share these digits (a run at 10:00 on 2026-11-17 did), so
    // only MSA, the text the sender reads, is checked.
    let msa = ack
        .split('\r')
        .find(|seg| seg.starts_with("MSA|"))
        .unwrap_or("");
    assert!(!msa.contains("2026111710"), "no time in the answer: {ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, version);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM feed_refusals WHERE control_id = $1")
        .bind(control_digest(FEED_AGENT, &late_control))
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 1);

    // The same time as the newest is not older: it applies.
    let ack = send(
        &mut s,
        &at(
            adt("A08", &tag("L"), &mrn, &family, &d, &phone("01632960004")),
            "20261117110000",
        ),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, version + 1);

    // A message with no usable time applies as before, and its audit row says the time was not known.
    let timeless_control = tag("L");
    let timeless = adt(
        "A08",
        &timeless_control,
        &mrn,
        &family,
        &d,
        &phone("01632960005"),
    )
    .replace("|20261021090000||", "|||")
    .replace("EVN|A08|20261021090000", "EVN|A08|");
    let ack = send(&mut s, &timeless).await.unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, version + 2);
    let known: Option<bool> = sqlx::query_scalar(
        "SELECT (detail->>'message_time_known')::boolean FROM audit_events WHERE detail->>'control_id' = $1",
    )
    .bind(control_digest(FEED_AGENT, &timeless_control))
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(known, Some(false));

    // Another feed's newest time does not hold this one back.
    let other_addr = start(&db, |c| c.agent = "mllp:other-feed".into()).await;
    let mut o = TcpStream::connect(other_addr).await.unwrap();
    let ack = send(
        &mut o,
        &at(
            adt("A08", &tag("L"), &mrn, &family, &d, &phone("01632960006")),
            "20261117080000",
        ),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_feeds_health_is_judged_from_the_database_and_a_change_is_stored_once() {
    // IH-8: a feed of its own, so other tests' refusals do not count.
    use electronic_patient_record::feed_health::{self, State, Thresholds};
    let db = db().await;
    let agent = tag("mllp:health");
    let t = Thresholds::default();
    let utc = jiff::tz::TimeZone::UTC;
    // Never sent: unknown, and that is stored.
    let now = jiff::Timestamp::now();
    let (a, changed) = feed_health::check(&db, &agent, now, &utc, &t)
        .await
        .unwrap();
    assert_eq!((a.state, changed), (State::Unknown, true));

    let name = agent.clone();
    let addr = start(&db, move |c| c.agent = name).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let ack = send(
        &mut s,
        &adt("A28", &tag("H"), &tag("mrn"), &tag("Well"), &dob(), ""),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let now = jiff::Timestamp::now();
    let (a, changed) = feed_health::check(&db, &agent, now, &utc, &t)
        .await
        .unwrap();
    assert_eq!((a.state, changed), (State::Healthy, true), "{a:?}");
    // The same state again stores nothing, so a restart that judges again raises nothing.
    let (_, changed) = feed_health::check(&db, &agent, now, &utc, &t)
        .await
        .unwrap();
    assert!(!changed);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM feed_alarm_states WHERE agent = $1")
        .bind(&agent)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(rows, 2);

    // A refusal makes it a warning; silence past every window makes it critical.
    let ack = send(
        &mut s,
        &adt("A08", &tag("H"), &tag("mrn"), &tag("Ill"), &dob(), "")
            .replace("PID|1||", "PID|1||9434765910^^^NHS^NH~"),
    )
    .await
    .unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    let (a, _) = feed_health::check(&db, &agent, jiff::Timestamp::now(), &utc, &t)
        .await
        .unwrap();
    assert_eq!(a.state, State::Warning, "{a:?}");
    let later = jiff::Timestamp::now() + electronic_patient_record::clock::days(2).unwrap();
    let (a, changed) = feed_health::check(&db, &agent, later, &utc, &t)
        .await
        .unwrap();
    assert_eq!((a.state, changed), (State::Critical, true), "{a:?}");
    assert!(a.reasons.contains(&feed_health::SILENT));
    assert_eq!(
        feed_health::last_state(&db, &agent)
            .await
            .unwrap()
            .map(|(s, _)| s),
        Some(State::Critical)
    );
    // The gauge says the same.
    assert!(
        electronic_patient_record::metrics::render()
            .unwrap()
            .contains(&format!("epr_feed_health{{sender=\"{agent}\"}} 3"))
    );
}

/// Certificates for the TLS tests, made with the `openssl` command in a fresh directory (a test CA, a server certificate
/// for 127.0.0.1 and a client certificate), so no private key is ever committed.
pub(crate) struct Certs {
    dir: std::path::PathBuf,
}

impl Certs {
    pub(crate) fn make() -> Certs {
        let dir = std::env::temp_dir().join(format!("epr-mllp-tls-{}", tag("t")));
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| {
            let out = std::process::Command::new("openssl")
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("the TLS tests need the openssl command");
            assert!(
                out.status.success(),
                "openssl {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        let ec = [
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-nodes",
        ];
        run(&[
            &["req", "-x509"][..],
            &ec,
            &[
                "-keyout",
                "ca.key",
                "-out",
                "ca.pem",
                "-days",
                "30",
                "-subj",
                "/CN=test ca",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign,cRLSign",
            ],
        ]
        .concat());
        for (name, usage, san) in [
            (
                "server",
                "serverAuth",
                "subjectAltName=IP:127.0.0.1,DNS:localhost",
            ),
            ("client", "clientAuth", "subjectAltName=DNS:test-sender"),
        ] {
            run(&[
                &["req"][..],
                &ec,
                &[
                    "-keyout",
                    &format!("{name}.key"),
                    "-out",
                    &format!("{name}.csr"),
                    "-subj",
                    &format!("/CN={name}"),
                ],
            ]
            .concat());
            std::fs::write(dir.join(format!("{name}.ext")), format!("basicConstraints=CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage={usage}\n{san}\n")).unwrap();
            run(&[
                "x509",
                "-req",
                "-in",
                &format!("{name}.csr"),
                "-CA",
                "ca.pem",
                "-CAkey",
                "ca.key",
                "-CAcreateserial",
                "-out",
                &format!("{name}.pem"),
                "-days",
                "30",
                "-extfile",
                &format!("{name}.ext"),
            ]);
        }
        Certs { dir }
    }
    pub(crate) fn path(&self, f: &str) -> String {
        self.dir.join(f).to_string_lossy().into_owned()
    }
}

impl Drop for Certs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A TLS client trusting the test CA, with the client certificate when `with_cert`.
fn tls_client(certs: &Certs, with_cert: bool) -> tokio_rustls::TlsConnector {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::{CertificateDer, PrivateKeyDer};
    let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_file_iter(certs.path("ca.pem")).unwrap() {
        roots.add(c.unwrap()).unwrap();
    }
    let b = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots);
    let config = if with_cert {
        let chain = CertificateDer::pem_file_iter(certs.path("client.pem"))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        b.with_client_auth_cert(
            chain,
            PrivateKeyDer::from_pem_file(certs.path("client.key")).unwrap(),
        )
        .unwrap()
    } else {
        b.with_no_client_auth()
    };
    tokio_rustls::TlsConnector::from(std::sync::Arc::new(config))
}

/// A listener with no database behind it: a type not handled is still answered `AR` (IH-1), which is all these tests
/// need to see that a message got through.
async fn start_tls(certs: &Certs, client_ca: bool, names: &[&str]) -> std::net::SocketAddr {
    let db = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(200))
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let ca = certs.path("ca.pem");
    let tls = mllp::tls_config(
        &certs.path("server.pem"),
        &certs.path("server.key"),
        client_ca.then_some(ca.as_str()),
    )
    .unwrap();
    let names: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
    start(&db, move |c| {
        c.tls = Some(tls);
        c.client_names = names;
    })
    .await
}

fn oru() -> String {
    adt("A28", "T1", "m1", "Nobody", "19800314", "").replace("ADT^A28^ADT_A05", "ORU^R01^ORU_R01")
}

#[tokio::test]
async fn with_tls_a_message_is_answered_over_tls_and_plain_text_gets_nothing() {
    // IH-10.
    let certs = Certs::make();
    let addr = start_tls(&certs, false, &[]).await;
    let tcp = TcpStream::connect(addr).await.unwrap();
    let name = rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
    let mut secure = tls_client(&certs, false)
        .connect(name, tcp)
        .await
        .expect("the handshake completes");
    let ack = send(&mut secure, &oru()).await.expect("an answer over TLS");
    assert_eq!(code(&ack), "AR", "{ack}");

    // The same port in plain text: no acknowledgement, ever.
    let mut plain = TcpStream::connect(addr).await.unwrap();
    plain
        .write_all(&mllp::frame(oru().as_bytes()))
        .await
        .unwrap();
    assert_eq!(read_ack(&mut plain).await, None);
}

#[tokio::test]
async fn with_a_client_ca_only_a_sender_with_a_certificate_is_served() {
    let certs = Certs::make();
    let addr = start_tls(&certs, true, &[]).await;
    let name = || rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
    // Without a certificate the handshake fails, or the first read finds the connection closed.
    let tcp = TcpStream::connect(addr).await.unwrap();
    if let Ok(mut s) = tls_client(&certs, false).connect(name(), tcp).await {
        let _ = s.write_all(&mllp::frame(oru().as_bytes())).await;
        assert_eq!(
            read_ack(&mut s).await,
            None,
            "a sender with no certificate was served"
        );
    }
    let tcp = TcpStream::connect(addr).await.unwrap();
    let mut s = tls_client(&certs, true)
        .connect(name(), tcp)
        .await
        .expect("a sender with a certificate is let in");
    assert_eq!(code(&send(&mut s, &oru()).await.unwrap()), "AR");
}

/// A TLS client that offers only `groups` and `versions`, trusting the test CA.
fn tls_client_offering(
    certs: &Certs,
    groups: Vec<&'static dyn rustls::crypto::SupportedKxGroup>,
    versions: &[&'static rustls::SupportedProtocolVersion],
) -> tokio_rustls::TlsConnector {
    use rustls_pki_types::CertificateDer;
    use rustls_pki_types::pem::PemObject;
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = groups;
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_file_iter(certs.path("ca.pem")).unwrap() {
        roots.add(c.unwrap()).unwrap();
    }
    let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tokio_rustls::TlsConnector::from(std::sync::Arc::new(config))
}

/// A TLS server with the test's certificate that takes only `groups` and `versions`.
pub(crate) fn tls_server_taking(
    certs: &Certs,
    groups: Vec<&'static dyn rustls::crypto::SupportedKxGroup>,
    versions: &[&'static rustls::SupportedProtocolVersion],
) -> std::sync::Arc<rustls::ServerConfig> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::{CertificateDer, PrivateKeyDer};
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = groups;
    let chain = CertificateDer::pem_file_iter(certs.path("server.pem"))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let key = PrivateKeyDer::from_pem_file(certs.path("server.key")).unwrap();
    let config = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .unwrap();
    std::sync::Arc::new(config)
}

#[tokio::test]
async fn a_sender_that_offers_the_hybrid_gets_it_and_an_older_one_is_still_served() {
    // PQ-3: preferred, never required (spec/post-quantum-cryptography/project.md).
    use electronic_patient_record::metrics::{MLLP_TLS_CLASSICAL, MLLP_TLS_HYBRID};
    use rustls::NamedGroup;
    use rustls::crypto::aws_lc_rs::kx_group::{SECP256R1, X25519, X25519MLKEM768};
    let certs = Certs::make();
    let addr = start_tls(&certs, false, &[]).await;
    let (hybrid_before, classical_before) = (MLLP_TLS_HYBRID.get(), MLLP_TLS_CLASSICAL.get());
    let tls13: &[_] = &[&rustls::version::TLS13];
    let tls12: &[_] = &[&rustls::version::TLS12];
    for (why, groups, versions, expected) in [
        (
            "the hybrid offered alone",
            vec![X25519MLKEM768],
            tls13,
            NamedGroup::X25519MLKEM768,
        ),
        (
            "the hybrid first, as current senders offer it",
            vec![X25519MLKEM768, X25519],
            tls13,
            NamedGroup::X25519MLKEM768,
        ),
        // From rustls 0.23.49 the listener takes the strongest group the sender supports, not the first it lists.
        (
            "a classical group first, the hybrid after it",
            vec![X25519, X25519MLKEM768],
            tls13,
            NamedGroup::X25519MLKEM768,
        ),
        ("no hybrid", vec![X25519], tls13, NamedGroup::X25519),
        (
            "TLS 1.2, which has no hybrid",
            vec![SECP256R1],
            tls12,
            NamedGroup::secp256r1,
        ),
    ] {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let name = rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
        let mut secure = tls_client_offering(&certs, groups, versions)
            .connect(name, tcp)
            .await
            .unwrap_or_else(|e| panic!("{why}: {e}"));
        let negotiated = secure
            .get_ref()
            .1
            .negotiated_key_exchange_group()
            .map(|g| g.name());
        assert_eq!(negotiated, Some(expected), "{why}");
        let ack = send(&mut secure, &oru()).await.expect(why);
        assert_eq!(code(&ack), "AR", "{why}: {ack}");
    }
    // Counted, so a fallback is seen (PQ-5). Other tests share the process, so at least.
    assert!(MLLP_TLS_HYBRID.get() >= hybrid_before + 3);
    assert!(MLLP_TLS_CLASSICAL.get() >= classical_before + 2);
}

#[test]
fn a_tls_setting_that_cannot_be_used_stops_the_start() {
    let certs = Certs::make();
    let empty = certs.path("empty.pem");
    std::fs::write(&empty, "\n").unwrap();
    let (cert, key, client_key, ca) = (
        certs.path("server.pem"),
        certs.path("server.key"),
        certs.path("client.key"),
        certs.path("ca.pem"),
    );
    let missing = certs.path("missing.pem");
    let bind = ("EPR_MLLP_BIND", "127.0.0.1:2575");
    let config = |pairs: Vec<(&str, &str)>| {
        let map: std::collections::HashMap<String, String> = std::iter::once(bind)
            .chain(pairs)
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(move |k| map.get(k).cloned())
    };
    assert!(
        config(vec![]).unwrap().unwrap().tls.is_none(),
        "no TLS unless asked"
    );
    // RV-53, H-021: the start says what the port lacks, and says nothing only when both ends are proved.
    let lacks = |pairs: Vec<(&str, &str)>| config(pairs).unwrap().unwrap().port_lacks();
    let server = || {
        vec![
            ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
            ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
        ]
    };
    assert_eq!(
        lacks(vec![]),
        Some("it has no authentication or encryption")
    );
    assert_eq!(
        lacks(server()),
        Some("it is encrypted and does not authenticate senders")
    );
    assert_eq!(
        lacks([server(), vec![("EPR_MLLP_TLS_CLIENT_CA_FILE", ca.as_str())]].concat()),
        None
    );
    assert!(
        config(vec![
            ("EPR_MLLP_TLS_CERT_FILE", &cert),
            ("EPR_MLLP_TLS_KEY_FILE", &key)
        ])
        .unwrap()
        .unwrap()
        .tls
        .is_some()
    );
    assert!(
        config(vec![
            ("EPR_MLLP_TLS_CERT_FILE", &cert),
            ("EPR_MLLP_TLS_KEY_FILE", &key),
            ("EPR_MLLP_TLS_CLIENT_CA_FILE", &ca)
        ])
        .unwrap()
        .unwrap()
        .tls
        .is_some()
    );
    for (why, pairs) in [
        (
            "a certificate with no key",
            vec![("EPR_MLLP_TLS_CERT_FILE", cert.as_str())],
        ),
        (
            "a key with no certificate",
            vec![("EPR_MLLP_TLS_KEY_FILE", key.as_str())],
        ),
        (
            "a missing file",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", missing.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
            ],
        ),
        (
            "an empty certificate",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", empty.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
            ],
        ),
        (
            "an empty key",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", empty.as_str()),
            ],
        ),
        (
            "a key that does not fit",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", client_key.as_str()),
            ],
        ),
        (
            "a certificate file that is a key",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", key.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
            ],
        ),
        (
            "a client CA with no TLS",
            vec![("EPR_MLLP_TLS_CLIENT_CA_FILE", ca.as_str())],
        ),
        (
            "an empty client CA",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
                ("EPR_MLLP_TLS_CLIENT_CA_FILE", empty.as_str()),
            ],
        ),
        (
            "client names with no client CA",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
                ("EPR_MLLP_TLS_CLIENT_NAMES", "test-sender"),
            ],
        ),
        (
            "a client name that is not a name",
            vec![
                ("EPR_MLLP_TLS_CERT_FILE", cert.as_str()),
                ("EPR_MLLP_TLS_KEY_FILE", key.as_str()),
                ("EPR_MLLP_TLS_CLIENT_CA_FILE", ca.as_str()),
                ("EPR_MLLP_TLS_CLIENT_NAMES", "test sender!"),
            ],
        ),
    ] {
        let got = config(pairs);
        assert!(got.is_err(), "{why} was accepted");
    }
    let named = config(vec![
        ("EPR_MLLP_TLS_CERT_FILE", &cert),
        ("EPR_MLLP_TLS_KEY_FILE", &key),
        ("EPR_MLLP_TLS_CLIENT_CA_FILE", &ca),
        ("EPR_MLLP_TLS_CLIENT_NAMES", " test-sender, 10.0.0.7 ,"),
    ])
    .unwrap()
    .unwrap();
    assert_eq!(named.client_names, ["test-sender", "10.0.0.7"]);
}

#[test]
fn a_certificate_is_named_only_for_a_name_it_is_valid_for() {
    // IH-6: the subject alternative name decides, not the common name ("client").
    use rustls_pki_types::pem::PemObject;
    let certs = Certs::make();
    let client = rustls_pki_types::CertificateDer::from_pem_file(certs.path("client.pem")).unwrap();
    let names = |n: &[&str]| n.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    assert_eq!(
        mllp::certificate_name(&client, &names(&["other", "test-sender"])).as_deref(),
        Some("test-sender")
    );
    for none in [&["client"][..], &["other-sender"], &["127.0.0.1"], &[]] {
        assert_eq!(
            mllp::certificate_name(&client, &names(none)),
            None,
            "{none:?}"
        );
    }
    let garbage = rustls_pki_types::CertificateDer::from(vec![0u8; 8]);
    assert_eq!(
        mllp::certificate_name(&garbage, &names(&["test-sender"])),
        None
    );
}

#[tokio::test]
async fn with_client_names_a_certificate_valid_for_none_of_them_is_closed() {
    let certs = Certs::make();
    let addr = start_tls(&certs, true, &["other-sender"]).await;
    let name = rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
    let tcp = TcpStream::connect(addr).await.unwrap();
    // The chain is good, so the handshake may complete; nothing is answered.
    if let Ok(mut s) = tls_client(&certs, true).connect(name, tcp).await {
        let _ = s.write_all(&mllp::frame(oru().as_bytes())).await;
        assert_eq!(
            read_ack(&mut s).await,
            None,
            "a certificate for another name was served"
        );
    }
    let addr = start_tls(&certs, true, &["test-sender"]).await;
    let name = rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
    let tcp = TcpStream::connect(addr).await.unwrap();
    let mut s = tls_client(&certs, true).connect(name, tcp).await.unwrap();
    assert_eq!(
        code(&send(&mut s, &oru()).await.unwrap()),
        "AR",
        "the listed name is served"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_name_a_client_certificate_was_checked_for_is_on_the_audit_row() {
    // IH-6: the sender is named by its certificate, not by what it says in MSH.
    let db = db().await;
    let certs = Certs::make();
    let agent = tag("mllp:named");
    let ca = certs.path("ca.pem");
    let tls = mllp::tls_config(
        &certs.path("server.pem"),
        &certs.path("server.key"),
        Some(&ca),
    )
    .unwrap();
    let addr = {
        let agent = agent.clone();
        start(&db, move |c| {
            c.agent = agent;
            c.tls = Some(tls);
            c.client_names = vec!["elsewhere".into(), "test-sender".into()];
        })
        .await
    };
    let name = rustls_pki_types::ServerName::try_from("127.0.0.1").unwrap();
    let tcp = TcpStream::connect(addr).await.unwrap();
    let mut s = tls_client(&certs, true).connect(name, tcp).await.unwrap();
    assert_eq!(code(&send(&mut s, &oru()).await.unwrap()), "AR");
    let named: Vec<Option<String>> =
        sqlx::query_scalar("SELECT detail->>'peer_certificate' FROM audit_events WHERE agent = $1")
            .bind(&agent)
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(named, [Some("test-sender".to_string())]);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_for_another_kind_of_deployment_is_kept_and_an_unreadable_msh_is_answered() {
    // IH-2: a deployment set to production takes only `P`; a `T` (training) message is refused, kept and answered `AR`
    // with the processing id it came with.
    let db = db().await;
    let addr = start(&db, |c| c.processing_id = Some('P')).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let control = tag("W");
    let training = adt("A28", &control, &tag("mrn"), &tag("Train"), &dob(), "")
        .replace(&format!("|{control}|P|2.5"), &format!("|{control}|T|2.5"));
    let ack = send(&mut s, &training).await.unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert!(ack.contains("processing id"), "{ack}");
    assert_eq!(
        ack.split('\r').next().unwrap().split('|').nth(10),
        Some("T"),
        "answered as the message's own kind: {ack}"
    );
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM feed_refusals WHERE control_id = $1")
        .bind(control_digest(FEED_AGENT, &control))
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 1);
    // The same message as production is applied.
    let ok = adt("A28", &tag("W"), &tag("mrn"), &tag("Live"), &dob(), "");
    assert_eq!(code(&send(&mut s, &ok).await.unwrap()), "AA");
    // An MSH with a NUL can never be stored: it is kept for a person, and the connection stays open (AD-11).
    let unreadable = format!(
        "MSH|^~\\&|REG|CLINIC|EPR|HOSP|20261117090000||ADT^A28|{}|P|2.5\rPID|1||\u{0}",
        tag("U")
    );
    let ack = send(&mut s, &unreadable).await.unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    let after = send(
        &mut s,
        &adt("A28", &tag("W"), &tag("mrn"), &tag("After"), &dob(), ""),
    )
    .await
    .unwrap();
    assert_eq!(code(&after), "AA", "{after}");
}

/// The refusals kept for a control id of [`FEED_AGENT`]: the reasons and the message.
async fn kept(db: &PgPool, control: &str) -> Vec<(String, String)> {
    sqlx::query("SELECT reasons::text AS why, message FROM feed_refusals WHERE control_id = $1")
        .bind(control_digest(FEED_AGENT, control))
        .fetch_all(db)
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get("why"), r.get("message")))
        .collect()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_that_can_never_be_stored_is_kept_once_and_holds_nothing_up() {
    // AD-11: answered "send again" or not at all, a sender that waits its turn repeated it for ever.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let message = |control: &str, given: &str| {
        let family = tag("Bad");
        adt("A28", control, &tag("mrn"), &family, &dob(), "").replace(
            &format!("{family}^{}", given_of(&family)),
            &format!("{family}^{given}"),
        )
    };
    let latin_1 = |text: String| -> Vec<u8> {
        text.chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap())
            .collect()
    };
    for (bytes, control, says, holds) in [
        {
            let c = tag("N");
            (message(&c, "An\0n").into_bytes(), c, "NUL", "An␀n")
        },
        {
            let c = tag("N");
            (
                message(&c, "An\\X00\\n").into_bytes(),
                c,
                "NUL",
                "An\\X00\\n",
            )
        },
        {
            let c = tag("N");
            (
                latin_1(message(&c, "M\u{fc}ller")),
                c,
                "not UTF-8",
                "M\u{fffd}ller",
            )
        },
    ] {
        // Sent twice, as a sender does: one entry, the same answer.
        for _ in 0..2 {
            s.write_all(&mllp::frame(&bytes)).await.unwrap();
            let ack = read_ack(&mut s).await.expect("answered");
            assert_eq!(code(&ack), "AR", "{ack}");
            assert!(ack.contains(says), "{ack}");
        }
        let kept = kept(&db, &control).await;
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(kept[0].0.contains(says), "{kept:?}");
        assert!(kept[0].1.contains(holds), "{kept:?}");
    }
    let next = adt("A28", &tag("N"), &tag("mrn"), &tag("Next"), &dob(), "");
    assert_eq!(code(&send(&mut s, &next).await.unwrap()), "AA");
    // One that reports a death says that it was not recorded; what is no message at all still gets no answer.
    let control = tag("N");
    let dead = message(&control, "M\u{fc}ller").replace("|F\r", "|F||||||||||||||||||||||Y\r");
    s.write_all(&mllp::frame(&latin_1(dead))).await.unwrap();
    assert_eq!(code(&read_ack(&mut s).await.unwrap()), "AR");
    let why = kept(&db, &control).await[0].0.clone();
    assert!(
        why.contains("reports a death, which was not recorded"),
        "{why}"
    );
    // Also when it would be refused for something else: a discharge, or a person with no name (RV-10).
    for (from, to) in [("ADT^A28", "ADT^A03"), ("^^^LOCAL||", "^^^LOCAL||^~")] {
        let control = tag("N");
        let dead = message(&control, "M\u{fc}ller")
            .replace("|F\r", "|F||||||||||||||||||||||Y\r")
            .replace(from, to);
        s.write_all(&mllp::frame(&latin_1(dead))).await.unwrap();
        assert_eq!(code(&read_ack(&mut s).await.unwrap()), "AR");
        let why = kept(&db, &control).await[0].0.clone();
        assert!(
            why.contains("reports a death, which was not recorded"),
            "{why}"
        );
    }
    s.write_all(&mllp::frame(b"\xff\xfe not a message"))
        .await
        .unwrap();
    assert_eq!(read_ack(&mut s).await, None);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn every_merged_holder_must_lead_to_the_named_record() {
    use electronic_patient_record::adt_feed::{self, FeedIdentity};
    let db = db().await;
    let who = FeedIdentity {
        agent: FEED_AGENT.into(),
        peer: None,
        peer_certificate: None,
        kept_answer: KeptAnswer::Reject,
        processing_id: None,
        rules: Default::default(),
    };
    let (mrn, old, family, birth) = (tag("mrn"), tag("old"), tag("Maple"), dob());
    let register = adt("A28", &tag("G"), &mrn, &family, &birth, "");
    let ack = adt_feed::process(&db, &register, &who, "R", "20261117090000")
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let survivor = by_mrn(&db, &mrn).await[0].clone();
    let mut body = serde_json::to_value(&survivor.patient).unwrap();
    body["identifiers"][0]["value"] = serde_json::json!(old);
    let mut ids: Vec<_> = (0..51).map(|_| uuid::Uuid::new_v4().to_string()).collect();
    ids.sort();
    let merged = async |sources: &[String], target: &str| {
        sqlx::query(
            "INSERT INTO patient_versions (patient_id, version, author, body)
                     SELECT unnest($1::uuid[]), 1, 'test', $2",
        )
        .bind(sources)
        .bind(&body)
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO patient_link_versions
                     (link_id,version,author,reason,source_patient_id,target_patient_id,status)
                     SELECT gen_random_uuid(),1,'test','same person',source,$2::uuid,'active'
                     FROM unnest($1::uuid[]) AS source",
        )
        .bind(sources)
        .bind(target)
        .execute(&db)
        .await
        .unwrap();
    };
    let update = |control: &str, phone: &str| {
        adt(
            "A08",
            control,
            &mrn,
            &family,
            &birth,
            &format!("|||||{phone}"),
        )
        .replace("^^^LOCAL||", &format!("^^^LOCAL~{old}^^^LOCAL||"))
    };
    merged(&ids[..50], &survivor.id).await;
    let first = update(&tag("G"), "01632960008");
    let ack = adt_feed::process(&db, &first, &who, "U", "20261117090100")
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let before = by_mrn(&db, &mrn).await[0].version;
    assert_eq!(before, 2);

    // The last record shares the old number but was merged into a different person.
    let other = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO patient_versions (patient_id, version, author, body)
                 VALUES ($1::uuid, 1, 'test', $2)",
    )
    .bind(&other)
    .bind(serde_json::json!({"names":[{"family":"Other"}]}))
    .execute(&db)
    .await
    .unwrap();
    merged(&ids[50..], &other).await;
    let control = tag("G");
    let second = update(&control, "01632960009");
    let ack = adt_feed::process(&db, &second, &who, "V", "20261117090200")
        .await
        .unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert_eq!(kept(&db, &control).await.len(), 1);
    assert_eq!(by_mrn(&db, &mrn).await[0].version, before);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_number_of_a_record_merged_away_registers_nobody_and_waits_for_a_person() {
    // AD-7: the two records differ so much by now that the matcher would not call the message a possible duplicate.
    use electronic_patient_record::links;
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (kept_mrn, gone_mrn) = (tag("mrn"), tag("mrn"));
    let (gone_family, gone_dob) = (tag("Gone"), dob());
    for (mrn, family, d) in [
        (&kept_mrn, tag("Kept"), dob()),
        (&gone_mrn, gone_family.clone(), gone_dob.clone()),
    ] {
        let ack = send(&mut s, &adt("A28", &tag("G"), mrn, &family, &d, ""))
            .await
            .unwrap();
        assert_eq!(code(&ack), "AA", "{ack}");
    }
    let survivor = by_mrn(&db, &kept_mrn).await[0].clone();
    // Found to be one person, and corrected to say so, which is why they could be merged.
    let gone = by_mrn(&db, &gone_mrn).await[0].clone();
    let source = gone.id.clone();
    let mut corrected = gone.patient.clone();
    corrected.names.clone_from(&survivor.patient.names);
    corrected
        .birth_date
        .clone_from(&survivor.patient.birth_date);
    let mut tx = db.begin().await.unwrap();
    patients_store::update(&mut *tx, &source, gone.version, "admin", None, &corrected)
        .await
        .unwrap();
    links::merge(&mut *tx, &survivor.id, &source, "admin", "same person")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let control = tag("G");
    let update = adt(
        "A08",
        &control,
        &gone_mrn,
        &gone_family,
        &gone_dob,
        "|||||01632960007",
    );
    let ack = send(&mut s, &update).await.unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert!(ack.contains("merged into another"), "{ack}");
    assert_eq!(kept(&db, &control).await.len(), 1);
    assert_eq!(
        by_mrn(&db, &gone_mrn).await.len(),
        0,
        "nobody was registered with it"
    );
    let holding: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM patient_current WHERE body::text LIKE '%' || $1 || '%'",
    )
    .bind(&gone_mrn)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(holding, 1, "the record merged away, and no third one");
    let now = patients_store::current(&db, &survivor.id).await.unwrap();
    assert_eq!(now.version, survivor.version, "nothing changed");

    // A message that names the surviving record too is about it.
    let both = adt(
        "A08",
        &tag("G"),
        &kept_mrn,
        survivor.patient.names[0].family.as_deref().unwrap(),
        &survivor
            .patient
            .birth_date
            .clone()
            .unwrap()
            .replace('-', ""),
        "|||||01632960008",
    )
    .replace("^^^LOCAL||", &format!("^^^LOCAL~{gone_mrn}^^^LOCAL||"));
    let ack = send(&mut s, &both).await.unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");

    // So is one that names it by a national number and carries the number of the record merged away. That number is no
    // correction of the surviving record's own, which would then find nobody (RV-11).
    let nhs = format!("{}^^^NHS^NH", national());
    let own = format!("{kept_mrn}^^^LOCAL");
    let theirs = format!("{gone_mrn}^^^LOCAL");
    for (numbers, phone) in [
        (format!("{own}~{nhs}"), "01632960009"),
        (format!("{nhs}~{theirs}"), "01632960010"),
    ] {
        let message = adt(
            "A08",
            &tag("G"),
            "MRN",
            survivor.patient.names[0].family.as_deref().unwrap(),
            &survivor
                .patient
                .birth_date
                .clone()
                .unwrap()
                .replace('-', ""),
            &format!("|||||{phone}"),
        )
        .replace("MRN^^^LOCAL", &numbers);
        let ack = send(&mut s, &message).await.unwrap();
        assert_eq!(code(&ack), "AA", "{ack}");
    }
    let now = patients_store::current(&db, &survivor.id).await.unwrap();
    assert!(
        now.patient
            .telecom
            .iter()
            .any(|t| t.value.contains("960010")),
        "the message was applied: {:?}",
        now.patient.telecom
    );
    assert_eq!(by_mrn(&db, &kept_mrn).await.len(), 1, "still found by it");
    assert!(
        !now.patient.identifiers.iter().any(|i| i.value == gone_mrn),
        "and does not hold the other's, which an undone merge gives back"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_dated_in_the_future_does_not_hold_back_the_right_ones() {
    // AD-10: its time was kept for ever, and every update for the patient refused until that day came.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (mrn, family, d) = (tag("mrn"), tag("Ahead"), dob());
    let at = |m: String, t: &str| m.replace("20261021090000", t);
    let control = tag("F");
    let ahead = at(
        adt("A28", &control, &mrn, &family, &d, ""),
        "20620101090000",
    );
    assert_eq!(code(&send(&mut s, &ahead).await.unwrap()), "AA");
    let known: Option<bool> = sqlx::query_scalar(
        "SELECT (detail->>'message_time_known')::boolean FROM audit_events WHERE detail->>'control_id' = $1",
    )
    .bind(control_digest(FEED_AGENT, &control))
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(known, Some(false));
    // One kept before this rule is passed over.
    let id = by_mrn(&db, &mrn).await[0].id.clone();
    sqlx::query(
        "INSERT INTO feed_message_times (agent, patient_id, message_time, control_id)
         VALUES ($1, $2::uuid, '2062-01-01T09:00:00Z', 'before')",
    )
    .bind(FEED_AGENT)
    .bind(&id)
    .execute(&db)
    .await
    .unwrap();
    let right = adt("A08", &tag("F"), &mrn, &family, &d, "|||||01632960009");
    let ack = send(&mut s, &right).await.unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, 2);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_unknown_sex_on_a_message_leaves_the_recorded_one() {
    // AD-6, end to end.
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (mrn, family, d) = (tag("mrn"), tag("Sex"), dob());
    let first = adt("A28", &tag("X"), &mrn, &family, &d, "");
    assert_eq!(code(&send(&mut s, &first).await.unwrap()), "AA");
    for unknown in ["U", "A", "N"] {
        let again = adt("A08", &tag("X"), &mrn, &family, &d, "")
            .replace(&format!("||{d}|F"), &format!("||{d}|{unknown}"));
        assert!(again.contains(&format!("|{unknown}\r")), "{again}");
        assert_eq!(code(&send(&mut s, &again).await.unwrap()), "AA");
    }
    let now = by_mrn(&db, &mrn).await[0].clone();
    assert_eq!(now.version, 1);
    assert_eq!(
        now.patient.sex,
        Some(electronic_patient_record_matcher::AdministrativeSex::Female)
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_with_nothing_to_change_looks_again_once_it_has_its_turn() {
    // AD-33: while an older message is changing the record, a newer one that repeats what was held planned to do
    // nothing, and the older change stood. This connection takes the older message's place: it holds the feed's lock
    // for the patient until the newer message waits for it, and changes the record.
    use sqlx::Connection;
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (mrn, family, d) = (tag("mrn"), tag("Race"), dob());
    let first = adt("A28", &tag("R"), &mrn, &family, &d, "");
    assert_eq!(code(&send(&mut s, &first).await.unwrap()), "AA");
    let held = by_mrn(&db, &mrn).await[0].clone();

    let url = std::env::var("DB_URL").unwrap();
    let mut older = sqlx::PgConnection::connect(&url).await.unwrap();
    let mut tx = older.begin().await.unwrap();
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('feed-order:' || $1 || ':' || $2, 0))",
    )
    .bind(FEED_AGENT)
    .bind(&held.id)
    .execute(&mut *tx)
    .await
    .unwrap();
    let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let newer = adt("A08", &tag("R"), &mrn, &family, &d, "");
    s.write_all(&mllp::frame(newer.as_bytes())).await.unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let n: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
            )
            .bind(backend)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
            if n > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the message with nothing to change waits its turn");
    let mut changed = held.patient.clone();
    changed.sex = Some(electronic_patient_record_matcher::AdministrativeSex::Other);
    patients_store::update(&mut *tx, &held.id, held.version, "older", None, &changed)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let ack = read_ack(&mut s).await.unwrap();
    assert_eq!(code(&ack), "AE", "sent again, it finds the change: {ack}");
    let ack = send(&mut s, &newer).await.unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let now = by_mrn(&db, &mrn).await[0].clone();
    assert_eq!(
        now.patient.sex, held.patient.sex,
        "the newer message stands"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_stopping_listener_finishes_what_it_holds_and_answers_nothing_it_did_not_do() {
    // IH-7: stop with a message certainly in hand: it is committed and answered `AA`. An idle connection is closed,
    // nothing new is served, and the listener ends within its bound.
    use sqlx::Connection;
    let db = db().await;
    // The message is held mid-transaction: this connection locks audit_events against writes, and the stop is sent
    // only once Postgres shows the feed's session waiting on that lock, so the finishing branch is taken every time.
    let url = std::env::var("DB_URL").unwrap();
    let mut holder = sqlx::PgConnection::connect(&url).await.unwrap();
    let mut hold = holder.begin().await.unwrap();
    sqlx::query("LOCK TABLE audit_events IN EXCLUSIVE MODE")
        .execute(&mut *hold)
        .await
        .unwrap();
    let held: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *hold)
        .await
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = Config::local(addr);
    config.agent = FEED_AGENT.into();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let served = tokio::spawn(mllp::serve_until(listener, db.clone(), config, stopped));

    let mut idle = TcpStream::connect(addr).await.unwrap();
    let mut busy = TcpStream::connect(addr).await.unwrap();
    let mrn = tag("mrn");
    let message = adt("A28", &tag("S"), &mrn, &tag("Stop"), &dob(), "");
    busy.write_all(&mllp::frame(message.as_bytes()))
        .await
        .unwrap();
    let waiting = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let n: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
            )
            .bind(held)
            .fetch_one(&mut *hold)
            .await
            .unwrap();
            if n > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(waiting.is_ok(), "the feed never reached the audit write");
    stop.send(true).unwrap();
    // Stopping does not abandon it: let it go and it finishes.
    tokio::time::sleep(Duration::from_millis(200)).await;
    hold.rollback().await.unwrap();

    let answer = read_ack(&mut busy)
        .await
        .expect("the message in hand is answered");
    assert_eq!(code(&answer), "AA", "{answer}");
    assert_eq!(by_mrn(&db, &mrn).await.len(), 1, "an AA with no change");
    let mut byte = [0u8; 1];
    let closed = tokio::time::timeout(Duration::from_secs(2), idle.read(&mut byte)).await;
    assert!(
        matches!(closed, Ok(Ok(0) | Err(_))),
        "the idle connection was closed: {closed:?}"
    );
    tokio::time::timeout(mllp::STOP_WAIT + Duration::from_secs(1), served)
        .await
        .expect("the listener ended within its bound")
        .unwrap();
    // Nothing is listening now.
    match TcpStream::connect(addr).await {
        Err(_) => {}
        Ok(mut late) => {
            let _ = late.write_all(&mllp::frame(message.as_bytes())).await;
            assert_eq!(read_ack(&mut late).await, None);
        }
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_message_from_a_sender_this_feed_does_not_take_is_kept_not_applied() {
    // IH-6: the feed takes REG at CLINIC, version 2.5, A28 and A08 only.
    let db = db().await;
    let addr = start(&db, |c| {
        c.rules = electronic_patient_record::adt_feed::SenderRules {
            applications: vec!["REG^CLINIC".into()],
            versions: vec!["2.5".into()],
            events: vec!["A28".into(), "A08".into()],
        };
    })
    .await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let mrn = tag("mrn");
    let good = adt("A28", &tag("R"), &mrn, &tag("Rule"), &dob(), "");
    assert_eq!(code(&send(&mut s, &good).await.unwrap()), "AA");
    for (why, message) in [
        (
            "another application",
            adt("A28", &tag("R"), &tag("mrn"), &tag("Rule"), &dob(), "")
                .replace("|REG|CLINIC|", "|OTHER|CLINIC|"),
        ),
        (
            "another facility",
            adt("A28", &tag("R"), &tag("mrn"), &tag("Rule"), &dob(), "")
                .replace("|REG|CLINIC|", "|REG|ELSEWHERE|"),
        ),
        (
            "another version",
            adt("A28", &tag("R"), &tag("mrn"), &tag("Rule"), &dob(), "")
                .replace("|P|2.5\r", "|P|2.4\r"),
        ),
        (
            "another event",
            adt("A04", &tag("R"), &tag("mrn"), &tag("Rule"), &dob(), ""),
        ),
    ] {
        let mrn = message
            .split("PID|1||")
            .nth(1)
            .unwrap()
            .split('^')
            .next()
            .unwrap()
            .to_string();
        let ack = send(&mut s, &message).await.unwrap();
        assert_eq!(code(&ack), "AR", "{why}: {ack}");
        assert!(ack.contains("kept for review"), "{why}: {ack}");
        assert!(by_mrn(&db, &mrn).await.is_empty(), "{why} was applied");
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_sample_set_goes_through_the_feed_as_its_readme_says() {
    // IH-11: the synthetic samples, sent in order through a production feed, for one patient.
    let db = db().await;
    let addr = start(&db, |c| c.processing_id = Some('P')).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../operations/hl7/samples");
    let mrn = tag("mrn");
    // A family name and birth date of this run's own: with the samples' fixed ones, the duplicate check rightly finds
    // the patient an earlier run left in a shared database, and the first message is refused.
    let (family, born) = (tag("Sample"), dob());
    let mut n = 0;
    let mut send_file = async |name: &str| {
        n += 1;
        let text = std::fs::read_to_string(dir.join(format!("{name}.hl7")))
            .unwrap()
            .trim_end()
            .lines()
            .collect::<Vec<_>>()
            .join("\r")
            .replace("{{control}}", &tag(&format!("S{n}")))
            .replace("{{mrn}}", &mrn)
            .replace("|Sample^", &format!("|{family}^"))
            .replace("|19800314|", &format!("|{born}|"))
            // The national test number would match patients an earlier run left in a shared database.
            .replace("~9434765919^^^NHS^NH", "");
        code(&send(&mut s, &text).await.unwrap()).to_string()
    };
    for (name, want) in [
        ("a28-register", "AA"),
        ("a08-update", "AA"),
        ("a01-admit", "AA"),
        ("a04-outpatient", "AA"),
        ("a31-update-person", "AA"),
        ("a08-death", "AA"),
        ("a28-training", "AR"),
        ("oru-not-handled", "AR"),
        ("no-pid", "AR"),
        ("bad-national-number", "AR"),
    ] {
        assert_eq!(send_file(name).await, want, "{name}");
    }
    let stored = by_mrn(&db, &mrn).await;
    assert_eq!(stored.len(), 1, "one patient");
    let id = stored[0].id.clone();
    assert!(
        death_store::answer(&db, &id).await.unwrap().holds_contact(),
        "the death report holds contact"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_dry_run_says_what_a_message_would_do_and_keeps_nothing() {
    // IH-11: the real path, rolled back. No patient, version, queue entry, audit row or count is left.
    use electronic_patient_record::adt_feed::{self, FeedIdentity};
    let db = db().await;
    let agent = tag("mllp:dry");
    let who = FeedIdentity {
        agent: agent.clone(),
        peer: None,
        peer_certificate: None,
        kept_answer: KeptAnswer::Reject,
        processing_id: None,
        rules: Default::default(),
    };
    let count = |sql: &'static str| {
        let (db, agent) = (db.clone(), agent.clone());
        async move {
            sqlx::query_scalar::<_, i64>(AssertSqlSafe(sql))
                .bind(agent)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };
    let trail = "SELECT count(*) FROM audit_events WHERE agent = $1";
    let queue = "SELECT count(*) FROM feed_refusals WHERE agent = $1";
    let (mrn, family, d) = (tag("mrn"), tag("Dry"), dob());
    let register = adt("A28", &tag("D"), &mrn, &family, &d, "");
    let metrics_before = electronic_patient_record::metrics::render().unwrap();

    let tried = adt_feed::dry_run(&db, &register, &who).await;
    assert_eq!(tried.would, "created", "{tried:?}");
    assert!(
        tried
            .acknowledgement
            .as_deref()
            .is_some_and(|a| a.contains("MSA|AA|")),
        "{tried:?}"
    );
    assert!(
        by_mrn(&db, &mrn).await.is_empty(),
        "a dry run created a patient"
    );
    assert_eq!(count(trail).await, 0, "a dry run left an audit row");

    // Now for real, then a dry run of an update says updated and changes nothing.
    let ack = adt_feed::process(&db, &register, &who, "A1", "20261117090000")
        .await
        .unwrap();
    assert!(ack.contains("MSA|AA|"), "{ack}");
    let rows = count(trail).await;
    let update = adt("A08", &tag("D"), &mrn, &family, &d, "|||||01632960009");
    let tried = adt_feed::dry_run(&db, &update, &who).await;
    assert_eq!(tried.would, "updated", "{tried:?}");
    assert_eq!(by_mrn(&db, &mrn).await[0].version, 1);
    assert_eq!(count(trail).await, rows);

    // A refusal is said, with the answer the feed would give, and is not kept.
    let conflict = adt("A08", &tag("D"), &mrn, &family, &dob(), "");
    let tried = adt_feed::dry_run(&db, &conflict, &who).await;
    assert_eq!(tried.would, "refused", "{tried:?}");
    assert!(
        tried.reasons.iter().any(|r| r.contains("birth date")),
        "{tried:?}"
    );
    assert!(
        tried
            .acknowledgement
            .as_deref()
            .is_some_and(|a| a.contains("MSA|AR|")),
        "{tried:?}"
    );
    assert_eq!(count(queue).await, 0, "a dry run kept a refusal");
    assert_eq!(count(trail).await, rows);
    let feed_series = |m: &str| {
        m.lines()
            .filter(|l| l.contains(&format!("sender=\"{agent}\"")))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    // Only the one real message was counted.
    assert!(feed_series(&metrics_before).is_empty());
    assert_eq!(
        feed_series(&electronic_patient_record::metrics::render().unwrap()).len(),
        1
    );
}

/// The listener the service starts: `Running::start` serves until it is stopped, `keep` holds it for `stop_kept`, and a
/// second `stop_kept` has nothing to stop.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_started_listener_serves_until_the_kept_one_is_stopped() {
    let db = db().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = Config::local(addr);
    config.agent = FEED_AGENT.into();
    mllp::keep(mllp::Running::start(
        &electronic_patient_record::runtime::Runtime::current(),
        listener,
        db.clone(),
        config,
    ));

    let mut stream = TcpStream::connect(addr).await.unwrap();
    let message = adt(
        "A28",
        &format!("RUN{}", mixed() % 1_000_000_000),
        &format!("RUN{}", mixed() % 1_000_000_000),
        &tag("Run"),
        &dob(),
        "",
    );
    let mut framed = vec![VT];
    framed.extend_from_slice(message.as_bytes());
    framed.extend_from_slice(&[FS, CR]);
    stream.write_all(&framed).await.unwrap();
    let ack = read_ack(&mut stream).await.expect("an answer");
    assert!(ack.contains("MSA|AA|"), "{ack}");
    drop(stream);

    assert!(mllp::stop_kept().await, "the listener stops in time");
    assert!(mllp::stop_kept().await, "nothing kept is a clean stop");
    let refused = TcpStream::connect(addr).await;
    assert!(refused.is_err(), "the stopped listener accepts nobody");
}

/// A dry run says what the feed would do without keeping anything: text that is not HL7, a message type it does not
/// take, and a message for another processing id are each said, and none touches the record.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_dry_run_names_text_that_is_not_hl7_a_type_not_taken_and_a_wrong_processing_id() {
    use electronic_patient_record::adt_feed::{self, FeedIdentity, WRONG_PROCESSING_ID};
    let db = db().await;
    let who = |processing_id| FeedIdentity {
        agent: tag("mllp:dry-kinds"),
        peer: None,
        peer_certificate: None,
        kept_answer: KeptAnswer::Reject,
        processing_id,
        rules: Default::default(),
    };

    let nonsense = adt_feed::dry_run(&db, "this is not a message", &who(None)).await;
    assert_eq!(nonsense.would, "not-hl7", "{nonsense:?}");
    assert!(nonsense.acknowledgement.is_none(), "{nonsense:?}");

    let other_type = adt("A99", &tag("D"), &tag("mrn"), &tag("Kind"), &dob(), "");
    let refused = adt_feed::dry_run(&db, &other_type, &who(None)).await;
    assert_eq!(refused.would, "refused", "{refused:?}");
    assert!(
        refused.reasons.iter().any(|r| r.contains("is not handled")),
        "{refused:?}"
    );
    assert!(
        refused
            .acknowledgement
            .as_deref()
            .is_some_and(|a| a.contains("MSA|AR|")),
        "{refused:?}"
    );

    // The message's own processing id is P; a deployment taking T refuses it, and says so.
    let valid = adt("A28", &tag("D"), &tag("mrn"), &tag("Kind"), &dob(), "");
    let wrong = adt_feed::dry_run(&db, &valid, &who(Some('T'))).await;
    assert_eq!(wrong.would, "refused", "{wrong:?}");
    assert!(
        wrong.reasons.iter().any(|r| r == WRONG_PROCESSING_ID),
        "{wrong:?}"
    );
}

/// A valid national number that no other test or earlier run is likely to hold.
fn national() -> String {
    loop {
        let nine = format!("7{:08}", mixed() % 100_000_000);
        if let Some(n) = (0..10)
            .map(|check| format!("{nine}{check}"))
            .find(|n| electronic_patient_record_matcher::is_valid_national_number(n))
        {
            return n;
        }
    }
}

/// The patients a lookup by `system|value` finds.
async fn holding(db: &PgPool, identifier: String) -> Vec<patients_store::Stored> {
    patients_store::search(
        db,
        &Search {
            identifier: Some(identifier),
            ..Search::default()
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn numbers_of_two_patients_on_one_message_wait_for_a_person_in_either_order() {
    // AC-1, H-021: every number on the message is looked up, not the first that finds somebody.
    use electronic_patient_record::adt_feed::{self, FeedIdentity};
    use electronic_patient_record_matcher::{
        HumanName, Identifier, NATIONAL_NUMBER_SYSTEM, Patient,
    };
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let (first, other, shared, nhs) = (tag("a"), tag("b"), tag("c"), national());
    let (family, born) = (tag("First"), dob());
    let system = |authority: &str| format!("urn:hl7v2:{authority}");

    let ack = send(&mut s, &adt("A28", &tag("N"), &first, &family, &born, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let a = by_mrn(&db, &first).await[0].id.clone();
    // Others on record: one with a number of another system, one with a national number, two that share a number.
    for (system, value) in [
        (system("OTHER"), other.clone()),
        (NATIONAL_NUMBER_SYSTEM.to_string(), nhs.clone()),
        (system("SHARED"), shared.clone()),
        (system("SHARED"), shared.clone()),
    ] {
        let name = tag("Else");
        let person = Patient {
            names: vec![HumanName {
                given: vec![given_of(&name)],
                family: Some(name),
            }],
            birth_date: Some(iso(&dob())),
            identifiers: vec![Identifier { system, value }],
            ..Default::default()
        };
        patients_store::create(&db, "t", None, &person)
            .await
            .unwrap();
    }

    let who = FeedIdentity {
        agent: tag("mllp:dry"),
        peer: None,
        peer_certificate: None,
        kept_answer: KeptAnswer::Reject,
        processing_id: None,
        rules: Default::default(),
    };
    let death = format!("{}20261104", "|".repeat(21));
    let mine = format!("{first}^^^LOCAL");
    for theirs in [
        format!("{other}^^^OTHER"),
        format!("{nhs}^^^NHS^NH"),
        format!("{shared}^^^SHARED"),
    ] {
        for numbers in [
            format!("{mine}~{theirs}"),
            format!("{theirs}~{mine}"),
            format!("{mine}~~{theirs}"),
            format!("~{mine}~{theirs}"),
        ] {
            let message = adt("A31", &tag("N"), "MRN", &family, &born, &death)
                .replace("MRN^^^LOCAL", &numbers);
            let tried = adt_feed::dry_run(&db, &message, &who).await;
            assert_eq!(tried.would, "refused", "{numbers}: {tried:?}");
            let ack = send(&mut s, &message).await.unwrap();
            assert_eq!(code(&ack), "AR", "{numbers}: {ack}");
            assert!(ack.contains("kept for review by a person"), "{ack}");
            assert!(ack.contains("patients carry"), "{ack}");
            for value in [&first, &other, &shared, &nhs] {
                assert!(!ack.contains(value.as_str()), "a number in the answer");
            }
            let now = patients_store::current(&db, &a).await.unwrap();
            assert_eq!(now.version, 1, "{numbers}");
            assert!(
                death_store::list(&db, &a).await.unwrap().is_empty(),
                "a death was reported about somebody: {numbers}"
            );
        }
    }
    assert_eq!(
        holding(&db, format!("urn:hl7v2:OTHER|{other}")).await.len(),
        1
    );

    // AC-14: neither a number over the limit nor a second PID can silently go missing.
    let too_many = format!("{mine}{}{other}^^^OTHER", "~".repeat(20));
    let long =
        adt("A31", &tag("N"), "MRN", &family, &born, &death).replace("MRN^^^LOCAL", &too_many);
    let two = adt("A31", &tag("N"), &first, &family, &born, "")
        + &format!("PID|2||{other}^^^OTHER||JONES^SAM||19800314|M{death}\r");
    for (message, reason) in [
        (long, "more than 20 PID-3 repetitions"),
        (two, "more than one PID segment"),
    ] {
        let tried = adt_feed::dry_run(&db, &message, &who).await;
        assert_eq!(tried.would, "refused", "{tried:?}");
        let ack = send(&mut s, &message).await.unwrap();
        assert_eq!(code(&ack), "AR", "{ack}");
        assert!(ack.contains("kept for review by a person"), "{ack}");
        assert!(ack.contains(reason), "{ack}");
        assert!(ack.contains("reports a death"), "{ack}");
        assert!(!ack.contains(&first) && !ack.contains(&other), "{ack}");
    }
    let b = &holding(&db, format!("urn:hl7v2:OTHER|{other}")).await[0].id;
    for id in [&a, b] {
        assert_eq!(patients_store::current(&db, id).await.unwrap().version, 1);
        assert!(death_store::list(&db, id).await.unwrap().is_empty());
    }

    // A second number nobody holds is added to the one patient, and both then find them, in either order.
    let new = tag("d");
    for numbers in [
        format!("{new}^^^OTHER~{mine}"),
        format!("{mine}~{new}^^^OTHER"),
    ] {
        let message =
            adt("A31", &tag("N"), "MRN", &family, &born, "").replace("MRN^^^LOCAL", &numbers);
        let ack = send(&mut s, &message).await.unwrap();
        assert_eq!(code(&ack), "AA", "{numbers}: {ack}");
        assert_eq!(
            patients_store::current(&db, &a).await.unwrap().version,
            2,
            "{numbers}"
        );
    }
    assert_eq!(
        holding(&db, format!("urn:hl7v2:OTHER|{new}")).await[0].id,
        a
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_number_given_to_somebody_else_meanwhile_is_not_added_by_the_feed() {
    // AC-1: the lookup is made again in the transaction that writes, under the lock every change of identifiers takes.
    use electronic_patient_record_matcher::Identifier;
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let people = [0, 1].map(|_| (tag("m"), tag("Race"), dob()));
    for (mrn, family, born) in &people {
        let ack = send(&mut s, &adt("A28", &tag("R"), mrn, family, born, ""))
            .await
            .unwrap();
        assert_eq!(code(&ack), "AA", "{ack}");
    }
    let [(mrn, family, born), (theirs, ..)] = &people;
    let them = by_mrn(&db, theirs).await[0].clone();
    let number = tag("n");

    // A person is giving the number to the second patient, and has not finished.
    let second = PgPool::connect(&std::env::var("DB_URL").unwrap())
        .await
        .unwrap();
    let mut edit = second.begin().await.unwrap();
    let mut changed = them.patient.clone();
    changed.identifiers.push(Identifier {
        system: "urn:hl7v2:OTHER".into(),
        value: number.clone(),
    });
    patients_store::update(&mut *edit, &them.id, 1, "clerk", Some("found"), &changed)
        .await
        .unwrap();

    let message = adt("A31", &tag("R"), "MRN", family, born, "")
        .replace("MRN^^^LOCAL", &format!("{mrn}^^^LOCAL~{number}^^^OTHER"));
    let sent = tokio::spawn(async move { send(&mut s, &message).await });
    let mut waiting = false;
    for _ in 0..40 {
        waiting = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_database d ON d.oid = l.database
                             WHERE d.datname = current_database() AND l.locktype = 'advisory' AND NOT l.granted)",
        )
        .fetch_one(&second)
        .await
        .unwrap();
        if waiting {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    edit.commit().await.unwrap();
    let ack = sent.await.unwrap().unwrap();
    assert!(waiting, "the feed did not wait for the edit: {ack}");
    assert_eq!(code(&ack), "AR", "{ack}");
    let held = holding(&db, format!("urn:hl7v2:OTHER|{number}")).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].id, them.id);
    assert_eq!(by_mrn(&db, mrn).await[0].version, 1);
}

/// H-021: a word sent where there is no hospital number is nobody's number. Taken for one, the second person sent with
/// it was written over the first: their name, birth date and telephone.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn two_people_sent_with_a_word_for_a_number_are_two_records() {
    let db = db().await;
    let addr = start(&db, |_| {}).await;
    let mut s = TcpStream::connect(addr).await.unwrap();
    let held = |family: String| {
        let db = &db;
        async move {
            let by_family = Search {
                family: Some(family),
                ..Search::default()
            };
            patients_store::search(db, &by_family).await.unwrap()
        }
    };
    let (first, second) = (tag("One"), tag("Two"));
    // The first arrives with no birth date, as somebody unidentified does.
    let ack = send(&mut s, &adt("A28", "W1", "UNKNOWN", &first, "", ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let d = dob();
    let ack = send(&mut s, &adt("A28", "W2", "UNKNOWN", &second, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AA", "{ack}");
    let one = held(first).await;
    assert_eq!(one.len(), 1, "the first person is still on record");
    assert_eq!((one[0].version, &one[0].patient.birth_date), (1, &None));
    let two = held(second.clone()).await;
    assert_eq!(two.len(), 1);
    assert_eq!(two[0].patient.birth_date.as_deref(), Some(iso(&d).as_str()));
    for record in [&one[0], &two[0]] {
        assert_eq!(record.patient.identifiers, [], "the word is not kept");
    }
    // With no number to know them by, a later message about the second is for a person to match.
    let ack = send(&mut s, &adt("A08", "W3", "UNKNOWN", &second, &d, ""))
        .await
        .unwrap();
    assert_eq!(code(&ack), "AR", "{ack}");
    assert_eq!(held(second).await.len(), 1);
}

//! The AC-11 data checks (`operations/data-checks/ac-11-*.sql`) against Postgres: what the identity defects AC-1, AC-2
//! and AC-5 may have left before 2026-12-18. Each lists the shape its defect left and not the near misses beside it.

use serde_json::{Value, json};
use sqlx::{PgPool, Row};

const SHARED: &str = include_str!("../../operations/data-checks/ac-11-shared-identifiers.sql");
const REPEATS: &str =
    include_str!("../../operations/data-checks/ac-11-same-name-and-birth-date.sql");
const ERASED: &str = include_str!("../../operations/data-checks/ac-11-erased-given-names.sql");
const WORDS: &str = include_str!("../../operations/data-checks/h-021-words-for-numbers.sql");
const NATIONAL: &str = "https://fhir.nhs.uk/Id/nhs-number";
const FEED: &str = "HL7 ADT A31 sha256:0";
const PERSON: &str = "corrected at the desk";

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

async fn uuid(db: &PgPool) -> String {
    sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(db)
        .await
        .expect("uuid")
}

/// A patient with these versions (why, body) in order; its id.
async fn patient(db: &PgPool, drill: bool, versions: &[(&str, Value)]) -> String {
    let id = uuid(db).await;
    for (n, (reason, body)) in (1_i32..).zip(versions) {
        sqlx::query(
            "INSERT INTO patient_versions (patient_id, version, author, reason, body, drill) \
             VALUES ($1::uuid, $2, 'data-check-test', $3, $4, $5)",
        )
        .bind(&id)
        .bind(n)
        .bind(reason)
        .bind(body)
        .bind(drill)
        .execute(db)
        .await
        .expect("insert a version");
    }
    id
}

/// Merge `source` into `target`, and take it back when `reversed`.
async fn merge(db: &PgPool, source: &str, target: &str, reversed: bool) {
    let link = uuid(db).await;
    let statuses: &[&str] = if reversed {
        &["active", "reversed"]
    } else {
        &["active"]
    };
    for (n, status) in (1_i32..).zip(statuses) {
        sqlx::query(
            "INSERT INTO patient_link_versions (link_id, version, author, reason, source_patient_id, \
             target_patient_id, status) VALUES ($1::uuid, $2, 'data-check-test', 'test', $3::uuid, $4::uuid, $5)",
        )
        .bind(&link)
        .bind(n)
        .bind(source)
        .bind(target)
        .bind(status)
        .execute(db)
        .await
        .expect("insert a link");
    }
}

/// The check's rows about these patients, with `columns` read from each.
async fn rows(
    db: &PgPool,
    check: &str,
    columns: &str,
    id_column: &str,
    ours: &[&String],
) -> Vec<sqlx::postgres::PgRow> {
    let sql = format!(
        "SELECT {columns} FROM (\n{}\n) found WHERE {id_column}::text = ANY($1)",
        check.trim_end().trim_end_matches(';')
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(ours.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        .fetch_all(db)
        .await
        .expect("the check runs")
}

fn numbers(list: &[(&str, &str)]) -> Value {
    let identifiers: Vec<Value> = list
        .iter()
        .map(|(system, value)| json!({ "system": system, "value": value }))
        .collect();
    json!({ "names": [{ "family": "Datacheck", "given": ["Ac"] }], "identifiers": identifiers })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_identifier_on_two_current_patients_is_listed_with_the_version_that_added_it() {
    let db = db().await;
    let t = uuid(&db).await;
    let mrn = |name: &str| format!("{name}-{t}");
    let (a, b, gone, undone, trained, left) = (
        mrn("a"),
        mrn("b"),
        mrn("gone"),
        mrn("undone"),
        mrn("trained"),
        mrn("left"),
    );
    let one = |value: &str| numbers(&[("urn:mrn", value)]);
    // AC-1's shape: the feed added A's number to B, whose own number only B holds.
    let first = patient(&db, false, &[(PERSON, one(&a))]).await;
    let second = patient(
        &db,
        false,
        &[
            (PERSON, one(&b)),
            (FEED, numbers(&[("urn:mrn", &b), ("urn:mrn", &a)])),
            (PERSON, numbers(&[("urn:mrn", &b), ("urn:mrn", &a)])),
        ],
    )
    .await;
    // A national number is one number however it was typed. Not a valid one, so that no other test shares it.
    let digits = format!("{t}00");
    let spaced = format!("{} {}", &digits[..4], &digits[4..]);
    let typed = patient(&db, false, &[(PERSON, numbers(&[(NATIONAL, &digits)]))]).await;
    let retyped = patient(&db, false, &[(PERSON, numbers(&[(NATIONAL, &spaced)]))]).await;
    // Merged and taken apart again: two current patients.
    let apart = patient(&db, false, &[(PERSON, one(&undone))]).await;
    let again = patient(&db, false, &[(PERSON, one(&undone))]).await;
    merge(&db, &again, &apart, true).await;
    // Not listed: merged away, a drill record, a number since given up, and one value in two systems.
    let kept = patient(&db, false, &[(PERSON, one(&gone))]).await;
    let away = patient(&db, false, &[(PERSON, one(&gone))]).await;
    merge(&db, &away, &kept, false).await;
    let real = patient(&db, false, &[(PERSON, one(&trained))]).await;
    let drill = patient(&db, true, &[(PERSON, one(&trained))]).await;
    let holds = patient(&db, false, &[(PERSON, one(&left))]).await;
    let held = patient(&db, false, &[(FEED, one(&left)), (PERSON, numbers(&[]))]).await;
    let elsewhere = patient(&db, false, &[(PERSON, numbers(&[("urn:other", &left)]))]).await;

    let ours = [
        &first, &second, &typed, &retyped, &apart, &again, &kept, &away, &real, &drill, &holds,
        &held, &elsewhere,
    ];
    let mut found: Vec<(String, i64, i32, bool)> = rows(
        &db,
        SHARED,
        "patient_id::text AS id, patients, added_in_version, by_feed",
        "patient_id",
        &ours,
    )
    .await
    .iter()
    .map(|r| {
        (
            r.get("id"),
            r.get("patients"),
            r.get("added_in_version"),
            r.get("by_feed"),
        )
    })
    .collect();
    found.sort();
    let mut want = vec![
        (first.clone(), 2, 1, false),
        (second.clone(), 2, 2, true),
        (typed.clone(), 2, 1, false),
        (retyped.clone(), 2, 1, false),
        (apart.clone(), 2, 1, false),
        (again.clone(), 2, 1, false),
    ];
    want.sort();
    assert_eq!(found, want);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn two_current_patients_with_one_name_and_birth_date_are_listed_once() {
    let db = db().await;
    let family = format!("Zz{}", uuid(&db).await.replace('-', ""));
    let who = |family: &str, given: &str, birth: Option<&str>| {
        (
            PERSON,
            json!({ "names": [{ "family": family, "given": [given] }], "birth_date": birth }),
        )
    };
    let born = Some("1950-02-01");
    let first = patient(&db, false, &[who(&family, "Zoë", born)]).await;
    let repeat = patient(&db, false, &[who(&family.to_uppercase(), "zoe", born)]).await;
    // Not listed: a twin, another birth date, none, a drill record, and a repeat already merged.
    let twin = patient(&db, false, &[who(&family, "Mary", born)]).await;
    let other = patient(&db, false, &[who(&family, "Zoe", Some("1950-01-02"))]).await;
    let unknown = patient(&db, false, &[who(&family, "Zoe", None)]).await;
    let unknown_too = patient(&db, false, &[who(&family, "Zoe", None)]).await;
    let drill = patient(&db, true, &[who(&family, "Zoe", born)]).await;
    let merged = patient(&db, false, &[who(&family, "Zoe", born)]).await;
    merge(&db, &merged, &first, false).await;

    let ours = [
        &first,
        &repeat,
        &twin,
        &other,
        &unknown,
        &unknown_too,
        &drill,
        &merged,
    ];
    let found: Vec<(String, String, bool)> = rows(
        &db,
        REPEATS,
        "first_patient_id::text AS a, second_patient_id::text AS b, share_an_identifier AS shared",
        "first_patient_id",
        &ours,
    )
    .await
    .iter()
    .map(|r| (r.get("a"), r.get("b"), r.get("shared")))
    .collect();
    assert_eq!(found, [(first.clone(), repeat.clone(), false)]);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn given_names_a_feed_message_took_off_are_listed_with_what_is_held_now() {
    let db = db().await;
    let named = |given: &[&str]| json!({ "names": [{ "family": "Datacheck", "given": given }] });
    let all = patient(
        &db,
        false,
        &[(PERSON, named(&["Ann", "Marie"])), (FEED, named(&[]))],
    )
    .await;
    let middle = patient(
        &db,
        false,
        &[(PERSON, named(&["Ann", "Marie"])), (FEED, named(&["Ann"]))],
    )
    .await;
    let first = patient(
        &db,
        false,
        &[
            (PERSON, named(&["James", "Robert"])),
            (FEED, named(&["Robert"])),
        ],
    )
    .await;
    let mended = patient(
        &db,
        false,
        &[
            (PERSON, named(&["Ann"])),
            (FEED, named(&[])),
            (PERSON, named(&["Ann"])),
        ],
    )
    .await;
    // Not listed: a person's edit, a name corrected in full, one gained, and a record with no name.
    let person = patient(
        &db,
        false,
        &[(FEED, named(&["Ann", "Marie"])), (PERSON, named(&["Ann"]))],
    )
    .await;
    let corrected = patient(
        &db,
        false,
        &[(PERSON, named(&["Ann", "Marie"])), (FEED, named(&["Zoe"]))],
    )
    .await;
    let gained = patient(
        &db,
        false,
        &[(PERSON, named(&["Ann"])), (FEED, named(&["Ann", "Marie"]))],
    )
    .await;
    let nameless = patient(
        &db,
        false,
        &[(PERSON, json!({})), (FEED, json!({ "names": [] }))],
    )
    .await;

    let ours = [
        &all, &middle, &first, &mended, &person, &corrected, &gained, &nameless,
    ];
    let mut found: Vec<(String, i32, Vec<String>, Vec<String>)> = rows(
        &db,
        ERASED,
        "patient_id::text AS id, version, given_before, given_now",
        "patient_id",
        &ours,
    )
    .await
    .iter()
    .map(|r| {
        (
            r.get("id"),
            r.get("version"),
            r.get("given_before"),
            r.get("given_now"),
        )
    })
    .collect();
    found.sort();
    let list = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut want = vec![
        (all.clone(), 2, list(&["Ann", "Marie"]), list(&[])),
        (middle.clone(), 2, list(&["Ann", "Marie"]), list(&["Ann"])),
        (
            first.clone(),
            2,
            list(&["James", "Robert"]),
            list(&["Robert"]),
        ),
        (mended.clone(), 2, list(&["Ann"]), list(&["Ann"])),
    ];
    want.sort();
    assert_eq!(found, want);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_patient_with_a_word_for_a_number_is_listed_with_the_names_the_record_has_had() {
    let db = db().await;
    let named = |family: &str, value: &str| {
        json!({ "names": [{ "family": family }],
                "identifiers": [{ "system": "urn:hl7v2:WARDS", "value": value }] })
    };
    // Two people whom the feed wrote over each other; one person changed twice under one name; zeros; a real number.
    let mixed = patient(
        &db,
        false,
        &[
            (FEED, named("Ash", "Unknown")),
            (FEED, named("Birch", "Unknown")),
        ],
    )
    .await;
    let alone = patient(
        &db,
        false,
        &[
            (FEED, named("Cedar", "N/A")),
            (PERSON, named("CEDAR", "N/A")),
        ],
    )
    .await;
    let zeros = patient(&db, false, &[(PERSON, named("Elm", "000-0"))]).await;
    let real = patient(&db, false, &[(FEED, named("Fir", "NA-1"))]).await;
    let drill = patient(&db, true, &[(FEED, named("Gum", "UNKNOWN"))]).await;
    let merged = patient(&db, false, &[(FEED, named("Holly", "UNKNOWN"))]).await;
    merge(&db, &merged, &real, false).await;
    let ours = [&mixed, &alone, &zeros, &real, &drill, &merged];
    let found: Vec<(String, String, i64, i64)> = rows(
        &db,
        WORDS,
        "identifier, patient_id::text AS id, family_names, versions_by_feed",
        "patient_id",
        &ours,
    )
    .await
    .iter()
    .map(|r| {
        (
            r.get("identifier"),
            r.get("id"),
            r.get("family_names"),
            r.get("versions_by_feed"),
        )
    })
    .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    for (word, id, names, by_feed) in [
        ("Unknown", mixed, 2, 2),
        ("N/A", alone, 1, 1),
        ("000-0", zeros, 1, 0),
    ] {
        assert!(
            found.contains(&(format!("urn:hl7v2:WARDS|{word}"), id, names, by_feed)),
            "{word}: {found:?}"
        );
    }
}

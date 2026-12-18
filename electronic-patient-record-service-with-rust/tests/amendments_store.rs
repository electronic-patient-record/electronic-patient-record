//! DB-gated (RC-4): an amendment request is append-only versions; the rules of `amendment.rs` hold
//! through the store; a correction can only be applied when the record really has a later version;
//! nothing can be edited or deleted; a reader's notice follows the request.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main amendments_store:: -- --ignored --test-threads=1
//! ```
use electronic_patient_record::allergies::{self, AllergyRecord};
use electronic_patient_record::amendment::{Event, Ground, Notice, State};
use electronic_patient_record::amendments_store as store;
use electronic_patient_record::links;
use electronic_patient_record::observations_store::{self as obs, ObservationRecord, Status};
use electronic_patient_record::patients_store::{self, StoreError};
use electronic_patient_record_matcher::{HumanName, Patient};
use sqlx::{AssertSqlSafe, PgPool, Row};

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

async fn person(db: &PgPool) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = Patient {
        names: vec![HumanName {
            family: Some(format!("Zzam{nanos}")),
            given: vec!["Sam".into()],
        }],
        birth_date: Some("1975-06-01".into()),
        ..Default::default()
    };
    patients_store::create(db, "t", None, &p).await.unwrap().id
}

fn heart(value: f64) -> ObservationRecord {
    ObservationRecord {
        reassesses: None,
        code: "8867-4".into(),
        value: Some(value),
        unit: Some("/min".into()),
        absent_reason: None,
        range: None,
        critical: None,
        effective_at: "2026-10-26T09:30:00Z".into(),
        status: Status::Final,
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_request_runs_its_course_through_the_store_and_every_step_is_kept() {
    let db = db().await;
    let p = person(&db).await;
    let o = obs::create(
        &db,
        &p,
        "nurse",
        None,
        &heart(172.0),
        "UTC",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();

    // A kind that cannot be amended, a version the record lacks, and a blank text are refused.
    for (kind, version, text) in [
        ("Patient", 1, "x"),
        ("Observation", 2, "x"),
        ("Observation", 0, "x"),
        ("Observation", 1, "  "),
    ] {
        let e = store::open(
            &db,
            &p,
            "pat",
            kind,
            &o.id,
            version,
            text,
            jiff::Timestamp::now(),
        )
        .await
        .unwrap_err();
        assert!(
            matches!(e, StoreError::BadQuery(_)),
            "{kind} {version}: {e:?}"
        );
    }
    let e = store::open(
        &db,
        &p,
        "pat",
        "Observation",
        &p,
        1,
        "x",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::NotFound), "{e:?}");

    let a = store::open(
        &db,
        &p,
        "pat",
        "Observation",
        &o.id,
        1,
        "It was 72",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    assert_eq!((a.version, a.request.state.word()), (1, "requested"));
    assert_eq!(
        store::notices(&db, &p, "Observation", &o.id).await.unwrap(),
        vec![Notice::Pending]
    );

    // The rules hold through the store: not by the requester, and a stale version is a conflict.
    let accept = |by: &str| Event::Accept {
        by: by.into(),
        reason: "checked".into(),
    };
    let e = store::advance(
        &db,
        &p,
        &a.id,
        1,
        "pat",
        accept("pat"),
        jiff::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::BadQuery(_)), "{e:?}");
    let e = store::advance(
        &db,
        &p,
        &a.id,
        5,
        "dr",
        accept("dr"),
        jiff::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::Conflict { current: 1 }), "{e:?}");

    let a2 = store::advance(
        &db,
        &p,
        &a.id,
        1,
        "dr",
        accept("dr"),
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    assert_eq!(a2.request.state.word(), "accepted");

    // The correction cannot be applied until the record has it.
    let apply = Event::Apply { version: 2 };
    let e = store::advance(
        &db,
        &p,
        &a.id,
        2,
        "dr",
        apply.clone(),
        jiff::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::BadQuery(_)), "{e:?}");
    obs::update(
        &db,
        &p,
        &o.id,
        1,
        "dr",
        Some("amendment"),
        &heart(72.0),
        "UTC",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    let a3 = store::advance(&db, &p, &a.id, 2, "dr", apply, jiff::Timestamp::now())
        .await
        .unwrap();
    assert_eq!(a3.request.state, State::Applied { version: 2 });
    assert_eq!(
        store::notices(&db, &p, "Observation", &o.id).await.unwrap(),
        vec![Notice::Amended { version: 2 }]
    );
    assert_eq!(store::list(&db, &p).await.unwrap().len(), 1);

    // Every step is kept, with the event that made it.
    let n: i64 = sqlx::query(AssertSqlSafe(format!(
        "SELECT count(*) AS n FROM amendment_versions WHERE amendment_id = '{}'::uuid",
        a.id
    )))
    .fetch_optional(&db)
    .await
    .unwrap()
    .unwrap()
    .try_get("n")
    .unwrap();
    assert_eq!(n, 3);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refusal_keeps_the_patients_statement_with_the_record_and_nothing_can_be_edited() {
    let db = db().await;
    let p = person(&db).await;
    let o = obs::create(
        &db,
        &p,
        "nurse",
        None,
        &heart(80.0),
        "UTC",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    let a = store::open(
        &db,
        &p,
        "pat",
        "Observation",
        &o.id,
        1,
        "Wrong",
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    let denied = store::advance(
        &db,
        &p,
        &a.id,
        1,
        "dr",
        Event::Deny {
            by: "dr".into(),
            ground: Ground::AccurateAndComplete,
            reason: "monitor print-out".into(),
        },
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    let said = store::advance(
        &db,
        &p,
        &a.id,
        denied.version,
        "pat",
        Event::Disagree {
            by: "pat".into(),
            statement: "I was not on that ward".into(),
        },
        jiff::Timestamp::now(),
    )
    .await
    .unwrap();
    assert_eq!(
        store::notices(&db, &p, "Observation", &o.id).await.unwrap(),
        vec![Notice::Refused {
            ground: Ground::AccurateAndComplete,
            disagreement: Some("I was not on that ward".into())
        }]
    );
    // A second statement is refused, and a decided request cannot be withdrawn.
    let e = store::advance(
        &db,
        &p,
        &a.id,
        said.version,
        "pat",
        Event::Withdraw { by: "pat".into() },
        jiff::Timestamp::now(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::BadQuery(_)), "{e:?}");

    // The table refuses edits and deletes.
    for sql in [
        format!(
            "UPDATE amendment_versions SET author = 'x' WHERE amendment_id = '{}'::uuid",
            a.id
        ),
        format!(
            "DELETE FROM amendment_versions WHERE amendment_id = '{}'::uuid",
            a.id
        ),
        "TRUNCATE amendment_versions".to_string(),
    ] {
        let e = sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&db)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("append-only"), "{sql}: {e}");
    }
}

async fn merge(db: &PgPool, target: &str, source: &str) {
    let mut tx = db.begin().await.unwrap();
    links::merge(&mut *tx, target, source, "admin", "same person")
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// How many notices each record shows for an allergy and for an observation, the two ways they are read.
async fn shown(db: &PgPool, patient: &str, allergy: &str, observation: &str) -> (usize, usize) {
    let mut counts = Vec::new();
    for (kind, id) in [
        ("AllergyIntolerance", allergy),
        ("Observation", observation),
    ] {
        let one = store::notices(db, patient, kind, id).await.unwrap();
        let all = store::notices_by_target(db, patient, kind).await.unwrap();
        assert_eq!(all.get(id).map_or(&[][..], Vec::as_slice), one, "{kind}");
        counts.push(one.len());
    }
    (counts[0], counts[1])
}

/// AC-3, H-035: a request made through the surviving record is about an entry of the one merged into it. The notice goes
/// where the entry goes when they are taken apart, and the request can still be decided there.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_disputed_entry_keeps_its_notice_through_an_unmerge() {
    let db = db().await;
    let now = jiff::Timestamp::now;
    let (a, b, c) = (person(&db).await, person(&db).await, person(&db).await);
    let record: AllergyRecord = serde_json::from_value(
        serde_json::json!({ "substance": "penicillin", "status": "active" }),
    )
    .unwrap();
    let allergy = allergies::create(&db, &a, "nurse", None, &record)
        .await
        .unwrap()
        .id;
    let pulse = obs::create(&db, &a, "nurse", None, &heart(172.0), "UTC", now())
        .await
        .unwrap()
        .id;
    let own = allergies::create(&db, &c, "nurse", None, &record)
        .await
        .unwrap()
        .id;
    merge(&db, &b, &a).await;
    merge(&db, &c, &b).await;
    let mut asked = Vec::new();
    for (kind, id) in [
        ("AllergyIntolerance", &allergy),
        ("Observation", &pulse),
        ("AllergyIntolerance", &own),
    ] {
        asked.push(
            store::open(&db, &c, "pat", kind, id, 1, "Wrong", now())
                .await
                .unwrap()
                .id,
        );
    }
    assert_eq!(
        shown(&db, &c, &allergy, &pulse).await,
        (1, 1),
        "while merged"
    );

    // The chain is cut above B: A is still part of B. Then A stands alone.
    links::unmerge(&db, &c, &b, "admin", "different people")
        .await
        .unwrap();
    assert_eq!(
        shown(&db, &b, &allergy, &pulse).await,
        (1, 1),
        "on B, which holds A"
    );
    assert_eq!(
        shown(&db, &c, &allergy, &pulse).await,
        (0, 0),
        "C has no such entry"
    );
    links::unmerge(&db, &b, &a, "admin", "different people")
        .await
        .unwrap();
    assert_eq!(shown(&db, &a, &allergy, &pulse).await, (1, 1), "on A alone");
    assert_eq!(
        shown(&db, &b, &allergy, &pulse).await,
        (0, 0),
        "B has no such entry"
    );
    // The request about C's own allergy is nobody else's.
    assert_eq!(shown(&db, &c, &own, &pulse).await, (1, 0));
    assert_eq!(store::list(&db, &a).await.unwrap().len(), 2);
    assert_eq!(store::list(&db, &b).await.unwrap().len(), 0);
    // The record it was asked through keeps the request, so it is not lost to the person who asked.
    assert_eq!(store::list(&db, &c).await.unwrap().len(), 3);

    // It is decided on the record that holds the entry, and only there.
    let accept = || Event::Accept {
        by: "dr".into(),
        reason: "checked".into(),
    };
    let e = store::advance(&db, &c, &asked[0], 1, "dr", accept(), now())
        .await
        .unwrap_err();
    assert!(
        matches!(&e, StoreError::BadQuery(m) if m.contains("not on this record")),
        "{e:?}"
    );
    let e = store::advance(&db, &b, &asked[0], 1, "dr", accept(), now())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::NotFound), "{e:?}");
    store::advance(&db, &a, &asked[0], 1, "dr", accept(), now())
        .await
        .unwrap();
    let mut mended = record.clone();
    mended.substance = "latex".into();
    allergies::update(&db, &a, &allergy, 1, "dr", Some("amendment"), &mended)
        .await
        .unwrap();
    store::advance(
        &db,
        &a,
        &asked[0],
        2,
        "dr",
        Event::Apply { version: 2 },
        now(),
    )
    .await
    .unwrap();
    assert_eq!(
        store::notices(&db, &a, "AllergyIntolerance", &allergy)
            .await
            .unwrap(),
        vec![Notice::Amended { version: 2 }]
    );
    // The person who asked can still withdraw, through the record they asked on.
    store::advance(
        &db,
        &c,
        &asked[1],
        1,
        "pat",
        Event::Withdraw { by: "pat".into() },
        now(),
    )
    .await
    .unwrap();
    assert_eq!(shown(&db, &a, &allergy, &pulse).await, (1, 0));
}

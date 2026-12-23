//! DB-gated: allergies are append-only versions; "no known allergies" is a recorded statement that
//! cannot contradict the record; the banner summary follows the records.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main allergies_store:: -- --ignored --test-threads=1
//! ```

use electronic_patient_record::allergies::{
    self as allergies, AllergyRecord, Category, Criticality, Status, Summary,
};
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

async fn patient(db: &PgPool) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = Patient {
        names: vec![HumanName {
            family: Some(format!("Zzallergy{nanos}")),
            given: vec!["Al".into()],
        }],
        birth_date: Some("1985-01-01".into()),
        ..Default::default()
    };
    patients_store::create(db, "t", None, &p).await.unwrap().id
}

fn rec(substance: &str, status: Status, criticality: Option<Criticality>) -> AllergyRecord {
    AllergyRecord {
        substance: substance.into(),
        coding: None,
        category: Some(Category::Medication),
        criticality,
        reaction: Some("hives".into()),
        onset: Some("2019-04".into()),
        status,
        late_entry: None,
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_allergy_is_versioned_ended_and_can_be_retracted_but_never_reopened() {
    let db = db().await;
    let p = patient(&db).await;
    assert_eq!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::NotRecorded
    );

    let v1 = allergies::create(
        &db,
        &p,
        "nurse-1",
        Some("history"),
        &rec("Penicillin", Status::Active, Some(Criticality::High)),
    )
    .await
    .unwrap();
    assert_eq!(v1.version, 1);
    let Summary::Active { items } = allergies::summary(&db, &p).await.unwrap() else {
        panic!()
    };
    assert_eq!(items[0].substance, "Penicillin");

    // End it: a new version; the summary no longer calls it active and does not claim none.
    let v2 = allergies::update(
        &db,
        &p,
        &v1.id,
        1,
        "dr-1",
        Some("tolerated challenge"),
        &rec("Penicillin", Status::Inactive, Some(Criticality::High)),
    )
    .await
    .unwrap();
    assert_eq!((v2.version, v2.allergy.status), (2, Status::Inactive));
    assert_eq!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::NoneActive { inactive: 1 }
    );

    // A stale write is a conflict and changes nothing.
    assert_eq!(
        allergies::update(
            &db,
            &p,
            &v1.id,
            1,
            "dr-2",
            None,
            &rec("Penicillin", Status::Active, None)
        )
        .await,
        Err(StoreError::Conflict { current: 2 })
    );

    // Retract it: entered in error is final.
    let v3 = allergies::update(
        &db,
        &p,
        &v1.id,
        2,
        "dr-1",
        Some("wrong chart"),
        &rec("Penicillin", Status::EnteredInError, None),
    )
    .await
    .unwrap();
    assert_eq!(v3.allergy.status, Status::EnteredInError);
    assert!(matches!(
        allergies::update(
            &db,
            &p,
            &v1.id,
            3,
            "dr-1",
            None,
            &rec("Penicillin", Status::Active, None)
        )
        .await,
        Err(StoreError::BadQuery(_))
    ));
    assert_eq!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::NotRecorded
    );

    // Three versions remain, with their authors.
    let rows = sqlx::query(
        "SELECT author FROM allergy_versions WHERE allergy_id = $1::uuid ORDER BY version",
    )
    .bind(v1.id.clone())
    .fetch_all(&db)
    .await
    .unwrap();
    let authors: Vec<String> = rows.iter().map(|r| r.try_get("author").unwrap()).collect();
    assert_eq!(authors, ["nurse-1", "dr-1", "dr-1"]);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn no_known_allergies_is_a_statement_that_cannot_contradict_the_record() {
    let db = db().await;
    let p = patient(&db).await;
    let a = allergies::create(&db, &p, "n", None, &rec("Latex", Status::Active, None))
        .await
        .unwrap();

    // Refused while an active allergy exists.
    assert!(matches!(
        allergies::assert_none_known(&db, &p, 0, "dr", None, true, true).await,
        Err(StoreError::BadQuery(_))
    ));
    allergies::update(
        &db,
        &p,
        &a.id,
        1,
        "dr",
        Some("resolved"),
        &rec("Latex", Status::Inactive, None),
    )
    .await
    .unwrap();

    let s = allergies::assert_none_known(&db, &p, 0, "dr", Some("asked the patient"), true, true)
        .await
        .unwrap();
    assert_eq!(
        (s.version, s.no_known_allergies, s.author.as_str()),
        (1, true, "dr")
    );
    assert!(matches!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::NoKnown { .. }
    ));
    // A stale statement write is a conflict.
    assert_eq!(
        allergies::assert_none_known(&db, &p, 0, "dr2", None, true, true).await,
        Err(StoreError::Conflict { current: 1 })
    );

    // A new allergy voids the statement: the summary shows the allergy, not "none".
    let b = allergies::create(
        &db,
        &p,
        "n",
        None,
        &rec("Nuts", Status::Active, Some(Criticality::High)),
    )
    .await
    .unwrap();
    assert!(matches!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::Active { .. }
    ));
    // Ending it afterwards does not bring the old statement back.
    allergies::update(
        &db,
        &p,
        &b.id,
        1,
        "dr",
        None,
        &rec("Nuts", Status::Inactive, None),
    )
    .await
    .unwrap();
    assert_eq!(
        allergies::summary(&db, &p).await.unwrap(),
        Summary::NoneActive { inactive: 2 }
    );

    // Withdrawing needs a statement to withdraw, and the second statement is version 2.
    let again = allergies::assert_none_known(&db, &p, 1, "dr", None, true, true)
        .await
        .unwrap();
    assert_eq!(again.version, 2);
    let gone = allergies::assert_none_known(&db, &p, 2, "dr", None, false, true)
        .await
        .unwrap();
    assert!(!gone.no_known_allergies);
    assert!(matches!(
        allergies::assert_none_known(&db, &p, 3, "dr", None, false, true).await,
        Err(StoreError::BadQuery(_))
    ));
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn bad_records_unknown_patients_and_races_are_refused() {
    let db = db().await;
    let p = patient(&db).await;
    assert!(matches!(
        allergies::create(&db, &p, "n", None, &rec("   ", Status::Active, None)).await,
        Err(StoreError::BadQuery(_))
    ));
    assert!(matches!(
        allergies::create(
            &db,
            &p,
            "n",
            None,
            &rec("Dust", Status::EnteredInError, None)
        )
        .await,
        Err(StoreError::BadQuery(_))
    ));
    assert_eq!(
        allergies::create(
            &db,
            "00000000-0000-4000-8000-000000000000",
            "n",
            None,
            &rec("Dust", Status::Active, None)
        )
        .await,
        Err(StoreError::NotFound)
    );
    assert_eq!(
        allergies::list(&db, "not-a-uuid").await,
        Err(StoreError::NotFound)
    );
    // Another patient's allergy id is not found under this patient.
    let other = patient(&db).await;
    let a = allergies::create(&db, &other, "n", None, &rec("Dust", Status::Active, None))
        .await
        .unwrap();
    assert_eq!(
        allergies::current(&db, &p, &a.id).await,
        Err(StoreError::NotFound)
    );

    let (ra, rb) = (
        rec("Dust", Status::Inactive, None),
        rec("Dust", Status::EnteredInError, None),
    );
    let (x, y) = tokio::join!(
        allergies::update(&db, &other, &a.id, 1, "a", None, &ra),
        allergies::update(&db, &other, &a.id, 1, "b", None, &rb),
    );
    assert_eq!(
        [x.is_ok(), y.is_ok()].iter().filter(|v| **v).count(),
        1,
        "{x:?} / {y:?}"
    );
}

/// CA-9: an allergy written down after a downtime keeps when it was found, in UTC, beside the time it was typed, which
/// stays the database's; a time after the writing, or one with no offset, is refused and nothing is written.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_late_entry_keeps_when_it_happened_beside_when_it_was_written() {
    use electronic_patient_record::late_entry::{LateEntry, LateSource};
    let db = db().await;
    let p = patient(&db).await;
    let late = |at: &str| AllergyRecord {
        late_entry: Some(LateEntry {
            occurred_at: at.into(),
            source: LateSource::Downtime,
        }),
        ..rec("Latex", Status::Active, Some(Criticality::High))
    };

    let v1 = allergies::create(&db, &p, "nurse-1", None, &late("2026-12-13T22:15:00+01:00"))
        .await
        .unwrap();
    let kept = v1
        .allergy
        .late_entry
        .clone()
        .expect("the late entry is kept");
    assert_eq!(kept.occurred_at, "2026-12-13T21:15:00.000000Z");
    assert_eq!(kept.source, LateSource::Downtime);
    assert!(
        v1.recorded_at.as_str() > kept.occurred_at.as_str(),
        "recorded_at is the time of writing, not the time it happened"
    );
    let read = allergies::current(&db, &p, &v1.id).await.unwrap();
    assert_eq!(read.allergy.late_entry, Some(kept));

    let before = allergies::list(&db, &p).await.unwrap().len();
    for bad in ["2999-01-01T00:00:00Z", "2026-12-13T09:30:00"] {
        let refused = allergies::create(&db, &p, "nurse-1", None, &late(bad)).await;
        assert!(
            matches!(&refused, Err(StoreError::BadQuery(m)) if m.contains("late_entry.occurred_at")),
            "{bad}: {refused:?}"
        );
    }
    assert_eq!(
        allergies::list(&db, &p).await.unwrap().len(),
        before,
        "nothing was written"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn allergy_tables_cannot_be_changed_or_removed() {
    let db = db().await;
    let p = patient(&db).await;
    let a = allergies::create(&db, &p, "n", None, &rec("Dust", Status::Active, None))
        .await
        .unwrap();
    allergies::assert_none_known(&db, &patient(&db).await, 0, "dr", None, true, true)
        .await
        .unwrap();
    for sql in [
        format!(
            "UPDATE allergy_versions SET author = 'x' WHERE allergy_id = '{}'",
            a.id
        ),
        format!("DELETE FROM allergy_versions WHERE allergy_id = '{}'", a.id),
        "TRUNCATE allergy_versions".to_string(),
        "UPDATE allergy_assertion_versions SET author = 'x'".to_string(),
        "DELETE FROM allergy_assertion_versions".to_string(),
        "TRUNCATE allergy_assertion_versions".to_string(),
    ] {
        let e = sqlx::raw_sql(AssertSqlSafe(sql.to_string()))
            .execute(&db)
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("append-only"), "{sql}: {e}");
    }
}

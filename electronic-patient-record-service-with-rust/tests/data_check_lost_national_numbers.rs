//! The CQ-47 data check (`operations/data-checks/cq-47-lost-national-numbers.sql`) against Postgres: it lists a version
//! that lost one of several national numbers or removed the last one. A one-for-one correction, a gain,
//! a change of order or different spacing should leave the report empty.

use sqlx::{PgPool, Row};

const CHECK: &str = include_str!("../../operations/data-checks/cq-47-lost-national-numbers.sql");
const NATIONAL: &str = "https://fhir.nhs.uk/Id/nhs-number";
const X: &str = "9434765919";
const Y: &str = "4010232137";
const Z: &str = "9434765870";

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

fn body(numbers: &[&str]) -> serde_json::Value {
    let mut identifiers: Vec<serde_json::Value> = numbers
        .iter()
        .map(|n| serde_json::json!({ "system": NATIONAL, "value": n }))
        .collect();
    identifiers.insert(
        identifiers.len().min(1),
        serde_json::json!({ "system": "urn:local:mrn", "value": "MRN-1" }),
    );
    serde_json::json!({
        "names": [{ "family": "Datacheck", "given": ["Cq"] }],
        "birth_date": "1950-01-01",
        "identifiers": identifiers,
    })
}

/// A patient with these versions in order; its id.
async fn patient(db: &PgPool, versions: &[&[&str]]) -> String {
    let id: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(db)
        .await
        .expect("uuid");
    for (n, numbers) in (1_i32..).zip(versions) {
        sqlx::query(
            "INSERT INTO patient_versions (patient_id, version, author, reason, body) \
             VALUES ($1::uuid, $2, 'data-check-test', 'CQ-47 data check test', $3)",
        )
        .bind(&id)
        .bind(n)
        .bind(body(numbers))
        .execute(db)
        .await
        .expect("insert a version");
    }
    id
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_check_lists_losses_from_several_national_numbers_and_removal_of_the_last_one() {
    let db = db().await;
    let form = patient(&db, &[&[X, Y], &[X, X]]).await;
    let feed = patient(&db, &[&[X, Y], &[X]]).await;
    let blanked = patient(&db, &[&[X, Y], &[]]).await;
    let restored = patient(&db, &[&[X], &["943 476 5919"], &[], &[X]]).await;
    let duplicate = patient(&db, &[&[X, X], &[]]).await;
    let empty = patient(&db, &[&[], &[]]).await;
    let gained = patient(&db, &[&[X], &[X, Y]]).await;
    let corrected = patient(&db, &[&[X], &[Z]]).await;
    let kept = patient(&db, &[&[X, Y], &[Y, X]]).await;
    let spaced = patient(&db, &[&["943 476 5919", Y], &[X, Y]]).await;
    let ours = [
        &form, &feed, &blanked, &restored, &duplicate, &empty, &gained, &corrected, &kept, &spaced,
    ];

    let sql = format!(
        "SELECT patient_id::text AS id, version, lost FROM (\n{}\n) found WHERE patient_id::text = ANY($1)",
        CHECK.trim_end().trim_end_matches(';')
    );
    let mut tx = db.begin().await.unwrap();
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await
        .unwrap();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(ours.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await
        .expect("the check runs");
    tx.rollback().await.unwrap();
    let mut found: Vec<(String, i32, Vec<String>)> = rows
        .iter()
        .map(|r| (r.get("id"), r.get("version"), r.get("lost")))
        .collect();
    found.sort();
    let mut want = vec![
        (form.clone(), 2, vec![Y.to_string()]),
        (feed.clone(), 2, vec![Y.to_string()]),
        (blanked.clone(), 2, vec![Y.to_string(), X.to_string()]),
        (restored.clone(), 3, vec![X.to_string()]),
        (duplicate.clone(), 2, vec![X.to_string()]),
    ];
    for w in &mut want {
        w.2.sort();
    }
    want.sort();
    assert_eq!(found, want);
}

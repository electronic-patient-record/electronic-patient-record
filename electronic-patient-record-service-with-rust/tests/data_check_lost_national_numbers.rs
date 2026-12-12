//! The CQ-47 data check (`operations/data-checks/cq-47-lost-national-numbers.sql`) against Postgres: it lists a version
//! that lost a national number when the one before held more than one (the old edit form's `[X, mrn, Y]` to
//! `[X, mrn, X]`, and the old feed's `[X, Y]` to `[X]`), and not a number gained, a single number corrected, an edit
//! that kept both, or the same number written with spaces.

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
async fn the_check_lists_only_versions_that_lost_one_of_several_national_numbers() {
    let db = db().await;
    let form = patient(&db, &[&[X, Y], &[X, X]]).await;
    let feed = patient(&db, &[&[X, Y], &[X]]).await;
    let blanked = patient(&db, &[&[X, Y], &[]]).await;
    let gained = patient(&db, &[&[X], &[X, Y]]).await;
    let corrected = patient(&db, &[&[X], &[Z]]).await;
    let kept = patient(&db, &[&[X, Y], &[Y, X]]).await;
    let spaced = patient(&db, &[&["943 476 5919", Y], &[X, Y]]).await;
    let ours = [&form, &feed, &blanked, &gained, &corrected, &kept, &spaced];

    let sql = format!(
        "SELECT patient_id::text AS id, version, lost FROM (\n{}\n) found WHERE patient_id::text = ANY($1)",
        CHECK.trim_end().trim_end_matches(';')
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(ours.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        .fetch_all(&db)
        .await
        .expect("the check runs");
    let mut found: Vec<(String, i32, Vec<String>)> = rows
        .iter()
        .map(|r| (r.get("id"), r.get("version"), r.get("lost")))
        .collect();
    found.sort();
    let mut want = vec![
        (form.clone(), 2, vec![Y.to_string()]),
        (feed.clone(), 2, vec![Y.to_string()]),
        (blanked.clone(), 2, vec![Y.to_string(), X.to_string()]),
    ];
    for w in &mut want {
        w.2.sort();
    }
    want.sort();
    assert_eq!(found, want);
}

//! DB-gated (CQ-9): the `*_current` views give exactly the latest version of each record, and a
//! filter on the patient seeks an index instead of building the current version of every record.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main current_views:: -- --ignored --test-threads=1
//! ```

use sqlx::Row;
use sqlx::{AssertSqlSafe, PgPool};

async fn db() -> PgPool {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    db
}

/// (view, versions table, record key, the patient column a page filters on)
const VIEWS: [(&str, &str, &str, &str); 17] = [
    (
        "consent_current",
        "consent_versions",
        "consent_id",
        "patient_id",
    ),
    (
        "allergy_current",
        "allergy_versions",
        "allergy_id",
        "patient_id",
    ),
    (
        "problem_current",
        "problem_versions",
        "problem_id",
        "patient_id",
    ),
    (
        "relative_history_current",
        "relative_history_versions",
        "entry_id",
        "patient_id",
    ),
    (
        "typing_current",
        "typing_versions",
        "typing_id",
        "patient_id",
    ),
    (
        "observation_current",
        "observation_versions",
        "observation_id",
        "patient_id",
    ),
    (
        "amendment_current",
        "amendment_versions",
        "amendment_id",
        "patient_id",
    ),
    (
        "death_assertion_current",
        "death_assertion_versions",
        "assertion_id",
        "patient_id",
    ),
    (
        "relationship_current",
        "relationship_versions",
        "relationship_id",
        "patient_id",
    ),
    (
        "patient_link_current",
        "patient_link_versions",
        "link_id",
        "source_patient_id",
    ),
    (
        "treatment_refusal_current",
        "treatment_refusal_versions",
        "refusal_id",
        "patient_id",
    ),
    (
        "decision_ability_current",
        "decision_ability_versions",
        "judgement_id",
        "patient_id",
    ),
    (
        "asking_now_current",
        "asking_now_versions",
        "record_id",
        "patient_id",
    ),
    (
        "declined_refusal_current",
        "declined_refusal_versions",
        "decline_id",
        "patient_id",
    ),
    (
        "speaker_current",
        "speaker_versions",
        "speaker_id",
        "patient_id",
    ),
    (
        "disclosure_current",
        "disclosure_versions",
        "disclosure_id",
        "patient_id",
    ),
    (
        "implant_current",
        "implant_versions",
        "implant_id",
        "patient_id",
    ),
];

async fn count(db: impl Into<electronic_patient_record::pool::Db<'_>>, sql: &str) -> i64 {
    let mut conn = db.into().acquire().await.unwrap();
    let db = &mut *conn;
    sqlx::query(AssertSqlSafe(sql.to_string()))
        .fetch_optional(&mut *db)
        .await
        .unwrap()
        .unwrap()
        .try_get::<i64, _>(0)
        .unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn each_view_is_the_latest_version_of_each_record() {
    let db = db().await;
    let patients = (
        "patient_current",
        "patient_versions",
        "patient_id",
        "patient_id",
    );
    for (view, table, key, _) in VIEWS.into_iter().chain([patients]) {
        // The definition the views had before: DISTINCT ON the key, highest version first.
        let latest =
            format!("SELECT DISTINCT ON ({key}) * FROM {table} ORDER BY {key}, version DESC");
        let cols = format!("SELECT * FROM {view}");
        let missing = count(
            &db,
            &format!("SELECT count(*) FROM (({latest}) EXCEPT ({cols})) d"),
        )
        .await;
        let extra = count(
            &db,
            &format!("SELECT count(*) FROM (({cols}) EXCEPT ({latest})) d"),
        )
        .await;
        assert_eq!((missing, extra), (0, 0), "{view}");
    }
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_filter_on_the_patient_seeks_an_index() {
    let db = db().await;
    for (view, _, _, column) in VIEWS {
        let mut tx = db.begin().await.unwrap();
        // Test tables are small enough that a scan would win anyway.
        sqlx::raw_sql("SET LOCAL enable_seqscan = off")
            .execute(&mut *tx)
            .await
            .unwrap();
        let plan: Vec<String> = sqlx::query(AssertSqlSafe(format!(
            "EXPLAIN SELECT * FROM {view}
                     WHERE {column} = '00000000-0000-4000-8000-000000000000'::uuid"
        )))
        .fetch_all(&mut *tx)
        .await
        .unwrap()
        .iter()
        .map(|r| r.try_get::<String, _>(0).unwrap())
        .collect();
        assert!(
            plan.iter()
                .any(|l| l.contains(&format!("Index Cond: ({column} =")))
                && !plan.iter().any(|l| l.contains("Unique")),
            "{view}: {plan:#?}"
        );
    }
}

/// Any view of a patient's entries, whoever adds it: `DISTINCT ON` something other than the patient keeps a filter on the
/// patient from reaching the table, so the read grows with every patient there is (AD-12).
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn no_view_of_a_patient_s_entries_is_built_for_every_patient_first() {
    let db = db().await;
    let views = "FROM pg_views v WHERE v.schemaname = 'public' AND v.viewname LIKE '%\\_current'
         AND EXISTS (SELECT 1 FROM information_schema.columns c
                     WHERE c.table_schema = 'public' AND c.table_name = v.viewname AND c.column_name = 'patient_id')";
    assert!(count(&db, &format!("SELECT count(*) {views}")).await > 20);
    let slow: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT v.viewname::text {views} AND v.definition ~ 'DISTINCT ON'
         AND v.definition !~ 'DISTINCT ON \\((\\w+\\.)?patient_id\\)' ORDER BY 1"
    )))
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(slow.is_empty(), "{slow:?}");
}

async fn plan(db: &PgPool, sql: &str) -> Vec<String> {
    let mut tx = db.begin().await.unwrap();
    // On a table of a few rows a scan wins, or a walk of the whole primary key with a filter. A bitmap scan needs a
    // condition that its index can answer, so what is left names the index.
    sqlx::raw_sql("SET LOCAL enable_seqscan = off; SET LOCAL enable_indexscan = off")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("EXPLAIN {sql}")))
        .fetch_all(&mut *tx)
        .await
        .unwrap()
        .iter()
        .map(|r| r.try_get::<String, _>(0).unwrap())
        .collect()
}

/// Patient search by an identifier or a birth date reaches an index on the versions table.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn patient_search_by_identifier_or_birth_date_uses_an_index() {
    let db = db().await;
    for (index, filter) in [
        (
            "patient_versions_id_keys",
            "id_keys @> ARRAY['https://fhir.nhs.uk/Id/nhs-number|9434765919']",
        ),
        (
            "patient_versions_family_name_keys",
            "family_name_keys && ARRAY['smith']",
        ),
        (
            "patient_versions_birth_date",
            "body->>'birth_date' = '1980-03-14'",
        ),
    ] {
        let p = plan(
            &db,
            &format!("SELECT * FROM patient_current WHERE {filter}"),
        )
        .await;
        assert!(
            p.iter().any(|l| l.contains(index)) && !p.iter().any(|l| l.contains("Unique")),
            "{index}: {p:#?}"
        );
    }
}

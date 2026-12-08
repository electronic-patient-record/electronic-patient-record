//! DB-gated, through the real router with login off (OM-5): a print of a patient's page is recorded in the audit log,
//! and so in the patient's access log as `printed`; a page that is not one of the three is refused and recorded
//! nowhere; a print whose audit row cannot be written is refused, so the screen says on the paper it was not recorded.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_prints:: -- --ignored --test-threads=1
//! ```

use crate::audit_switch::{install, sql, uninstall};
use axa_test::prelude::request_with;
use axum::http::StatusCode;
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};
use sqlx::Row;

fn settings() -> Vec<(&'static str, &'static str)> {
    let url: &'static str = Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    );
    vec![("DB_URL", url), ("EPR_REQUIRE_AUTH", "false")]
}

fn patient() -> Value {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    serde_json::to_value(Patient {
        names: vec![HumanName {
            family: Some(format!("Printer{n}")),
            given: vec!["Ada".into()],
        }],
        birth_date: Some(format!("19{:02}-0{}-1{}", n % 100, 1 + n % 9, n % 10)),
        ..Default::default()
    })
    .unwrap()
}

async fn prints(db: &sqlx::PgPool, id: &str) -> Vec<Value> {
    sqlx::query(
        "SELECT detail FROM audit_events_all WHERE resource_ref = 'Patient/print' AND patient_ref = $1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(db)
    .await
    .unwrap()
    .iter()
    .map(|r| r.get::<Value, _>("detail"))
    .collect()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_print_is_recorded_a_wrong_page_is_refused_and_an_unrecordable_print_is_refused() {
    request_with::<App, _, _>(&settings(), |server, ctx| async move {
        let db = &ctx.pool();
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": patient() }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let path = format!("/api/patients/{id}/printed");
        let patient_ref = format!("Patient/{id}");

        // Recorded, with the page and the time the answer gives.
        let r = server
            .post(&path)
            .json(&json!({ "page": "emergency" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let body = r.json::<Value>();
        assert_eq!(body["page"], "emergency");
        let rows = prints(db, &patient_ref).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["printed"], "emergency");
        assert_eq!(rows[0]["printed_at"], body["printed_at"]);

        // A page that is not one of the three is refused, and recorded nowhere.
        let r = server
            .post(&path)
            .json(&json!({ "page": "everything" }))
            .await;
        assert_eq!(
            r.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            r.text()
        );
        assert_eq!(prints(db, &patient_ref).await.len(), 1);

        // A print whose audit row cannot be written is refused.
        install(db).await;
        sql(db, "UPDATE epr_test_audit_switch SET fail = true").await;
        let r = server.post(&path).json(&json!({ "page": "summary" })).await;
        sql(db, "UPDATE epr_test_audit_switch SET fail = false").await;
        uninstall(db).await;
        assert_eq!(
            r.status_code(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            r.text()
        );
        assert_eq!(prints(db, &patient_ref).await.len(), 1);
    })
    .await;
}

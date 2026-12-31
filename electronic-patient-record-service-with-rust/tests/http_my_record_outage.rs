//! DB-gated, through the real router with login **on** (RV-41, H-005): a failed lookup is not a refusal. When the
//! consent lookup fails, `GET /api/me/patients` answers a server error and no list, where it used to answer 200
//! with the patient's own record left out. A database of its own, because the test breaks it.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_my_record_outage:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use crate::scratch::Scratch;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue};
use electronic_patient_record::app::App;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_failed_consent_lookup_is_not_shown_as_having_no_record() {
    let idp = TestIdp::start().await;
    let map = json!({ "clinical-admin": { "role": ["clinical-admin"] }, "patient": { "role": ["patient"] } })
        .to_string();
    let scratch = Scratch::new().await;
    let db = scratch.db.clone();
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", &scratch.url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &map),
    ];
    let token = |role: &str, sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        })
    };
    let sub = "0c4f1e2a-0000-4000-8000-0000000000c1";
    let admin = bearer(&token(
        "clinical-admin",
        "0c4f1e2a-0000-4000-8000-0000000000a3",
    ));
    let patient = bearer(&token("patient", sub));

    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let made = server
            .post("/api/patients")
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some("Outage".into()), given: vec!["Own".into()] }],
                birth_date: Some(dob()),
                ..Default::default()
            }).unwrap() }))
            .await;
        assert_eq!(made.status_code(), 201, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let linked = server
            .post(&format!("/api/patients/{pid}/relationships"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(
                &json!({ "relationship": { "subject": sub, "kind": "self", "status": "active" },
                           "reason": "identity checked in person" }),
            )
            .await;
        assert_eq!(linked.status_code(), 201, "{}", linked.text());
        let mine = || {
            server
                .get("/api/me/patients")
                .add_header(patient.0.clone(), patient.1.clone())
        };

        let before = mine().await;
        assert_eq!(before.status_code(), 200, "{}", before.text());
        assert!(before.text().contains(&pid));

        sqlx::query("ALTER VIEW consent_current RENAME TO consent_current_gone")
            .execute(&db)
            .await
            .unwrap();
        let during = mine().await;
        assert!(
            during.status_code().is_server_error(),
            "{} {}",
            during.status_code(),
            during.text()
        );
        assert!(
            during.json::<Value>().get("records").is_none(),
            "{}",
            during.text()
        );
    })
    .await;
    scratch.finish().await;
}

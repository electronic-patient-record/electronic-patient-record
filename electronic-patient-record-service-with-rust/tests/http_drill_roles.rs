//! DB-gated, through the real router with login **on**: who may register a drill or test record (EC-10, H-033). A drill
//! record is found by no ordinary search and its mark cannot be taken off, so only a clinical administrator makes one.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_drill_roles:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn only_a_clinical_administrator_registers_a_drill_record() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician", "receptionist", "integrator"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let role_map = map.to_string();
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", &db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &role_map),
    ];
    let token = |roles: &[&str], sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": roles });
            c["sub"] = json!(sub);
        })
    };

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let db = &ctx.pool();
        let register = async |who: &str, family: &str, drill: Option<bool>| {
            let (h, v) = bearer(who);
            let mut body = json!({
                "override_reason": "test setup: a repeat run on one database",
                "patient": {
                    "names": [{ "family": family, "given": ["Ann"] }],
                    "birth_date": crate::birth_dates::unshared()
                }
            });
            if let Some(drill) = drill {
                body["drill"] = json!(drill);
            }
            server
                .post("/api/patients")
                .add_header(h, v)
                .json(&body)
                .await
        };
        let named = async |family: &str| -> i64 {
            sqlx::query_scalar(
                "SELECT count(*) FROM patient_versions WHERE body::text LIKE '%' || $1 || '%'",
            )
            .bind(family)
            .fetch_one(db)
            .await
            .unwrap()
        };

        // Those who register real patients and may not make a drill record: refused, audited, and nothing is kept.
        for role in ["clinician", "receptionist", "integrator"] {
            let sub = uuid::Uuid::new_v4().to_string();
            let who = token(&[role], &sub);
            let family = format!("Drill{}", uuid::Uuid::new_v4().simple());
            let refused = register(&who, &family, Some(true)).await;
            assert_eq!(
                refused.status_code(),
                StatusCode::FORBIDDEN,
                "{role}: {}",
                refused.text()
            );
            assert_eq!(named(&family).await, 0, "{role}: nothing is registered");
            let audited: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM audit_events_all
                 WHERE agent = $1 AND resource_ref = 'DrillRecord/create' AND outcome = 4",
            )
            .bind(&sub)
            .fetch_one(db)
            .await
            .unwrap();
            assert_eq!(audited, 1, "{role}: the refusal is in the audit trail");

            // A real patient, with the word left out or false, as before.
            for drill in [None, Some(false)] {
                let family = format!("Real{}", uuid::Uuid::new_v4().simple());
                let made = register(&who, &family, drill).await;
                assert_eq!(
                    made.status_code(),
                    StatusCode::CREATED,
                    "{role}: {}",
                    made.text()
                );
                assert_eq!(made.json::<Value>()["drill"], false, "{role}");
            }
        }

        // The administrator, and a clinician who is one too.
        for roles in [&["clinical-admin"][..], &["clinician", "clinical-admin"]] {
            let who = token(roles, &uuid::Uuid::new_v4().to_string());
            let family = format!("Drill{}", uuid::Uuid::new_v4().simple());
            let made = register(&who, &family, Some(true)).await;
            assert_eq!(
                made.status_code(),
                StatusCode::CREATED,
                "{roles:?}: {}",
                made.text()
            );
            assert_eq!(made.json::<Value>()["drill"], true, "{roles:?}");
        }
    })
    .await;
}

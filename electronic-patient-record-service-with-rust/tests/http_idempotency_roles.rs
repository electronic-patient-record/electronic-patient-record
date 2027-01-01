//! DB-gated, through the real router with login **on** (OF-1): an `Idempotency-Key` belongs to the token
//! subject that sent it. Two clinicians may use the same key without seeing each other's answer, and a
//! retry by the first gets the first's answer. One test, because the token guard is configured once per
//! process.
//!
//! Covered: the same key from two subjects writes twice; a retry by one subject replays its own answer
//! and writes nothing; the replay's audit row names the replaying subject. Not covered: a refused
//! subject reserving a key (authorization runs first, so it cannot), the hourly purge, and `/fhir/`.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_idempotency_roles:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use sqlx::Row;

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

fn unique(label: &str) -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut s = String::from(label);
    while n > 0 {
        s.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_key_belongs_to_the_subject_that_sent_it() {
    let idp = TestIdp::start().await;
    let map: Value = json!({
        "clinician": { "role": ["clinician"] },
        "clinical-admin": { "role": ["clinical-admin"] },
        "nurse": { "role": ["nurse"] },
    });
    // This app's own settings: no process environment is written, so the file can join `main.rs`.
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
    let sub_a = "0c4f1e2a-0000-4000-8000-0000000000e1";
    let sub_b = "0c4f1e2a-0000-4000-8000-0000000000e2";
    let token = |sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": ["clinician"] });
            c["sub"] = json!(sub);
        })
    };
    let (a, b) = (token(sub_a), token(sub_b));
    // The same subject as A after a handover: with one role more.
    let a_wider = idp.token(|c| {
        c["realm_access"] = json!({ "roles": ["clinician", "nurse"] });
        c["sub"] = json!(sub_a);
    });
    let admin = idp.token(|c| {
        c["realm_access"] = json!({ "roles": ["clinical-admin"] });
        c["sub"] = json!("0c4f1e2a-0000-4000-8000-0000000000e3");
    });

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let (ah, av) = bearer(&a);
        let (bh, bv) = bearer(&b);
        let key = HeaderName::from_static("idempotency-key");
        let replayed = HeaderName::from_static("idempotent-replayed");
        let k = unique("shared");
        let title = unique("idem hazard ");
        let body = json!({ "title": title, "severity": 4, "likelihood": 2 });
        let send = |h: HeaderName, v: HeaderValue| {
            let (server, key, k, body) = (&server, key.clone(), k.clone(), body.clone());
            async move {
                server
                    .post("/api/hazards")
                    .add_header(h, v)
                    .add_header(key, HeaderValue::from_str(&k).unwrap())
                    .json(&body)
                    .await
            }
        };
        let titled = || async {
            server
                .get("/api/hazards")
                .add_header(ah.clone(), av.clone())
                .await
                .text()
                .matches(&title)
                .count()
        };

        let first_a = send(ah.clone(), av.clone()).await;
        assert_eq!(
            first_a.status_code(),
            StatusCode::CREATED,
            "{}",
            first_a.text()
        );
        // The other subject, the same key and body: its own record, not A's answer.
        let first_b = send(bh.clone(), bv.clone()).await;
        assert_eq!(
            first_b.status_code(),
            StatusCode::CREATED,
            "{}",
            first_b.text()
        );
        assert!(
            first_b.maybe_header(&replayed).is_none(),
            "B was given A's answer"
        );
        assert_ne!(
            first_a.json::<Value>()["id"],
            first_b.json::<Value>()["id"],
            "one key from two subjects must write two records"
        );
        assert_eq!(titled().await, 2);

        // A retry by A replays A's answer and writes nothing, and the audit row names A.
        let again_a = send(ah.clone(), av.clone()).await;
        assert_eq!(
            again_a.status_code(),
            StatusCode::CREATED,
            "{}",
            again_a.text()
        );
        assert_eq!(again_a.header(&replayed), "true");
        assert_eq!(again_a.text(), first_a.text());
        assert_eq!(titled().await, 2, "a replay writes nothing");
        let row = sqlx::query(
            "SELECT agent FROM audit_events_all WHERE resource_ref = 'IdempotentReplay' \
                 ORDER BY id DESC LIMIT 1",
        )
        .fetch_optional(&ctx.pool())
        .await
        .unwrap()
        .expect("a replay row");
        assert_eq!(row.try_get::<String, _>("agent").unwrap(), sub_a);

        // And B's retry replays B's.
        let again_b = send(bh.clone(), bv.clone()).await;
        assert_eq!(again_b.header(&replayed), "true");
        assert_eq!(again_b.text(), first_b.text());
        assert_eq!(
            sqlx::query(AssertSqlSafe(format!(
                "SELECT count(*)::bigint AS n FROM axa_idempotency WHERE key = '{k}'"
            )))
            .fetch_optional(&ctx.pool())
            .await
            .unwrap()
            .unwrap()
            .try_get::<i64, _>("n")
            .unwrap(),
            2,
            "one row per subject and key"
        );

        // RV-48, H-043: a role more between a lost answer and its retry is the same caller: replayed, not written again.
        let (wh, wv) = bearer(&a_wider);
        let after_handover = send(wh.clone(), wv.clone()).await;
        assert_eq!(after_handover.header(&replayed), "true", "{}", after_handover.text());
        assert_eq!(after_handover.text(), first_a.text());
        assert_eq!(titled().await, 2, "one key, one write, when a role is added");
        // A key first sent with the wider roles, retried with fewer: the kept answer is not given again, and the
        // caller is told that it was written, so that nobody writes it a second time.
        let (k2, second) = (unique("wider"), unique("idem narrowed "));
        let narrowed = |h: HeaderName, v: HeaderValue| {
            let (server, key, k2, second) = (&server, key.clone(), k2.clone(), second.clone());
            async move {
                server
                    .post("/api/hazards")
                    .add_header(h, v)
                    .add_header(key, HeaderValue::from_str(&k2).unwrap())
                    .json(&json!({ "title": second, "severity": 4, "likelihood": 2 }))
                    .await
            }
        };
        let made = narrowed(wh.clone(), wv.clone()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let fewer = narrowed(ah.clone(), av.clone()).await;
        assert_eq!(fewer.status_code(), StatusCode::FORBIDDEN, "{}", fewer.text());
        assert_eq!(fewer.json::<Value>()["already_written"], true, "{}", fewer.text());
        assert!(!fewer.text().contains(&second), "{}", fewer.text());
        assert!(fewer.maybe_header(&replayed).is_none());
        let listed = server
            .get("/api/hazards")
            .add_header(ah.clone(), av.clone())
            .await
            .text();
        assert_eq!(listed.matches(&second).count(), 1, "one key, one write, when a role is taken away");

        // CQ-55: a kept answer holds patient data, so who may have it is decided again.
        let (dh, dv) = bearer(&admin);
        let purpose = (
            HeaderName::from_static("x-purpose-of-use"),
            HeaderValue::from_static("treatment"),
        );
        let keyed = |url: String, k: String, body: Value| {
            let (server, key, ah, av, purpose) =
                (&server, key.clone(), ah.clone(), av.clone(), purpose.clone());
            async move {
                server
                    .post(&url)
                    .add_header(ah, av)
                    .add_header(purpose.0, purpose.1)
                    .add_header(key, HeaderValue::from_str(&k).unwrap())
                    .json(&body)
                    .await
            }
        };
        let family = unique("replay");
        let register = json!({ "patient": { "names": [{ "family": family, "given": [family] }],
            "birth_date": "1931-02-03" }, "override_reason": "idempotency test" });
        let pk = unique("patient");
        let made = keyed("/api/patients".into(), pk.clone(), register.clone()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let audited = |reference: &str| {
            let sql = format!(
                "SELECT count(*)::bigint AS n FROM audit_events_all \
                     WHERE patient_ref = 'Patient/{pid}' AND {reference}"
            );
            let db = ctx.pool();
            async move {
                sqlx::query(AssertSqlSafe(sql))
                    .fetch_optional(&db)
                    .await
                    .unwrap()
                    .unwrap()
                    .try_get::<i64, _>("n")
                    .unwrap()
            }
        };
        let again = keyed("/api/patients".into(), pk.clone(), register.clone()).await;
        assert_eq!(again.header(&replayed), "true", "{}", again.text());
        assert_eq!(
            audited("resource_ref = 'IdempotentReplay'").await,
            1,
            "a replayed create names the patient it showed"
        );

        let care = server
            .post(&format!("/api/patients/{pid}/relationships"))
            .add_header(dh.clone(), dv.clone())
            .json(&json!({ "relationship": {
                "subject": sub_a, "kind": "care-team", "status": "active" } }))
            .await;
        assert_eq!(care.status_code(), StatusCode::CREATED, "{}", care.text());
        let care = care.json::<Value>();
        let url = format!("/api/patients/{pid}/observations");
        let ok = json!({ "observation": {
            "code": "8867-4", "value": 72.0, "unit": "/min",
            "effective_at": "2026-12-01T09:30:00Z", "status": "final" }, "reason": "entered late" });
        let ok_key = unique("obs");
        let first = keyed(url.clone(), ok_key.clone(), ok.clone()).await;
        assert_eq!(first.status_code(), StatusCode::CREATED, "{}", first.text());
        let again = keyed(url.clone(), ok_key.clone(), ok.clone()).await;
        assert_eq!(again.header(&replayed), "true", "{}", again.text());

        let ended = server
            .put(&format!(
                "/api/patients/{pid}/relationships/{}",
                care["id"].as_str().unwrap()
            ))
            .add_header(dh.clone(), dv.clone())
            .json(&json!({ "relationship": {
                "subject": sub_a, "kind": "care-team", "status": "ended" },
                "expected_version": care["version"], "reason": "left the team" }))
            .await;
        assert_eq!(ended.status_code(), StatusCode::OK, "{}", ended.text());
        let refused = keyed(url.clone(), ok_key.clone(), ok.clone()).await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN, "{}", refused.text());
        assert!(!refused.text().contains("8867-4"), "{}", refused.text());
        assert!(refused.maybe_header(&replayed).is_none());
        assert_eq!(
            audited("outcome <> 0 AND resource_ref = 'Observation/read'").await,
            1,
            "the refusal names the patient"
        );

        // A refusal of disclosure recorded since the first answer holds a replayed create back too.
        let objection = server
            .post(&format!("/api/patients/{pid}/consents"))
            .add_header(dh.clone(), dv.clone())
            .json(&json!({ "consent": { "kind": "general", "status": "active",
                "provisions": [{ "effect": "deny", "purposes": ["treatment"] }] } }))
            .await;
        assert_eq!(objection.status_code(), StatusCode::CREATED, "{}", objection.text());
        let refused = keyed("/api/patients".into(), pk.clone(), register.clone()).await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN, "{}", refused.text());
        assert!(!refused.text().contains(&family), "{}", refused.text());
        let rows = sqlx::query(AssertSqlSafe(format!(
            "SELECT count(*)::bigint AS n FROM observation_versions WHERE patient_id = '{pid}'::uuid"
        )))
        .fetch_optional(&ctx.pool())
        .await
        .unwrap()
        .unwrap()
        .try_get::<i64, _>("n")
        .unwrap();
        assert_eq!(rows, 1, "no retry wrote again");
    })
    .await;
}

//! DB-gated, through the real router (OM-4, DR-9): a disclosure to a body outside is recorded whole or refused; it is
//! never changed, only told later or marked entered in error; the patient reads only those they were told about and
//! none marked entered in error; the audit trail holds no word of what went or why.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_disclosures:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};
use sqlx::Row;

fn letters() -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut s = String::new();
    while n > 0 {
        s.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}

fn db_url() -> &'static str {
    Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    )
}

/// Told: the coroner, under a court order.
fn told() -> Value {
    json!({ "what": "QUOKKA summary", "to": "the coroner", "why": "an inquest", "basis": "court-order",
        "compelled": true, "decided_by": "Dr F, Caldicott guardian", "disclosed_at": "2026-12-01T09:00:00Z",
        "told": "yes", "told_at": "2026-12-02T09:00:00Z" })
}

/// Kept from the patient for now: the police, in the public interest.
fn withheld() -> Value {
    json!({ "what": "WOMBAT letters", "to": "the police", "why": "a serious crime", "basis": "public-interest",
        "compelled": false, "decided_by": "Dr F, Caldicott guardian", "disclosed_at": "2026-12-03T09:00:00Z",
        "told": "not-yet", "not_told_because": "it would prejudice the investigation", "review_on": "2027-03-01" })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_disclosure_is_recorded_whole_told_later_or_marked_in_error_and_never_changed() {
    let settings = vec![("DB_URL", db_url()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": { "names": [{ "family": format!("om{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" },
                "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let list = format!("/api/patients/{pid}/disclosures");

        // Not told, with no reason or review day; told, with no time; a day ahead: each refused, nothing kept.
        let mut unexplained = withheld();
        unexplained["not_told_because"] = Value::Null;
        let mut no_time = told();
        no_time["told_at"] = Value::Null;
        let mut ahead = told();
        ahead["disclosed_at"] = json!("2999-01-01T00:00:00Z");
        for bad in [unexplained, no_time, ahead] {
            let r = server.post(&list).json(&json!({ "disclosure": bad })).await;
            assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
        }
        assert_eq!(server.get(&list).await.json::<Value>(), json!({ "disclosures": [] }));

        let a = server.post(&list).json(&json!({ "disclosure": told() })).await;
        assert_eq!(a.status_code(), StatusCode::CREATED, "{}", a.text());
        let b = server.post(&list).json(&json!({ "disclosure": withheld() })).await;
        assert_eq!(b.status_code(), StatusCode::CREATED, "{}", b.text());
        let (a, b) = (a.json::<Value>(), b.json::<Value>());
        let shown = server.get(&list).await.json::<Value>();
        let ids: Vec<&str> = shown["disclosures"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec![b["id"].as_str().unwrap(), a["id"].as_str().unwrap()], "newest disclosed first");

        // Told later: why not and the review day go; what went does not change. Told twice is refused.
        let bid = b["id"].as_str().unwrap();
        let tell = format!("{list}/{bid}/told");
        assert_eq!(server.post(&tell).json(&json!({ "expected_version": 0, "told_at": "2027-03-01T09:00:00Z" })).await.status_code(), StatusCode::CONFLICT);
        let r = server.post(&tell).json(&json!({ "expected_version": 1, "told_at": "2026-12-05T09:00:00Z" })).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let now = r.json::<Value>();
        assert_eq!((now["version"].clone(), now["disclosure"]["told"].clone()), (json!(2), json!("yes")));
        assert_eq!(now["disclosure"]["not_told_because"], Value::Null);
        assert_eq!(now["disclosure"]["what"], "WOMBAT letters");
        assert_eq!(server.post(&tell).json(&json!({ "expected_version": 2, "told_at": "2026-12-06T09:00:00Z" })).await.status_code(), StatusCode::UNPROCESSABLE_ENTITY);

        // Marked entered in error, with a reason; then nothing more.
        let aid = a["id"].as_str().unwrap();
        let eie = format!("{list}/{aid}/entered-in-error");
        assert_eq!(server.post(&eie).json(&json!({ "expected_version": 1, "reason": " " })).await.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let r = server.post(&eie).json(&json!({ "expected_version": 1, "reason": "the wrong patient" })).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["state"], "entered-in-error");
        assert_eq!(server.post(&format!("{list}/{aid}/told")).json(&json!({ "expected_version": 2, "told_at": "2026-12-06T09:00:00Z" })).await.status_code(), StatusCode::UNPROCESSABLE_ENTITY);

        // The table refuses a change made around the service.
        let changed = sqlx::query("UPDATE disclosure_versions SET author = 'x' WHERE disclosure_id = $1::uuid")
            .bind(aid)
            .execute(&ctx.pool())
            .await;
        assert!(changed.is_err());

        // The audit trail holds ids, basis and told; never what went or why.
        let rows: Vec<String> = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1 AND detail IS NOT NULL")
            .bind(format!("Patient/{pid}"))
            .fetch_all(&ctx.pool())
            .await
            .unwrap()
            .iter()
            .map(|r| r.get("d"))
            .collect();
        let all = rows.join("\n");
        for secret in ["QUOKKA", "WOMBAT", "coroner", "police", "Caldicott", "prejudice", "wrong patient"] {
            assert!(!all.contains(secret), "{secret}: {all}");
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn staff_record_and_the_patient_reads_only_what_they_were_told() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician", "nurse", "patient", "proxy"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let db_url = db_url();
    let role_map = map.to_string();
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &role_map),
    ];
    let sub = |n: u8| format!("0c4f1e2a-0000-4000-8000-00000000f7{n:02x}");
    let token = |role: &str, n: u8| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub(n));
        })
    };
    let (admin, doctor, nurse, own) = (
        token("clinical-admin", 0),
        token("clinician", 1),
        token("nurse", 2),
        token("patient", 3),
    );
    // One person who is staff and the patient, and one who is staff and a proxy (AD-14).
    let both = |n: u8| {
        idp.token(|c| {
            c["realm_access"] =
                json!({ "roles": ["clinician", if n == 3 { "patient" } else { "proxy" }] });
            c["sub"] = json!(sub(n));
        })
    };
    let (own_staff, proxy_staff) = (both(3), both(4));
    // A proxy whose terms list the access log, one whose terms do not, and a clinician with no care relationship.
    let (proxy, narrow, stranger) = (token("proxy", 4), token("proxy", 5), token("clinician", 6));
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let server = &server;
        let call = |token: &str, purpose: &'static str, path: String, body: Option<Value>| {
            let auth = HeaderValue::from_str(&format!("Bearer {token}")).unwrap();
            async move {
                let r = match &body {
                    Some(b) => server.post(&path).json(b),
                    None => server.get(&path),
                };
                let r = r
                    .add_header(HeaderName::from_static("authorization"), auth)
                    .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static(purpose))
                    .await;
                (r.status_code(), r.text())
            }
        };
        let (status, text) = call(&admin, "operations", "/api/patients".into(), Some(json!({
            "patient": { "names": [{ "family": format!("om{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" },
            "override_reason": "test setup" }))).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let pid = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        for (n, kind) in [(1, "care-team"), (2, "care-team"), (3, "self")] {
            let (status, text) = call(&admin, "operations", format!("/api/patients/{pid}/relationships"),
                Some(json!({ "relationship": { "subject": sub(n), "kind": kind, "status": "active" }, "reason": "test" }))).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
        }
        let expires = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 3600;
        for (n, scopes) in [(4, json!(["access-log"])), (5, json!(["identity"]))] {
            let (status, text) = call(&admin, "operations", format!("/api/patients/{pid}/relationships"),
                Some(json!({ "relationship": { "subject": sub(n), "kind": "proxy", "status": "active",
                    "proxy": { "basis": "parental-responsibility", "scopes": scopes, "expires_at": expires } },
                    "reason": "test" }))).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
        }
        let list = format!("/api/patients/{pid}/disclosures");
        // A nurse may not record one; a clinician and the administrator may; the patient may not.
        assert_eq!(call(&nurse, "treatment", list.clone(), Some(json!({ "disclosure": told() }))).await.0, StatusCode::FORBIDDEN);
        assert_eq!(call(&own, "patient-access", list.clone(), Some(json!({ "disclosure": told() }))).await.0, StatusCode::FORBIDDEN);
        let (status, text) = call(&doctor, "treatment", list.clone(), Some(json!({ "disclosure": told() }))).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        // Only the treating team decides not to tell (decided 2026-12-09): not the administrator, not a clinician with
        // no care relationship; the clinician on the care team may.
        let (status, text) = call(&admin, "operations", list.clone(), Some(json!({ "disclosure": withheld() }))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        assert!(text.contains("treating team"), "{text}");
        let (status, text) = call(&stranger, "treatment", list.clone(), Some(json!({ "disclosure": withheld() }))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        let (status, text) = call(&doctor, "treatment", list.clone(), Some(json!({ "disclosure": withheld() }))).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let withheld_id = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();

        // Staff see both; the patient sees only the one they were told about, and nothing says the other exists.
        let (status, text) = call(&doctor, "treatment", list.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["disclosures"].as_array().unwrap().len(), 2);
        let (status, text) = call(&own, "patient-access", list.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let mine = serde_json::from_str::<Value>(&text).unwrap();
        assert_eq!(mine["disclosures"].as_array().unwrap().len(), 1, "{mine}");
        assert_eq!(mine["disclosures"][0]["disclosure"]["to"], "the coroner");
        assert!(!text.contains("WOMBAT") && !text.contains(&withheld_id), "{text}");
        // Being staff as well shows them no more of their own record, or of one they are a proxy for, whatever they say
        // the purpose is. A refusal is no more either.
        for who in [&own_staff, &proxy_staff] {
            for purpose in ["patient-access", "treatment", "operations"] {
                let (status, text) = call(who, purpose, list.clone(), None).await;
                assert!(status == StatusCode::OK || status == StatusCode::FORBIDDEN, "{purpose}: {status} {text}");
                assert!(!text.contains("WOMBAT") && !text.contains(&withheld_id), "{purpose}: {text}");
            }
            assert_eq!(call(who, "patient-access", list.clone(), None).await.0, StatusCode::OK);
        }
        // A proxy whose terms list the access log reads what the patient reads (decided 2026-12-09); one whose terms
        // do not is refused.
        let (status, text) = call(&proxy, "patient-access", list.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["disclosures"].as_array().unwrap().len(), 1, "{text}");
        assert!(!text.contains("WOMBAT") && !text.contains(&withheld_id), "{text}");
        assert_eq!(call(&narrow, "patient-access", list.clone(), None).await.0, StatusCode::FORBIDDEN);
        assert_eq!(call(&proxy, "patient-access", list.clone(), Some(json!({ "disclosure": told() }))).await.0, StatusCode::FORBIDDEN);

        // Only the administrator records that the patient was told; then the patient reads it.
        let tell = format!("{list}/{withheld_id}/told");
        let body = json!({ "expected_version": 1, "told_at": "2026-12-05T09:00:00Z" });
        assert_eq!(call(&doctor, "treatment", tell.clone(), Some(body.clone())).await.0, StatusCode::FORBIDDEN);
        let (status, text) = call(&admin, "operations", tell, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let (_, text) = call(&own, "patient-access", list.clone(), None).await;
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["disclosures"].as_array().unwrap().len(), 2);
    })
    .await;
}

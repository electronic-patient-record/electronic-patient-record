//! What a write does when it is sent twice (OF-1, H-043): a double click, or a form sent again after its answer was lost.
//! Every write about one patient is sent twice at the same moment, with no `Idempotency-Key`, and then once more, and the
//! rows of every table are counted. Most of them write once, because a version, a lock or a rule stops the second. Those
//! that store another entry are in [`REPEATS`], and `unkeyed_writes.rs` reads the screens: each must send a key with those.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main sent_twice:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use crate::refusal_writes::{CLINICIAN, PNG, Who, Write, shape, writes};
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record::routes::TABLE;
use electronic_patient_record::{task_rules, tasks_store};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use std::collections::{BTreeMap, BTreeSet};

/// The routes that store another entry when they are sent twice without a key.
pub(crate) const REPEATS: &[&str] = &[
    "POST /api/patients",
    "POST /api/patients/{id}/allergies",
    "POST /api/patients/{id}/amendments",
    "POST /api/patients/{id}/asking-now",
    "POST /api/patients/{id}/assessments",
    "POST /api/patients/{id}/compatibility-typing",
    "POST /api/patients/{id}/death/assertions",
    "POST /api/patients/{id}/decision-ability",
    "POST /api/patients/{id}/declined-refusals",
    "POST /api/patients/{id}/disclosures",
    "POST /api/patients/{id}/implants",
    "POST /api/patients/{id}/observations",
    "POST /api/patients/{id}/problems",
    "POST /api/patients/{id}/referrals",
    "POST /api/patients/{id}/relative-history",
    "POST /api/patients/{id}/results",
    "POST /api/patients/{id}/speakers",
    "POST /api/patients/{id}/treatment-refusals",
    "POST /api/hazards",
];

/// Routes that are not a `GET` and are not sent here, with why.
const NOT_SENT: &[(&str, &str)] = &[
    (
        "POST /api/patients/compare",
        "stores nothing but an audit row",
    ),
    (
        "POST /api/patients/confirm",
        "stores nothing but an audit row",
    ),
    (
        "POST /api/patients/{id}/printed",
        "stores nothing but an audit row: two prints are two rows",
    ),
    (
        "POST /api/audit/exports",
        "stores nothing but an audit row: two exports are two rows",
    ),
    ("POST /api/feed/dry-run", "stores nothing but an audit row"),
    ("POST /api/tasks/dry-run", "stores nothing but an audit row"),
    (
        "POST /fhir/R4/Patient/$match",
        "stores nothing but an audit row",
    ),
    (
        "POST /fhir/R4/Patient",
        "for programs: no screen sends it, and it reads no key (spec/09-api-surface.md)",
    ),
    (
        "POST /api/referral-messages",
        "for programs: no screen sends it, and a program may send a key with it",
    ),
    (
        "POST /api/tokens",
        "a name is used once, so the second is a 409 (tests/http_api_tokens.rs)",
    ),
    (
        "POST /api/tokens/{token_id}/description",
        "a version stops the second (tests/http_api_tokens.rs)",
    ),
    (
        "POST /api/tokens/{token_id}/revoke",
        "a version stops the second (tests/http_api_tokens.rs)",
    ),
    (
        "PUT /api/hazards/{hazard_id}",
        "a version stops the second (tests/hazards_store.rs)",
    ),
    (
        "POST /api/referrals/{referral_id}/acknowledge",
        "one row for a referral's version, by its primary key",
    ),
    (
        "POST /api/referral-queue/{id}/clear",
        "one row for an entry, by its primary key",
    ),
    (
        "POST /api/feed/refusals/{id}/resolve",
        "one row for a refusal, by its primary key",
    ),
    (
        "POST /api/break-glass/reviews/{id}",
        "one row for a grant, by its primary key",
    ),
];

/// The writes that the walk with a refusal in force leaves out, and one that names no patient in its path.
fn more() -> Vec<Write> {
    vec![
        (
            Who::Admin,
            "POST",
            "/api/patients",
            "source",
            json!({ "patient": "{person}", "override_reason": "sent twice" }),
        ),
        (
            Who::Clinician,
            "POST",
            "/api/hazards",
            "",
            json!({ "title": "sent twice", "severity": 4, "likelihood": 2 }),
        ),
        (
            Who::Patient,
            "POST",
            "/api/patients/{id}/amendments",
            "amendment_id",
            json!({ "kind": "AllergyIntolerance", "target_id": "{allergy_id}", "version": 2, "text": "I never had this" }),
        ),
        (
            Who::Clinician,
            "PUT",
            "/api/patients/{id}/amendments/{amendment_id}",
            "",
            json!({ "expected_version": 1, "step": "accept", "reason": "the chart shows it" }),
        ),
        (
            Who::Admin,
            "POST",
            "/api/patients/{id}/merge",
            "",
            json!({ "source": "{source}", "reason": "registered twice" }),
        ),
        (
            Who::Admin,
            "POST",
            "/api/patients/{id}/unmerge",
            "",
            json!({ "source": "{source}", "reason": "two people after all" }),
        ),
        (
            Who::Clinician,
            "POST",
            "/api/patients/{id}/break-glass",
            "",
            json!({ "reason": "collapsed in the street", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }),
        ),
        (
            Who::Clinician,
            "POST",
            "/api/tasks/{task_id}/close",
            "",
            json!({ "expected_version": 1, "status": "done", "reason": "seen on the ward" }),
        ),
    ]
}

/// Tables that keep what was asked and not what was recorded: a second request is a second row, as it should be.
const NOT_COUNTED: &[&str] = &["audit_events", "axa_idempotency"];

/// Every table's rows, by its name.
async fn rows(db: &PgPool) -> BTreeMap<String, i64> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE' ORDER BY 1",
    )
    .fetch_all(db)
    .await
    .unwrap();
    let counts = tables
        .iter()
        .filter(|t| !NOT_COUNTED.iter().any(|not| t.starts_with(not)))
        .map(|t| format!("SELECT '{t}' AS name, count(*) AS n FROM \"{t}\""))
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    sqlx::query_as::<_, (String, i64)>(AssertSqlSafe(counts))
        .fetch_all(db)
        .await
        .unwrap()
        .into_iter()
        .collect()
}

/// The tables that grew, with how many rows each.
fn grown(before: &BTreeMap<String, i64>, after: &BTreeMap<String, i64>) -> BTreeMap<String, i64> {
    after
        .iter()
        .map(|(t, n)| (t.clone(), n - before.get(t).copied().unwrap_or(0)))
        .filter(|(_, n)| *n != 0)
        .collect()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_write_sent_twice_is_stored_once_or_is_on_the_list() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician", "patient"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let (db_url, role_map) = (
        std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests"),
        map.to_string(),
    );
    // A place where a refusal is weighed and may be declined, so that declining one can be sent too.
    let pack = std::env::temp_dir().join(format!("epr-sent-twice-{}.toml", std::process::id()));
    std::fs::write(
        &pack,
        "[pack]\nid = \"t\"\nplace = \"Test\"\nlaw_as_of = \"2026-11-27\"\n[[rule]]\nkey = \"strength\"\nvalue = \"considered\"\nsource = \"test\"\n",
    )
    .unwrap();
    let settings: Vec<(&str, &str)> = vec![
        ("EPR_DISCLOSURE_RULES_FILE", pack.to_str().unwrap()),
        ("DB_URL", &db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &role_map),
    ];
    let token = |role: &str, sub: &str| {
        let t = idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        });
        HeaderValue::from_str(&format!("Bearer {t}")).unwrap()
    };
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000009a2");
    let clinician = token("clinician", CLINICIAN);
    // A login is one patient's only, so each run has its own.
    let patient = uuid::Uuid::new_v4().to_string();
    let themselves = token("patient", &patient);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let send = async |who: Who, method: &str, path: &str, body: &Value, fhir: &Value| {
            let who = match who {
                Who::Admin => &admin,
                Who::Clinician => &clinician,
                Who::Patient => &themselves,
            };
            let (path, etag) = match body.as_str() {
                Some("photo") => (format!("{path}?expected_version=0"), None),
                Some("withdraw") => (format!("{path}?expected_version=1"), None),
                Some("fhir") => (path.to_string(), Some("W/\"2\"")),
                _ => (path.to_string(), None),
            };
            let mut r = server
                .method(Method::from_bytes(method.as_bytes()).unwrap(), &path)
                .add_header(HeaderName::from_static("authorization"), who.clone());
            if themselves == *who {
                r = r.add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("patient-access"));
            }
            if let Some(etag) = etag {
                r = r.add_header(HeaderName::from_static("if-match"), HeaderValue::from_static(etag));
            }
            r = match body.as_str() {
                Some("photo") => r
                    .add_header(HeaderName::from_static("content-type"), HeaderValue::from_static("image/png"))
                    .bytes(PNG.to_vec().into()),
                Some("withdraw") => r,
                Some("fhir") => r.json(fhir),
                _ => r.json(body),
            };
            let answer = r.await;
            (answer.status_code(), answer.text())
        };
        let person = {
            let family: String = uuid::Uuid::new_v4().simple().to_string().chars()
                .map(|c| if c.is_ascii_digit() { (c as u8 - b'0' + b'g') as char } else { c }).collect();
            json!({ "names": [{ "family": family, "given": ["Twy"] }], "birth_date": dob() })
        };
        let id_of = |text: &str| serde_json::from_str::<Value>(text).ok().and_then(|v| v["id"].as_str().map(str::to_string));
        let mut ids: BTreeMap<&str, String> = BTreeMap::new();
        let (status, text) = send(Who::Admin, "POST", "/api/patients",
            &json!({ "patient": person, "override_reason": "sent twice" }), &Value::Null).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let id = id_of(&text).unwrap();
        ids.insert("id", id.clone());
        for (subject, kind) in [(CLINICIAN, "care-team"), (patient.as_str(), "self")] {
            let (status, text) = send(Who::Admin, "POST", &format!("/api/patients/{id}/relationships"),
                &json!({ "relationship": { "subject": subject, "kind": kind, "status": "active" }, "reason": "passport seen" }), &Value::Null).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
        }
        let (status, text) = send(Who::Clinician, "GET", &format!("/fhir/R4/Patient/{id}"), &Value::Null, &Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let mut fhir: Value = serde_json::from_str(&text).unwrap();
        fhir["telecom"] = json!([{ "system": "phone", "value": "01632 960002" }]);

        // A task on the clinician's list, as a rule makes it.
        let mut rule = task_rules::catalogue().unwrap().iter().find(|r| r.task.team == "clinician").unwrap().clone();
        rule.approved_by = "A Clinician".into();
        rule.approved_on = "2026-11-18".into();
        let facts: BTreeMap<String, String> = rule.conditions.iter().map(|c| (c.fact.clone(), c.any_of[0].clone())).collect();
        let mut conn = ctx.pool().acquire().await.unwrap();
        let task = tasks_store::create_from_event(&mut conn, std::slice::from_ref(&rule), rule.event, &facts, &id,
            &tasks_store::Source { kind: "result".into(), id: format!("r-{id}"), version: None },
            jiff::civil::date(2026, 11, 18), &BTreeSet::new()).await.unwrap().remove(0);
        drop(conn);
        ids.insert("task_id", task.id);

        let fill = |text: &str, ids: &BTreeMap<&str, String>| {
            ids.iter().fold(text.to_string(), |t, (name, value)| t.replace(&format!("{{{name}}}"), value))
        };
        let (mut wrong, mut again) = (Vec::new(), BTreeSet::new());
        for (who, method, route, gives, body) in writes().into_iter().chain(more()) {
            let path = fill(route, &ids);
            let mut body: Value = serde_json::from_str(&fill(&body.to_string(), &ids)).unwrap();
            if body["patient"] == "{person}" {
                body["patient"] = person.clone();
                body["patient"]["telecom"] = json!([{ "system": "phone", "value": "01632 960001" }]);
            }
            let name = format!("{method} {route}");
            let start = rows(&ctx.pool()).await;
            let (one, two) = tokio::join!(send(who, method, &path, &body, &fhir), send(who, method, &path, &body, &fhir));
            let both = rows(&ctx.pool()).await;
            let three = send(who, method, &path, &body, &fhir).await;
            let end = rows(&ctx.pool()).await;
            let (pair, third) = (grown(&start, &both), grown(&both, &end));
            if !one.0.is_success() && !two.0.is_success() {
                wrong.push(format!("{name} was never carried out: {} {}", one.1, two.1));
            }
            if [&one, &two, &three].iter().any(|r| r.0.is_server_error()) {
                wrong.push(format!("{name} failed: {} {} {}", one.1, two.1, three.1));
            }
            if !third.is_empty() || pair.values().any(|n| *n > 1) {
                again.insert(name);
            }
            if !gives.is_empty() && let Some(made) = id_of(&one.1).filter(|_| one.0.is_success()).or_else(|| id_of(&two.1)) {
                ids.insert(gives, made);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(again.iter().map(String::as_str).collect::<BTreeSet<_>>(), REPEATS.iter().copied().collect(),
            "what is stored again when it is sent twice is not what REPEATS says");
    })
    .await;
    let _ = std::fs::remove_file(&pack);
}

#[test]
fn every_route_that_writes_is_sent_twice_or_says_why_not() {
    let served: BTreeSet<String> = TABLE
        .iter()
        .filter(|(m, ..)| *m != "GET")
        .map(|(m, p, ..)| shape(&format!("{m} {p}")))
        .collect();
    let named: Vec<String> = writes()
        .into_iter()
        .chain(more())
        .map(|(_, m, p, ..)| shape(&format!("{m} {p}")))
        .chain(NOT_SENT.iter().map(|(route, _)| shape(route)))
        .collect();
    assert_eq!(
        named.iter().cloned().collect::<BTreeSet<_>>(),
        served,
        "a new write: add it to the walk, so that it is known whether sending it twice stores it twice"
    );
    assert_eq!(named.len(), served.len(), "a route is listed twice");
}

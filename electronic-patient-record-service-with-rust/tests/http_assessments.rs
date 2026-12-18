//! DB-gated, through the real router with login **on** (WL-3): two versions of one form, answers under
//! each, both shown with their own version and that version's questions, the newest version named beside
//! them and each form a draft until approved; a missing answer, or no answer without a reason, refused;
//! who may record and read; and no answer or reason in the audit trail. One test, because the token
//! guard is configured once per process.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_assessments:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row};

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn answers_keep_the_form_version_they_were_given_under() {
    let idp = TestIdp::start().await;
    let roles = ["clinical-admin", "nurse", "receptionist"];
    let map: Value = roles
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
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
    let token = |role: &str, sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        })
    };
    const NURSE: &str = "0c4f1e2a-0000-4000-8000-0000000000c7";
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000c6");
    let nurse = token("nurse", NURSE);
    let receptionist = token("receptionist", "0c4f1e2a-0000-4000-8000-0000000000c8");

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let (ah, av) = bearer(&admin);
        let (nh, nv) = bearer(&nurse);
        let (rh, rv) = bearer(&receptionist);
        let family = format!("assess{}", nanos());
        let made = server
            .post("/api/patients")
            .add_header(ah.clone(), av.clone())
            .json(&json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some(family.clone()), given: vec![family] }],
                birth_date: Some(dob()),
                ..Default::default()
            }).unwrap() }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let rel = server
            .post(&format!("/api/patients/{pid}/relationships"))
            .add_header(ah.clone(), av.clone())
            .json(&json!({ "relationship": { "subject": NURSE, "kind": "care-team", "status": "active" },
                           "reason": "test" }))
            .await;
        assert_eq!(rel.status_code(), StatusCode::CREATED, "{}", rel.text());
        let url = format!("/api/patients/{pid}/assessments");
        let post = |body: Value| {
            let server = &server;
            let (h, v) = (nh.clone(), nv.clone());
            let url = url.clone();
            async move { server.post(&url).add_header(h, v).json(&json!({ "assessment": body })).await }
        };

        // Refused: a question left out; no answer and no reason; an answer the question does not take.
        for body in [
            json!({ "form": "skin-check", "form_version": 1, "answers": [{ "question": "intact", "value": true }] }),
            json!({ "form": "skin-check", "form_version": 1, "answers": [
                { "question": "intact", "value": true }, { "question": "redness", "value": null }] }),
            json!({ "form": "skin-check", "form_version": 2, "answers": [
                { "question": "intact", "value": true }, { "question": "redness", "value": false },
                { "question": "where", "value": "knees" }] }),
        ] {
            let r = post(body.clone()).await;
            assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{body}: {}", r.text());
        }

        // Under version 1, with one question unanswered for a reason; then under version 2.
        let one = post(json!({ "form": "skin-check", "form_version": 1, "answers": [
            { "question": "intact", "value": true },
            { "question": "redness", "value": null, "absent_reason": "declined to be examined there" }] }))
        .await;
        assert_eq!(one.status_code(), StatusCode::CREATED, "{}", one.text());
        let two = post(json!({ "form": "skin-check", "form_version": 2, "answers": [
            { "question": "intact", "value": false }, { "question": "redness", "value": true },
            { "question": "where", "value": "sacrum" }] }))
        .await;
        assert_eq!(two.status_code(), StatusCode::CREATED, "{}", two.text());

        // One done on paper in a downtime and written down later (CA-9): when it was done is kept, in UTC,
        // beside the time of writing; a time after writing, or one that is not a time, is refused.
        let answers = json!([{ "question": "intact", "value": true },
                              { "question": "redness", "value": false }]);
        for bad in ["2999-01-01T00:00:00Z", "yesterday"] {
            let r = post(json!({ "form": "skin-check", "form_version": 1, "answers": answers,
                                 "late_entry": { "occurred_at": bad, "source": "downtime" } }))
            .await;
            assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {}", r.text());
            assert!(r.text().contains("late_entry"), "{bad}: {}", r.text());
        }
        let late = post(json!({ "form": "skin-check", "form_version": 1, "answers": answers,
                                "late_entry": { "occurred_at": "2026-12-13T23:30:00+01:00", "source": "downtime" } }))
        .await;
        assert_eq!(late.status_code(), StatusCode::CREATED, "{}", late.text());
        let late: Value = late.json();
        assert_eq!(late["late_entry"], json!({ "occurred_at": "2026-12-13T22:30:00.000000Z", "source": "downtime" }));
        assert_ne!(late["recorded_at"], late["late_entry"]["occurred_at"]);
        assert_eq!(two.json::<Value>()["late_entry"], Value::Null, "written at the time: null");

        // Reception may not read or record them.
        assert_eq!(
            server.get(&url).add_header(rh.clone(), rv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );

        // Both are shown with their own version and that version's questions.
        let list = server.get(&url).add_header(nh.clone(), nv.clone()).await;
        assert_eq!(list.status_code(), StatusCode::OK, "{}", list.text());
        let list: Value = list.json();
        assert_eq!(list["forms"].as_array().unwrap().len(), 2, "the catalogue: {list}");
        let items = list["assessments"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(
            items.iter().filter(|a| !a["late_entry"].is_null()).count(),
            1,
            "the late one says so in the list too: {list}"
        );
        let by_version = |v: i64| {
            items
                .iter()
                .filter(|a| a["late_entry"].is_null())
                .find(|a| a["form"]["version"] == v)
                .unwrap_or_else(|| panic!("version {v}: {list}"))
        };
        let (v1, v2) = (by_version(1), by_version(2));
        assert_eq!(v1["answers"].as_array().unwrap().len(), 2);
        assert_eq!(v2["answers"].as_array().unwrap().len(), 3);
        assert_eq!(v1["answers"][1]["value"], Value::Null);
        assert_eq!(v1["answers"][1]["absent_reason"], "declined to be examined there");
        assert_eq!(v2["answers"][2]["text"], "Where is the skin damaged or red?");
        for a in [v1, v2] {
            assert_eq!(a["form"]["latest_version"], 2);
            assert_eq!(a["form"]["approved"], false, "a draft says so");
        }

        // The trail names the form version, never an answer or a reason.
        let rows = sqlx::query(AssertSqlSafe(format!(
            "SELECT detail::text AS d FROM audit_events WHERE resource_ref = 'QuestionnaireResponse' AND patient_ref = 'Patient/{pid}'"
        )))
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        // Refusals (the late entries included) are audited without the patient, as refused answers are.
        assert!(rows.len() >= 4, "three records and a read: {}", rows.len());
        for row in rows {
            let d: String = row.try_get("d").unwrap();
            for secret in ["declined", "sacrum", "knees"] {
                assert!(!d.contains(secret), "{secret} leaked into the audit row: {d}");
            }
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn one_recorded_by_mistake_is_marked_stays_in_the_list_and_keeps_who_recorded_it() {
    use electronic_patient_record::links;
    let idp = TestIdp::start().await;
    let roles = ["clinical-admin", "clinician", "nurse"];
    let map: Value = roles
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
    const NURSE: &str = "0c4f1e2a-0000-4000-8000-0000000000d7";
    const CLINICIAN: &str = "0c4f1e2a-0000-4000-8000-0000000000d8";
    let token = |role: &str, sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        })
    };
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000d6");
    let nurse = token("nurse", NURSE);
    let clinician = token("clinician", CLINICIAN);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let db = ctx.pool();
        let send = async |who: &str, url: &str, body: Value| {
            let (h, v) = bearer(who);
            let r = server.post(url).add_header(h, v).json(&body).await;
            (r.status_code(), r.text())
        };
        let read = async |who: &str, pid: &str| {
            let (h, v) = bearer(who);
            let r = server.get(&format!("/api/patients/{pid}/assessments")).add_header(h, v).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            r.json::<Value>()["assessments"].clone()
        };
        let mut people = Vec::new();
        // The first two are one person registered twice, so that the matcher always agrees to merge them.
        let one_person = (format!("mark{}", nanos()), dob());
        for n in 0..3 {
            let (family, born) = if n < 2 {
                one_person.clone()
            } else {
                (format!("other{}", nanos()), dob())
            };
            let (s, t) = send(&admin, "/api/patients", json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some(family.clone()), given: vec![family] }],
                birth_date: Some(born),
                ..Default::default()
            }).unwrap(), "override_reason": "test setup" })).await;
            assert_eq!(s, StatusCode::CREATED, "{t}");
            let pid = serde_json::from_str::<Value>(&t).unwrap()["id"].as_str().unwrap().to_string();
            for sub in [NURSE, CLINICIAN] {
                let (s, t) = send(&admin, &format!("/api/patients/{pid}/relationships"),
                    json!({ "relationship": { "subject": sub, "kind": "care-team", "status": "active" }, "reason": "test" })).await;
                assert_eq!(s, StatusCode::CREATED, "{t}");
            }
            people.push(pid);
        }
        let [old, surviving, other] = <[String; 3]>::try_from(people).unwrap();
        let record = async |pid: &str, intact: bool| {
            let (s, t) = send(&nurse, &format!("/api/patients/{pid}/assessments"), json!({ "assessment": {
                "form": "skin-check", "form_version": 1, "answers": [
                    { "question": "intact", "value": intact }, { "question": "redness", "value": false }] } })).await;
            assert_eq!(s, StatusCode::CREATED, "{t}");
            serde_json::from_str::<Value>(&t).unwrap()
        };
        let mistaken = record(&old, false).await;
        assert_eq!(mistaken["entered_in_error"], Value::Null, "one that stands says so");
        let right = record(&old, true).await;
        let id = mistaken["id"].as_str().unwrap();
        let mark = |pid: &str| format!("/api/patients/{pid}/assessments/{id}/entered-in-error");
        let why = json!({ "expected_version": 1, "reason": " done on the wrong person " });

        // Only a clinician, with a reason, at the version read, and on this patient's chart.
        let (s, t) = send(&nurse, &mark(&old), why.clone()).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{t}");
        for (body, want) in [
            (json!({ "expected_version": 1, "reason": "  " }), StatusCode::UNPROCESSABLE_ENTITY),
            (json!({ "expected_version": 1, "reason": "x".repeat(501) }), StatusCode::UNPROCESSABLE_ENTITY),
            (json!({ "expected_version": 2, "reason": "early" }), StatusCode::CONFLICT),
        ] {
            let (s, t) = send(&clinician, &mark(&old), body.clone()).await;
            assert_eq!(s, want, "{body}: {t}");
        }
        for chart in [&surviving, &other] {
            let (s, t) = send(&clinician, &mark(chart), why.clone()).await;
            assert_eq!(s, StatusCode::NOT_FOUND, "{t}");
        }
        assert_eq!(read(&nurse, &old).await[1], mistaken, "nothing above changed it");

        // Two records of one person are merged: it can be marked from the chart that survives, on its own record.
        links::merge(&db, &surviving, &old, "admin", "same person").await.unwrap();
        let (s, t) = send(&clinician, &mark(&surviving), why.clone()).await;
        assert_eq!(s, StatusCode::OK, "{t}");
        let marked: Value = serde_json::from_str(&t).unwrap();
        assert_eq!(marked["version"], 2);
        assert_eq!(marked["patient_id"], json!(old));
        assert_eq!(marked["entered_in_error"]["reason"], "done on the wrong person");
        assert_eq!(marked["entered_in_error"]["author"], CLINICIAN);
        // Who recorded it, when, and what they answered stay as they were.
        for kept in ["author", "recorded_at", "form", "answers", "late_entry", "id"] {
            assert_eq!(marked[kept], mistaken[kept], "{kept}");
        }
        assert_ne!(marked["entered_in_error"]["recorded_at"], marked["recorded_at"]);

        // It stays in the list, in its place, and the one that stands is untouched.
        let list = read(&nurse, &surviving).await;
        assert_eq!(list, json!([right, marked]));

        // It is final.
        for version in [1, 2] {
            let (s, t) = send(&clinician, &mark(&surviving), json!({ "expected_version": version, "reason": "again" })).await;
            let want = if version == 1 { StatusCode::CONFLICT } else { StatusCode::UNPROCESSABLE_ENTITY };
            assert_eq!(s, want, "{t}");
        }
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM assessment_versions WHERE assessment_id = $1::uuid")
            .bind(id).fetch_one(&db).await.unwrap();
        assert_eq!(rows, 2, "both versions are kept");

        // The trail says which and that it was marked, and names both records; never why.
        let trail: Vec<String> = sqlx::query_scalar(
            "SELECT detail::text FROM audit_events WHERE resource_ref = 'QuestionnaireResponse' AND patient_ref = $1
             AND detail::text LIKE '%entered_in_error%'",
        )
        .bind(format!("Patient/{surviving}"))
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(trail.len(), 1, "{trail:?}");
        assert!(trail[0].contains(id) && trail[0].contains(&old), "{trail:?}");
        assert!(!trail[0].contains("wrong person"), "{trail:?}");
    })
    .await;
}

//! DB-gated, through the real router with login **on** (RC-6): who may record, read and retract an
//! observation, that a refused record is 422 with a code for each problem, that a proxy is refused until it
//! has a scope for observations, that a read needs a care relationship like any clinical content, and that
//! the audit trail never holds a measured value. One test, because the token guard is configured once per
//! process.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_observations:: -- --ignored --test-threads=1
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

fn unix() -> i64 {
    i64::try_from(nanos() / 1_000_000_000).unwrap()
}

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

fn observation(value: f64, unit: &str, status: &str) -> Value {
    json!({
        "code": "8867-4", "value": value, "unit": unit,
        "range": { "low": 60.0, "high": 100.0 },
        "effective_at": electronic_patient_record::clock::rfc3339_offset(jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1)), "status": status
    })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn who_may_record_read_and_retract_an_observation() {
    let idp = TestIdp::start().await;
    let roles = [
        "clinical-admin",
        "clinician",
        "nurse",
        "receptionist",
        "proxy",
    ];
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
    const CLINICIAN: &str = "0c4f1e2a-0000-4000-8000-0000000000e1";
    const NURSE: &str = "0c4f1e2a-0000-4000-8000-0000000000e2";
    const PROXY: &str = "0c4f1e2a-0000-4000-8000-0000000000e3";
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000e0");
    let clinician = token("clinician", CLINICIAN);
    let nurse = token("nurse", NURSE);
    let receptionist = token("receptionist", "0c4f1e2a-0000-4000-8000-0000000000e4");
    let proxy = token("proxy", PROXY);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let (ah, av) = bearer(&admin);
        let (ch, cv) = bearer(&clinician);
        let (nh, nv) = bearer(&nurse);
        let (rh, rv) = bearer(&receptionist);
        let (ph, pv) = bearer(&proxy);
        let make = |label: &str| {
            let family = format!("obs{label}{}", nanos());
            json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some(family.clone()), given: vec![family] }],
                birth_date: Some(dob()),
                ..Default::default()
            }).unwrap() })
        };
        let made = server
            .post("/api/patients")
            .add_header(ah.clone(), av.clone())
            .json(&make("a"))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let stranger = server
            .post("/api/patients")
            .add_header(ah.clone(), av.clone())
            .json(&make("b"))
            .await;
        assert_eq!(stranger.status_code(), StatusCode::CREATED);
        let sid = stranger.json::<Value>()["id"].as_str().unwrap().to_string();

        // The clinician and the nurse are on this patient's care team; the proxy may see identity and
        // allergies, but no scope names observations.
        let rel = format!("/api/patients/{pid}/relationships");
        for (sub, kind, extra) in [
            (CLINICIAN, "care-team", Value::Null),
            (NURSE, "care-team", Value::Null),
            (
                PROXY,
                "proxy",
                json!({ "basis": "parental-responsibility", "scopes": ["identity", "allergies"],
                        "expires_at": unix() + 3600 }),
            ),
        ] {
            let mut relationship = json!({ "subject": sub, "kind": kind, "status": "active" });
            if !extra.is_null() {
                relationship["proxy"] = extra;
            }
            let r = server
                .post(&rel)
                .add_header(ah.clone(), av.clone())
                .json(&json!({ "relationship": relationship, "reason": "test" }))
                .await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        }
        let url = format!("/api/patients/{pid}/observations");

        // A clinician records one. The flag is computed from the sender's range, not stored.
        let created = server
            .post(&url)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": observation(71.37, "/min", "final"), "reason": "on arrival" }))
            .await;
        assert_eq!(created.status_code(), StatusCode::CREATED, "{}", created.text());
        let created: Value = created.json();
        assert_eq!(created["flag"], "normal");
        assert_eq!(created["version"], 1);
        let id = created["id"].as_str().unwrap().to_string();

        // A refused record is 422 with a code for each problem, in order, and is audited as a refusal.
        let refused = server
            .post(&url)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": {
                "code": "8310-5", "value": 98.6, "unit": "[degF]",
                "effective_at": "soon", "status": "final" } }))
            .await;
        assert_eq!(refused.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let body: Value = refused.json();
        assert_eq!(body["error_codes"], json!(["unit_mismatch", "effective_at_invalid"]));
        assert_eq!(body["errors"].as_array().unwrap().len(), 2);
        let zero = server
            .post(&url)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": observation(0.0, "/min", "final") }))
            .await;
        assert_eq!(zero.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(zero.json::<Value>()["error_codes"], json!(["value_implausible"]));

        // A receptionist has no business with vital signs: refused by the route gate, read or write.
        assert_eq!(
            server.get(&url).add_header(rh.clone(), rv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            server
                .post(&url)
                .add_header(rh.clone(), rv.clone())
                .json(&json!({ "observation": observation(70.0, "/min", "final") }))
                .await
                .status_code(),
            StatusCode::FORBIDDEN
        );

        // A proxy whose terms do not name observations is refused, though it may read the identity.
        assert_eq!(
            server.get(&url).add_header(ph.clone(), pv.clone())
                .add_header(
                    HeaderName::from_static("x-purpose-of-use"),
                    HeaderValue::from_static("patient-access"),
                )
                .await
                .status_code(),
            StatusCode::FORBIDDEN
        );

        // Clinical content needs a care relationship: the clinician has none with the stranger.
        let denied = server
            .get(&format!("/api/patients/{sid}/observations"))
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(denied.status_code(), StatusCode::FORBIDDEN);
        assert_eq!(denied.json::<Value>()["break_glass_offer"], true);
        // As at a time it is the same decision: not for reception, a proxy, or someone with no relationship.
        let now = electronic_patient_record::clock::rfc3339_micros(jiff::Timestamp::now());
        for (patient, who, expected) in [
            (&pid, (ch.clone(), cv.clone()), StatusCode::OK),
            (&pid, (rh.clone(), rv.clone()), StatusCode::FORBIDDEN),
            (&pid, (ph.clone(), pv.clone()), StatusCode::FORBIDDEN),
            (&sid, (ch.clone(), cv.clone()), StatusCode::FORBIDDEN),
        ] {
            let r = server
                .get(&format!("/api/patients/{patient}/observations/as-at?time={now}"))
                .add_header(who.0, who.1)
                .await;
            assert_eq!(r.status_code(), expected, "{}", r.text());
        }
        assert_eq!(
            server
                .post(&format!("/api/patients/{sid}/observations"))
                .add_header(ch.clone(), cv.clone())
                .json(&json!({ "observation": observation(70.0, "/min", "final") }))
                .await
                .status_code(),
            StatusCode::FORBIDDEN
        );

        // A nurse may record and correct, but not retract: marking a mistake is its own permission.
        let nurse_made = server
            .post(&url)
            .add_header(nh.clone(), nv.clone())
            .json(&json!({ "observation": observation(88.0, "/min", "final") }))
            .await;
        assert_eq!(nurse_made.status_code(), StatusCode::CREATED, "{}", nurse_made.text());
        let nurse_id = nurse_made.json::<Value>()["id"].as_str().unwrap().to_string();
        let corrected = server
            .put(&format!("{url}/{nurse_id}"))
            .add_header(nh.clone(), nv.clone())
            .json(&json!({ "observation": observation(86.0, "/min", "final"),
                           "expected_version": 1, "reason": "misread" }))
            .await;
        assert_eq!(corrected.status_code(), StatusCode::OK, "{}", corrected.text());
        let retract_nurse = server
            .put(&format!("{url}/{nurse_id}"))
            .add_header(nh.clone(), nv.clone())
            .json(&json!({ "observation": observation(86.0, "/min", "entered-in-error"),
                           "expected_version": 2 }))
            .await;
        assert_eq!(retract_nurse.status_code(), StatusCode::FORBIDDEN);
        let retract = server
            .put(&format!("{url}/{nurse_id}"))
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": observation(86.0, "/min", "entered-in-error"),
                           "expected_version": 2, "reason": "wrong patient" }))
            .await;
        assert_eq!(retract.status_code(), StatusCode::OK, "{}", retract.text());
        // A stale version is a 409 naming the current one.
        let stale = server
            .put(&format!("{url}/{id}"))
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": observation(72.0, "/min", "final"), "expected_version": 5 }))
            .await;
        assert_eq!(stale.status_code(), StatusCode::CONFLICT);

        // The list holds every status, each with its flag; the retracted one says so.
        let listed = server.get(&url).add_header(ch.clone(), cv.clone()).await;
        assert_eq!(listed.status_code(), StatusCode::OK, "{}", listed.text());
        let listed: Value = listed.json();
        let all = listed["observations"].as_array().unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|o| o["status"] == "entered-in-error"));

        // The FHIR search is the same decision and the same audit row. An entry in error is not
        // returned, the flag is the computed one, and the gate refuses as it does for the JSON route.
        let fhir_url = format!("/fhir/R4/Observation?patient={pid}");
        let bundle = server.get(&fhir_url).add_header(ch.clone(), cv.clone()).await;
        assert_eq!(bundle.status_code(), StatusCode::OK, "{}", bundle.text());
        let bundle: Value = bundle.json();
        assert_eq!(bundle["type"], "searchset");
        let entries = bundle["entry"].as_array().unwrap();
        assert_eq!(entries.len(), 1, "{bundle}");
        let r = &entries[0]["resource"];
        assert_eq!(r["resourceType"], "Observation");
        assert_eq!(r["id"], id);
        assert_eq!(r["valueQuantity"]["value"], 71.37);
        assert_eq!(r["interpretation"][0]["coding"][0]["code"], "N");
        assert_eq!(r["subject"]["reference"], format!("Patient/{pid}"));
        assert_eq!(
            server.get(&fhir_url).add_header(rh.clone(), rv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            server.get(&fhir_url).add_header(ph.clone(), pv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        let denied = server
            .get(&format!("/fhir/R4/Observation?patient={sid}"))
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(denied.status_code(), StatusCode::FORBIDDEN);
        assert!(denied.text().contains("does not mean"), "{}", denied.text());
        for bad in ["/fhir/R4/Observation", &format!("{fhir_url}&category=vital-signs")] {
            assert_eq!(
                server.get(bad).add_header(ch.clone(), cv.clone()).await.status_code(),
                StatusCode::BAD_REQUEST,
                "{bad}"
            );
        }

        // The R5 view is the same decision, the same audit row and the same refusals, converted (IO-16).
        let r5_url = format!("/fhir/R5/Observation?patient={pid}");
        let r5 = server.get(&r5_url).add_header(ch.clone(), cv.clone()).await;
        assert_eq!(r5.status_code(), StatusCode::OK, "{}", r5.text());
        let r5: Value = r5.json();
        assert_eq!(r5["entry"][0]["resource"]["valueQuantity"]["value"], 71.37);
        assert_eq!(r5["entry"][0]["resource"]["interpretation"][0]["coding"][0]["code"], "N");
        assert_eq!(r5["link"][0]["relation"], "self");
        assert!(r5["entry"][0]["fullUrl"].as_str().unwrap().starts_with("/fhir/R5/Observation/"), "{r5}");
        for (who_h, who_v) in [(rh.clone(), rv.clone()), (ph.clone(), pv.clone())] {
            assert_eq!(
                server.get(&r5_url).add_header(who_h, who_v).await.status_code(),
                StatusCode::FORBIDDEN
            );
        }
        let denied = server
            .get(&format!("/fhir/R5/Observation?patient={sid}"))
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(denied.status_code(), StatusCode::FORBIDDEN);
        assert!(denied.text().contains("does not mean"), "{}", denied.text());
        // Another release asked for in Accept is refused, never answered in this one; writes are not served.
        let asked = server
            .get(&r5_url)
            .add_header(ch.clone(), cv.clone())
            .add_header(HeaderName::from_static("accept"), HeaderValue::from_static("application/fhir+json; fhirVersion=4.0"))
            .await;
        assert_eq!(asked.status_code(), StatusCode::NOT_ACCEPTABLE);
        // And the same the other way round, on every route of /fhir/R4, reads and writes (IO-17).
        let r5 = HeaderValue::from_static("application/fhir+json; fhirVersion=5.0");
        let mounted = electronic_patient_record::controllers::fhir::routes().mounted();
        assert!(mounted.len() > 10, "{mounted:?}");
        for (method, path) in mounted {
            let path = path.replace("{id}", &pid);
            let call = match method.as_str() {
                "GET" => server.get(&path),
                "POST" => server.post(&path).json(&json!({})),
                "PUT" => server.put(&path).json(&json!({})),
                other => panic!("no case for {other} {path}"),
            };
            let refused = call
                .add_header(ch.clone(), cv.clone())
                .add_header(HeaderName::from_static("accept"), r5.clone())
                .await;
            // The audit log is closed to a clinician, and that is said before anything about releases.
            let expected = if path.ends_with("/AuditEvent") {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::NOT_ACCEPTABLE
            };
            assert_eq!(refused.status_code(), expected, "{method} {path}");
            assert_eq!(refused.json::<Value>()["resourceType"], "OperationOutcome");
        }
        // This release, asked for by name, is still answered by each.
        for (url, release) in [(r5_url.clone(), "5.0"), (r5_url.replace("R5", "R4"), "4.0")] {
            let named = format!("application/fhir+json; fhirVersion={release}");
            let given = server
                .get(&url)
                .add_header(ch.clone(), cv.clone())
                .add_header(HeaderName::from_static("accept"), HeaderValue::from_str(&named).unwrap())
                .await;
            assert_eq!(given.status_code(), StatusCode::OK, "{url} {release}: {}", given.text());
        }
        let meta = server.get("/fhir/R5/metadata").add_header(ch.clone(), cv.clone()).await;
        assert_eq!(meta.status_code(), StatusCode::OK);
        assert_eq!(meta.json::<Value>()["fhirVersion"], "5.0.0");
        for write in [
            server.post("/fhir/R5/Patient").add_header(ch.clone(), cv.clone()).json(&json!({})).await,
            server.put(&format!("/fhir/R5/Patient/{pid}")).add_header(ch.clone(), cv.clone()).json(&json!({})).await,
        ] {
            assert!(
                matches!(write.status_code(), StatusCode::FORBIDDEN | StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_FOUND),
                "{}",
                write.status_code()
            );
        }
        let patient = server.get(&format!("/fhir/R5/Patient/{pid}")).add_header(ch.clone(), cv.clone()).await;
        assert_eq!(patient.status_code(), StatusCode::OK, "{}", patient.text());
        assert_eq!(patient.json::<Value>()["resourceType"], "Patient");

        // The history keeps every version, oldest first, with its reason; the retraction does not hide
        // the values it replaced. The same access decision as the list applies.
        let versions_url = format!("{url}/{nurse_id}/versions");
        let history = server.get(&versions_url).add_header(ch.clone(), cv.clone()).await;
        assert_eq!(history.status_code(), StatusCode::OK, "{}", history.text());
        let history: Value = history.json();
        let v = history["versions"].as_array().unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(
            v.iter().map(|x| x["version"].as_i64().unwrap()).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!((v[0]["value"].as_f64(), v[1]["value"].as_f64()), (Some(88.0), Some(86.0)));
        assert_eq!(v[1]["reason"], "misread");
        assert_eq!(v[2]["status"], "entered-in-error");
        assert_eq!(
            server.get(&versions_url).add_header(rh.clone(), rv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            server.get(&versions_url).add_header(ph.clone(), pv.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        // Under a patient the clinician has no relationship with, the history is refused, not "not found".
        assert_eq!(
            server
                .get(&format!("/api/patients/{sid}/observations/{nurse_id}/versions"))
                .add_header(ch.clone(), cv.clone())
                .await
                .status_code(),
            StatusCode::FORBIDDEN
        );

        // The audit trail names the records and never a measured value, a unit or a range.
        let rows = sqlx::query(AssertSqlSafe(format!(
                    "SELECT detail::text AS d FROM audit_events WHERE resource_ref = 'Observation' AND patient_ref = 'Patient/{pid}'"
                )))
.fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert!(rows.len() >= 5, "creates, a read and updates are audited: {}", rows.len());
        for row in rows {
            let d: String = row.try_get("d").unwrap();
            for secret in ["71.37", "/min", "\"low\"", "98.6", "degF"] {
                assert!(!d.contains(secret), "{secret} leaked into the audit row: {d}");
            }
        }

        // An old reading needs a reason, and is never refused with one.
        let mut old = observation(71.0, "/min", "final");
        old["effective_at"] = json!("2025-01-01T09:00:00Z");
        let asked = server
            .post(&url)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": old }))
            .await;
        assert_eq!(asked.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", asked.text());
        assert_eq!(
            asked.json::<Value>()["error_codes"],
            json!(["effective_at_reason_required"])
        );
        let late = server
            .post(&url)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "observation": old, "reason": "typed up after downtime" }))
            .await;
        assert_eq!(late.status_code(), StatusCode::CREATED, "{}", late.text());

        // A time before the patient was born cannot be right, whatever the reason.
        let born = server.get(&format!("/api/patients/{pid}")).add_header(ch.clone(), cv.clone()).await;
        let born = born.json::<Value>()["patient"]["birth_date"].as_str().unwrap().to_string();
        if !born.starts_with("1900") {
            old["effective_at"] = json!("1900-01-01T09:00:00Z");
            let impossible = server
                .post(&url)
                .add_header(ch.clone(), cv.clone())
                .json(&json!({ "observation": old, "reason": "any reason" }))
                .await;
            assert_eq!(impossible.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", impossible.text());
            assert_eq!(
                impossible.json::<Value>()["error_codes"],
                json!(["effective_at_before_birth"])
            );
        }
    })
    .await;
}

/// EH-2: which readings were on the record at a past time, for example when a decision was made. One taken before and
/// written down after is not there; one corrected or marked in error since is there as it was; the merges are those that
/// stood then.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_observations_as_at_a_time_are_those_written_by_then_with_the_merges_of_then() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let person = json!({ "names": [{ "family": format!("Readingsthen{}", nanos()), "given": ["R"] }], "birth_date": dob() });
        let mut people = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "observation route test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, gone) = (&people[0], &people[1]);
        let list = format!("/api/patients/{kept}/observations");
        let then = async |time: &str| {
            let r = server.get(&format!("{list}/as-at?time={time}")).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            r.json::<Value>()
        };
        let now = async || crate::db_clock::now(&ctx.pool()).await;

        // Taken an hour ago, and written down only now: a moment before that, the record did not have it.
        let unwritten = now().await;
        let made = server
            .post(&list)
            .json(&json!({ "observation": observation(71.37, "/min", "final") }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let made = made.json::<Value>();
        let (id, written) = (made["id"].as_str().unwrap(), made["recorded_at"].as_str().unwrap());
        assert!(made["effective_at"].as_str().unwrap() < unwritten.as_str());
        assert_eq!(then(&unwritten).await["observations"], json!([]));

        // Corrected since, then marked in error since.
        for (version, value, status) in [(1, 117.25, "final"), (2, 117.25, "entered-in-error")] {
            let r = server
                .put(&format!("{list}/{id}"))
                .json(&json!({ "observation": observation(value, "/min", status),
                               "expected_version": version, "reason": "misread" }))
                .await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        }
        let past = then(written).await;
        assert_eq!((&past["basis"], &past["as_at"]), (&json!("reconstruction-of-stored-versions"), &json!(written)));
        let one = &past["observations"][0];
        assert_eq!((&one["version"], &one["changed_since"], &one["from_merged_record"]), (&json!(1), &json!(true), &json!(false)));
        assert_eq!((&one["value"], &one["flag"], &one["status"]), (&json!(71.37), &json!("normal"), &json!("final")));
        let latest = then(&now().await).await;
        let one = &latest["observations"][0];
        assert_eq!((&one["version"], &one["changed_since"], &one["status"]), (&json!(3), &json!(false), &json!("entered-in-error")));

        // One on another record: on this one only while the two were merged.
        let r = server
            .post(&format!("/api/patients/{gone}/observations"))
            .json(&json!({ "observation": observation(64.5, "/min", "final") }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let apart = now().await;
        let merge = electronic_patient_record::links::merge(&ctx.pool(), kept, gone, "admin", "same person")
            .await
            .expect("merge");
        electronic_patient_record::links::unmerge(&ctx.pool(), kept, gone, "admin", "different people")
            .await
            .expect("unmerge");
        let others = |answer: &Value| -> Vec<Value> {
            answer["observations"].as_array().unwrap().iter()
                .filter(|o| o["value"] == 64.5)
                .map(|o| o["from_merged_record"].clone())
                .collect()
        };
        assert!(others(&then(&apart).await).is_empty(), "not merged yet");
        assert_eq!(others(&then(&merge.recorded_at).await), [json!(true)], "merged then");
        assert!(others(&then(&now().await).await).is_empty(), "apart again");

        for bad in ["", "?time=2026-01-01", "?time=2999-01-01T00:00:00Z"] {
            let r = server.get(&format!("{list}/as-at{bad}")).await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }
        let r = server
            .get(&format!("/api/patients/00000000-0000-4000-8000-000000000000/observations/as-at?time={written}"))
            .await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND);

        // The audit row says which time was asked for, and no value.
        let rows = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1 AND detail->>'as_at' = $2")
            .bind(format!("Patient/{kept}"))
            .bind(written)
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].get::<String, _>("d").contains("71.37"));
    })
    .await;
}

/// PN-3, H-095, H-096: a pain number is refused without its scale, and one not given is a reason and never 0.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_pain_score_names_its_scale_and_one_not_given_is_a_reason_never_zero() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url)];
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let family = format!("pain{}", nanos());
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some(family.clone()), given: vec![family] }],
                birth_date: Some(dob()),
                ..Default::default()
            }).unwrap() }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let path = format!("/api/patients/{pid}/observations");
        let at = electronic_patient_record::clock::rfc3339_offset(
            jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1),
        );
        let send = |mut o: Value| {
            o["effective_at"] = json!(at);
            o["status"] = json!("final");
            json!({ "observation": o })
        };
        for (o, code) in [
            // Pain severity with no scale named; then FACES, refused whole until it is decided.
            (
                json!({ "code": "38208-5", "value": 6, "unit": "{score}" }),
                "code_unsupported",
            ),
            (
                json!({ "code": "38221-8", "value": 5, "unit": "{score}" }),
                "code_unsupported",
            ),
            (json!({ "code": "72514-3", "value": 6 }), "unit_missing"),
            (
                json!({ "code": "72514-3", "value": 5.5, "unit": "{score}" }),
                "value_not_whole",
            ),
            (
                json!({ "code": "72514-3", "value": 11, "unit": "{score}" }),
                "value_implausible",
            ),
            (
                json!({ "code": "72514-3", "value": 2, "unit": "{score}", "range": { "high": 3 } }),
                "range_not_used",
            ),
            (
                json!({ "code": "72514-3", "absent_reason": "failed" }),
                "reason_not_used",
            ),
            (
                json!({ "code": "8867-4", "absent_reason": "asleep" }),
                "reason_not_used",
            ),
            (json!({ "code": "72514-3" }), "value_missing"),
        ] {
            let r = server.post(&path).json(&send(o.clone())).await;
            assert_eq!(
                r.status_code(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{o} {}",
                r.text()
            );
            assert_eq!(r.json::<Value>()["error_codes"], json!([code]), "{o}");
        }
        let listed = server.get(&path).await.json::<Value>();
        assert_eq!(
            listed["observations"],
            json!([]),
            "a refused score is not stored"
        );

        for o in [
            json!({ "code": "72514-3", "value": 0, "unit": "{score}" }),
            json!({ "code": "72514-3", "absent_reason": "asleep" }),
        ] {
            let r = server.post(&path).json(&send(o)).await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        }
        let listed = server.get(&path).await.json::<Value>();
        let rows = listed["observations"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let scored = rows.iter().find(|r| r["absent_reason"].is_null()).unwrap();
        assert_eq!(scored["value"], 0.0, "zero is a score");
        assert!(scored["flag"].is_null());
        let asleep = rows
            .iter()
            .find(|r| r["absent_reason"] == "asleep")
            .unwrap();
        assert!(asleep["value"].is_null(), "never 0: {asleep}");

        let sent = server
            .get(&format!("/fhir/R4/Observation?patient={pid}"))
            .await
            .json::<Value>();
        let sent: Vec<&Value> = sent["entry"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| &e["resource"])
            .collect();
        assert!(sent.iter().any(|o| o["valueInteger"] == 0));
        assert!(
            sent.iter()
                .any(|o| o["dataAbsentReason"]["text"] == "asleep"
                    && o.get("valueInteger").is_none())
        );
    })
    .await;
}

/// PN-8, H-100: a score taken after an intervention names the score before it and when the intervention was, and the
/// earlier score is not touched. A link that would mislead is refused.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_reassessment_names_the_score_before_it_which_is_left_unchanged() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url)];
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let mut paths = Vec::new();
        for n in ["a", "b"] {
            let family = format!("reassess{n}{}", nanos());
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": serde_json::to_value(Patient {
                    names: vec![HumanName { family: Some(family.clone()), given: vec![family] }],
                    birth_date: Some(dob()),
                    ..Default::default()
                }).unwrap() }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
            paths.push((format!("/api/patients/{pid}/observations"), pid));
        }
        let (path, pid) = paths[0].clone();
        let now = jiff::Timestamp::now();
        let ago = |minutes: i64| {
            electronic_patient_record::clock::rfc3339_micros(
                now - jiff::SignedDuration::from_mins(minutes),
            )
        };
        let score = |value: i64, minutes: i64| {
            json!({ "code": "72514-3", "value": value, "unit": "{score}", "effective_at": ago(minutes), "status": "final" })
        };
        let after = |mut o: Value, id: &str, at: String| {
            o["reassesses"] = json!({ "observation_id": id, "intervention_at": at });
            o
        };
        let post = async |path: &str, o: &Value| {
            let r = server.post(path).json(&json!({ "observation": o })).await;
            (r.status_code(), r.json::<Value>())
        };
        let stored = async |path: &str, o: &Value| {
            let (status, body) = post(path, o).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
            body
        };
        let first = stored(&path, &score(6, 180)).await;
        let first_id = first["id"].as_str().unwrap();
        let theirs = stored(&paths[1].0, &score(6, 180)).await;
        let heart = stored(
            &path,
            &json!({ "code": "8867-4", "value": 70, "unit": "/min", "effective_at": ago(180), "status": "final" }),
        )
        .await;

        for (o, code) in [
            (
                after(score(3, 60), theirs["id"].as_str().unwrap(), ago(120)),
                "reassessment_not_found",
            ),
            (
                after(score(3, 60), "not-an-id", ago(120)),
                "reassessment_not_found",
            ),
            (
                after(score(3, 60), heart["id"].as_str().unwrap(), ago(120)),
                "reassessment_other_scale",
            ),
            (
                after(score(3, 60), first_id, ago(181)),
                "intervention_at_before_earlier_score",
            ),
            (
                after(score(3, 60), first_id, ago(59)),
                "intervention_at_after_score",
            ),
            (
                after(score(3, 180), first_id, ago(180)),
                "reassessment_not_later",
            ),
        ] {
            let (status, body) = post(&path, &o).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{o} {body}");
            assert_eq!(body["error_codes"], json!([code]), "{o}");
        }

        let second = stored(&path, &after(score(3, 60), &first_id.to_uppercase(), ago(120))).await;
        let link = json!({ "observation_id": first_id, "intervention_at": ago(120) });
        assert_eq!(second["reassesses"], link);

        // The earlier score is as it was: one version, the same in every field.
        let listed = server.get(&path).await.json::<Value>();
        let row = |id: &Value| {
            listed["observations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["id"] == *id)
                .unwrap()
                .clone()
        };
        assert_eq!(row(&first["id"]), first);
        assert!(first.get("reassesses").is_none());
        assert_eq!(row(&second["id"])["reassesses"], link);
        let versions = server
            .get(&format!("{path}/{first_id}/versions"))
            .await
            .json::<Value>();
        assert_eq!(versions["versions"].as_array().unwrap().len(), 1);

        // A receiver gets the link as the order of the two, not as a value worked out from another.
        let sent = server
            .get(&format!("/fhir/R4/Observation?patient={pid}"))
            .await
            .json::<Value>();
        let links: Vec<&Value> = sent["entry"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["resource"].get("extension"))
            .collect();
        assert_eq!(
            links,
            [&json!([{
                "url": "http://hl7.org/fhir/StructureDefinition/observation-sequelTo",
                "valueReference": { "reference": format!("Observation/{first_id}") },
            }])]
        );

        // It cannot be made to follow itself.
        let second_path = format!("{path}/{}", second["id"].as_str().unwrap());
        let put = async |path: &str, version: i64, o: &Value| {
            let r = server
                .put(path)
                .json(&json!({ "observation": o, "expected_version": version, "reason": "misheard" }))
                .await;
            (r.status_code(), r.json::<Value>())
        };
        let (status, body) = put(
            &second_path,
            1,
            &after(score(3, 60), second["id"].as_str().unwrap(), ago(120)),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["error_codes"], json!(["reassessment_not_found"]));

        // The earlier score turns out to be a mistake: the later one can still be corrected with its link as it was, and
        // no new score can be linked to it.
        let mut mistaken = score(6, 180);
        mistaken["status"] = json!("entered-in-error");
        let (status, body) = put(&format!("{path}/{first_id}"), 1, &mistaken).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, body) = put(&second_path, 1, &after(score(4, 60), first_id, ago(120))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["reassesses"], link);
        let (status, body) = post(&path, &after(score(2, 30), first_id, ago(120))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["error_codes"], json!(["reassessment_entered_in_error"]));

        // Retracting the later one is never refused for its link.
        let mut gone = after(score(4, 60), theirs["id"].as_str().unwrap(), ago(120));
        gone["status"] = json!("entered-in-error");
        let (status, body) = put(&second_path, 2, &gone).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    })
    .await;
}

/// OM-10, H-091: an average is of the readings named and no others, names each with its version, gives no number on too
/// few days, and refuses a reading it cannot use rather than leaving it out.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_average_names_its_readings_and_refuses_one_it_cannot_use() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", &db_url),
        ("EPR_REQUIRE_AUTH", "false"),
        ("EPR_CALCULATORS", "true"),
    ];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let mut people = Vec::new();
        for _ in 0..2 {
            let person = json!({ "names": [{ "family": format!("Average{}", nanos()), "given": ["A"] }], "birth_date": dob() });
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "average route test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let today = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
        let reading = |code: &str, value: Option<f64>, days_ago: i32| {
            let day = today.checked_sub(jiff::Span::new().days(days_ago)).unwrap();
            let mut o = json!({ "code": code, "effective_at": format!("{day}T08:00:00Z"), "status": "final" });
            match value {
                Some(v) => { o["value"] = json!(v); o["unit"] = json!(if code == "8867-4" { "/min" } else { "mm[Hg]" }); }
                None => o["absent_reason"] = json!("failed"),
            }
            o
        };
        let add = async |who: &str, o: Value| {
            let r = server.post(&format!("/api/patients/{who}/observations")).json(&json!({ "observation": o })).await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
            r.json::<Value>()["id"].as_str().unwrap().to_string()
        };
        let me = people[0].as_str();
        let mut systolic = Vec::new();
        for (days_ago, value) in [(5, 190.0), (4, 130.0), (3, 141.0), (2, 137.0)] {
            systolic.push(add(me, reading("8480-6", Some(value), days_ago)).await);
        }
        let gap = add(me, reading("8480-6", None, 2)).await;
        let diastolic = add(me, reading("8462-4", Some(83.0), 3)).await;
        // Taken in a clinic, and not named: it must not count.
        add(me, reading("8480-6", Some(210.0), 1)).await;
        let pulse = add(me, reading("8867-4", Some(70.0), 1)).await;
        let theirs = add(&people[1], reading("8480-6", Some(120.0), 1)).await;

        let path = format!("/api/patients/{me}/observations/average");
        let rule = "rule=nice-ng136-home-blood-pressure";
        let ask = async |ids: &[&str]| server.get(&format!("{path}?{rule}&readings={}", ids.join(","))).await;
        let mut ids: Vec<&str> = systolic.iter().map(String::as_str).collect();
        ids.extend([gap.as_str(), diastolic.as_str()]);
        let r = ask(&ids).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let body = r.json::<Value>();
        assert_eq!(body["rule"], "nice-ng136-home-blood-pressure@2");
        assert_eq!(body["not_checked"], json!(["where-taken", "how-taken"]));
        let (s, d) = (&body["averages"][0], &body["averages"][1]);
        assert_eq!((&s["code"], &s["value"], &s["days"], &s["no_value"]), (&json!("8480-6"), &json!(136.0), &json!(4), &Value::Null));
        let used: Vec<&str> = s["used"].as_array().unwrap().iter().map(|u| u["id"].as_str().unwrap()).collect();
        assert_eq!(used, [&systolic[1], &systolic[2], &systolic[3]]);
        assert_eq!(s["used"][0]["version"], 1);
        let mut why: Vec<(&str, &str)> = s["dropped"].as_array().unwrap().iter()
            .map(|d| (d["id"].as_str().unwrap(), d["why"].as_str().unwrap())).collect();
        why.sort_by_key(|w| w.1);
        assert_eq!(why, [(systolic[0].as_str(), "first-day"), (gap.as_str(), "missing")]);
        assert_eq!((&d["code"], &d["value"], &d["no_value"], &d["days"]), (&json!("8462-4"), &Value::Null, &json!("too-few-days"), &json!(1)));

        // A correction changes the next average, which names the new version.
        let url = format!("/api/patients/{me}/observations/{}", systolic[1]);
        let r = server.put(&url).json(&json!({ "observation": reading("8480-6", Some(133.0), 4), "expected_version": 1, "reason": "misread" })).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let again = ask(&ids).await.json::<Value>();
        assert_eq!((&again["averages"][0]["value"], &again["averages"][0]["used"][0]["version"]), (&json!(137.0), &json!(2)));

        // One that cannot be used refuses the whole, and says which.
        let mut wrong = reading("8480-6", Some(133.0), 4);
        wrong["status"] = json!("entered-in-error");
        let r = server.put(&url).json(&json!({ "observation": wrong, "expected_version": 2, "reason": "wrong patient" })).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let r = ask(&[&systolic[1], &systolic[2], &pulse, &theirs]).await;
        assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
        assert_eq!(r.json::<Value>()["errors"], json!([
            format!("{} was entered in error", systolic[1]),
            format!("{pulse} is not a quantity this rule averages"),
            format!("{theirs} is not a reading of this patient"),
        ]));

        // Nothing is chosen for the caller.
        let one = &systolic[2];
        let many = vec![one.as_str(); 101].join(",");
        for bad in [String::new(), format!("?{rule}"), format!("?{rule}&readings="), format!("?readings={one}"),
            format!("?rule=mean&readings={one}"), format!("?{rule}&readings=all"), format!("?{rule}&readings={one},{one}"),
            format!("?{rule}&readings={many}")] {
            let r = server.get(&format!("{path}{bad}")).await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }
        let r = server.get(&format!("/api/patients/00000000-0000-4000-8000-000000000000/observations/average?{rule}&readings={one}")).await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND);

        // The audit rows hold the rule and counts, and no value.
        let rows = sqlx::query("SELECT (detail - 'request_id')::text AS d FROM audit_events WHERE patient_ref = $1 AND detail ? 'average'")
            .bind(format!("Patient/{me}"))
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 3);
        for row in rows {
            let d = row.get::<String, _>("d");
            assert_eq!(serde_json::from_str::<Value>(&d).unwrap()["average"], "nice-ng136-home-blood-pressure@2");
            assert!(d.contains("\"readings\"") && !d.contains("130") && !d.contains("137") && !d.contains("141"), "{d}");
        }
    })
    .await;
}

/// OQ-6: a calculated value is off unless the deployment turns it on, and the refusal says so.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_average_is_off_unless_the_deployment_turns_calculators_on() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let person = json!({ "names": [{ "family": format!("Averageoff{}", nanos()), "given": ["A"] }], "birth_date": dob() });
        let made = server.post("/api/patients").json(&json!({ "patient": person })).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let r = server
            .get(&format!("/api/patients/{id}/observations/average?rule=nice-ng136-home-blood-pressure&readings={id}"))
            .await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND, "{}", r.text());
        assert!(r.text().contains("switched off"), "{}", r.text());
    })
    .await;
}

//! DB-gated, through the real router with login **on** (AR-1): the `aggregate-reporter` role reads anonymous counts
//! across the application under the `reporting` purpose, and nothing else; no other role reads them; the answer names
//! no patient; and each look is audited with no patient. The app is booted with its own settings (no process
//! environment is written), so this file runs inside `main.rs`.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_aggregates:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};
use sqlx::Row;

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

fn purpose(code: &'static str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("x-purpose-of-use"),
        HeaderValue::from_static(code),
    )
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_aggregate_reporter_reads_anonymous_counts_and_nothing_else() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let idp = TestIdp::start().await;
    let roles = [
        "clinical-admin",
        "clinician",
        "auditor",
        "aggregate-reporter",
    ];
    let map: Value = roles
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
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
    const REPORTER: &str = "0c4f1e2a-0000-4000-8000-0000000000b1";
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000b2");
    let clinician = token("clinician", "0c4f1e2a-0000-4000-8000-0000000000b3");
    let auditor = token("auditor", "0c4f1e2a-0000-4000-8000-0000000000b4");
    let reporter = token("aggregate-reporter", REPORTER);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let family = format!("aggr{nanos}");
    // With one fixed date, two runs' long numbered family names are alike enough for the duplicate check to refuse the
    // registration (seen 2026-12-11 on a database many runs old).
    let date = crate::birth_dates::unshared();
    let dob = move || date.clone();

    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let (ah, av) = bearer(&admin);
        let (rh, rv) = bearer(&reporter);
        let made = server
            .post("/api/patients")
            .add_header(ah.clone(), av.clone())
            .json(&json!({ "patient": serde_json::to_value(Patient {
                names: vec![HumanName { family: Some(family.clone()), given: vec!["Aggr".into()] }],
                birth_date: Some(dob()),
                ..Default::default()
            }).unwrap() }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();

        // The reporter, under the reporting purpose: every measure, each a rounded count or null with a reason.
        let (ph, pv) = purpose("reporting");
        let r = server
            .get("/api/aggregates")
            .add_header(rh.clone(), rv.clone())
            .add_header(ph.clone(), pv.clone())
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let body = r.json::<Value>();
        let measures = body["measures"].as_array().unwrap();
        let names: Vec<&str> = measures
            .iter()
            .map(|m| m["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            electronic_patient_record::aggregates_store::MEASURES
                .iter()
                .map(|(n, _)| *n)
                .collect::<Vec<_>>()
        );
        let below = body["suppressed_below"].as_u64().unwrap();
        let step = body["rounded_to"].as_u64().unwrap();
        for m in measures {
            match m["value"].as_u64() {
                Some(v) => {
                    assert!(v == 0 || (v % step == 0 && v + step / 2 >= below), "{m}");
                    assert!(m.get("reason").is_none(), "{m}");
                }
                None => assert!(m["value"].is_null() && m["reason"].is_string(), "{m}"),
            }
        }
        // Nothing about a person: not the record's id, not its name.
        assert!(!r.text().contains(&pid), "{}", r.text());
        assert!(!r.text().contains(&family), "{}", r.text());

        // Another purpose does not fit the role.
        let (ah2, av2) = purpose("audit");
        let wrong = server
            .get("/api/aggregates")
            .add_header(rh.clone(), rv.clone())
            .add_header(ah2.clone(), av2.clone())
            .await;
        assert_eq!(
            wrong.status_code(),
            StatusCode::FORBIDDEN,
            "{}",
            wrong.text()
        );

        // The reporter reaches nothing else: no record, no FHIR, no audit trail, no write.
        for path in [
            format!("/api/patients/{pid}"),
            format!("/fhir/R4/Patient/{pid}"),
            "/api/audit".to_string(),
            format!("/api/patients?family={family}"),
        ] {
            let x = server
                .get(&path)
                .add_header(rh.clone(), rv.clone())
                .add_header(ph.clone(), pv.clone())
                .await;
            assert_eq!(
                x.status_code(),
                StatusCode::FORBIDDEN,
                "{path}: {}",
                x.text()
            );
        }
        let write = server
            .post("/api/patients")
            .add_header(rh.clone(), rv.clone())
            .json(&json!({ "patient": { "names": [{ "family": "X", "given": ["Y"] }] } }))
            .await;
        assert_eq!(
            write.status_code(),
            StatusCode::FORBIDDEN,
            "{}",
            write.text()
        );

        // No other role reads the aggregates, whatever purpose it claims.
        for (who, code) in [
            (&clinician, "treatment"),
            (&auditor, "audit"),
            (&admin, "operations"),
        ] {
            let (h, v) = bearer(who);
            let (qh, qv) = purpose(code);
            let x = server
                .get("/api/aggregates")
                .add_header(h, v)
                .add_header(qh, qv)
                .await;
            assert_eq!(
                x.status_code(),
                StatusCode::FORBIDDEN,
                "{code}: {}",
                x.text()
            );
        }
    })
    .await;

    // Each look is audited, naming the measures and no patient.
    let pool = sqlx::PgPool::connect(&db_url).await.unwrap();
    let row = sqlx::query(
        "SELECT patient_ref, detail FROM audit_events WHERE agent LIKE $1 AND outcome = 0 \
         AND resource_ref LIKE 'Aggregates%' ORDER BY id DESC LIMIT 1",
    )
    .bind(format!("%{REPORTER}%"))
    .fetch_one(&pool)
    .await
    .expect("an audit row for the reporter's look");
    let patient: Option<String> = row.try_get("patient_ref").unwrap();
    assert_eq!(patient, None);
    let detail: Value = row.try_get("detail").unwrap();
    assert!(
        detail.to_string().contains("patients-on-record"),
        "{detail}"
    );
}

/// AD-62: a disclosure marked entered in error did not happen, and is not counted.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_disclosure_recorded_by_mistake_is_not_counted() {
    use electronic_patient_record::{aggregates_store, patients_store};
    let scratch = crate::scratch::Scratch::new().await;
    let db = scratch.db.clone();
    let person = Patient {
        names: vec![HumanName {
            family: Some("Zzaggregate".into()),
            given: vec![],
        }],
        ..Default::default()
    };
    let patient = patients_store::create(&db, "t", None, &person)
        .await
        .unwrap()
        .id;
    let write = async |id: &str, version: i32, state: &str, reason: Option<&str>| {
        sqlx::query(
            "INSERT INTO disclosure_versions (disclosure_id, version, patient_id, author, reason, state, basis, told, body)
             VALUES ($1::uuid, $2, $3::uuid, 't', $4, $5, 'law', 'not-yet', '{}')",
        )
        .bind(id)
        .bind(version)
        .bind(&patient)
        .bind(reason)
        .bind(state)
        .execute(&db)
        .await
        .unwrap();
    };
    let (kept, mistake) = (
        "0d620000-0000-4000-8000-000000000001",
        "0d620000-0000-4000-8000-000000000002",
    );
    write(kept, 1, "recorded", None).await;
    write(mistake, 1, "recorded", None).await;
    write(mistake, 2, "entered-in-error", Some("wrong patient")).await;
    let counts = aggregates_store::counts(&db).await.unwrap();
    let outside = counts
        .iter()
        .find(|(name, _)| *name == "disclosures-outside-last-12-months")
        .unwrap();
    assert_eq!(outside.1, 1);
    scratch.finish().await;
}

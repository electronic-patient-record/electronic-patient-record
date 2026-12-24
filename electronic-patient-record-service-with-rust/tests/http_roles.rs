//! DB-gated, through the real router with login **on** (CQ-16): Keycloak-shaped tokens with roles,
//! minted by a local OIDC stand-in (`authentication_verifier::test_idp`), so the route gate and
//! the record decision both run. Covers the role refusal on `/api` and `/fhir`, consent masking
//! of duplicate candidates, and the break-the-glass offer, grant and flag.
//!
//! One test: the guard is configured once per process, from the environment, before the app boots.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_roles:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};

/// A family name no earlier run shares: letters only, from the clock, so the matcher's name
/// similarity stays low against patients left in the database by other runs.
fn tag(label: &str) -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut letters = String::new();
    while n > 0 {
        letters.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    format!("{label}{letters}")
}

fn patient(family: &str, dob: &str) -> Value {
    serde_json::to_value(Patient {
        names: vec![HumanName {
            family: Some(family.into()),
            given: vec![family.into()],
        }],
        birth_date: Some(dob.into()),
        ..Default::default()
    })
    .unwrap()
}

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn roles_consent_and_break_glass_through_the_router() {
    let idp = TestIdp::start().await;
    let roles = ["clinical-admin", "clinician", "auditor", "patient"];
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
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000a1");
    let clinician = token("clinician", "0c4f1e2a-0000-4000-8000-0000000000c1");
    let auditor = token("auditor", "0c4f1e2a-0000-4000-8000-0000000000d1");
    let patient_sub = uuid::Uuid::new_v4().to_string();
    let themselves = token("patient", &patient_sub);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let (h, v) = bearer(&admin);
        let family = tag("roles");
        let born = dob();
        let body = json!({ "patient": patient(&family, &born) });
        let first = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&body)
            .await;
        assert_eq!(first.status_code(), StatusCode::CREATED, "{}", first.text());
        let id = first.json::<Value>()["id"].as_str().unwrap().to_string();

        // The route gate: an auditor may not register anyone, on /api or on /fhir.
        let (ah, av) = bearer(&auditor);
        let refused = server
            .post("/api/patients")
            .add_header(ah.clone(), av.clone())
            .json(&body)
            .await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN);
        assert_eq!(refused.json::<Value>()["detail"], "forbidden");
        let fhir = server
            .post("/fhir/R4/Patient")
            .add_header(ah.clone(), av.clone())
            .json(&json!({ "resourceType": "Patient" }))
            .await;
        assert_eq!(fhir.status_code(), StatusCode::FORBIDDEN);
        assert_eq!(fhir.json::<Value>()["resourceType"], "OperationOutcome");

        // No token at all: 401.
        let anon = server.post("/api/patients").json(&body).await;
        assert_eq!(anon.status_code(), StatusCode::UNAUTHORIZED);

        // Consent masking: the patient refuses disclosure for operations, so a later
        // registration of the same person is still 409 but the candidate is only "restricted".
        let consent = json!({ "consent": {
            "kind": "general", "status": "active",
            "provisions": [{ "effect": "deny", "purposes": ["operations"] }]
        }});
        let c = server
            .post(&format!("/api/patients/{id}/consents"))
            .add_header(h.clone(), v.clone())
            .json(&consent)
            .await;
        assert_eq!(c.status_code(), StatusCode::CREATED, "{}", c.text());
        let again = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&body)
            .await;
        assert_eq!(
            again.status_code(),
            StatusCode::CONFLICT,
            "{}",
            again.text()
        );
        let json: Value = again.json();
        assert_eq!(json["candidates"], json!([{ "restricted": true }]));
        assert!(
            !json.to_string().contains(&family),
            "the 409 must not name the person"
        );

        // Break the glass: a clinician with no relationship is offered it, takes it, and reads.
        let other = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&json!({ "patient": patient(&tag("other"), &dob()) }))
            .await;
        assert_eq!(other.status_code(), StatusCode::CREATED, "{}", other.text());
        let pid = other.json::<Value>()["id"].as_str().unwrap().to_string();
        let (ch, cv) = bearer(&clinician);
        let allergies = format!("/api/patients/{pid}/allergies");
        let denied = server
            .get(&allergies)
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(denied.status_code(), StatusCode::FORBIDDEN);
        assert_eq!(denied.json::<Value>()["break_glass_offer"], true);

        let grant = format!("/api/patients/{pid}/break-glass");
        let blank = server
            .post(&grant)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "reason": " ", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }))
            .await;
        // A reason with no answers about the emergency opens nothing (RF-6, PI-10): each is somebody's word.
        let unanswered = server
            .post(&grant)
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "reason": "collapsed in the street" }))
            .await;
        assert!(
            unanswered.status_code().is_client_error(),
            "{}",
            unanswered.text()
        );
        assert_eq!(
            blank.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            blank.text()
        );
        // An `Idempotency-Key` is not read here: the second answer is what holds now, a 200, and not the kept 201 (RV-18).
        let key = HeaderName::from_static("idempotency-key");
        let opened = server
            .post(&grant)
            .add_header(ch.clone(), cv.clone())
            .add_header(key.clone(), HeaderValue::from_static("one-emergency"))
            .json(&json!({ "reason": "collapsed in the street", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }))
            .await;
        assert_eq!(
            opened.status_code(),
            StatusCode::CREATED,
            "{}",
            opened.text()
        );
        let expires = opened.json::<Value>()["expires_at"].clone();
        let repeat = server
            .post(&grant)
            .add_header(ch.clone(), cv.clone())
            .add_header(key.clone(), HeaderValue::from_static("one-emergency"))
            .json(&json!({ "reason": "collapsed in the street", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }))
            .await;
        assert_eq!(
            repeat.status_code(),
            StatusCode::OK,
            "asking again does not extend it"
        );
        assert_eq!(repeat.json::<Value>()["expires_at"], expires);

        let read = server
            .get(&allergies)
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(read.status_code(), StatusCode::OK, "{}", read.text());

        // The read is flagged in the trail, and the grant waits for review.
        let flagged = server
            .get(&format!("/api/audit?break_glass=true&patient={pid}"))
            .add_header(ah.clone(), av.clone())
            .await;
        assert_eq!(flagged.status_code(), StatusCode::OK, "{}", flagged.text());
        let rows = flagged.json::<Value>();
        let text = rows.to_string();
        let events = rows["events"].as_array().expect("events");
        assert_eq!(events.len(), 3, "grant, repeat and read: {text}");
        assert!(events.iter().all(|e| e["break_glass"] == true));
        assert!(
            !text.contains("collapsed in the street"),
            "no free text in the trail"
        );
        assert!(
            text.contains(&pid),
            "a flagged row names the patient: {text}"
        );
        // The same on a drill record: the list says which is which (EC-10).
        let made = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&json!({ "drill": true, "override_reason": "test setup: a repeat run on one database",
                "patient": { "names": [{ "family": "Drillgrant", "given": ["Ann"] }],
                    "birth_date": crate::birth_dates::unshared() } }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let exercise = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let opened = server
            .post(&grant.replace(&pid, &exercise))
            .add_header(ch.clone(), cv.clone())
            .json(&json!({ "reason": "an exercise", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }))
            .await;
        assert_eq!(opened.status_code(), StatusCode::CREATED, "{}", opened.text());
        let reviews = server
            .get("/api/break-glass/reviews")
            .add_header(ah, av)
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("audit"),
            )
            .await;
        assert_eq!(reviews.status_code(), StatusCode::OK, "{}", reviews.text());
        let listed = reviews.json::<Value>();
        for (patient, drill) in [(&pid, false), (&exercise, true)] {
            let g = listed["grants"]
                .as_array()
                .unwrap()
                .iter()
                .find(|g| g["patient_id"] == json!(patient))
                .unwrap_or_else(|| panic!("{patient} waits for review: {listed}"));
            assert_eq!(g["drill"], json!(drill), "{g}");
        }
        assert!(reviews.json::<Value>()["site_time_zone"].is_string());
        let (ah2, av2) = bearer(&auditor);
        let count = server
            .get("/api/break-glass/reviews/count")
            .add_header(ah2, av2)
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("audit"),
            )
            .await;
        assert!(count.json::<Value>()["unreviewed"].as_i64() >= Some(1));

        // Dates are days in the zone that the person recording them gives, and it is never filled in (AD-9).
        let consent = |period: Value| {
            json!({ "consent": { "status": "active", "period": period,
                "provisions": [{ "effect": "deny", "purposes": ["research"] }] } })
        };
        let link = |period: Value| {
            json!({ "relationship": { "subject": "somebody-dated", "kind": "care-team", "status": "active",
                "period": period } })
        };
        let dated = |zone: Value| json!({ "start": "2090-01-01", "time_zone": zone });
        for (path, body, bodies) in [
            ("consents", "consent", &consent as &dyn Fn(Value) -> Value),
            ("relationships", "relationship", &link),
        ] {
            let send = async |period: Value| {
                server
                    .post(&format!("/api/patients/{pid}/{path}"))
                    .add_header(h.clone(), v.clone())
                    .json(&bodies(period))
                    .await
            };
            for (zone, says) in [
                (Value::Null, "which time zone"),
                (json!("NZDT"), "not an IANA time zone name"),
            ] {
                let refused = send(dated(zone)).await;
                assert_eq!(refused.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{path}");
                assert!(refused.text().contains(says), "{path}: {}", refused.text());
            }
            let kept = send(dated(json!("Pacific/Auckland"))).await;
            assert_eq!(kept.status_code(), StatusCode::CREATED, "{}", kept.text());
            assert_eq!(
                kept.json::<Value>()[body]["period"]["time_zone"],
                "Pacific/Auckland"
            );
        }

        // Found inappropriate, the access is over at the next request, and may be declared again (2026-12-23).
        let grant_id = listed["grants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["patient_id"] == json!(pid))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let (ah3, av3) = bearer(&auditor);
        let verdict = server
            .post(&format!("/api/break-glass/reviews/{grant_id}"))
            .add_header(ah3, av3)
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("audit"),
            )
            .json(&json!({ "outcome": "inappropriate", "note": "no emergency found" }))
            .await;
        assert_eq!(verdict.status_code(), StatusCode::OK, "{}", verdict.text());
        let after = server
            .get(&allergies)
            .add_header(ch.clone(), cv.clone())
            .await;
        assert_eq!(after.status_code(), StatusCode::FORBIDDEN, "{}", after.text());
        assert_eq!(after.json::<Value>()["break_glass_offer"], true);

        // WL-2: a patient's choice follows the person. A refusal recorded on one record stands for the
        // record it is merged into, and the refusal's audit row says which record it came from.
        let (h, v) = bearer(&admin);
        let family = tag("merged");
        let born = dob();
        let person = json!({ "patient": patient(&family, &born) });
        let survivor = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&person)
            .await;
        assert_eq!(
            survivor.status_code(),
            StatusCode::CREATED,
            "{}",
            survivor.text()
        );
        let keep = survivor.json::<Value>()["id"].as_str().unwrap().to_string();
        let mut again = person.clone();
        again["override_reason"] = json!("registered twice at two sites");
        let duplicate = server
            .post("/api/patients")
            .add_header(h.clone(), v.clone())
            .json(&again)
            .await;
        assert_eq!(
            duplicate.status_code(),
            StatusCode::CREATED,
            "{}",
            duplicate.text()
        );
        let away = duplicate.json::<Value>()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let care = server
            .post(&format!("/api/patients/{keep}/relationships"))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "relationship": {
                "subject": "0c4f1e2a-0000-4000-8000-0000000000c1",
                "kind": "care-team", "status": "active" } }))
            .await;
        assert_eq!(care.status_code(), StatusCode::CREATED, "{}", care.text());
        let login = server
            .post(&format!("/api/patients/{away}/relationships"))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "relationship": { "subject": patient_sub, "kind": "self", "status": "active" },
                "reason": "passport seen" }))
            .await;
        assert_eq!(login.status_code(), StatusCode::CREATED, "{}", login.text());
        let objection = server
            .post(&format!("/api/patients/{away}/consents"))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "consent": {
                "kind": "general", "status": "active",
                "provisions": [{ "effect": "deny", "purposes": ["treatment"] }]
            }}))
            .await;
        assert_eq!(
            objection.status_code(),
            StatusCode::CREATED,
            "{}",
            objection.text()
        );
        let (ch, cv) = bearer(&clinician);
        let survivor_allergies = format!("/api/patients/{keep}/allergies");
        let before = server
            .get(&survivor_allergies)
            .add_header(ch.clone(), cv.clone())
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("treatment"),
            )
            .await;
        assert_eq!(
            before.status_code(),
            StatusCode::OK,
            "before the merge: {}",
            before.text()
        );
        let merged = server
            .post(&format!("/api/patients/{keep}/merge"))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "source": away, "reason": "the same person, registered twice" }))
            .await;
        assert!(merged.status_code().is_success(), "{}", merged.text());
        let after = server
            .get(&survivor_allergies)
            .add_header(ch.clone(), cv.clone())
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("treatment"),
            )
            .await;
        assert_eq!(
            after.status_code(),
            StatusCode::FORBIDDEN,
            "the merged-in refusal stands: {}",
            after.text()
        );
        // The refusal that closes the survivor is on its list, with the record it belongs to, where it is withdrawn (AD-17).
        for (opened, elsewhere) in [(&keep, true), (&away, false)] {
            let listed = server
                .get(&format!("/api/patients/{opened}/consents"))
                .add_header(h.clone(), v.clone())
                .await;
            assert_eq!(listed.status_code(), StatusCode::OK, "{}", listed.text());
            let listed = listed.json::<Value>();
            let [one] = listed["consents"].as_array().expect("consents").as_slice() else {
                panic!("one refusal, on either record: {listed}");
            };
            assert!(one["patient_id"].as_str().unwrap().eq_ignore_ascii_case(&away), "{one}");
            assert_eq!(one["from_merged_record"], elsewhere, "{opened}");
        }
        let (ah3, av3) = bearer(&auditor);
        let trail = server
            .get(&format!("/api/audit?patient={keep}"))
            .add_header(ah3, av3)
            .await;
        assert_eq!(trail.status_code(), StatusCode::OK, "{}", trail.text());
        let rows = trail.json::<Value>();
        let refusal = rows["events"]
            .as_array()
            .expect("events")
            .iter()
            .find(|e| e["outcome"] == 4 && e["detail"]["consent_from_merged"].is_array())
            .unwrap_or_else(|| panic!("a refusal naming the merged-in record: {rows}"));
        assert_eq!(
            refusal["detail"]["consent_from_merged"],
            json!([away.to_lowercase()])
        );

        // The surviving record has a choice of its own. Staff who open the record merged away are given both; somebody whose
        // login reaches only that record is given that record's, since the merge may be a mistake (RV-8).
        let own = server
            .post(&format!("/api/patients/{keep}/consents"))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "consent": { "kind": "general", "status": "active",
                "provisions": [{ "effect": "deny", "purposes": ["research"] }] } }))
            .await;
        assert_eq!(own.status_code(), StatusCode::CREATED, "{}", own.text());
        let (ph, pv) = bearer(&themselves);
        for ((name, value), purpose, expected) in [
            ((h.clone(), v.clone()), "operations", 2),
            ((ph, pv), "patient-access", 1),
        ] {
            let listed = server
                .get(&format!("/api/patients/{away}/consents"))
                .add_header(name, value)
                .add_header(
                    HeaderName::from_static("x-purpose-of-use"),
                    HeaderValue::from_static(purpose),
                )
                .await;
            assert_eq!(listed.status_code(), StatusCode::OK, "{}", listed.text());
            let listed = listed.json::<Value>();
            let listed = listed["consents"].as_array().unwrap();
            assert_eq!(listed.len(), expected, "{purpose}: {listed:?}");
            assert!(listed.iter().any(|c| c["patient_id"] == json!(away)));
        }

        // One recorded with a day before its zone was asked can still be marked as explained, and not otherwise changed (RV-15).
        let old: String = sqlx::query_scalar(
            "INSERT INTO consent_versions (consent_id, version, patient_id, author, status, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, 'old', 'active', $2) RETURNING consent_id::text",
        )
        .bind(&keep)
        .bind(json!({ "status": "active", "period": { "end": "2090-01-01" },
            "provisions": [{ "effect": "deny", "purposes": ["payment"] }] }))
        .fetch_one(&ctx.pool())
        .await
        .unwrap();
        let mut as_read = server
            .get(&format!("/api/patients/{keep}/consents"))
            .add_header(h.clone(), v.clone())
            .add_header(
                HeaderName::from_static("x-purpose-of-use"),
                HeaderValue::from_static("operations"),
            )
            .await
            .json::<Value>()["consents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == json!(old))
            .expect("the old consent")["consent"]
            .clone();
        as_read["writing_explained"] = json!("yes");
        let mut wider = as_read.clone();
        wider["provisions"][0]["purposes"] = json!([]);
        for (body, expected) in [
            (wider, StatusCode::UNPROCESSABLE_ENTITY),
            (as_read, StatusCode::OK),
        ] {
            let changed = server
                .put(&format!("/api/patients/{keep}/consents/{old}"))
                .add_header(h.clone(), v.clone())
                .json(&json!({ "consent": body, "expected_version": 1 }))
                .await;
            assert_eq!(changed.status_code(), expected, "{}", changed.text());
        }

        // Withdrawing the refusal opens the surviving record, so its log says so as well (RV-9).
        let refused = objection.json::<Value>();
        let mut withdrawn = refused["consent"].clone();
        withdrawn["status"] = json!("inactive");
        let withdrawn = server
            .put(&format!(
                "/api/patients/{away}/consents/{}",
                refused["id"].as_str().unwrap()
            ))
            .add_header(h.clone(), v.clone())
            .json(&json!({ "consent": withdrawn, "expected_version": 1, "reason": "changed their mind" }))
            .await;
        assert_eq!(withdrawn.status_code(), StatusCode::OK, "{}", withdrawn.text());
        for (opened, records) in [(&keep, json!([away.to_lowercase()])), (&away, Value::Null)] {
            let (ah, av) = bearer(&auditor);
            let trail = server
                .get(&format!("/api/audit?patient={opened}"))
                .add_header(ah, av)
                .await
                .json::<Value>();
            let row = trail["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["detail"]["consent"] == refused["id"] && e["detail"]["version"] == 2)
                .unwrap_or_else(|| panic!("the withdrawal on {opened}: {trail}"));
            assert_eq!(row["detail"]["status"], "inactive");
            assert_eq!(row["detail"]["records"], records, "{opened}");
        }
    })
    .await;
}

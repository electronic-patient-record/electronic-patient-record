//! DB-gated, through the real router with login off: the shapes of version conflicts (409
//! a problem with `detail` `version conflict` and `current_version`) on patients, allergies, the allergy
//! statement and photos, and of the refusals that merge and unmerge answer instead (422 with the
//! reason). A merge race that ends in 409 is tested at the store (`tests/links_store.rs`), not
//! here: it cannot be made to happen in sequence (CQ-16).
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_conflicts:: -- --ignored --test-threads=1
//! ```

use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record_matcher::{HumanName, NATIONAL_NUMBER_SYSTEM, Patient};
use serde_json::{Value, json};

/// A valid national number from the clock and `salt`, so two calls in one test differ.
fn national_number(salt: u32) -> String {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
        .wrapping_add(salt * 7919);
    (0..)
        .map(|i: u32| format!("{:09}", (seed + i) % 1_000_000_000))
        .find_map(|nine| {
            (0..10)
                .map(|check| format!("{nine}{check}"))
                .find(|n| electronic_patient_record_matcher::is_valid_national_number(n))
        })
        .unwrap()
}

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

/// Letters only, from the clock: no earlier run's patient looks like a duplicate.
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

fn patient(family: &str) -> Value {
    serde_json::to_value(Patient {
        names: vec![HumanName {
            family: Some(family.into()),
            given: vec![family.into()],
        }],
        birth_date: Some(crate::birth_dates::unshared()),
        ..Default::default()
    })
    .unwrap()
}

fn conflict(body: &Value, current: i64) {
    assert_eq!(
        body,
        &json!({
            "type": "about:blank",
            "title": "Conflict",
            "status": 409,
            "detail": "version conflict",
            "current_version": current,
        })
    );
}

/// This app's own settings: login off, no process environment written, so the file can join `main.rs`.
fn settings() -> Vec<(&'static str, &'static str)> {
    // Leaked on purpose: a test process is short, and `request_with` wants settings that outlive the call.
    let url: &'static str = Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    );
    vec![("DB_URL", url), ("EPR_REQUIRE_AUTH", "false")]
}

/// CQ-52, H-001 and H-020. A shared number can still leave a conflict for a person.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn compare_and_merge_report_the_same_identity_conflicts_in_both_orders() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("Identity");
        let number = |n| json!({ "system": NATIONAL_NUMBER_SYSTEM, "value": n });
        let x = number(national_number(3));
        let y = number(national_number(4));
        let one = json!({
            "names": [{ "family": family, "given": ["Sam"] }],
            "birth_date": "1990-05-01", "identifiers": [x]
        });
        let mut two = one.clone();
        two["identifiers"] = json!([x, y]);
        let mut year = one.clone();
        year["birth_date"] = json!("1980");
        let mut ids = Vec::new();
        for patient in [&one, &two, &year, &one] {
            let made = server
                .post("/api/patients")
                .json(&json!({
                    "patient": patient, "override_reason": "test duplicate"
                }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            ids.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        for (other, identity, decision, codes) in [
            (
                1,
                &two,
                "non_match",
                json!([{"code": "different_national_numbers"}]),
            ),
            (
                2,
                &year,
                "review",
                json!([{"code": "same_national_number_different_birth_dates"}]),
            ),
            (3, &one, "auto_link", json!([])),
        ] {
            for (a, b, source, target) in [
                (&one, identity, &ids[0], &ids[other]),
                (identity, &one, &ids[other], &ids[0]),
            ] {
                let compared = server
                    .post("/api/patients/compare")
                    .json(&json!({"a": a, "b": b}))
                    .await;
                assert_eq!(
                    compared.status_code(),
                    StatusCode::OK,
                    "{}",
                    compared.text()
                );
                let result = compared.json::<Value>();
                assert_eq!(result["decision"], decision, "{result}");
                assert_eq!(result["conflict_codes"], codes, "{result}");
                let path = format!("/api/patients/{target}");
                let request = json!({"source": source, "reason": "test decision"});
                let merge = server.post(&format!("{path}/merge")).json(&request).await;
                let refused = decision == "non_match";
                let expected = if refused {
                    StatusCode::UNPROCESSABLE_ENTITY
                } else {
                    StatusCode::CREATED
                };
                assert_eq!(merge.status_code(), expected, "{}", merge.text());
                let answer = merge.json::<Value>();
                assert_eq!(answer["conflict_codes"], codes, "{answer}");
                let history = server.get(&format!("{path}/links")).await.json::<Value>();
                let links = history["links"].as_array().unwrap();
                if refused {
                    assert!(links.is_empty(), "{history}");
                    continue;
                }
                assert_eq!(answer["match_decision"], decision);
                assert_eq!(answer["match_score"], result["score"]);
                let stored = links.iter().find(|l| l["id"] == answer["id"]).unwrap();
                assert_eq!(stored["match_decision"], decision);
                assert!(stored.get("conflict_codes").is_none());
                let undo = server.post(&format!("{path}/unmerge")).json(&request).await;
                assert_eq!(undo.status_code(), StatusCode::OK, "{}", undo.text());
                assert!(undo.json::<Value>().get("conflict_codes").is_none());
            }
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn stale_versions_are_409_with_the_current_version_and_bad_merges_are_422() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let mut ids = Vec::new();
        for _ in 0..2 {
            let created = server
                .post("/api/patients")
                .json(&json!({ "patient": patient(&tag("conf")) }))
                .await;
            assert_eq!(created.status_code(), StatusCode::CREATED, "{}", created.text());
            ids.push(created.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let id = &ids[0];

        // Patient: a stale PUT.
        let stored = server.get(&format!("/api/patients/{id}")).await.json::<Value>();
        let put = server
            .put(&format!("/api/patients/{id}"))
            .json(&json!({ "patient": stored["patient"], "expected_version": 9 }))
            .await;
        assert_eq!(put.status_code(), StatusCode::CONFLICT, "{}", put.text());
        conflict(&put.json::<Value>(), 1);

        // Allergy: create, then change from a stale version.
        let allergy = json!({ "substance": "penicillin", "status": "active" });
        let made = server
            .post(&format!("/api/patients/{id}/allergies"))
            .json(&json!({ "allergy": allergy }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let made = made.json::<Value>();
        let allergy_id = made["id"].as_str().or(made["allergy_id"].as_str()).expect("id");
        let stale = server
            .put(&format!("/api/patients/{id}/allergies/{allergy_id}"))
            .json(&json!({ "allergy": allergy, "expected_version": 5 }))
            .await;
        assert_eq!(stale.status_code(), StatusCode::CONFLICT, "{}", stale.text());
        conflict(&stale.json::<Value>(), 1);

        // The allergy statement: state it, then state it again from version 0.
        let statement = format!("/api/patients/{id}/allergy-statement");
        // "No known allergies" is refused while an allergy is active, so withdraw first by ending it.
        let ended = server
            .put(&format!("/api/patients/{id}/allergies/{allergy_id}"))
            .json(&json!({ "allergy": { "substance": "penicillin", "status": "inactive" }, "expected_version": 1 }))
            .await;
        assert_eq!(ended.status_code(), StatusCode::OK, "{}", ended.text());
        let first = server
            .put(&statement)
            .json(&json!({ "none_known": true, "expected_version": 0 }))
            .await;
        assert!(first.status_code().is_success(), "{}", first.text());
        let again = server
            .put(&statement)
            .json(&json!({ "none_known": true, "expected_version": 0 }))
            .await;
        assert_eq!(again.status_code(), StatusCode::CONFLICT, "{}", again.text());
        conflict(&again.json::<Value>(), 1);

        // Photo: put from 0, then put and withdraw from a stale version.
        let photo = format!("/api/patients/{id}/photo");
        let png = HeaderValue::from_static("image/png");
        let ct = HeaderName::from_static("content-type");
        let first = server
            .put(&format!("{photo}?expected_version=0"))
            .add_header(ct.clone(), png.clone())
            .bytes(PNG.to_vec().into())
            .await;
        assert!(first.status_code().is_success(), "{}", first.text());
        let stale_put = server
            .put(&format!("{photo}?expected_version=0"))
            .add_header(ct, png)
            .bytes(PNG.to_vec().into())
            .await;
        assert_eq!(stale_put.status_code(), StatusCode::CONFLICT, "{}", stale_put.text());
        conflict(&stale_put.json::<Value>(), 1);
        let stale_withdraw = server
            .post(&format!("{photo}/withdraw?expected_version=4"))
            .await;
        assert_eq!(stale_withdraw.status_code(), StatusCode::CONFLICT);
        conflict(&stale_withdraw.json::<Value>(), 1);

        // Consent and relationship: a stale change.
        let consent = json!({ "kind": "general", "status": "active",
            "provisions": [{ "effect": "permit", "purposes": ["treatment"] }] });
        let made = server
            .post(&format!("/api/patients/{id}/consents"))
            .json(&json!({ "consent": consent }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let consent_id = made.json::<Value>()["id"].as_str().expect("id").to_string();
        let stale = server
            .put(&format!("/api/patients/{id}/consents/{consent_id}"))
            .json(&json!({ "consent": consent, "expected_version": 4 }))
            .await;
        assert_eq!(stale.status_code(), StatusCode::CONFLICT, "{}", stale.text());
        conflict(&stale.json::<Value>(), 1);
        let rel = json!({ "subject": "nurse-1", "kind": "care-team", "status": "active" });
        let made = server
            .post(&format!("/api/patients/{id}/relationships"))
            .json(&json!({ "relationship": rel }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let rel_id = made.json::<Value>()["id"].as_str().expect("id").to_string();
        let stale = server
            .put(&format!("/api/patients/{id}/relationships/{rel_id}"))
            .json(&json!({ "relationship": rel, "expected_version": 4 }))
            .await;
        assert_eq!(stale.status_code(), StatusCode::CONFLICT, "{}", stale.text());
        conflict(&stale.json::<Value>(), 1);

        // FHIR: a miss and an unsupported search are OperationOutcomes, not the JSON error shapes.
        let missing = server
            .get("/fhir/R4/Patient/00000000-0000-4000-8000-000000000000")
            .await;
        assert_eq!(missing.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(missing.json::<Value>()["resourceType"], "OperationOutcome");
        let prefix = server.get("/fhir/R4/Patient?birthdate=gt1990-01-01").await;
        assert_eq!(prefix.status_code(), StatusCode::BAD_REQUEST);
        assert_eq!(prefix.json::<Value>()["resourceType"], "OperationOutcome");

        // Merge and unmerge: refusals are 422 with the reason, never a 409 or a 500.
        let into_self = server
            .post(&format!("/api/patients/{id}/merge"))
            .json(&json!({ "source": id, "reason": "same" }))
            .await;
        assert_eq!(into_self.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let into_self = into_self.json::<Value>();
        assert!(into_self["errors"].is_array());
        // A stable code so a client can say it in the reader's language (CQ-38).
        assert_eq!(into_self["refusal"], "same_record");
        assert!(into_self.get("refusal_into").is_none());
        let not_merged = server
            .post(&format!("/api/patients/{id}/unmerge"))
            .json(&json!({ "source": ids[1], "reason": "oops" }))
            .await;
        assert_eq!(not_merged.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(not_merged.text().contains("not currently merged"));
        assert_eq!(not_merged.json::<Value>()["refusal"], "not_merged");

        // A chain of merges cannot join two different national numbers (CQ-46, H-020): A has one, B has none and C
        // has another, so each direct pair is acceptable and the three together are not. The refusal carries the
        // matcher's stable code, and the first link stays.
        let family = tag("bridge");
        let dob = patient(&family)["birth_date"].clone();
        let (x, y) = (national_number(1), national_number(2));
        let mut chain = Vec::new();
        for number in [Some(&x), None, Some(&y)] {
            let identifiers: Vec<Value> = number
                .into_iter()
                .map(|n| json!({ "system": NATIONAL_NUMBER_SYSTEM, "value": n }))
                .collect();
            let made = server
                .post("/api/patients")
                .json(&json!({
                    "patient": { "names": [{ "family": family, "given": ["Sam"] }], "birth_date": dob,
                                 "identifiers": identifiers, "addresses": [], "telecom": [] },
                    "override_reason": "test: three records of one name"
                }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            chain.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (a, b, c) = (&chain[0], &chain[1], &chain[2]);
        let first = server
            .post(&format!("/api/patients/{b}/merge"))
            .json(&json!({ "source": a, "reason": "same person" }))
            .await;
        assert_eq!(first.status_code(), StatusCode::CREATED, "{}", first.text());
        for (target, source) in [(c, b), (b, c)] {
            let refused = server
                .post(&format!("/api/patients/{target}/merge"))
                .json(&json!({ "source": source, "reason": "same person" }))
                .await;
            assert_eq!(refused.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.text());
            let body = refused.json::<Value>();
            assert_eq!(
                body["conflict_codes"],
                json!([{ "code": "different_national_numbers" }]),
                "{body}"
            );
        }
        let links = server.get(&format!("/api/patients/{b}/links")).await.json::<Value>();
        let links = links["links"].as_array().unwrap();
        assert_eq!(links.len(), 1, "the first link stays and nothing was added: {links:?}");
        assert_eq!(links[0]["source"], json!(a));
        assert_eq!(links[0]["status"], "active");
        // An edit that would join them is refused the same way.
        let stored = server.get(&format!("/api/patients/{b}")).await.json::<Value>();
        let mut edited = stored["patient"].clone();
        edited["identifiers"] = json!([{ "system": NATIONAL_NUMBER_SYSTEM, "value": y }]);
        let put = server
            .put(&format!("/api/patients/{b}"))
            .json(&json!({ "patient": edited, "expected_version": stored["version"], "reason": "number found" }))
            .await;
        assert_eq!(put.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", put.text());
        assert_eq!(
            put.json::<Value>()["conflict_codes"],
            json!([{ "code": "different_national_numbers" }])
        );
    })
    .await;
}

/// SM-4 (H-020): the record merged away is read-only with login off too, for each kind of write that a chart takes; the
/// answer names the surviving record, and an unmerge opens it again.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_record_merged_away_is_read_only_with_login_off() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let body = json!({ "patient": patient(&tag("away")), "override_reason": "two records of one person" });
        let mut ids = Vec::new();
        for _ in 0..2 {
            let made = server.post("/api/patients").json(&body).await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            ids.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, old) = (&ids[0], &ids[1]);
        let link = json!({ "source": old, "reason": "the same person" });
        let merged = server.post(&format!("/api/patients/{kept}/merge")).json(&link).await;
        assert_eq!(merged.status_code(), StatusCode::CREATED, "{}", merged.text());

        let allergy = json!({ "allergy": { "substance": "latex", "status": "active" } });
        let allergies = format!("/api/patients/{old}/allergies");
        let writes = [
            server.post(&allergies).json(&allergy).await,
            server
                .put(&format!("/api/patients/{old}/allergy-statement"))
                .json(&json!({ "none_known": true, "expected_version": 0 }))
                .await,
            server
                .put(&format!("/api/patients/{old}"))
                .json(&json!({ "patient": body["patient"], "expected_version": 1 }))
                .await,
            server
                .post(&format!("/api/patients/{old}/referrals"))
                .json(&json!({ "referral": { "recipient": "Cardiology", "reason": "r", "question": "q", "priority": "urgent" } }))
                .await,
        ];
        for r in writes {
            assert_eq!(r.status_code(), StatusCode::CONFLICT, "{}", r.text());
            assert_eq!(r.json::<Value>()["replaced_by"], json!(kept));
        }
        // Still read, and the surviving record still written.
        assert_eq!(server.get(&allergies).await.status_code(), StatusCode::OK);
        let on_kept = server.post(&format!("/api/patients/{kept}/allergies")).json(&allergy).await;
        assert_eq!(on_kept.status_code(), StatusCode::CREATED, "{}", on_kept.text());

        let undone = server.post(&format!("/api/patients/{kept}/unmerge")).json(&link).await;
        assert_eq!(undone.status_code(), StatusCode::OK, "{}", undone.text());
        let again = server.post(&allergies).json(&allergy).await;
        assert_eq!(again.status_code(), StatusCode::CREATED, "{}", again.text());
    })
    .await;
}

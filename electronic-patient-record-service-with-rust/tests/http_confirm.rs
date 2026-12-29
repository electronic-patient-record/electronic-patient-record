//! DB-gated, through the real router with sign-in on (DR-20, H-107, H-108): whether the person in front of a member of
//! staff is a patient they treat, without showing whose record it is. Every answer but one is the same `no_match`.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_confirm:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::patients_store;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};

const TREATS: &str = "0c4f1e2a-0000-4000-8000-0000000007c1";
const NURSE: &str = "0c4f1e2a-0000-4000-8000-0000000007c3";
const STRANGER: &str = "0c4f1e2a-0000-4000-8000-0000000007c2";
const HOSPITAL: &str = "urn:example:hospital-number";

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
#[expect(
    clippy::too_many_lines,
    reason = "one patient, and every answer about them"
)]
async fn only_whoever_treats_the_patient_is_told_that_all_the_parts_agree() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician", "nurse", "auditor"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let (db_url, role_map) = (
        std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests"),
        map.to_string(),
    );
    let settings: Vec<(&str, &str)> = vec![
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
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000007c0");
    let treats = token("clinician", TREATS);
    let nurse = token("nurse", NURSE);
    let stranger = token("clinician", STRANGER);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let post_for = async |who: &HeaderValue, purpose: &'static str, path: &str, body: &Value| {
            let answer = server
                .post(path)
                .add_header(HeaderName::from_static("authorization"), who.clone())
                .add_header(
                    HeaderName::from_static("x-purpose-of-use"),
                    HeaderValue::from_static(purpose),
                )
                .json(body)
                .await;
            (answer.status_code(), answer.text())
        };
        let confirm = async |who: &HeaderValue, body: &Value| {
            let (status, text) =
                post_for(who, "treatment", "/api/patients/confirm", body).await;
            assert_eq!(status, StatusCode::OK, "{text}");
            serde_json::from_str::<Value>(&text).unwrap()
        };
        let no_match = json!({ "result": "no_match" });

        let before: i64 = sqlx::query_scalar("SELECT coalesce(max(id), 0) FROM audit_events")
            .fetch_one(&ctx.pool())
            .await
            .unwrap();
        let (family, born) = (format!("Confirm{}", uuid::Uuid::new_v4().simple()), dob());
        let number = uuid::Uuid::new_v4().simple().to_string();
        let register = async |number: &str| {
            let (status, text) = post_for(&admin, "operations", "/api/patients", &json!({
                "patient": { "names": [{ "family": family, "given": ["Zoë", "Ann"] }], "birth_date": born,
                    "identifiers": [{ "system": HOSPITAL, "value": number }] },
                "override_reason": "test setup" })).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
            serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string()
        };
        let id = register(&number).await;
        for who in [TREATS, NURSE] {
            let (status, text) = post_for(&admin, "operations", &format!("/api/patients/{id}/relationships"),
                &json!({ "relationship": { "subject": who, "kind": "care-team", "status": "active" } })).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
        }
        // The patient refuses that anything is shown, their identity too.
        let (status, text) = post_for(&admin, "operations", &format!("/api/patients/{id}/consents"),
            &json!({ "consent": { "kind": "general", "status": "active", "provisions": [{ "effect": "deny" }] } })).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");

        let matched = json!({ "result": "match", "id": id, "site_time_zone": "UTC", "site_time_zone_set": false });
        let right = json!({ "family": family.to_uppercase(), "given": "Zoe", "birth_date": born,
            "identifier": format!("{HOSPITAL}|{number}") });
        assert_eq!(confirm(&treats, &right).await, matched);
        // Known by the middle name, which is what the patient says (MN-3).
        let mut by_middle = right.clone();
        by_middle["given"] = json!("ann");
        assert_eq!(confirm(&treats, &by_middle).await, matched);
        assert_eq!(confirm(&stranger, &by_middle).await, no_match);

        // A nurse may change no identity and may record an entry: the refusal to show the patient says so to a screen, and
        // the entry is taken. Somebody who does not treat them is told nothing.
        assert_eq!(confirm(&nurse, &right).await, matched);
        for (who, told) in [(&nurse, true), (&treats, true), (&stranger, false)] {
            let answer = server
                .get(&format!("/api/patients/{id}"))
                .add_header(HeaderName::from_static("authorization"), who.clone())
                .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("treatment"))
                .await;
            assert_eq!(answer.status_code(), StatusCode::FORBIDDEN);
            assert_eq!(answer.text().contains("\"may_write\":true"), told, "{}", answer.text());
        }
        let (status, text) = post_for(&nurse, "treatment", &format!("/api/patients/{id}/allergies"),
            &json!({ "allergy": { "substance": "penicillin", "status": "active" } })).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");

        // One part that differs, a number nobody holds, and somebody who does not treat the patient: one answer.
        for (part, other) in [
            ("family", json!("Another")),
            ("given", json!("Olive")),
            ("birth_date", json!("1901-01-01")),
            ("identifier", json!(format!("{HOSPITAL}|{}", uuid::Uuid::new_v4().simple()))),
        ] {
            let mut said = right.clone();
            said[part] = other;
            assert_eq!(confirm(&treats, &said).await, no_match, "{part}");
        }
        assert_eq!(confirm(&stranger, &right).await, no_match);

        // Said before anything is looked up, so it says nothing of a patient: a purpose, a role, a part left out.
        let (status, text) = post_for(&treats, "operations", "/api/patients/confirm", &right).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        let (status, text) = post_for(&admin, "operations", "/api/patients/confirm", &right).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        for part in ["family", "given", "birth_date", "identifier"] {
            let mut said = right.clone();
            said[part] = json!(" ");
            let (status, text) = post_for(&treats, "treatment", "/api/patients/confirm", &said).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{part}: {text}");
        }
        // The right day written another way is one that cannot be read, and never "no match".
        for other in [born.replace('-', ""), format!("{born}T00:00:00"), "1975-6-1".into()] {
            let mut said = right.clone();
            said["birth_date"] = json!(other);
            let (status, text) = post_for(&treats, "treatment", "/api/patients/confirm", &said).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{other}: {text}");
        }

        // The match is on the patient's record. The rest name no patient, and nothing that was sent is kept.
        let rows: Vec<(Option<String>, Value)> = sqlx::query_as(
            "SELECT patient_ref, detail FROM audit_events WHERE agent = ANY($1) AND id > $2 AND detail->>'operation' = 'Patient/$confirm' ORDER BY id",
        )
        .bind(vec![TREATS, STRANGER])
        .bind(before)
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        let on_the_record: Vec<_> = rows.iter().filter(|(p, _)| p.is_some()).collect();
        assert_eq!(on_the_record.len(), 2, "{rows:?}");
        for (patient, _) in on_the_record {
            assert_eq!(patient.as_deref(), Some(format!("Patient/{id}").as_str()));
        }
        let why: Vec<&str> = rows.iter().filter_map(|(_, d)| d["why"].as_str()).collect();
        assert_eq!(why, ["not_treating", "differs", "differs", "differs", "nobody", "not_treating"]);
        let kept = format!("{rows:?}").to_lowercase();
        for said in [family.to_lowercase(), number.clone(), born.clone()] {
            assert!(!kept.contains(&said), "{said} is in the audit trail");
        }

        // Two records that agree are no match: which one is meant is not a guess to make.
        let second = register(&number).await;
        assert_eq!(confirm(&treats, &right).await, no_match);

        // Merged, they are one, and the number that only the old record holds leads to the one that survives.
        let merge = async |source: &str| {
            let (status, text) = post_for(&admin, "operations", &format!("/api/patients/{id}/merge"),
                &json!({ "source": source, "reason": "same person" })).await;
            assert!(status.is_success(), "{text}");
        };
        merge(&second).await;
        assert_eq!(confirm(&treats, &right).await, matched);
        let old_number = uuid::Uuid::new_v4().simple().to_string();
        merge(&register(&old_number).await).await;
        let mut by_old = right.clone();
        by_old["identifier"] = json!(format!("{HOSPITAL}|{old_number}"));
        assert_eq!(confirm(&treats, &by_old).await, matched);
        assert_eq!(confirm(&stranger, &by_old).await, no_match);

        // Even an exact match on a former record cannot confirm a temporary survivor.
        let db = ctx.pool();
        let mut survivor = patients_store::current(&db, &id).await.unwrap();
        survivor.patient.temporary_identity = true;
        let temporary = patients_store::update(&db, &id, survivor.version, "test", None, &survivor.patient).await.unwrap();
        assert_eq!(confirm(&treats, &by_old).await, no_match);
        assert_eq!(confirm(&treats, &right).await, no_match);
        survivor.patient.temporary_identity = false;
        patients_store::update(&db, &id, temporary.version, "test", Some("identity verified"), &survivor.patient).await.unwrap();
        assert_eq!(confirm(&treats, &by_old).await, matched);
    })
    .await;
}

/// A record beyond the lookup limit might also agree. A partial page cannot identify the patient.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn confirmation_needs_the_whole_list_of_number_holders() {
    let url = std::env::var("DB_URL").unwrap();
    let settings = [("DB_URL", url.as_str()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let db = ctx.pool();
        let number = uuid::Uuid::new_v4().to_string();
        let born = dob();
        let body = json!({
            "names": [{"family": "Maple", "given": ["Jo"]}], "birth_date": born,
            "identifiers": [{"system": HOSPITAL, "value": number}]
        });
        let said = json!({"family": "Maple", "given": "Jo", "birth_date": born,
            "identifier": format!("{HOSPITAL}|{number}")});
        let mut ids: Vec<_> = (0..53).map(|_| uuid::Uuid::new_v4().to_string()).collect();
        ids.sort();
        let insert = async |ids: &[String], body: Value, drill: bool| {
            sqlx::query("INSERT INTO patient_versions (patient_id, version, author, body, drill)
                         SELECT unnest($1::uuid[]), 1, 'confirmation-test', $2, $3")
                .bind(ids).bind(body).bind(drill).execute(&db).await.unwrap();
        };
        let mut other = body.clone();
        other["names"][0]["family"] = json!("Beech");
        insert(&ids[..1], body.clone(), false).await;
        insert(&ids[1..50], other.clone(), false).await;
        insert(&ids[52..], body.clone(), true).await;
        let confirm = async || {
            let reply = server.post("/api/patients/confirm").json(&said).await;
            assert_eq!(reply.status_code(), StatusCode::OK, "{}", reply.text());
            reply.json::<Value>()
        };
        assert_eq!(confirm().await["id"], ids[0], "50 real holders and a drill");
        let before: i64 = sqlx::query_scalar("SELECT max(id) FROM audit_events")
            .fetch_one(&db).await.unwrap();
        // Even a nonmatching extra holder means we do not have the whole list.
        insert(&ids[50..51], other, false).await;
        assert_eq!(confirm().await, json!({"result":"no_match"}));
        insert(&ids[51..52], body, false).await;
        assert_eq!(confirm().await, json!({"result":"no_match"}));
        let rows: Vec<(Option<String>, Value)> = sqlx::query_as(
            "SELECT patient_ref, detail FROM audit_events WHERE id > $1 AND detail->>'operation' = 'Patient/$confirm'")
            .bind(before).fetch_all(&db).await.unwrap();
        assert_eq!(rows.len(), 2);
        for (patient, detail) in rows {
            assert_eq!(patient, None);
            assert_eq!(detail["why"], "too_many_holders");
            let detail = detail.to_string();
            for value in [&number, &born, &ids[0], &ids[51]] {
                assert!(!detail.contains(value));
            }
        }
    }).await;
}

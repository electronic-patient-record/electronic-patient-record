//! DB-gated, through the real router with login off: FHIR `Patient/$match` (ID-6). The supplied patient's
//! stored record comes back first, with a score and a match grade; a different person does not come back;
//! `onlyCertainMatches` keeps only what the matcher would link; nothing is linked; one audit row names the ids
//! answered and none of the demographics supplied; a body that is not a usable `Parameters` is a 400. With login
//! on, a patient whose refusal of disclosure hides them from the caller is left out and counted in the audit row.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_patient_match:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};

/// Letters only, from the clock: no earlier run's patient looks like this one.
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

fn settings() -> Vec<(&'static str, &'static str)> {
    let url: &'static str = Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    );
    vec![("DB_URL", url), ("EPR_REQUIRE_AUTH", "false")]
}

fn parameters(patient: &Value, extra: &[Value]) -> Value {
    let mut parameter = vec![json!({ "name": "resource", "resource": patient })];
    parameter.extend_from_slice(extra);
    json!({ "resourceType": "Parameters", "parameter": parameter })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn match_answers_the_stored_record_with_a_score_and_grade_links_nothing_and_audits_ids_only()
{
    request_with::<App, _, _>(&settings(), |server, ctx| async move {
        // A birth date of this run's own, so an earlier run's patient is no duplicate of this one.
        let born = crate::birth_dates::unshared();
        let family = tag("Matchfam");
        let given = tag("Matchgiv");
        let fhir_patient = json!({
            "resourceType": "Patient",
            "name": [{ "family": family, "given": [given] }],
            "birthDate": born,
        });
        let made = server.post("/fhir/R4/Patient").text(fhir_patient.to_string()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        // A different person, who must not come back.
        let other = json!({
            "resourceType": "Patient",
            "name": [{ "family": tag("Otherfam"), "given": [tag("Othergiv")] }],
            "birthDate": crate::birth_dates::unshared(),
        });
        let made_other = server.post("/fhir/R4/Patient").text(other.to_string()).await;
        assert_eq!(made_other.status_code(), StatusCode::CREATED, "{}", made_other.text());
        let other_id = made_other.json::<Value>()["id"].as_str().unwrap().to_string();

        let answer = server
            .post("/fhir/R4/Patient/$match")
            .text(parameters(&fhir_patient, &[]).to_string())
            .await;
        assert_eq!(answer.status_code(), StatusCode::OK, "{}", answer.text());
        let bundle = answer.json::<Value>();
        assert_eq!(bundle["resourceType"], "Bundle");
        assert_eq!(bundle["type"], "searchset");
        let entries = bundle["entry"].as_array().expect("entries");
        assert_eq!(entries[0]["resource"]["id"], id.as_str(), "{bundle}");
        let search = &entries[0]["search"];
        assert_eq!(search["mode"], "match");
        let score = search["score"].as_f64().expect("a score");
        assert!(score > 0.0 && score <= 1.0, "{score}");
        assert_eq!(
            search["extension"][0]["url"],
            "http://hl7.org/fhir/StructureDefinition/match-grade"
        );
        // With no shared verified identifier the matcher never allows an automatic link: a person decides.
        assert_eq!(search["extension"][0]["valueCode"], "possible");
        assert!(
            entries.iter().all(|e| e["resource"]["id"] != other_id.as_str()),
            "a different person came back: {bundle}"
        );
        let scores: Vec<f64> = entries.iter().map(|e| e["search"]["score"].as_f64().unwrap()).collect();
        assert!(scores.windows(2).all(|w| w[0] >= w[1]), "strongest first: {scores:?}");

        // Only certain matches: none, since this pair would never be linked automatically.
        let certain = server
            .post("/fhir/R4/Patient/$match")
            .text(
                parameters(&fhir_patient, &[json!({ "name": "onlyCertainMatches", "valueBoolean": true })])
                    .to_string(),
            )
            .await;
        assert_eq!(certain.status_code(), StatusCode::OK, "{}", certain.text());
        let certain = certain.json::<Value>();
        assert!(certain["entry"].as_array().is_none_or(Vec::is_empty), "{certain}");
        assert_eq!(certain["total"], 0);

        // RV-57: a list that was cut says so, and gives no total.
        let twin = server
            .post("/api/patients")
            .json(&json!({ "patient": { "names": [{ "family": family, "given": [given] }], "birth_date": born },
                "override_reason": "a second record, for the cut list" }))
            .await;
        assert_eq!(twin.status_code(), StatusCode::CREATED, "{}", twin.text());
        let cut = server
            .post("/fhir/R4/Patient/$match")
            .text(parameters(&fhir_patient, &[json!({ "name": "count", "valueInteger": 1 })]).to_string())
            .await
            .json::<Value>();
        assert!(cut.get("total").is_none(), "{cut}");
        let modes: Vec<&str> = cut["entry"].as_array().unwrap().iter().map(|e| e["search"]["mode"].as_str().unwrap()).collect();
        assert_eq!(modes, ["match", "outcome"], "{cut}");
        let issue = &cut["entry"][1]["resource"]["issue"][0];
        assert_eq!((issue["severity"].as_str(), issue["code"].as_str()), (Some("warning"), Some("incomplete")), "{cut}");

        // Nothing was linked or merged.
        let read = server.get(&format!("/api/patients/{id}")).await.json::<Value>();
        assert!(read["replaced_by"].is_null(), "{read}");
        assert_eq!(read["replaces"], json!([]));

        // One audit row per call, with the ids answered and none of the demographics supplied.
        let rows: Vec<(Value,)> = sqlx::query_as(
            "SELECT detail FROM audit_events WHERE detail->>'operation' = 'Patient/$match' AND detail->'candidates' ? $1",
        )
        .bind(&id)
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        assert_eq!(rows.len(), 1, "{rows:?}");
        let detail = rows[0].0.to_string();
        for supplied in [family.as_str(), given.as_str(), born.as_str()] {
            assert!(!detail.contains(supplied), "the audit row holds {supplied}: {detail}");
        }

        // A body that is not a usable Parameters.
        for (body, says) in [
            (json!({ "resourceType": "Patient" }), "Parameters"),
            (json!({ "resourceType": "Parameters", "parameter": [] }), "required"),
            (parameters(&fhir_patient, &[json!({ "name": "onlyCertainMatches", "valueString": "yes" })]), "valueBoolean"),
            (parameters(&fhir_patient, &[json!({ "name": "count", "valueInteger": 0 })]), "count"),
            (parameters(&fhir_patient, &[json!({ "name": "nickname", "valueString": "x" })]), "not supported"),
        ] {
            let refused = server.post("/fhir/R4/Patient/$match").text(body.to_string()).await;
            assert_eq!(refused.status_code(), StatusCode::BAD_REQUEST, "{body}");
            let outcome = refused.json::<Value>();
            assert_eq!(outcome["resourceType"], "OperationOutcome");
            assert!(outcome.to_string().contains(says), "{outcome}");
        }
    })
    .await;
}

/// AC-4, CQ-81, H-094: twins who carry one number are never graded certain.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_wholly_different_given_name_under_one_number_is_never_a_certain_match() {
    check_grades("Sam", &[("Sam", "certain", 1), ("Olive", "possible", 0)]).await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_initial_with_a_different_accent_is_not_certain() {
    check_grades("E", &[("É", "possible", 0)]).await;
}

async fn check_grades(stored: &'static str, cases: &'static [(&str, &str, u64)]) {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros();
        let (family, born, number) = (tag("Twinfam"), crate::birth_dates::unshared(), crate::http_log_privacy::national_number(seed));
        let named = |given: &str| {
            json!({
                "resourceType": "Patient",
                "identifier": [{ "system": electronic_patient_record_matcher::NATIONAL_NUMBER_SYSTEM, "value": number }],
                "name": [{ "family": family, "given": [given] }],
                "birthDate": born,
            })
        };
        let made = server.post("/fhir/R4/Patient").text(named(stored).to_string()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        for &(given, grade, certain) in cases {
            let ask = async |extra: &[Value]| {
                let answer = server
                    .post("/fhir/R4/Patient/$match")
                    .text(parameters(&named(given), extra).to_string())
                    .await;
                assert_eq!(answer.status_code(), StatusCode::OK, "{}", answer.text());
                answer.json::<Value>()
            };
            let bundle = ask(&[]).await;
            let first = &bundle["entry"][0];
            assert_eq!(first["resource"]["id"], id.as_str(), "{given}: {bundle}");
            assert_eq!(first["search"]["extension"][0]["valueCode"], grade, "{given}");
            let only = ask(&[json!({ "name": "onlyCertainMatches", "valueBoolean": true })]).await;
            assert_eq!(only["total"], certain, "{given}: {only}");
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn match_leaves_out_a_patient_whose_refusal_of_disclosure_hides_them() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician"]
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
    let token = |role: &str, n: u8| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(format!("0c4f1e2a-0000-4000-8000-00000000e6{n:02x}"));
        })
    };
    let (admin, doctor) = (token("clinical-admin", 0), token("clinician", 1));
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let server = &server;
        let call = |token: &str, path: &str, body: Value| {
            let auth = HeaderValue::from_str(&format!("Bearer {token}")).unwrap();
            let path = path.to_string();
            async move {
                server
                    .post(&path)
                    .json(&body)
                    .add_header(HeaderName::from_static("authorization"), auth)
                    .add_header(
                        HeaderName::from_static("x-purpose-of-use"),
                        HeaderValue::from_static("treatment"),
                    )
                    .await
            }
        };
        let fhir_patient = json!({
            "resourceType": "Patient",
            "name": [{ "family": tag("Hidfam"), "given": [tag("Hidgiv")] }],
            "birthDate": crate::birth_dates::unshared(),
        });
        let made = call(&admin, "/fhir/R4/Patient", fhir_patient.clone()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();

        // Before the refusal the clinician is answered the patient.
        let seen = call(&doctor, "/fhir/R4/Patient/$match", parameters(&fhir_patient, &[])).await;
        assert_eq!(seen.status_code(), StatusCode::OK, "{}", seen.text());
        assert_eq!(seen.json::<Value>()["entry"][0]["resource"]["id"], id.as_str());

        let refused = call(
            &admin,
            &format!("/api/patients/{id}/consents"),
            json!({ "consent": {
                "kind": "general", "status": "active",
                "provisions": [{ "effect": "deny", "purposes": ["treatment"] }]
            }}),
        )
        .await;
        assert_eq!(refused.status_code(), StatusCode::CREATED, "{}", refused.text());

        let hidden = call(&doctor, "/fhir/R4/Patient/$match", parameters(&fhir_patient, &[])).await;
        assert_eq!(hidden.status_code(), StatusCode::OK, "{}", hidden.text());
        let hidden = hidden.json::<Value>();
        assert!(
            hidden["entry"].as_array().into_iter().flatten().all(|e| e["resource"]["id"] != id.as_str()),
            "a patient who refused disclosure was answered: {hidden}"
        );
        let counted: Vec<(Value,)> = sqlx::query_as(
            "SELECT detail FROM audit_events WHERE detail->>'operation' = 'Patient/$match' ORDER BY recorded_at DESC, id DESC LIMIT 1",
        )
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        assert_eq!(counted[0].0["hidden_by_consent"], 1, "{counted:?}");
    })
    .await;
}

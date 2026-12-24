//! A patient's refusal of disclosure closes looking, never writing (H-006, H-107, OQ-DR14): in the provider's own record staff
//! go on recording what they saw, said and did. Every route that writes about one patient is listed here; a new one fails
//! until it is, and the database test sends each of them with a refusal of everything in force.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main refusal_writes:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record::routes::TABLE;
use electronic_patient_record::{task_rules, tasks_store};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Who sends a write: someone who treats the patient, or the administrator who keeps the record. The patient sends none of
/// [`writes`]; `sent_twice.rs` has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    Clinician,
    Admin,
    Patient,
}
use Who::{Admin, Clinician};

/// One write: who, the method, the route, the name its answer's id goes by in later routes, and the body. `{name}` in a
/// route or a body is an id an earlier answer gave: nothing here is read back, because reading is refused.
pub(crate) type Write = (Who, &'static str, &'static str, &'static str, Value);

/// Every write about one patient, in an order that needs nothing but earlier answers.
#[expect(clippy::too_many_lines, reason = "one list of every route")]
pub(crate) fn writes() -> Vec<Write> {
    let recent = electronic_patient_record::clock::rfc3339_offset(
        jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1),
    );
    let observation = json!({ "code": "8867-4", "value": 72.0, "unit": "/min", "effective_at": recent, "status": "final" });
    let mut mistaken = observation.clone();
    mistaken["status"] = json!("entered-in-error");
    let problem = json!({ "title": "Asthma", "certainty": "confirmed", "status": "active" });
    let relative = json!({ "genetic": "full-sibling", "environment": "childhood", "condition": "Asthma", "presence": "present",
        "source": "patient", "status": "recorded" });
    let typing = json!({ "finding": { "kind": "abo", "group": "o" }, "laboratory": "Lab", "sample": "S1",
        "collected_at": "2026-11-20T09:00:00Z", "status": "reported" });
    let label = json!({ "act": "add", "label": "R", "basis": "clinical" });
    let suspicion = json!({ "condition": "Suspected lower gastrointestinal cancer", "point_of_suspicion": "2026-11-09T09:30:00Z",
        "source": "clinician", "by": "Dr A", "grounds": { "kind": "criterion", "detail": "NG12 criterion met" },
        "patient_told": "told", "pathway": "suspected-cancer-wales", "pathway_version": 1 });
    let mut amended = suspicion.clone();
    amended["point_of_suspicion"] = json!("2026-11-08T16:00:00Z");
    let result = json!({ "test": "Serum sodium", "value": "131", "unit": "mmol/L", "status": "final", "issued": "2026-11-09T09:00:00Z" });
    let mut corrected = result.clone();
    corrected["status"] = json!("corrected");
    let refusal = json!({ "kind": "spoken-now", "treatment": "blood products", "if_life_at_risk": "not-stated",
        "form": { "written": "no", "signed": "no", "witnessed": "no", "seen": "not-seen" },
        "said_by": "patient", "identity": "certain", "state": "stands" });
    let mut doubted = refusal.clone();
    doubted["state"] = json!("doubted");
    doubted["doubt"] = json!("said while in pain");
    let implant = json!({ "device": "hip prosthesis", "site": "left hip", "implanted_on": "2020-05-01", "mri": "safe",
        "source": "operation note" });
    let speaker = json!({ "role": "relative", "name": "their sister", "views": [] });
    let nurse = json!({ "subject": "nurse-of-the-walk", "kind": "care-team", "status": "active" });
    let mut left = nurse.clone();
    left["status"] = json!("ended");
    let wrong = json!({ "expected_version": 1, "reason": "wrong patient" });
    vec![
        // Care: what was measured, found, done and said.
        (
            Clinician,
            "POST",
            "/api/patients/{id}/observations",
            "observation_id",
            json!({ "observation": observation }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/observations/{observation_id}",
            "",
            json!({ "observation": mistaken, "expected_version": 1 }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/allergy-statement",
            "",
            json!({ "none_known": true, "expected_version": 0 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/allergies",
            "allergy_id",
            json!({ "allergy": { "substance": "penicillin", "status": "active" } }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/allergies/{allergy_id}",
            "",
            json!({ "allergy": { "substance": "penicillin", "status": "inactive" }, "expected_version": 1 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/problems",
            "problem_id",
            json!({ "record": problem }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/problems/{problem_id}",
            "",
            json!({ "record": problem, "expected_version": 1, "reason": "r" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/problems/{problem_id}/labels",
            "",
            label.clone(),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/relative-history",
            "entry_id",
            json!({ "record": relative }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/relative-history/{entry_id}",
            "",
            json!({ "record": relative, "expected_version": 1, "reason": "r" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/relative-history/{entry_id}/labels",
            "",
            label.clone(),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/compatibility-typing",
            "typing_id",
            json!({ "record": typing }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/compatibility-typing/{typing_id}",
            "",
            json!({ "record": typing, "expected_version": 1, "reason": "r" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/compatibility-typing/{typing_id}/labels",
            "",
            label,
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/referrals",
            "referral_id",
            json!({ "referral": { "recipient": "Cardiology outpatients",
            "reason": "chest pain", "question": "please assess", "priority": "routine" } }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/referrals/{referral_id}/suspicion",
            "",
            json!({ "suspicion": suspicion }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/referrals/{referral_id}/suspicion",
            "",
            json!({ "suspicion": amended, "expected_version": 1, "reason": "checked" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
            "",
            json!({ "outcome": { "kind": "ruled-out", "by": "Dr B", "detail": "normal colonoscopy" }, "expected_version": 2 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
            "",
            json!({ "seq": 1, "reason": "recorded on the wrong referral" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/referrals/{referral_id}/events",
            "",
            json!({ "event": "request-cancel", "expected_version": 1, "note": "no longer needed" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/watch-list",
            "watch_id",
            json!({ "entry": { "reason": "recheck sodium" } }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/watch-list/{watch_id}",
            "",
            json!({ "expected_version": 1, "end_reason": "sodium normal" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/assessments",
            "assessment_id",
            json!({ "assessment": { "form": "skin-check", "form_version": 1,
            "answers": [{ "question": "intact", "value": true }, { "question": "redness", "value": false }] } }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/assessments/{assessment_id}/entered-in-error",
            "",
            wrong.clone(),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/results",
            "result_id",
            json!({ "result": result }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/results/{result_id}",
            "",
            json!({ "result": corrected, "expected_version": 1, "reason": "recalibrated" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/results/{result_id}/sign-off",
            "",
            json!({ "version": 2 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/implants",
            "implant_id",
            json!({ "implant": implant }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/implants/{implant_id}",
            "",
            json!({ "implant": implant, "expected_version": 1, "reason": "checked" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/treatment-refusals",
            "refusal_id",
            json!({ "refusal": refusal }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/treatment-refusals/{refusal_id}",
            "",
            json!({ "refusal": doubted, "expected_version": 1 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/decision-ability",
            "judgement_id",
            json!({ "judgement": { "about": "whether to accept blood",
            "at": "2026-01-01T10:00:00Z", "conscious": "yes", "communicates": "speaks", "decides": "can", "because": "explained it back", "by": "Dr A" } }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/decision-ability/{judgement_id}/entered-in-error",
            "",
            wrong.clone(),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/asking-now",
            "record_id",
            json!({ "asked": { "offered": "admission",
            "explained": { "risks": "yes", "benefits": "yes", "alternatives": "not-known" }, "refused": "to stay", "told_may_change_mind": "yes",
            "in_private": "yes", "written": "no", "signed": "no", "witnessed": "no", "at": "2026-01-01T10:00:00Z", "by": "Dr A" } }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/asking-now/{record_id}/entered-in-error",
            "",
            wrong.clone(),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/speakers",
            "speaker_id",
            json!({ "speaker": speaker }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/speakers/{speaker_id}",
            "",
            json!({ "speaker": speaker, "expected_version": 1 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/adjustments",
            "adjustment_id",
            json!({ "code": "large-print", "reason": "they asked" }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/adjustments/{adjustment_id}",
            "",
            json!({ "expected_version": 1, "action": "end", "reason": "no longer needed" }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/death/assertions",
            "assertion_id",
            json!({ "source": "hospital",
            "occurred": { "kind": "known", "at": "2026-11-01" }, "reason": "the ward telephoned" }),
        ),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/death/assertions/{assertion_id}",
            "",
            json!({ "expected_version": 1, "to": "withdrawn-in-error", "reason": "the wrong record" }),
        ),
        // Who they are, and the record's own keeping.
        (
            Clinician,
            "PUT",
            "/api/patients/{id}",
            "",
            json!({ "patient": "{person}", "expected_version": 1, "reason": "moved house" }),
        ),
        (Clinician, "PUT", "/fhir/R4/Patient/{id}", "", json!("fhir")),
        (
            Clinician,
            "PUT",
            "/api/patients/{id}/photo",
            "",
            json!("photo"),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/photo/withdraw",
            "",
            json!("withdraw"),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/consents",
            "consent_id",
            json!({ "consent": { "kind": "general", "status": "active",
            "provisions": [{ "effect": "deny", "purposes": ["research"] }] } }),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/declined-refusals",
            "decline_id",
            json!({ "consent_id": "{consent_id}", "declined": {
            "by": "Dr F, Caldicott guardian", "ground": "law", "because": "a court order", "told_at": "2026-01-01T10:00:00Z", "told_how": "in person",
            "complain_to": "the privacy officer" } }),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
            "",
            json!({ "expected_version": 1, "reason": "wrong consent" }),
        ),
        (
            Admin,
            "PUT",
            "/api/patients/{id}/consents/{consent_id}",
            "",
            json!({ "consent": { "kind": "general", "status": "inactive",
            "provisions": [{ "effect": "deny", "purposes": ["research"] }] }, "expected_version": 1 }),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/relationships",
            "relationship_id",
            json!({ "relationship": nurse }),
        ),
        (
            Admin,
            "PUT",
            "/api/patients/{id}/relationships/{relationship_id}",
            "",
            json!({ "relationship": left, "expected_version": 1 }),
        ),
        (
            Clinician,
            "POST",
            "/api/patients/{id}/disclosures",
            "disclosure_id",
            json!({ "disclosure": { "what": "the March discharge summary", "to": "the police",
            "why": "a serious crime", "basis": "public-interest", "compelled": false, "decided_by": "Dr F, Caldicott guardian",
            "disclosed_at": "2026-01-01T10:00:00Z", "told": "not-yet", "not_told_because": "it would prejudice the investigation", "review_on": "2026-06-01" } }),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/disclosures/{disclosure_id}/told",
            "",
            json!({ "expected_version": 1, "told_at": "2026-06-01T09:00:00Z" }),
        ),
        (
            Admin,
            "POST",
            "/api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
            "",
            json!({ "expected_version": 2, "reason": "wrong patient" }),
        ),
    ]
}

/// Routes about one patient that are not a `GET` and are not in [`writes`], with why.
const NOT_WALKED: &[(&str, &str)] = &[
    (
        "POST /api/patients/{id}/printed",
        "a way out: it records a print, and a refusal closes printing",
    ),
    (
        "POST /api/patients/{id}/break-glass",
        "opens reading, and records nothing about the patient's care",
    ),
    (
        "POST /api/patients/{id}/merge",
        "joins two records; the policy test in the domain crate covers its kind",
    ),
    (
        "POST /api/patients/{id}/unmerge",
        "parts two records; the policy test in the domain crate covers its kind",
    ),
    (
        "POST /api/patients/{id}/amendments",
        "asked by the patient or a proxy; the policy test covers its kind",
    ),
    (
        "PUT /api/patients/{id}/amendments/{amendment_id}",
        "a step on what the patient asked; the policy test covers its kind",
    ),
];

/// Writes that leave no mark of having been written unseen (H-108), with why.
const NOT_MARKED: &[(&str, &str)] = &[
    (
        "POST /api/patients/{id}/problems/{problem_id}/labels",
        "a label is a mark on an entry and writes no version of it",
    ),
    (
        "POST /api/patients/{id}/relative-history/{entry_id}/labels",
        "a label is a mark on an entry and writes no version of it",
    ),
    (
        "POST /api/patients/{id}/compatibility-typing/{typing_id}/labels",
        "a label is a mark on an entry and writes no version of it",
    ),
    (
        "POST /api/patients/{id}/referrals/{referral_id}/suspicion",
        "a suspicion has no entry of its own: the referral shows it with who raised it",
    ),
    (
        "PUT /api/patients/{id}/referrals/{referral_id}/suspicion",
        "a suspicion has no entry of its own: the referral shows it with who raised it",
    ),
    (
        "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
        "a suspicion has no entry of its own: the referral shows it with who raised it",
    ),
    (
        "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
        "a suspicion has no entry of its own: the referral shows it with who raised it",
    ),
    (
        "POST /api/patients/{id}/results/{result_id}/sign-off",
        "a signature is on a version and writes none",
    ),
    (
        "PUT /api/patients/{id}/photo",
        "a photo repeats and contradicts nothing",
    ),
    (
        "POST /api/patients/{id}/photo/withdraw",
        "a photo repeats and contradicts nothing",
    ),
    (
        "POST /api/patients/{id}/consents",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/declined-refusals",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "PUT /api/patients/{id}/consents/{consent_id}",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/relationships",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "PUT /api/patients/{id}/relationships/{relationship_id}",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/disclosures",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/disclosures/{disclosure_id}/told",
        "a refusal does not close it: whoever writes it can read it",
    ),
    (
        "POST /api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
        "a refusal does not close it: whoever writes it can read it",
    ),
];

/// A route with each parameter after the patient's id as `{}`: two routes name a parameter differently from this list.
pub(crate) fn shape(route: &str) -> String {
    let (start, rest) = route.split_once("{id}").unwrap_or((route, ""));
    let rest: Vec<&str> = rest
        .split('/')
        .map(|part| if part.starts_with('{') { "{}" } else { part })
        .collect();
    format!("{start}{{id}}{}", rest.join("/"))
}

#[test]
fn every_route_that_writes_about_a_patient_is_walked_with_a_refusal_in_force() {
    let served: BTreeSet<String> = TABLE
        .iter()
        .filter(|(m, p, ..)| {
            *m != "GET"
                && (p.starts_with("/api/patients/{id}") || p.starts_with("/fhir/R4/Patient/{id}"))
        })
        .map(|(m, p, ..)| shape(&format!("{m} {p}")))
        .collect();
    let walked: Vec<String> = writes()
        .iter()
        .map(|(_, m, p, ..)| shape(&format!("{m} {p}")))
        .chain(NOT_WALKED.iter().map(|(route, _)| shape(route)))
        .collect();
    assert_eq!(
        walked.iter().cloned().collect::<BTreeSet<_>>(),
        served,
        "a new write: add it to `writes`, so that a refusal of disclosure is proved not to stop it"
    );
    assert_eq!(walked.len(), served.len(), "a route is listed twice");
}

/// The ids of the entries that an answer says were written unseen, however deep.
fn said_unseen(answer: &Value, ids: &mut BTreeSet<String>) {
    match answer {
        Value::Array(items) => items.iter().for_each(|v| said_unseen(v, ids)),
        Value::Object(entry) => {
            if entry.get("written_unseen") == Some(&json!(true))
                && let Some(id) = entry.get("id").and_then(Value::as_str)
            {
                ids.insert(id.to_lowercase());
            }
            entry.values().for_each(|v| said_unseen(v, ids));
        }
        _ => {}
    }
}

pub(crate) const CLINICIAN: &str = "0c4f1e2a-0000-4000-8000-0000000009c1";
pub(crate) const PNG: [u8; 11] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn staff_write_every_kind_of_entry_for_a_patient_who_refuses_disclosure() {
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let (db_url, role_map) = (
        std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests"),
        map.to_string(),
    );
    // A place where a refusal is weighed and may be declined, so that declining one can be walked too.
    let pack = std::env::temp_dir().join(format!("epr-refusal-writes-{}.toml", std::process::id()));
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
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000009a1");
    let clinician = token("clinician", CLINICIAN);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let call = async |who: &HeaderValue, method: &str, path: &str, body: Option<Value>, key: Option<&str>| {
            let mut r = server
                .method(Method::from_bytes(method.as_bytes()).unwrap(), path)
                .add_header(HeaderName::from_static("authorization"), who.clone());
            if let Some(k) = key {
                r = r.add_header(HeaderName::from_static("idempotency-key"), HeaderValue::from_str(k).unwrap());
            }
            if let Some(b) = body {
                r = r.json(&b);
            }
            let answer = r.await;
            (answer.status_code(), answer.text())
        };
        let family: String = uuid::Uuid::new_v4().simple().to_string().chars().map(|c| if c.is_ascii_digit() { (c as u8 - b'0' + b'g') as char } else { c }).collect();
        let person = json!({ "names": [{ "family": family, "given": ["Wye"] }], "birth_date": dob() });
        let (status, text) = call(&admin, "POST", "/api/patients", Some(json!({ "patient": person, "override_reason": "refusal test" })), None).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let p = format!("/api/patients/{id}");
        let (status, text) = call(&admin, "POST", &format!("{p}/relationships"),
            Some(json!({ "relationship": { "subject": CLINICIAN, "kind": "care-team", "status": "active" } })), None).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let (status, fhir) = call(&clinician, "GET", &format!("/fhir/R4/Patient/{id}"), None, None).await;
        assert_eq!(status, StatusCode::OK, "{fhir}");
        let fhir: Value = serde_json::from_str(&fhir).unwrap();

        // A task on the clinician's list, as a rule makes it.
        let mut rule = task_rules::catalogue().unwrap().iter().find(|r| r.task.team == "clinician").unwrap().clone();
        rule.approved_by = "A Clinician".into();
        rule.approved_on = "2026-11-18".into();
        let facts: BTreeMap<String, String> = rule.conditions.iter().map(|c| (c.fact.clone(), c.any_of[0].clone())).collect();
        let mut conn = ctx.pool().acquire().await.unwrap();
        let task = tasks_store::create_from_event(&mut conn, std::slice::from_ref(&rule), rule.event, &facts, &id,
            &tasks_store::Source { kind: "result".into(), id: format!("r-{id}"), version: None },
            jiff::civil::date(2026, 11, 18), &BTreeSet::new()).await.unwrap().remove(0);
        // And one closed under a key before the patient refuses: the answer holds it whole, then and when it is sent again.
        let early = tasks_store::create_from_event(&mut conn, std::slice::from_ref(&rule), rule.event, &facts, &id,
            &tasks_store::Source { kind: "result".into(), id: format!("early-{id}"), version: None },
            jiff::civil::date(2026, 11, 18), &BTreeSet::new()).await.unwrap().remove(0);
        drop(conn);
        let early_key = uuid::Uuid::new_v4().to_string();
        let close_early = async || {
            call(&clinician, "POST", &format!("/api/tasks/{}/close", early.id),
                Some(json!({ "expected_version": 1, "status": "done", "reason": "seen on the ward" })), Some(&early_key)).await
        };
        for _ in 0..2 {
            let (status, text) = close_early().await;
            assert_eq!(status, StatusCode::OK, "{text}");
            assert!(text.contains(&early.title) && text.contains(&id), "{text}");
        }

        // The patient refuses everything, to everyone, and looking is closed.
        let (status, text) = call(&admin, "POST", &format!("{p}/consents"),
            Some(json!({ "consent": { "kind": "general", "status": "active", "provisions": [{ "effect": "deny" }] } })), None).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let refusal = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let marks = async || -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM unseen_writes WHERE patient_id = $1::uuid")
                .bind(&id).fetch_one(&ctx.pool()).await.unwrap()
        };
        assert_eq!(marks().await, 0, "what was written before the refusal was written by somebody who could see");
        let mut unmarked = Vec::new();
        let closed = async || {
            for path in [p.clone(), format!("{p}/allergies"), format!("{p}/observations"), format!("{p}/problems")] {
                let (status, text) = call(&clinician, "GET", &path, None, None).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{path} can be read: {text}");
                assert!(text.contains("\"may_write\":true"), "{path} does not say that they may still record: {text}");
            }
        };
        closed().await;

        let mut wrong = Vec::new();
        let mut ids: BTreeMap<&str, String> = BTreeMap::from([("id", id.clone())]);
        let fill = |text: &str, ids: &BTreeMap<&str, String>| ids.iter().fold(text.to_string(), |t, (name, value)| t.replace(&format!("{{{name}}}"), value));
        for (who, method, route, gives, body) in writes() {
            let before = marks().await;
            let path = fill(route, &ids);
            let who = if who == Admin { &admin } else { &clinician };
            let auth = (HeaderName::from_static("authorization"), who.clone());
            let (status, text) = match body.as_str() {
                Some("photo") => {
                    let r = server.put(&format!("{path}?expected_version=0")).add_header(auth.0, auth.1)
                        .add_header(HeaderName::from_static("content-type"), HeaderValue::from_static("image/png")).bytes(PNG.to_vec().into()).await;
                    (r.status_code(), r.text())
                }
                Some("withdraw") => {
                    let r = server.post(&format!("{path}?expected_version=1")).add_header(auth.0, auth.1).await;
                    (r.status_code(), r.text())
                }
                Some("fhir") => {
                    let mut changed = fhir.clone();
                    changed["telecom"] = json!([{ "system": "phone", "value": "01632 960002" }]);
                    let r = server.put(&path).add_header(auth.0, auth.1)
                        .add_header(HeaderName::from_static("if-match"), HeaderValue::from_static("W/\"2\"")).json(&changed).await;
                    (r.status_code(), r.text())
                }
                _ => {
                    let mut body: Value = serde_json::from_str(&fill(&body.to_string(), &ids)).unwrap();
                    if body["patient"] == "{person}" {
                        body["patient"] = person.clone();
                        body["patient"]["telecom"] =
                            json!([{ "system": "phone", "value": "01632 960001" }]);
                    }
                    call(who, method, &path, Some(body), None).await
                }
            };
            if !status.is_success() {
                wrong.push(format!("{status} {method} {route}: {text}"));
            }
            let route_name = format!("{method} {route}");
            if (marks().await > before) == NOT_MARKED.iter().any(|(r, _)| *r == route_name) {
                unmarked.push(route_name);
            }
            if !gives.is_empty() {
                let made = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["id"].as_str().map(str::to_string));
                ids.insert(gives, made.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()));
            }
        }

        // The one closed before is told to be closed, and is not given out again (RV-17).
        let (status, text) = close_early().await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["already_written"], true, "{text}");
        assert!(!text.contains(&early.title) && !text.contains(&id), "{text}");

        // A task can be closed by someone who holds its id. The answer says only that it is closed.
        let (status, text) = call(&clinician, "POST", &format!("/api/tasks/{}/close", task.id),
            Some(json!({ "expected_version": 1, "status": "done", "reason": "seen on the ward" })), None).await;
        if !status.is_success() {
            wrong.push(format!("{status} POST /api/tasks/{{task_id}}/close: {text}"));
        }
        if text.contains(&task.title) || text.contains(&id) {
            wrong.push(format!("closing a task gives out what the refusal closes: {text}"));
        }
        assert!(wrong.is_empty(), "a refusal of disclosure stopped a write:\n{}", wrong.join("\n"));
        assert!(unmarked.is_empty(), "written unseen and not marked, or listed in NOT_MARKED and marked:\n{}", unmarked.join("\n"));

        // A lost answer: the same create again is told that it was written, and is given nothing of it.
        let reading = json!({ "observation": { "code": "8867-4", "value": 71.0, "unit": "/min",
            "effective_at": electronic_patient_record::clock::rfc3339_offset(jiff::Timestamp::now()), "status": "final" } });
        let key = uuid::Uuid::new_v4().to_string();
        let (status, text) = call(&clinician, "POST", &format!("{p}/observations"), Some(reading.clone()), Some(&key)).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let (status, text) = call(&clinician, "POST", &format!("{p}/observations"), Some(reading), Some(&key)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
        let again: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(again["already_written"], true, "{text}");
        assert!(!text.contains("8867-4"), "{text}");

        // "No known allergies", said by somebody who may not read them, is kept and does not tell them what is there.
        let (status, text) = call(&clinician, "POST", &format!("{p}/allergies"),
            Some(json!({ "allergy": { "substance": "cefalexin", "status": "active" } })), None).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let stated: i32 = sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM allergy_assertion_versions WHERE patient_id = $1::uuid")
            .bind(&id).fetch_one(&ctx.pool()).await.unwrap();
        let (status, text) = call(&clinician, "PUT", &format!("{p}/allergy-statement"),
            Some(json!({ "none_known": true, "expected_version": stated })), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        closed().await;

        // The refusal is withdrawn. Whoever reads is told of each entry whose current version was written unseen.
        let (status, text) = call(&admin, "PUT", &format!("{p}/consents/{refusal}"),
            Some(json!({ "consent": { "kind": "general", "status": "inactive", "provisions": [{ "effect": "deny" }] },
                "expected_version": 1, "reason": "changed their mind" })), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let marked: BTreeSet<(String, String)> = sqlx::query_as(
            "SELECT DISTINCT kind, entry_id::text FROM unseen_writes WHERE patient_id = $1::uuid")
            .bind(&id).fetch_all(&ctx.pool()).await.unwrap().into_iter().collect();
        let mut said = BTreeSet::new();
        for (method, route, ..) in TABLE.iter().filter(|(m, r, ..)| *m == "GET" && r.starts_with("/api/patients/{id}")) {
            if route.matches('{').count() > 1 {
                continue;
            }
            for who in [&clinician, &admin] {
                let (_, text) = call(who, method, &route.replace("{id}", &id), None, None).await;
                said_unseen(&serde_json::from_str(&text).unwrap_or_default(), &mut said);
            }
        }
        let unsaid: Vec<_> = marked.iter().filter(|(kind, entry)| !kind.ends_with("/statement") && !said.contains(entry)).collect();
        assert!(unsaid.is_empty(), "written unseen, and no reader is told: {unsaid:?}");
        // Read by its own id in FHIR, where the address names no patient, it says so too (RV-13).
        for (kind, resource) in [("Condition", "Condition"), ("Implant", "Device")] {
            let (_, entry) = marked.iter().find(|(k, _)| k == kind).expect(kind);
            for release in ["R4", "R5"] {
                let (status, text) = call(&clinician, "GET", &format!("/fhir/{release}/{resource}/{entry}"), None, None).await;
                assert!(status.is_success() && text.contains("written-unseen"), "{release} {resource}: {status} {text}");
            }
        }

        // The allergy stands above the later statement, and both say how they were written.
        let (_, text) = call(&clinician, "GET", &format!("{p}/allergies"), None, None).await;
        let list: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(list["summary"]["state"], "active", "{text}");
        assert_eq!(list["statement"]["written_unseen"], true, "{text}");
        let cefalexin = list["allergies"].as_array().unwrap().iter().find(|a| a["allergy"]["substance"] == "cefalexin").unwrap();
        assert_eq!(cefalexin["written_unseen"], true, "{text}");
        let (_, text) = call(&clinician, "GET", &format!("/fhir/R4/AllergyIntolerance?patient={id}"), None, None).await;
        assert!(text.contains("written-unseen"), "{text}");

        // Counted by kind, and never by patient (DR-14).
        let figures = electronic_patient_record::metrics::render().unwrap();
        let counted = "epr_unseen_writes_total{kind=\"AllergyIntolerance\"} ";
        assert!(figures.contains(counted) && !figures.contains(&id.to_string()), "{figures}");

        // Somebody who can see the record changes it: that version has no mark. Nor has a new entry.
        let before = marks().await;
        let entry = cefalexin["id"].as_str().unwrap();
        let (status, text) = call(&clinician, "PUT", &format!("{p}/allergies/{entry}"),
            Some(json!({ "allergy": { "substance": "cefalexin", "status": "active", "reaction": "rash" }, "expected_version": 1 })), None).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let (_, text) = call(&clinician, "GET", &format!("{p}/allergies"), None, None).await;
        let list: Value = serde_json::from_str(&text).unwrap();
        let cefalexin = list["allergies"].as_array().unwrap().iter().find(|a| a["allergy"]["substance"] == "cefalexin").unwrap();
        assert_eq!(cefalexin.get("written_unseen"), None, "{text}");
        assert_eq!(marks().await, before);
    })
    .await;
}

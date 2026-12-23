//! A patient's refusal holds on every way out (VC-6, H-006): every route that gives something out says what a refusal does to
//! it, and a new one fails here until it is listed. The database test then signs in, reads each route of a patient, has
//! the patient refuse, and reads them all again.
//!
//! What leaves without being asked for goes through the outbox, whose runner makes the same decision for the recipient:
//! `tests/outbox_store.rs::a_patients_refusal_stops_the_delivery_and_is_audited_once`. An HL7 message is only received, and
//! its answer holds nothing of the record.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main refusal_census:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record::routes::TABLE;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What a patient's refusal does to a route that gives something out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnRefusal {
    /// The patient is left out of what is found, or shown only as restricted.
    LeftOut,
    /// It still lists the record, by id and never by name or content. Opening the record is refused.
    Pointers(&'static str),
    /// It holds messages from outside that nobody has matched to a patient yet, and asks about no one's consent.
    Unmatched,
    /// It gives out nothing about a patient.
    NoPatient,
    /// It is the patient's own.
    Own,
}
use OnRefusal::{LeftOut, NoPatient, Own, Pointers, Unmatched};

/// Every route that gives something out and is not under one patient. Those under one patient are closed, but for [`STAYS_OPEN`],
/// and the walk shows it.
const ACROSS: &[(&str, &str, OnRefusal)] = &[
    ("GET", "/api/patients", LeftOut),
    ("GET", "/fhir/R4/Patient", LeftOut),
    ("GET", "/fhir/R5/Patient", LeftOut),
    ("POST", "/fhir/R4/Patient/$match", LeftOut),
    ("POST", "/api/patients/compare", NoPatient),
    ("GET", "/api/tasks", LeftOut),
    (
        "GET",
        "/api/referrals/worklist",
        Pointers("a referral the reader sent"),
    ),
    ("GET", "/api/referrals/worklist/count", NoPatient),
    ("GET", "/api/watch-list", Pointers("the reader's own list")),
    (
        "GET",
        "/api/death-reports",
        Pointers("someone must act on a report of death"),
    ),
    ("GET", "/api/death-reports/count", NoPatient),
    (
        "GET",
        "/api/overdue-reviews",
        Pointers("someone must look at a need again"),
    ),
    ("GET", "/api/overdue-reviews/count", NoPatient),
    (
        "GET",
        "/api/disclosure-reviews",
        Pointers("someone must tell the patient"),
    ),
    ("GET", "/api/disclosure-reviews/count", NoPatient),
    (
        "GET",
        "/api/patient-links/clashes",
        Pointers("two records may be one person"),
    ),
    (
        "GET",
        "/api/break-glass/reviews",
        Pointers("the auditor's review"),
    ),
    ("GET", "/api/break-glass/reviews/count", NoPatient),
    ("GET", "/api/audit", Pointers("the auditor's trail")),
    ("GET", "/api/audit/export", Pointers("the auditor's trail")),
    (
        "POST",
        "/api/audit/exports",
        Pointers("the auditor's trail"),
    ),
    ("GET", "/api/audit/exports/{id}", NoPatient),
    (
        "GET",
        "/api/audit/exports/{id}/file",
        Pointers("the auditor's trail"),
    ),
    (
        "GET",
        "/fhir/R4/AuditEvent",
        Pointers("the auditor's trail"),
    ),
    ("GET", "/api/audit/verify", NoPatient),
    ("GET", "/api/referral-queue", Unmatched),
    ("GET", "/api/referral-queue/count", NoPatient),
    ("GET", "/api/referral-queue/{id}", Unmatched),
    ("GET", "/api/feed/refusals", Unmatched),
    ("GET", "/api/feed/refusals/count", NoPatient),
    ("GET", "/api/feed/refusals/{id}", Unmatched),
    ("GET", "/api/feed/health", NoPatient),
    ("GET", "/api/aggregates", NoPatient),
    ("GET", "/api/hazards", NoPatient),
    ("GET", "/api/tokens", NoPatient),
    ("GET", "/api/openapi.json", NoPatient),
    ("GET", "/fhir/R4/metadata", NoPatient),
    ("GET", "/fhir/R5/metadata", NoPatient),
    ("GET", "/api/me/patients", Own),
    ("GET", "/api/me/patients/{id}/access-log", Own),
];

/// Routes of one patient that a refusal does not close, with why. The text after the patient's id.
const STAYS_OPEN: &[(&str, &str)] = &[
    (
        "/consents",
        "the refusal itself, so that it can be shown and withdrawn",
    ),
    (
        "/declined-refusals",
        "a refusal the site did not accept, and why",
    ),
    (
        "/relationships",
        "who is on the care team; an administrator keeps it",
    ),
    ("/links", "which records are joined, by id"),
    (
        "/disclosures",
        "what was sent outside and why; not decided (OQ-VC1)",
    ),
];

/// Whether a route is about one named patient: by the path, or in FHIR by `?patient=` or the resource's own id.
fn of_one_patient(path: &str) -> bool {
    path.starts_with("/api/patients/{id}")
        || (path.starts_with("/fhir/")
            && !path.ends_with("/Patient")
            && !path.ends_with("/$match")
            && !path.ends_with("/metadata")
            && !path.ends_with("/AuditEvent"))
}

#[test]
fn every_route_that_gives_something_out_says_what_a_refusal_does() {
    let gives = |m: &str, p: &str| {
        m == "GET" || p.ends_with("/$match") || p.ends_with("/compare") || p.ends_with("/exports")
    };
    let served: BTreeSet<(&str, &str)> = TABLE
        .iter()
        .filter(|(m, p, ..)| gives(m, p) && !of_one_patient(p))
        .map(|(m, p, ..)| (*m, *p))
        .collect();
    let listed: BTreeSet<(&str, &str)> = ACROSS.iter().map(|(m, p, _)| (*m, *p)).collect();
    assert_eq!(
        listed, served,
        "a new way out: say what a patient's refusal does to it, and prove it below"
    );
    assert_eq!(listed.len(), ACROSS.len(), "a route is listed twice");
}

const CLINICIAN: &str = "0c4f1e2a-0000-4000-8000-0000000006c1";
const PATIENT: &str = "0c4f1e2a-0000-4000-8000-0000000006e1";

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refusal_closes_every_route_of_the_patient_and_takes_them_out_of_every_search() {
    let idp = TestIdp::start().await;
    let map: Value = [
        "clinical-admin",
        "clinician",
        "on-duty-clinician",
        "patient",
    ]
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
        ("EPR_CALCULATORS", "true"),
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
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000006a1");
    let clinician = token("clinician", CLINICIAN);
    let on_duty = token("on-duty-clinician", "0c4f1e2a-0000-4000-8000-0000000006b1");
    let patient = token("patient", PATIENT);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let call = async |who: &HeaderValue, method: &str, path: &str, body: Option<Value>| {
            let mut r = server
                .method(Method::from_bytes(method.as_bytes()).unwrap(), path)
                .add_header(HeaderName::from_static("authorization"), who.clone());
            if let Some(b) = body {
                r = r.json(&b);
            }
            let answer = r.await;
            (answer.status_code(), answer.text())
        };
        let make = async |who: &HeaderValue, path: &str, body: Value| -> String {
            let (status, text) = call(who, "POST", path, Some(body)).await;
            assert_eq!(status, StatusCode::CREATED, "{path}: {text}");
            serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().expect("an id").to_string()
        };

        // Letters no other run shares, so the name is found only where this patient is.
        let family: String = uuid::Uuid::new_v4().simple().to_string().chars().map(|c| if c.is_ascii_digit() { (c as u8 - b'0' + b'g') as char } else { c }).collect();
        let born = dob();
        let person = json!({ "names": [{ "family": family, "given": ["Vee"] }], "birth_date": born });
        let id = make(&admin, "/api/patients", json!({ "patient": person, "override_reason": "refusal test" })).await;
        let p = format!("/api/patients/{id}");
        for (sub, kind) in [(CLINICIAN, "care-team"), (PATIENT, "self")] {
            make(&admin, &format!("{p}/relationships"), json!({ "relationship": { "subject": sub, "kind": kind, "status": "active" } , "reason": "passport seen" })).await;
        }
        let put = server
            .put(&format!("{p}/photo?expected_version=0"))
            .add_header(HeaderName::from_static("authorization"), clinician.clone())
            .add_header(HeaderName::from_static("content-type"), HeaderValue::from_static("image/png"))
            .bytes(vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3].into())
            .await;
        assert!(put.status_code().is_success(), "{}", put.text());
        let reading = make(&clinician, &format!("{p}/observations"), json!({ "observation": { "code": "8480-6", "value": 131.0,
            "unit": "mm[Hg]", "effective_at": "2026-10-26T09:30:00Z", "status": "final" }, "reason": "entered late" })).await;
        let problem = make(&clinician, &format!("{p}/problems"), json!({ "record": { "title": "Asthma", "certainty": "confirmed", "status": "active" } })).await;
        let relative = make(&clinician, &format!("{p}/relative-history"), json!({ "record": { "genetic": "full-sibling", "environment": "childhood",
            "condition": "Asthma", "presence": "present", "source": "patient", "status": "recorded" } })).await;
        let typing = make(&clinician, &format!("{p}/compatibility-typing"), json!({ "record": { "finding": { "kind": "abo", "group": "o" },
            "laboratory": "Lab", "sample": "S1", "collected_at": "2026-11-20T09:00:00Z", "status": "reported" } })).await;
        let implant = make(&clinician, &format!("{p}/implants"), json!({ "implant": { "device": "a pacemaker", "site": "left chest",
            "implanted_on": "2024-03-14", "mri": "not-known", "source": "implant card" } })).await;
        let referral = make(&clinician, &format!("{p}/referrals"), json!({ "referral": { "recipient": "Cardiology outpatients",
            "reason": "chest pain", "question": "please assess", "priority": "routine" } })).await;
        make(&clinician, &format!("{p}/watch-list"), json!({ "entry": { "reason": "waiting for a scan" } })).await;
        let time = crate::db_clock::now(&ctx.pool()).await;

        let fill = |template: &str| {
            let path = template
                .replace("/Device/{id}", &format!("/Device/{implant}"))
                .replace("/Condition/{id}", &format!("/Condition/{problem}"))
                .replace("{id}", &id)
                .replace("{observation_id}", &reading)
                .replace("{problem_id}", &problem)
                .replace("{entry_id}", &relative)
                .replace("{typing_id}", &typing)
                .replace("{referral_id}", &referral);
            assert!(!path.contains('{'), "{template}: a parameter this test cannot fill");
            match template {
                t if t.ends_with("/as-at") => format!("{path}?time={time}"),
                t if t.ends_with("/observations/average") => format!("{path}?rule=nice-ng136-home-blood-pressure&readings={reading}"),
                t if t.starts_with("/fhir/") && !t.contains("{id}") => format!("{path}?patient={id}"),
                _ => path,
            }
        };
        let routes: Vec<String> = TABLE.iter().filter(|(m, t, ..)| *m == "GET" && of_one_patient(t)).map(|(_, t, ..)| fill(t)).collect();
        assert!(routes.len() > 40, "the walk saw only {} routes", routes.len());
        let searches = [
            ("GET", format!("/api/patients?family={family}"), None),
            ("GET", format!("/fhir/R4/Patient?family={family}"), None),
            ("GET", format!("/fhir/R5/Patient?family={family}"), None),
            ("POST", "/fhir/R4/Patient/$match".to_string(), Some(json!({ "resourceType": "Parameters", "parameter": [{ "name": "resource",
                "resource": { "resourceType": "Patient", "name": [{ "family": family, "given": ["Vee"] }], "birthDate": born } }] }))),
        ];

        // Before: somebody who cares for the patient, or keeps the record, reads every route and finds them in every search.
        let mut wrong = Vec::new();
        for path in &routes {
            let who = if path.ends_with("/relationships") { &admin } else { &clinician };
            let (status, text) = call(who, "GET", path, None).await;
            if !status.is_success() {
                wrong.push(format!("before: {status} {path} {text}"));
            }
        }
        for (method, path, body) in &searches {
            let (status, text) = call(&clinician, method, path, body.clone()).await;
            if !(status.is_success() && text.contains(&id)) {
                wrong.push(format!("before: {status} {path} does not find the patient: {text}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));

        // What a write would answer with, stored before the refusal: words that only this patient's record holds.
        let secret = format!("SECRET{family}");
        let need = make(&clinician, &format!("{p}/adjustments"), json!({ "code": "large-print", "note": secret, "reason": "they asked" })).await;
        let letter = make(&clinician, &format!("{p}/referrals"), json!({ "referral": { "recipient": "Cardiology outpatients",
            "reason": secret, "question": "please assess", "priority": "routine" } })).await;

        make(&admin, &format!("{p}/consents"), json!({ "consent": { "kind": "general", "status": "active", "provisions": [{ "effect": "deny" }] } })).await;

        // A write is not stopped by the refusal, and its answer says which version was made and nothing the record holds
        // (AD-13).
        for (method, path, body) in [
            ("PUT", format!("{p}/adjustments/{need}"), json!({ "expected_version": 1, "action": "review", "reason": "still needed" })),
            ("POST", format!("{p}/referrals/{letter}/events"), json!({ "expected_version": 1, "event": "request-cancel", "note": "not needed" })),
        ] {
            let (status, text) = call(&clinician, method, &path, Some(body)).await;
            if !status.is_success() || text.contains(&secret) || !text.contains(r#""withheld":"refusal-of-disclosure""#) || !text.contains(r#""version":2"#) {
                wrong.push(format!("after: {status} {path} answers {text}"));
            }
        }

        for path in &routes {
            let who = if path.ends_with("/relationships") { &admin } else { &clinician };
            let (status, text) = call(who, "GET", path, None).await;
            let open = STAYS_OPEN.iter().any(|(end, _)| *path == format!("{p}{end}"));
            let expected = if open { StatusCode::OK } else { StatusCode::FORBIDDEN };
            if status != expected || text.contains(&family) {
                wrong.push(format!("after: {status} {path} {text}"));
            }
        }
        for (method, path, body) in &searches {
            let (status, text) = call(&clinician, method, path, body.clone()).await;
            if !status.is_success() || text.contains(&id) {
                wrong.push(format!("after: {status} {path} still finds the patient: {text}"));
            }
        }
        // The lists across patients that still point at the record never name the person.
        let mut read = BTreeSet::new();
        for (_, path, _) in ACROSS.iter().filter(|(m, p, what)| *m == "GET" && !p.contains('{') && matches!(what, LeftOut | Pointers(_))) {
            for who in [&admin, &clinician, &on_duty] {
                let asked = if *path == "/api/tasks" { "/api/tasks?team=clinician" } else { path };
                let (status, text) = call(who, "GET", asked, None).await;
                if status.is_success() {
                    read.insert(*path);
                }
                if text.contains(&family) {
                    wrong.push(format!("after: {path} names the patient"));
                }
            }
        }
        for path in ["/api/tasks", "/api/referrals/worklist", "/api/watch-list", "/api/death-reports", "/api/overdue-reviews", "/api/disclosure-reviews"] {
            assert!(read.contains(path), "nobody could read {path}, so nothing was shown about it");
        }
        // The patient still reads their own.
        for path in ["adjustments", "allergies"] {
            let own = server
                .get(&format!("{p}/{path}"))
                .add_header(HeaderName::from_static("authorization"), patient.clone())
                .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("patient-access"))
                .await;
            if own.status_code() != StatusCode::OK {
                wrong.push(format!("after: the patient's own {path}: {} {}", own.status_code(), own.text()));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    })
    .await;
}

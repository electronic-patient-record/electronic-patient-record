//! A patient's refusal holds on every way out (VC-6, H-006): every route that gives something out says what a refusal does to
//! it, and a new one fails here until it is listed. The database test then signs in, reads each route of a patient, has
//! the patient refuse, and reads them all again. Every route that writes is driven too: a
//! refusal does not stop a write, and no answer to one gives out what a read would not (decided by the maintainer 2026-12-23).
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
    (
        "POST",
        "/api/patients/confirm",
        Pointers(
            "whoever treats the patient may write for them, and gave all that is known of them",
        ),
    ),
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

/// Writes to one patient's record that a refusal does not stop, with why. The text after the patient's id.
const STAYS_WRITABLE: &[(&str, &str)] = &[
    (
        "/consents",
        "the refusal itself, or nobody could withdraw it",
    ),
    ("/declined-refusals", "why the site did not accept one"),
    ("/relationships", "who is on the care team"),
    ("/merge", "which records are one person's"),
    ("/unmerge", "a wrong merge must be undone"),
    ("/disclosures", "what was sent outside and why"),
    (
        "/break-glass",
        "the declaration, which lifts no refusal; it shows nothing",
    ),
];

/// A body each write to a closed record can read. No route here is let off: a new one fails until it has a body.
fn write_body(method: &str, template: &str) -> Value {
    let mistake = json!({ "expected_version": 99, "reason": "wrong patient" });
    let end = template
        .strip_prefix("/api/patients/{id}")
        .unwrap_or(template);
    let first = |body: Value| {
        let mut body = body;
        if end.ends_with('}') {
            body["expected_version"] = json!(99);
            body["reason"] = json!("r");
        }
        body
    };
    let entry = |record: Value| {
        if end.ends_with("/labels") {
            json!({ "act": "add", "label": "R", "basis": "clinical" })
        } else {
            first(json!({ "record": record }))
        }
    };
    let suspicion = json!({ "condition": "Suspected lower gastrointestinal cancer", "point_of_suspicion": "2026-11-09T09:30:00Z",
        "source": "clinician", "by": "Dr A", "grounds": { "kind": "criterion", "detail": "NG12 criterion met" },
        "patient_told": "told", "pathway": "suspected-cancer-wales", "pathway_version": 1 });
    match end {
        "" => {
            json!({ "patient": { "names": [{ "family": "Other", "given": ["Vee"] }], "birth_date": "1970-01-02" }, "expected_version": 99 })
        }
        "/fhir/R4/Patient/{id}" => {
            json!({ "resourceType": "Patient", "name": [{ "family": "Other", "given": ["Vee"] }], "birthDate": "1970-01-02" })
        }
        "/allergy-statement" => json!({ "none_known": true, "expected_version": 99 }),
        e if e.starts_with("/allergies") => {
            first(json!({ "allergy": { "substance": "penicillin", "status": "active" } }))
        }
        "/adjustments" => json!({ "code": "large-print", "reason": "they asked" }),
        "/adjustments/{adjustment_id}" => {
            json!({ "expected_version": 99, "action": "end", "reason": "r" })
        }
        "/amendments" => {
            json!({ "kind": "Observation", "target_id": NOWHERE, "version": 1, "text": "62, not 72" })
        }
        "/amendments/{amendment_id}" => {
            json!({ "expected_version": 99, "step": "accept", "reason": "r" })
        }
        e if e.ends_with("/suspicion/outcome/entered-in-error") => {
            json!({ "seq": 1, "reason": "wrong referral" })
        }
        e if e.ends_with("/suspicion/outcome") => {
            json!({ "outcome": { "kind": "ruled-out", "by": "Dr B", "detail": "normal" }, "expected_version": 99 })
        }
        e if e.ends_with("/suspicion") && method == "POST" => json!({ "suspicion": suspicion }),
        e if e.ends_with("/suspicion") => {
            json!({ "suspicion": suspicion, "expected_version": 99, "reason": "r" })
        }
        e if e.ends_with("/entered-in-error") => mistake,
        "/asking-now" => {
            json!({ "asked": { "offered": "admission", "explained": { "risks": "yes", "benefits": "yes", "alternatives": "not-known" },
            "refused": "to stay", "told_may_change_mind": "yes", "in_private": "yes", "written": "no", "signed": "no",
            "witnessed": "no", "at": "2026-01-01T10:00:00Z", "by": "Dr A" } })
        }
        "/assessments" => {
            json!({ "assessment": { "form": "skin-check", "form_version": 1, "answers": [
            { "question": "intact", "value": true }, { "question": "redness", "value": false }] } })
        }
        e if e.starts_with("/compatibility-typing") => entry(
            json!({ "finding": { "kind": "abo", "group": "o" }, "laboratory": "Lab", "sample": "S1",
            "collected_at": "2026-11-20T09:00:00Z", "status": "reported" }),
        ),
        e if e.starts_with("/problems") => {
            entry(json!({ "title": "Asthma", "certainty": "confirmed", "status": "active" }))
        }
        e if e.starts_with("/relative-history") => entry(
            json!({ "genetic": "full-sibling", "environment": "childhood", "condition": "Asthma",
            "presence": "present", "source": "patient", "status": "recorded" }),
        ),
        "/death/assertions" => {
            json!({ "source": "hospital", "occurred": { "kind": "known", "at": "2026-11-01" }, "reason": "the ward telephoned" })
        }
        "/death/assertions/{assertion_id}" => {
            json!({ "expected_version": 99, "to": "withdrawn-in-error", "reason": "r" })
        }
        "/decision-ability" => {
            json!({ "judgement": { "about": "whether to accept blood", "at": "2026-01-01T10:00:00Z", "conscious": "yes",
            "communicates": "speaks", "decides": "can", "because": "explained it back", "by": "Dr A" } })
        }
        e if e.starts_with("/implants") => first(
            json!({ "implant": { "device": "hip prosthesis", "site": "left hip",
            "implanted_on": "2020-05-01", "mri": "safe", "source": "operation note" } }),
        ),
        e if e.starts_with("/observations") => first(
            json!({ "observation": { "code": "8480-6", "value": 131.0, "unit": "mm[Hg]",
            "effective_at": "2026-10-26T09:30:00Z", "status": "final" }, "reason": "entered late" }),
        ),
        "/printed" => json!({ "page": "record" }),
        "/referrals" => {
            json!({ "referral": { "recipient": "Cardiology outpatients", "reason": "chest pain", "question": "please assess",
            "priority": "routine" } })
        }
        "/referrals/{referral_id}/events" => {
            json!({ "event": "request-cancel", "expected_version": 99, "note": "r" })
        }
        "/results/{result_id}/sign-off" => json!({ "version": 99 }),
        e if e.starts_with("/results") => first(
            json!({ "result": { "test": "Serum sodium", "value": "131", "unit": "mmol/L",
            "status": "final", "issued": "2026-11-09T09:00:00Z" } }),
        ),
        e if e.starts_with("/speakers") => {
            first(json!({ "speaker": { "role": "relative", "name": "their sister", "views": [] } }))
        }
        e if e.starts_with("/treatment-refusals") => first(
            json!({ "refusal": { "kind": "spoken-now", "treatment": "blood products",
            "if_life_at_risk": "not-stated", "form": { "written": "no", "signed": "no", "witnessed": "no", "seen": "not-seen" },
            "said_by": "patient", "identity": "certain", "state": "stands" } }),
        ),
        "/watch-list" => json!({ "entry": { "reason": "recheck sodium" } }),
        "/watch-list/{entry_id}" => {
            json!({ "expected_version": 99, "end_reason": "sodium normal" })
        }
        // The photo's body is an image, sent by the test.
        "/photo" | "/photo/withdraw" => Value::Null,
        _ => panic!("{template}: a new write to a patient's record needs a body here"),
    }
}

/// An id that nothing has.
const NOWHERE: &str = "0c4f1e2a-0000-4000-8000-00000000dead";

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
        m == "GET"
            || ["/$match", "/compare", "/confirm", "/exports"]
                .iter()
                .any(|end| p.ends_with(end))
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

        // Every write to a patient's record, on a second patient, since some of them succeed. Before the refusal somebody
        // on the care team may do each one; what they name need not exist, so it is a miss or a stale version at worst.
        let second = json!({ "names": [{ "family": format!("Zw{family}"), "given": ["Wyn"] }], "birth_date": dob() });
        let w = make(&admin, "/api/patients", json!({ "patient": second, "override_reason": "refusal test" })).await;
        for (sub, kind) in [(CLINICIAN, "care-team"), (PATIENT, "self")] {
            make(&admin, &format!("/api/patients/{w}/relationships"), json!({ "relationship": { "subject": sub, "kind": kind, "status": "active" }, "reason": "passport seen" })).await;
        }
        let writes: Vec<(&str, &str)> = TABLE
            .iter()
            // Only the patient asks for a correction to their record; that is tried below.
            .filter(|(m, t, ..)| *m != "GET" && of_one_patient(t) && (*m, *t) != ("POST", "/api/patients/{id}/amendments"))
            .filter(|(_, t, ..)| !STAYS_WRITABLE.iter().any(|(open, _)| t.strip_prefix("/api/patients/{id}").is_some_and(|end| end.starts_with(open))))
            .map(|(m, t, ..)| (*m, *t))
            .collect();
        assert!(writes.len() > 35, "the walk saw only {} writes", writes.len());
        let write = async |who: &HeaderValue, method: &str, template: &str| {
            let mut path = template.replace("{id}", &w);
            while let (Some(a), Some(b)) = (path.find('{'), path.find('}')) {
                path.replace_range(a..=b, NOWHERE);
            }
            if template.contains("/photo") {
                path.push_str("?expected_version=99");
            }
            let mut r = server
                .method(Method::from_bytes(method.as_bytes()).unwrap(), &path)
                .add_header(HeaderName::from_static("authorization"), who.clone());
            if template.starts_with("/fhir/") {
                r = r.add_header(HeaderName::from_static("if-match"), HeaderValue::from_static("W/\"99\""));
            }
            r = if template.contains("/photo") {
                r.add_header(HeaderName::from_static("content-type"), HeaderValue::from_static("image/png"))
                    .bytes(vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3].into())
            } else {
                r.json(&write_body(method, template))
            };
            let answer = r.await;
            (answer.status_code(), answer.text())
        };
        let mut writers = Vec::new();
        for (method, template) in &writes {
            let mut said = Vec::new();
            for who in [&clinician, &admin] {
                let (status, text) = write(who, method, template).await;
                let reached = status.is_success() || status == StatusCode::NOT_FOUND || status == StatusCode::CONFLICT || status == StatusCode::PRECONDITION_FAILED;
                said.push(format!("{status} {text}"));
                if reached {
                    writers.push((who, *method, *template));
                    break;
                }
            }
            if said.len() == 2 && writers.last().is_none_or(|(_, m, t)| (m, t) != (method, template)) {
                wrong.push(format!("before: nobody could {method} {template}: {said:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));

        make(&admin, &format!("{p}/consents"), json!({ "consent": { "kind": "general", "status": "active", "provisions": [{ "effect": "deny" }] } })).await;
        // Words that only this record holds, stored before the refusal.
        let secret = format!("SECRET{family}");
        let need = make(&clinician, &format!("/api/patients/{w}/adjustments"), json!({ "code": "large-print", "note": secret, "reason": "they asked" })).await;
        let letter = make(&clinician, &format!("/api/patients/{w}/referrals"), json!({ "referral": { "recipient": "Cardiology outpatients",
            "reason": secret, "question": "please assess", "priority": "routine" } })).await;
        let refusal = json!({ "kind": "general", "status": "active", "provisions": [{ "effect": "deny" }] });
        let refused = make(&admin, &format!("/api/patients/{w}/consents"), json!({ "consent": refusal })).await;

        // Whoever could write before still can, and no answer, a miss and a conflict included, gives out what a read would not.
        let gives_out = |text: &str| text.contains(&secret) || text.contains(&format!("Zw{family}"));
        let mut accepted = 0_u32;
        for (who, method, template) in &writers {
            let (status, text) = write(who, method, template).await;
            // It says that somebody printed what they had on the screen, so it is a read.
            if template.ends_with("/printed") {
                assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
                continue;
            }
            let cut = text.is_empty() || text.contains(r#""withheld":"refusal-of-disclosure""#);
            if status == StatusCode::FORBIDDEN || gives_out(&text) || (status.is_success() && !cut) {
                wrong.push(format!("after: {status} {method} {template} {text}"));
            }
            accepted += u32::from(status.is_success());
        }
        assert!(accepted > 8, "only {accepted} writes were accepted, so little was shown about their answers");
        for (method, path, body) in [
            ("PUT", format!("/api/patients/{w}/adjustments/{need}"), json!({ "expected_version": 1, "action": "review", "reason": "still needed" })),
            ("POST", format!("/api/patients/{w}/referrals/{letter}/events"), json!({ "expected_version": 1, "event": "request-cancel", "note": "not needed" })),
        ] {
            let (status, text) = call(&clinician, method, &path, Some(body)).await;
            if !status.is_success() || gives_out(&text) || !text.contains(r#""withheld":"refusal-of-disclosure""#) || !text.contains(r#""version":2"#) {
                wrong.push(format!("after: {status} {path} answers {text}"));
            }
        }
        // A FHIR answer is the whole patient or nothing: here nothing, and the version in the `ETag`.
        let fhir = server
            .put(&format!("/fhir/R4/Patient/{w}"))
            .add_header(HeaderName::from_static("authorization"), admin.clone())
            .add_header(HeaderName::from_static("if-match"), HeaderValue::from_static("W/\"1\""))
            .json(&json!({ "resourceType": "Patient", "id": w, "name": [{ "family": format!("Zw{family}"), "given": ["Wyn", "Ann"] }], "birthDate": dob() }))
            .await;
        if fhir.status_code() != StatusCode::OK || !fhir.text().is_empty() || fhir.headers().get("etag").is_none_or(|v| v != "W/\"2\"") {
            wrong.push(format!("after: {} the FHIR update answers {:?} {}", fhir.status_code(), fhir.headers(), fhir.text()));
        }
        // Nor can a death be learnt by guessing. On a patient of its own, since a confirmed death closes the patient's login:
        // before the refusal the right day is let through (it changes nothing) and a wrong one is not; after it neither is.
        let third = json!({ "names": [{ "family": format!("Zx{family}"), "given": ["Wyn"] }], "birth_date": dob() });
        let z = make(&admin, "/api/patients", json!({ "patient": third, "override_reason": "refusal test" })).await;
        make(&admin, &format!("/api/patients/{z}/relationships"), json!({ "relationship": { "subject": CLINICIAN, "kind": "care-team", "status": "active" }, "reason": "passport seen" })).await;
        let report = make(&clinician, &format!("/api/patients/{z}/death/assertions"), json!({ "source": "hospital", "occurred": { "kind": "known", "at": "2026-11-01" }, "reason": "the ward telephoned" })).await;
        let verified = server
            .put(&format!("/api/patients/{z}/death/assertions/{report}"))
            .add_header(HeaderName::from_static("authorization"), clinician.clone())
            .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("operations"))
            .json(&json!({ "expected_version": 1, "to": "verified", "reason": "seen" }))
            .await;
        assert_eq!(verified.status_code(), StatusCode::OK, "{}", verified.text());
        let guess = async |day: &str, version: &str| {
            let r = server
                .put(&format!("/fhir/R4/Patient/{z}"))
                .add_header(HeaderName::from_static("authorization"), admin.clone())
                .add_header(HeaderName::from_static("if-match"), HeaderValue::from_str(version).unwrap())
                .json(&json!({ "resourceType": "Patient", "id": z, "name": [{ "family": format!("Zx{family}"), "given": ["Wyn"] }], "birthDate": dob(), "deceasedDateTime": day }))
                .await;
            (r.status_code(), r.text())
        };
        assert_eq!(guess("2026-11-01", "W/\"1\"").await.0, StatusCode::OK);
        assert_eq!(guess("2026-11-02", "W/\"2\"").await.0, StatusCode::UNPROCESSABLE_ENTITY);
        make(&admin, &format!("/api/patients/{z}/consents"), json!({ "consent": refusal })).await;
        let (right, wrong_day) = (guess("2026-11-01", "W/\"2\"").await, guess("2026-11-02", "W/\"2\"").await);
        assert_eq!(right, wrong_day, "the right day and a wrong one are answered alike");
        assert_eq!(right.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", right.1);
        // Nor from the FHIR patient, when the refusal closes the answer about a death and nothing else (RV-7).
        let born = dob(); // one date for the record and the question: each call gives another
        let fourth = json!({ "names": [{ "family": format!("Zy{family}"), "given": ["Wyn"] }], "birth_date": born });
        let y = make(&admin, "/api/patients", json!({ "patient": fourth, "override_reason": "refusal test" })).await;
        make(&admin, &format!("/api/patients/{y}/relationships"), json!({ "relationship": { "subject": CLINICIAN, "kind": "care-team", "status": "active" }, "reason": "passport seen" })).await;
        let day = "2026-11-03";
        let report = make(&clinician, &format!("/api/patients/{y}/death/assertions"), json!({ "source": "hospital", "occurred": { "kind": "known", "at": day }, "reason": "the ward telephoned" })).await;
        let verified = server
            .put(&format!("/api/patients/{y}/death/assertions/{report}"))
            .add_header(HeaderName::from_static("authorization"), clinician.clone())
            .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("operations"))
            .json(&json!({ "expected_version": 1, "to": "verified", "reason": "seen" }))
            .await;
        assert_eq!(verified.status_code(), StatusCode::OK, "{}", verified.text());
        let asked = json!({ "resourceType": "Parameters", "parameter": [{ "name": "resource", "resource":
            { "resourceType": "Patient", "name": [{ "family": format!("Zy{family}"), "given": ["Wyn"] }], "birthDate": born } }] });
        let in_fhir = [
            ("GET", format!("/fhir/R4/Patient/{y}"), None),
            ("GET", format!("/fhir/R5/Patient/{y}"), None),
            ("GET", format!("/fhir/R4/Patient?family=Zy{family}"), None),
            ("POST", "/fhir/R4/Patient/$match".to_string(), Some(asked)),
        ];
        for closed in [false, true] {
            if closed {
                make(&admin, &format!("/api/patients/{y}/consents"), json!({ "consent": { "kind": "general", "status": "active", "provisions": [{ "effect": "deny", "resources": ["DeathAssertion"] }] } })).await;
                let (status, text) = call(&clinician, "GET", &format!("/api/patients/{y}/death"), None).await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{text}");
            }
            for (method, path, body) in &in_fhir {
                let (status, text) = call(&clinician, method, path, body.clone()).await;
                assert!(status.is_success() && text.contains(&y), "{path} finds the patient: {status} {text}");
                assert_eq!(text.contains(day), !closed, "{path}, refused: {closed}: {text}");
            }
        }
        // Reading it is closed all the same, to the person who has just written.
        for path in ["adjustments", "referrals", "observations"] {
            let (status, text) = call(&clinician, "GET", &format!("/api/patients/{w}/{path}"), None).await;
            if status != StatusCode::FORBIDDEN {
                wrong.push(format!("after: {status} {path} is read: {text}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        let audited: Vec<String> = sqlx::query_scalar(
            "SELECT coalesce(resource_ref, '-') || ' ' || coalesce(detail::text, '-') FROM audit_events WHERE patient_ref = $1 AND outcome = 4 AND detail::text LIKE '%ConsentDenied%'",
        )
        .bind(format!("Patient/{w}"))
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        assert_eq!(audited.len(), 4, "the three reads and the printing are refused, and no write is: {audited:#?}");
        // The patient still asks for a correction to their own record (nothing has that id, so it is a miss).
        let own = server
            .post(&format!("/api/patients/{w}/amendments"))
            .add_header(HeaderName::from_static("authorization"), patient.clone())
            .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static("patient-access"))
            .json(&write_body("POST", "/api/patients/{id}/amendments"))
            .await;
        if own.status_code() == StatusCode::FORBIDDEN {
            wrong.push(format!("after: the patient's own request: {}", own.text()));
        }
        // Withdrawn, the refusal stops nothing.
        let mut withdrawn = refusal.clone();
        withdrawn["status"] = json!("inactive");
        let (status, text) = call(&admin, "PUT", &format!("/api/patients/{w}/consents/{refused}"), Some(json!({ "consent": withdrawn, "expected_version": 1, "reason": "they changed their mind" }))).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let (status, text) = write(&clinician, "POST", "/api/patients/{id}/observations").await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        assert!(!text.contains("withheld"), "with no refusal the answer is whole: {text}");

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

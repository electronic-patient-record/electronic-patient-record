//! DB-gated, through the real router with login off (CQ-39): when a write's audit row cannot be written, the
//! write is refused. A trigger on `audit_events` is switched on only around one request, so that request's audit
//! insert fails; the answer must be 500 and no store may gain a row. Then the same request is sent with audit
//! working and must succeed, so the 500 is proved to come from the audit row and not from a bad request.
//!
//! Covered here (login off): patients, FHIR create and update, consent, relationship, allergy, the allergy
//! statement, photo put and withdraw, merge and unmerge, results and their sign-off. Break-glass and the feed queue need login on, so they
//! are in `http_audit_refusal_roles.rs`.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_audit_refusal:: -- --ignored --test-threads=1
//! ```

use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};

use crate::audit_switch::{
    DRIVEN, LOGIN_OFF, LOGIN_ON, install, refused_then_accepted, sql, uninstall,
};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

/// A read in write clothing: it audits, but it changes nothing.
// A POST that keeps nothing but its own audit row: the comparison, the feed's dry run (IH-11, rolled back), and the
// task rules' dry run (TL-3, which writes nothing).
const NOT_A_WRITE: [&str; 5] = [
    "POST /api/patients/compare",
    // Writes only its audit row; `http_confirm.rs` holds that nothing is answered without it (DR-20).
    "POST /api/patients/confirm",
    // Writes only its audit row; `http_prints.rs` holds that a print whose row cannot be written is refused (OM-5).
    "POST /api/patients/{id}/printed",
    "POST /api/feed/dry-run",
    "POST /api/tasks/dry-run",
];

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

/// This app's own settings: login off, no process environment written, so the file can join `main.rs`.
fn settings() -> Vec<(&'static str, &'static str)> {
    // Leaked on purpose: a test process is short, and `request_with` wants settings that outlive the call.
    let url: &'static str = Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    );
    // A disclosure pack that lets a refusal be declined (DR-10), so that route can be driven.
    let pack = std::env::temp_dir().join(format!(
        "epr-audit-refusal-pack-{}.toml",
        std::process::id()
    ));
    std::fs::write(
        &pack,
        "[pack]\nid = \"t\"\nplace = \"Test\"\nlaw_as_of = \"2026-11-27\"\n[[rule]]\nkey = \"strength\"\nvalue = \"considered\"\nsource = \"test\"\n",
    )
    .unwrap();
    let pack: &'static str = Box::leak(pack.to_string_lossy().into_owned().into_boxed_str());
    vec![
        ("DB_URL", url),
        ("EPR_REQUIRE_AUTH", "false"),
        ("EPR_DISCLOSURE_RULES_FILE", pack),
    ]
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_write_whose_audit_row_cannot_be_written_is_refused_on_every_covered_route() {
    // Both audit-refusal tests share one process in `main.rs`: this one records only what it drives.
    DRIVEN.lock().unwrap().clear();
    request_with::<App, _, _>(&settings(), |server, ctx| async move {
        let db = &ctx.pool();
        install(db).await;

        // Two real patients to work on, created with audit working.
        let mut ids = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": patient(&tag("aud")) }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            ids.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let id = ids[0].clone();
        let other = ids[1].clone();

        // Patient create (API), and update.
        let new_patient = patient(&tag("audnew"));
        refused_then_accepted(db, "POST /api/patients", || async {
            let r = server
                .post("/api/patients")
                .json(&json!({ "patient": new_patient }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let stored = server
            .get(&format!("/api/patients/{id}"))
            .await
            .json::<Value>();
        let mut changed = stored["patient"].clone();
        changed["birth_date"] = stored["patient"]["birth_date"].clone();
        changed["telecom"] = json!([{ "system": "phone", "value": "01632 960001" }]);
        refused_then_accepted(db, "PUT /api/patients/{id}", || async {
            let r = server
                .put(&format!("/api/patients/{id}"))
                .json(&json!({ "patient": changed, "expected_version": 1 }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // FHIR create.
        let fhir = {
            let n = patient(&tag("audfhir"));
            json!({
                "resourceType": "Patient",
                "name": [{ "family": n["names"][0]["family"], "given": n["names"][0]["given"] }],
                "birthDate": n["birth_date"],
            })
        };
        refused_then_accepted(db, "POST /fhir/R4/Patient", || async {
            let r = server.post("/fhir/R4/Patient").json(&fhir).await;
            (r.status_code(), r.text())
        })
        .await;

        // FHIR $match (ID-6): it writes only its audit row, and answers no candidate without it.
        let asked = json!({ "resourceType": "Parameters", "parameter": [{ "name": "resource", "resource": fhir }] });
        refused_then_accepted(db, "POST /fhir/R4/Patient/$match", || async {
            let r = server.post("/fhir/R4/Patient/$match").json(&asked).await;
            (r.status_code(), r.text())
        })
        .await;

        // FHIR update, with If-Match.
        let fhir_read = server
            .get(&format!("/fhir/R4/Patient/{other}"))
            .await
            .json::<Value>();
        let mut fhir_changed = fhir_read.clone();
        fhir_changed["telecom"] = json!([{ "system": "phone", "value": "01632 960002" }]);
        refused_then_accepted(db, "PUT /fhir/R4/Patient/{id}", || async {
            let r = server
                .put(&format!("/fhir/R4/Patient/{other}"))
                .add_header(
                    HeaderName::from_static("if-match"),
                    HeaderValue::from_static("W/\"1\""),
                )
                .json(&fhir_changed)
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // Allergy create, update, and the statement.
        let allergy = json!({ "substance": "penicillin", "status": "active" });
        refused_then_accepted(db, "POST /api/patients/{id}/allergies", || async {
            let r = server
                .post(&format!("/api/patients/{id}/allergies"))
                .json(&json!({ "allergy": allergy }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/allergies"))
            .await
            .json::<Value>();
        let allergy_id = listed["allergies"][0]["id"]
            .as_str()
            .expect("an allergy id")
            .to_string();
        let ended = json!({ "substance": "penicillin", "status": "inactive" });
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/allergies/{allergy_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/allergies/{allergy_id}"))
                    .json(&json!({ "allergy": ended, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        // The statement needs no active allergy: the other patient has none.
        refused_then_accepted(db, "PUT /api/patients/{id}/allergy-statement", || async {
            let r = server
                .put(&format!("/api/patients/{other}/allergy-statement"))
                .json(&json!({ "none_known": true, "expected_version": 0 }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // The problem list and relative history: record, then change.
        for (path, id_name, record) in [
            (
                "problems",
                "problem_id",
                json!({ "title": "Asthma", "certainty": "confirmed", "status": "active" }),
            ),
            (
                "relative-history",
                "entry_id",
                json!({ "genetic": "full-sibling", "environment": "childhood", "condition": "Asthma", "presence": "present",
                        "source": "patient", "status": "recorded" }),
            ),
            (
                "compatibility-typing",
                "typing_id",
                json!({ "finding": { "kind": "abo", "group": "o" }, "laboratory": "Lab", "sample": "S1",
                        "collected_at": "2026-11-20T09:00:00Z", "status": "reported" }),
            ),
        ] {
            refused_then_accepted(db, &format!("POST /api/patients/{{id}}/{path}"), || async {
                let r = server
                    .post(&format!("/api/patients/{id}/{path}"))
                    .json(&json!({ "record": record }))
                    .await;
                (r.status_code(), r.text())
            })
            .await;
            let listed = server
                .get(&format!("/api/patients/{id}/{path}"))
                .await
                .json::<Value>();
            let entry = listed["entries"][0]["id"]
                .as_str()
                .expect("an entry id")
                .to_string();
            refused_then_accepted(
                db,
                &format!("PUT /api/patients/{{id}}/{path}/{{{id_name}}}"),
                || async {
                    let r = server
                        .put(&format!("/api/patients/{id}/{path}/{entry}"))
                        .json(&json!({ "record": record, "expected_version": 1, "reason": "r" }))
                        .await;
                    (r.status_code(), r.text())
                },
            )
            .await;
            refused_then_accepted(
                db,
                &format!("POST /api/patients/{{id}}/{path}/{{{id_name}}}/labels"),
                || async {
                    let r = server
                        .post(&format!("/api/patients/{id}/{path}/{entry}/labels"))
                        .json(&json!({ "act": "add", "label": "R", "basis": "clinical" }))
                        .await;
                    (r.status_code(), r.text())
                },
            )
            .await;
        }

        // Referral: send, then step. Login is off, so the sender is the referrer and may ask to cancel.
        let referral = json!({
            "recipient": "Cardiology outpatients", "reason": "chest pain",
            "question": "please assess", "priority": "routine"
        });
        refused_then_accepted(db, "POST /api/patients/{id}/referrals", || async {
            let r = server
                .post(&format!("/api/patients/{id}/referrals"))
                .json(&json!({ "referral": referral }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/referrals"))
            .await
            .json::<Value>();
        let referral_id = listed["referrals"][0]["id"]
            .as_str()
            .expect("a referral id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/referrals/{referral_id}/events",
            || async {
                let r = server
                    .post(&format!(
                        "/api/patients/{id}/referrals/{referral_id}/events"
                    ))
                    .json(&json!({
                        "event": "request-cancel", "expected_version": 1,
                        "note": "no longer needed"
                    }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A suspicion on that referral, then an amendment with a reason (RS-1).
        let suspicion = json!({
            "condition": "Suspected lower gastrointestinal cancer",
            "point_of_suspicion": "2026-11-09T09:30:00Z",
            "source": "clinician", "by": "Dr A",
            "grounds": { "kind": "criterion", "detail": "NG12 criterion met" },
            "patient_told": "told",
            "pathway": "suspected-cancer-wales", "pathway_version": 1
        });
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/referrals/{referral_id}/suspicion",
            || async {
                let r = server
                    .post(&format!(
                        "/api/patients/{id}/referrals/{referral_id}/suspicion"
                    ))
                    .json(&json!({ "suspicion": suspicion }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        let mut amended = suspicion.clone();
        amended["point_of_suspicion"] = json!("2026-11-08T16:00:00Z");
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/referrals/{referral_id}/suspicion",
            || async {
                let r = server
                    .put(&format!(
                        "/api/patients/{id}/referrals/{referral_id}/suspicion"
                    ))
                    .json(&json!({ "suspicion": amended, "expected_version": 1,
                                   "reason": "first seen the day before" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
            || async {
                let r = server
                    .post(&format!(
                        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome"
                    ))
                    .json(&json!({ "outcome": { "kind": "ruled-out", "by": "Dr B",
                                                "detail": "normal colonoscopy" },
                                   "expected_version": 2 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
            || async {
                let r = server
                    .post(&format!(
                        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error"
                    ))
                    .json(&json!({ "seq": 1, "reason": "recorded on the wrong referral" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A watch list entry, then its ending by its owner (WL-6).
        refused_then_accepted(db, "POST /api/patients/{id}/watch-list", || async {
            let r = server
                .post(&format!("/api/patients/{id}/watch-list"))
                .json(&json!({ "entry": { "reason": "recheck sodium" } }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let entries = server
            .get(&format!("/api/patients/{id}/watch-list"))
            .await
            .json::<Value>();
        let entry_id = entries["entries"][0]["id"]
            .as_str()
            .expect("an entry id")
            .to_string();
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/watch-list/{entry_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/watch-list/{entry_id}"))
                    .json(&json!({ "expected_version": 1, "end_reason": "sodium normal" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A decline puts a second referral on the worklist; acknowledging it is a write that must be audited.
        let second = server
            .post(&format!("/api/patients/{id}/referrals"))
            .json(&json!({ "referral": referral }))
            .await;
        assert_eq!(
            second.status_code(),
            StatusCode::CREATED,
            "{}",
            second.text()
        );
        let second_id = second.json::<Value>()["id"].as_str().unwrap().to_string();
        let declined = server
            .post("/api/referral-messages")
            .json(&json!({
                "referral_ref": second_id, "event": "decline", "note": "no capacity",
                "message": "Declined: no capacity"
            }))
            .await;
        assert_eq!(
            declined.status_code(),
            StatusCode::OK,
            "{}",
            declined.text()
        );
        assert_eq!(declined.json::<Value>()["result"], "moved");
        refused_then_accepted(
            db,
            "POST /api/referrals/{referral_id}/acknowledge",
            || async {
                let r = server
                    .post(&format!("/api/referrals/{second_id}/acknowledge"))
                    .json(&json!({ "version": 2 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Integration tokens (TL-1): issue one, then describe and revoke another issued with audit working.
        refused_then_accepted(db, "POST /api/tokens", || async {
            let r = server
                .post("/api/tokens")
                .json(&json!({ "name": tag("audtoken"), "scopes": ["referral-queue:create"], "expires_in_days": 30 }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let made = server
            .post("/api/tokens")
            .json(&json!({ "name": tag("audtokentwo"), "scopes": ["referral-queue:create"], "expires_in_days": 30 }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let token_id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        refused_then_accepted(
            db,
            "POST /api/tokens/{token_id}/description",
            || async {
                let r = server
                    .post(&format!("/api/tokens/{token_id}/description"))
                    .json(&json!({ "expected_version": 1, "description": "the referral feed" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        refused_then_accepted(db, "POST /api/tokens/{token_id}/revoke", || async {
            let r = server
                .post(&format!("/api/tokens/{token_id}/revoke"))
                .json(&json!({ "expected_version": 2, "reason": "rotated" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // An inbound referral message (queued: it names no referral), and its clearance.
        refused_then_accepted(db, "POST /api/referral-messages", || async {
            let r = server
                .post("/api/referral-messages")
                .json(&json!({ "event": "outcome", "note": "seen", "message": "Seen; discharged" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let queued = server.get("/api/referral-queue").await.json::<Value>();
        let entry_id = queued["entries"][0]["id"]
            .as_str()
            .expect("a queue entry id")
            .to_string();
        refused_then_accepted(db, "POST /api/referral-queue/{id}/clear", || async {
            let r = server
                .post(&format!("/api/referral-queue/{entry_id}/clear"))
                .json(&json!({ "how": "dismissed", "reason": "a test message" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // Observation create and update.
        let observation = json!({
            "code": "8867-4", "value": 72.0, "unit": "/min",
            "effective_at": electronic_patient_record::clock::rfc3339_offset(jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1)), "status": "final"
        });
        refused_then_accepted(db, "POST /api/patients/{id}/observations", || async {
            let r = server
                .post(&format!("/api/patients/{id}/observations"))
                .json(&json!({ "observation": observation }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/observations"))
            .await
            .json::<Value>();
        let observation_id = listed["observations"][0]["id"]
            .as_str()
            .expect("an observation id")
            .to_string();
        let mistaken = json!({
            "code": "8867-4", "value": 72.0, "unit": "/min",
            "effective_at": electronic_patient_record::clock::rfc3339_offset(jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1)), "status": "entered-in-error"
        });
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/observations/{observation_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/observations/{observation_id}"))
                    .json(&json!({ "observation": mistaken, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Amendment request and a step on it: the requester asks about the observation, then withdraws
        // (with login off one agent is both sides, and may not decide its own request).
        refused_then_accepted(db, "POST /api/patients/{id}/amendments", || async {
            let r = server
                .post(&format!("/api/patients/{id}/amendments"))
                .json(&json!({
                    "kind": "Observation", "target_id": observation_id, "version": 1,
                    "text": "the rate was 62, not 72"
                }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/amendments"))
            .await
            .json::<Value>();
        let amendment_id = listed["amendments"][0]["id"]
            .as_str()
            .expect("an amendment id")
            .to_string();
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/amendments/{amendment_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/amendments/{amendment_id}"))
                    .json(&json!({ "expected_version": 1, "step": "withdraw" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A reasonable adjustment and a change to it.
        refused_then_accepted(db, "POST /api/patients/{id}/adjustments", || async {
            let r = server
                .post(&format!("/api/patients/{id}/adjustments"))
                .json(&json!({ "code": "large-print", "reason": "they asked" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/adjustments"))
            .await
            .json::<Value>();
        let adjustment_id = listed["adjustments"][0]["id"]
            .as_str()
            .expect("an adjustment id")
            .to_string();
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/adjustments/{adjustment_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/adjustments/{adjustment_id}"))
                    .json(&json!({ "expected_version": 1, "action": "end",
                        "reason": "no longer needed" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // An assessment under a versioned form (WL-3).
        refused_then_accepted(db, "POST /api/patients/{id}/assessments", || async {
            let r = server
                .post(&format!("/api/patients/{id}/assessments"))
                .json(&json!({ "assessment": { "form": "skin-check", "form_version": 1, "answers": [
                    { "question": "intact", "value": true },
                    { "question": "redness", "value": false }
                ] } }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        let assessment_id = server
            .get(&format!("/api/patients/{id}/assessments"))
            .await
            .json::<Value>()["assessments"][0]["id"]
            .as_str()
            .expect("an assessment id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/assessments/{assessment_id}/entered-in-error",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/assessments/{assessment_id}/entered-in-error"))
                    .json(&json!({ "expected_version": 1, "reason": "wrong patient" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A result, a correction and a sign-off of the corrected version (WL-1).
        let result = json!({ "test": "Serum sodium", "value": "131", "unit": "mmol/L",
            "status": "final", "issued": "2026-11-09T09:00:00Z" });
        refused_then_accepted(db, "POST /api/patients/{id}/results", || async {
            let r = server
                .post(&format!("/api/patients/{id}/results"))
                .json(&json!({ "result": result }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/results"))
            .await
            .json::<Value>();
        let result_id = listed["results"][0]["current"]["id"]
            .as_str()
            .expect("a result id")
            .to_string();
        let mut corrected = result.clone();
        corrected["status"] = json!("corrected");
        refused_then_accepted(db, "PUT /api/patients/{id}/results/{result_id}", || async {
            let r = server
                .put(&format!("/api/patients/{id}/results/{result_id}"))
                .json(&json!({ "result": corrected, "expected_version": 1, "reason": "recalibrated" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/results/{result_id}/sign-off",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/results/{result_id}/sign-off"))
                    .json(&json!({ "version": 2 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A death report and a step on it.
        refused_then_accepted(db, "POST /api/patients/{id}/death/assertions", || async {
            let r = server
                .post(&format!("/api/patients/{id}/death/assertions"))
                .json(&json!({ "source": "hospital",
                    "occurred": { "kind": "known", "at": "2026-11-01" },
                    "reason": "the ward telephoned" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let listed = server
            .get(&format!("/api/patients/{id}/death/assertions"))
            .await
            .json::<Value>();
        let assertion_id = listed["assertions"][0]["id"]
            .as_str()
            .expect("an assertion id")
            .to_string();
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/death/assertions/{assertion_id}",
            || async {
                let r = server
                    .put(&format!(
                        "/api/patients/{id}/death/assertions/{assertion_id}"
                    ))
                    .json(&json!({ "expected_version": 1, "to": "withdrawn-in-error",
                        "reason": "the wrong record" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // The hazard register: raise a hazard, then record a control on it (a control needs no officer
        // role, so it works with login off; a retirement is refused without the role, by design).
        refused_then_accepted(db, "POST /api/hazards", || async {
            let r = server
                .post("/api/hazards")
                .json(&json!({ "title": "audit refusal", "severity": 2, "likelihood": 2 }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let hazards = server.get("/api/hazards").await.json::<Value>();
        let hazard_id = hazards["hazards"][0]["id"]
            .as_str()
            .expect("a hazard id")
            .to_string();
        refused_then_accepted(db, "PUT /api/hazards/{hazard_id}", || async {
            let r = server
                .put(&format!("/api/hazards/{hazard_id}"))
                .json(&json!({ "expected_version": 1, "event": "control", "text": "a check" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // Photo put and withdraw.
        let png = HeaderValue::from_static("image/png");
        let ct = HeaderName::from_static("content-type");
        refused_then_accepted(db, "PUT /api/patients/{id}/photo", || async {
            let r = server
                .put(&format!("/api/patients/{id}/photo?expected_version=0"))
                .add_header(ct.clone(), png.clone())
                .bytes(PNG.to_vec().into())
                .await;
            (r.status_code(), r.text())
        })
        .await;
        refused_then_accepted(db, "POST /api/patients/{id}/photo/withdraw", || async {
            let r = server
                .post(&format!(
                    "/api/patients/{id}/photo/withdraw?expected_version=1"
                ))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // Consent create and update.
        let consent = json!({ "kind": "general", "status": "active",
            "provisions": [{ "effect": "permit", "purposes": ["treatment"] }] });
        refused_then_accepted(db, "POST /api/patients/{id}/consents", || async {
            let r = server
                .post(&format!("/api/patients/{id}/consents"))
                .json(&json!({ "consent": consent }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let consents = server
            .get(&format!("/api/patients/{id}/consents"))
            .await
            .json::<Value>();
        let consent_id = consents["consents"][0]["id"]
            .as_str()
            .expect("a consent id")
            .to_string();
        let inactive = json!({ "kind": "general", "status": "inactive",
            "provisions": [{ "effect": "permit", "purposes": ["treatment"] }] });
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/consents/{consent_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/consents/{consent_id}"))
                    .json(&json!({ "consent": inactive, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Refusal of treatment create and update (RF-5).
        let refusal = json!({ "kind": "spoken-now", "treatment": "blood products", "if_life_at_risk": "not-stated",
            "form": { "written": "no", "signed": "no", "witnessed": "no", "seen": "not-seen" },
            "said_by": "patient", "identity": "certain", "state": "stands" });
        refused_then_accepted(db, "POST /api/patients/{id}/treatment-refusals", || async {
            let r = server
                .post(&format!("/api/patients/{id}/treatment-refusals"))
                .json(&json!({ "refusal": refusal }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let refusals = server
            .get(&format!("/api/patients/{id}/treatment-refusals"))
            .await
            .json::<Value>();
        let refusal_id = refusals["refusals"][0]["id"]
            .as_str()
            .expect("a refusal id")
            .to_string();
        let doubted = json!({ "kind": "spoken-now", "treatment": "blood products", "if_life_at_risk": "not-stated",
            "form": { "written": "no", "signed": "no", "witnessed": "no", "seen": "not-seen" },
            "said_by": "patient", "identity": "certain", "state": "doubted", "doubt": "said while in pain" });
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/treatment-refusals/{refusal_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/treatment-refusals/{refusal_id}"))
                    .json(&json!({ "refusal": doubted, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A judgement of whether a person can decide, and marking it entered in error (RF-8).
        let judgement = json!({ "about": "whether to accept blood", "at": "2026-01-01T10:00:00Z",
            "conscious": "yes", "communicates": "speaks", "decides": "can", "because": "explained it back", "by": "Dr A" });
        refused_then_accepted(db, "POST /api/patients/{id}/decision-ability", || async {
            let r = server
                .post(&format!("/api/patients/{id}/decision-ability"))
                .json(&json!({ "judgement": judgement }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let judgements = server
            .get(&format!("/api/patients/{id}/decision-ability"))
            .await
            .json::<Value>();
        let judgement_id = judgements["judgements"][0]["id"]
            .as_str()
            .expect("a judgement id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/decision-ability/{judgement_id}/entered-in-error",
            || async {
                let r = server
                    .post(&format!(
                        "/api/patients/{id}/decision-ability/{judgement_id}/entered-in-error"
                    ))
                    .json(&json!({ "expected_version": 1, "reason": "wrong patient" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Asking now, and marking it entered in error (RF-10).
        let asked = json!({ "offered": "admission", "explained": { "risks": "yes", "benefits": "yes", "alternatives": "not-known" },
            "refused": "to stay", "told_may_change_mind": "yes", "in_private": "yes", "written": "no", "signed": "no",
            "witnessed": "no", "at": "2026-01-01T10:00:00Z", "by": "Dr A" });
        refused_then_accepted(db, "POST /api/patients/{id}/asking-now", || async {
            let r = server
                .post(&format!("/api/patients/{id}/asking-now"))
                .json(&json!({ "asked": asked }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let asked_list = server
            .get(&format!("/api/patients/{id}/asking-now"))
            .await
            .json::<Value>();
        let record_id = asked_list["records"][0]["id"]
            .as_str()
            .expect("a record id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/asking-now/{record_id}/entered-in-error",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/asking-now/{record_id}/entered-in-error"))
                    .json(&json!({ "expected_version": 1, "reason": "wrong patient" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A declined refusal of disclosure, and marking it entered in error (DR-10). The consent above was withdrawn, so a
        // refusal of its own is recorded first.
        let refusing = server
            .post(&format!("/api/patients/{id}/consents"))
            .json(&json!({ "consent": { "kind": "general", "status": "active",
                "provisions": [{ "effect": "deny", "purposes": ["research"] }] } }))
            .await;
        assert_eq!(refusing.status_code(), StatusCode::CREATED, "{}", refusing.text());
        let refusing_id = refusing.json::<Value>()["id"].as_str().unwrap().to_string();
        let declined = json!({ "by": "Dr F, Caldicott guardian", "ground": "law", "because": "a court order",
            "told_at": "2026-01-01T10:00:00Z", "told_how": "in person", "complain_to": "the privacy officer" });
        refused_then_accepted(db, "POST /api/patients/{id}/declined-refusals", || async {
            let r = server
                .post(&format!("/api/patients/{id}/declined-refusals"))
                .json(&json!({ "consent_id": refusing_id, "declined": declined }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let declines = server
            .get(&format!("/api/patients/{id}/declined-refusals"))
            .await
            .json::<Value>();
        let decline_id = declines["declines"][0]["id"]
            .as_str()
            .expect("a decline id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/declined-refusals/{decline_id}/entered-in-error"))
                    .json(&json!({ "expected_version": 1, "reason": "wrong consent" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // A disclosure outside, the patient told later, and one marked entered in error (OM-4).
        let withheld = json!({ "what": "the March discharge summary", "to": "the police", "why": "a serious crime",
            "basis": "public-interest", "compelled": false, "decided_by": "Dr F, Caldicott guardian",
            "disclosed_at": "2026-01-01T10:00:00Z", "told": "not-yet",
            "not_told_because": "it would prejudice the investigation", "review_on": "2026-06-01" });
        refused_then_accepted(db, "POST /api/patients/{id}/disclosures", || async {
            let r = server
                .post(&format!("/api/patients/{id}/disclosures"))
                .json(&json!({ "disclosure": withheld }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let disclosures = server
            .get(&format!("/api/patients/{id}/disclosures"))
            .await
            .json::<Value>();
        let disclosure_id = disclosures["disclosures"][0]["id"]
            .as_str()
            .expect("a disclosure id")
            .to_string();
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/disclosures/{disclosure_id}/told",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/disclosures/{disclosure_id}/told"))
                    .json(&json!({ "expected_version": 1, "told_at": "2026-06-01T09:00:00Z" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;
        refused_then_accepted(
            db,
            "POST /api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
            || async {
                let r = server
                    .post(&format!("/api/patients/{id}/disclosures/{disclosure_id}/entered-in-error"))
                    .json(&json!({ "expected_version": 2, "reason": "wrong patient" }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // An implant, and a change to it (OM-8).
        let implant = json!({ "device": "hip prosthesis", "site": "left hip", "implanted_on": "2020-05-01",
            "mri": "safe", "source": "operation note" });
        refused_then_accepted(db, "POST /api/patients/{id}/implants", || async {
            let r = server
                .post(&format!("/api/patients/{id}/implants"))
                .json(&json!({ "implant": implant }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let implants = server
            .get(&format!("/api/patients/{id}/implants"))
            .await
            .json::<Value>();
        let implant_id = implants["implants"][0]["id"]
            .as_str()
            .expect("an implant id")
            .to_string();
        refused_then_accepted(db, "PUT /api/patients/{id}/implants/{implant_id}", || async {
            let r = server
                .put(&format!("/api/patients/{id}/implants/{implant_id}"))
                .json(&json!({ "implant": implant, "expected_version": 1, "reason": "checked" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // Who speaks, and a change to it (RF-9).
        let speaker = json!({ "role": "relative", "name": "their sister", "views": [] });
        refused_then_accepted(db, "POST /api/patients/{id}/speakers", || async {
            let r = server
                .post(&format!("/api/patients/{id}/speakers"))
                .json(&json!({ "speaker": speaker }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let speakers = server
            .get(&format!("/api/patients/{id}/speakers"))
            .await
            .json::<Value>();
        let speaker_id = speakers["speakers"][0]["id"]
            .as_str()
            .expect("a speaker id")
            .to_string();
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/speakers/{speaker_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/speakers/{speaker_id}"))
                    .json(&json!({ "speaker": { "role": "relative", "name": "their sister",
                        "views": [{ "about": "blood", "says": "refuses" }] }, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Relationship create and update.
        let rel = json!({ "subject": "nurse-1", "kind": "care-team", "status": "active" });
        refused_then_accepted(db, "POST /api/patients/{id}/relationships", || async {
            let r = server
                .post(&format!("/api/patients/{id}/relationships"))
                .json(&json!({ "relationship": rel }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        let rels = server
            .get(&format!("/api/patients/{id}/relationships"))
            .await
            .json::<Value>();
        let rel_id = rels["relationships"][0]["id"]
            .as_str()
            .expect("a relationship id")
            .to_string();
        let ended_rel = json!({ "subject": "nurse-1", "kind": "care-team", "status": "ended" });
        refused_then_accepted(
            db,
            "PUT /api/patients/{id}/relationships/{relationship_id}",
            || async {
                let r = server
                    .put(&format!("/api/patients/{id}/relationships/{rel_id}"))
                    .json(&json!({ "relationship": ended_rel, "expected_version": 1 }))
                    .await;
                (r.status_code(), r.text())
            },
        )
        .await;

        // Merge, then unmerge. The two patients are different people, so merge is refused as a
        // proposal only if the matcher says no; use two records of one person.
        let twin_family = tag("audtwin");
        let twin = patient(&twin_family);
        let mut twin_ids = Vec::new();
        for override_reason in [None, Some("same person, second record for the test")] {
            let mut body = json!({ "patient": twin });
            if let Some(r) = override_reason {
                body["override_reason"] = json!(r);
            }
            let made = server.post("/api/patients").json(&body).await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            twin_ids.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (target, source) = (twin_ids[0].clone(), twin_ids[1].clone());
        refused_then_accepted(db, "POST /api/patients/{id}/merge", || async {
            let r = server
                .post(&format!("/api/patients/{target}/merge"))
                .json(&json!({ "source": source, "reason": "same person" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;
        refused_then_accepted(db, "POST /api/patients/{id}/unmerge", || async {
            let r = server
                .post(&format!("/api/patients/{target}/unmerge"))
                .json(&json!({ "source": source, "reason": "mistake" }))
                .await;
            (r.status_code(), r.text())
        })
        .await;

        // RV-70: a refusal whose audit row cannot be written is still a refusal, and is counted as one without a row.
        // With login off nobody is the patient or their proxy, so the patient's access log is refused.
        let counted = electronic_patient_record::metrics::UNAUDITED_REFUSALS.get();
        sql(db, "UPDATE epr_test_audit_switch SET fail = true").await;
        let log = server.get(&format!("/api/me/patients/{id}/access-log")).await;
        sql(db, "UPDATE epr_test_audit_switch SET fail = false").await;
        assert_eq!(log.status_code(), StatusCode::FORBIDDEN, "{}", log.text());
        assert!(
            electronic_patient_record::metrics::UNAUDITED_REFUSALS.get() > counted,
            "the refusal with no audit row was not counted"
        );

        uninstall(db).await;

        let mut driven = DRIVEN.lock().unwrap().clone();
        driven.sort();
        let mut covered: Vec<String> = LOGIN_OFF.iter().map(ToString::to_string).collect();
        covered.sort();
        assert_eq!(
            driven, covered,
            "LOGIN_OFF must list exactly what this test drives"
        );
    })
    .await;
}

/// Census (database-free): every route in the policy table that is not a GET is driven by this file or
/// by `http_audit_refusal_roles.rs`, or is a read. A new write route therefore fails here until it is given an
/// audit-failure test and listed in `audit_switch::LOGIN_OFF` or `LOGIN_ON`.
#[test]
fn every_write_route_is_covered_or_listed_as_a_gap() {
    let mut writes: Vec<String> = electronic_patient_record::routes::TABLE
        .iter()
        .filter(|(method, ..)| *method != "GET")
        .map(|(method, template, ..)| format!("{method} {template}"))
        .filter(|r| !NOT_A_WRITE.contains(&r.as_str()))
        .collect();
    writes.sort();
    let mut known: Vec<String> = LOGIN_OFF
        .iter()
        .chain(LOGIN_ON.iter())
        .map(ToString::to_string)
        .collect();
    known.sort();
    assert_eq!(
        writes, known,
        "a write route was added or removed: give it an audit-failure test and list it in tests/audit_switch/mod.rs"
    );
}

//! DB-gated, through the real router with login **on** (CA-3, second slice): the referral routes and who
//! may take which step. The app is booted with its own settings, so this file runs inside `main.rs`.
//!
//! Covered: a clinician sends a referral; the sender cannot answer it (422); another clinician accepts;
//! a stale version is a 409; a cancellation is only a request, needs a note, and only the other subject
//! confirms it; nothing follows an end state; the history lists every step; a receptionist is refused
//! (403); a referral id under another patient is a 404; the patient reads their own list; the audit rows
//! name ids, states and roles but never the reason, the question or a note.
//! Not covered: a recipient proved to be the named team (the service has no such model, OQ-PC2 assumed),
//! the redirect that creates a linked referral (not built), break-the-glass reads, and consent refusals.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_referrals:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};
use sqlx::Row;

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

const REASON: &str = "Secret-reason-xylophone";
const QUESTION: &str = "Secret-question-zeppelin";
const NOTE: &str = "Secret-note-marmalade";

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn who_may_take_which_step() {
    let idp = TestIdp::start().await;
    let roles = ["clinical-admin", "clinician", "patient", "receptionist"];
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
    const SENDER: &str = "0c4f1e2a-0000-4000-8000-0000000000a1";
    const RECIPIENT: &str = "0c4f1e2a-0000-4000-8000-0000000000a2";
    const PATIENT: &str = "0c4f1e2a-0000-4000-8000-0000000000a3";
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000a0");
    let sender = token("clinician", SENDER);
    let recipient = token("clinician", RECIPIENT);
    let patient = token("patient", PATIENT);
    let receptionist = token("receptionist", "0c4f1e2a-0000-4000-8000-0000000000a4");

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let (ah, av) = bearer(&admin);
        let (sh, sv) = bearer(&sender);
        let (rh, rv) = bearer(&recipient);
        let (ph, pv) = bearer(&patient);
        let (xh, xv) = bearer(&receptionist);
        let purpose = HeaderName::from_static("x-purpose-of-use");
        let access = HeaderValue::from_static("patient-access");

        let mut ids = Vec::new();
        for label in ["referral", "other"] {
            let family = format!("{label}{}", nanos());
            let made = server
                .post("/api/patients")
                .add_header(ah.clone(), av.clone())
                .json(&json!({ "patient": {
                    "names": [{ "family": family, "given": [family] }],
                    "birth_date": dob() } }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            ids.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (pid, other) = (ids[0].clone(), ids[1].clone());
        for (sub, kind) in [
            (SENDER, "care-team"),
            (RECIPIENT, "care-team"),
            (PATIENT, "self"),
        ] {
            let r = server
                .post(&format!("/api/patients/{pid}/relationships"))
                .add_header(ah.clone(), av.clone())
                .json(&json!({
                    "relationship": { "subject": sub, "kind": kind, "status": "active" },
                    "reason": "test"
                }))
                .await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        }
        let base = format!("/api/patients/{pid}/referrals");

        // CA-9: one typed later says when it was made; a time not yet come, or with no offset, sends nothing.
        for at in ["2999-01-01T00:00:00Z", "2026-12-13T21:15:00"] {
            let r = server
                .post(&base)
                .add_header(sh.clone(), sv.clone())
                .json(&json!({ "referral": {
                    "recipient": "Cardiology outpatients", "reason": REASON,
                    "question": QUESTION, "priority": "urgent",
                    "late_entry": { "occurred_at": at, "source": "downtime" } } }))
                .await;
            assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{at}: {}", r.text());
            assert!(r.text().contains("late_entry.occurred_at"), "{}", r.text());
        }
        // The sender sends it.
        let sent = server
            .post(&base)
            .add_header(sh.clone(), sv.clone())
            .json(&json!({ "referral": {
                "recipient": "Cardiology outpatients", "reason": REASON,
                "question": QUESTION, "priority": "urgent",
                "late_entry": { "occurred_at": "2026-12-13T22:15:00+01:00", "source": "downtime" } } }))
            .await;
        assert_eq!(sent.status_code(), StatusCode::CREATED, "{}", sent.text());
        let sent: Value = sent.json();
        let late = json!({ "occurred_at": "2026-12-13T21:15:00.000000Z", "source": "downtime" });
        assert_eq!(sent["referral"]["late_entry"], late, "kept in UTC");
        assert_eq!(sent["state"], "requested");
        assert_eq!(sent["version"], 1);
        // The screen's buttons come from the service: accept from the recipient, cancel from the referrer.
        let next: Vec<(&str, &str)> = sent["next"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| (n["event"].as_str().unwrap(), n["by"].as_str().unwrap()))
            .collect();
        assert!(next.contains(&("accept", "recipient")));
        assert!(next.contains(&("request-cancel", "referrer")));
        let rid = sent["id"].as_str().unwrap().to_string();
        let events = format!("{base}/{rid}/events");
        let step =
            |h: HeaderName, v: HeaderValue, event: &str, version: i32, note: Option<&str>| {
                let (server, events) = (&server, events.clone());
                let body = json!({ "event": event, "expected_version": version, "note": note });
                async move { server.post(&events).add_header(h, v).json(&body).await }
            };

        // The sender cannot answer its own referral.
        let own = step(sh.clone(), sv.clone(), "accept", 1, None).await;
        assert_eq!(
            own.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            own.text()
        );
        // An unknown event is a 422 too.
        let unknown = step(rh.clone(), rv.clone(), "approve", 1, None).await;
        assert_eq!(unknown.status_code(), StatusCode::UNPROCESSABLE_ENTITY);

        // The other clinician accepts.
        let accepted = step(rh.clone(), rv.clone(), "accept", 1, None).await;
        assert_eq!(
            accepted.status_code(),
            StatusCode::OK,
            "{}",
            accepted.text()
        );
        let accepted: Value = accepted.json();
        assert_eq!(
            (accepted["state"].as_str(), accepted["version"].as_i64()),
            (Some("accepted"), Some(2))
        );
        assert_eq!(accepted["last_event"]["role"], "recipient");
        assert_eq!(accepted["referral"]["late_entry"], late, "a step keeps it");
        // A stale version is a 409.
        let stale = step(rh.clone(), rv.clone(), "book", 1, None).await;
        assert_eq!(
            stale.status_code(),
            StatusCode::CONFLICT,
            "{}",
            stale.text()
        );

        // A cancellation is a request, and it needs a note.
        let no_note = step(sh.clone(), sv.clone(), "request-cancel", 2, None).await;
        assert_eq!(no_note.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let asked = step(sh.clone(), sv.clone(), "request-cancel", 2, Some(NOTE)).await;
        assert_eq!(asked.status_code(), StatusCode::OK, "{}", asked.text());
        assert_eq!(asked.json::<Value>()["state"], "cancel-requested");
        // The sender cannot confirm it.
        let self_confirm = step(sh.clone(), sv.clone(), "confirm-cancel", 3, None).await;
        assert_eq!(self_confirm.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let cancelled = step(rh.clone(), rv.clone(), "confirm-cancel", 3, None).await;
        assert_eq!(
            cancelled.status_code(),
            StatusCode::OK,
            "{}",
            cancelled.text()
        );
        let cancelled: Value = cancelled.json();
        assert_eq!(cancelled["state"], "cancelled");
        assert!(
            cancelled["next"].as_array().unwrap().is_empty(),
            "an end state offers no step"
        );
        // Nothing follows an end state.
        let after = step(rh.clone(), rv.clone(), "accept", 4, None).await;
        assert_eq!(after.status_code(), StatusCode::UNPROCESSABLE_ENTITY);

        // The history lists every step, oldest first.
        let history = server
            .get(&format!("{base}/{rid}"))
            .add_header(sh.clone(), sv.clone())
            .await;
        assert_eq!(history.status_code(), StatusCode::OK, "{}", history.text());
        let states: Vec<String> = history.json::<Value>()["versions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["state"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            states,
            ["requested", "accepted", "cancel-requested", "cancelled"]
        );

        // The patient reads their own list; a receptionist is refused; another patient's id is a miss.
        let own_list = server
            .get(&base)
            .add_header(ph.clone(), pv.clone())
            .add_header(purpose.clone(), access.clone())
            .await;
        assert_eq!(
            own_list.status_code(),
            StatusCode::OK,
            "{}",
            own_list.text()
        );
        assert_eq!(
            own_list.json::<Value>()["referrals"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let refused = server.get(&base).add_header(xh.clone(), xv.clone()).await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN);
        let wrong = server
            .get(&format!("/api/patients/{other}/referrals/{rid}"))
            .add_header(ah.clone(), av.clone())
            .await;
        assert_ne!(
            wrong.status_code(),
            StatusCode::OK,
            "another patient's referral must not be disclosed"
        );
        let wrong_step = server
            .post(&format!("/api/patients/{other}/referrals/{rid}/events"))
            .add_header(rh.clone(), rv.clone())
            .json(&json!({ "event": "accept", "expected_version": 4 }))
            .await;
        assert_ne!(wrong_step.status_code(), StatusCode::OK);

        // The audit rows name ids, states and roles, never the substance.
        let rows = sqlx::query(
            "SELECT detail::text AS d FROM audit_events_all WHERE resource_ref = 'Referral'",
        )
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        assert!(
            rows.len() >= 8,
            "every send, step, refusal and read is audited"
        );
        for row in rows {
            let d: String = row.try_get("d").unwrap();
            for secret in [REASON, QUESTION, NOTE] {
                assert!(
                    !d.contains(secret),
                    "an audit row carried clinical text: {d}"
                );
            }
        }
    })
    .await;
}

/// XP-15: a deployment's own reasons, as long a list as it likes. One is required; its words reach the care team and the
/// patient, and not a proxy, someone in an emergency with no relationship, an audit row or a task.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_deployments_own_reasons_reach_the_care_team_and_the_patient_and_nobody_else() {
    const WORDS: &str = "Scared of treatment, quokka";
    let idp = TestIdp::start().await;
    let map: Value = ["clinical-admin", "clinician", "patient", "proxy"]
        .iter()
        .map(|r| ((*r).to_string(), json!({ "role": [r] })))
        .collect();
    let dir = std::env::temp_dir().join(format!("epr-reasons-{}", nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("reasons.toml");
    let mut list = format!(
        "[[reason]]\ncode = \"unknown\"\nwords = \"Unknown\"\n[[reason]]\ncode = \"scared\"\nwords = \"{WORDS}\"\n"
    );
    for i in 0..300 {
        list.push_str(&format!(
            "[[reason]]\ncode = \"r-{i}\"\nwords = \"Reason {i}\"\n"
        ));
    }
    std::fs::write(&file, list).unwrap();
    let file = file.to_str().unwrap().to_string();
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let role_map = map.to_string();
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", &db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &role_map),
        ("EPR_MISSED_REASONS_FILE", &file),
    ];
    let token = |role: &str, sub: &str| {
        bearer(&idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        }))
    };
    const DOCTOR: &str = "0c4f1e2a-0000-4000-8000-0000000000e1";
    const CLINIC: &str = "0c4f1e2a-0000-4000-8000-0000000000e2";
    const SELF: &str = "0c4f1e2a-0000-4000-8000-0000000000e3";
    const PROXY: &str = "0c4f1e2a-0000-4000-8000-0000000000e4";
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000e0");
    let (doctor, clinic, own) = (
        token("clinician", DOCTOR),
        token("clinician", CLINIC),
        token("patient", SELF),
    );
    let (proxy, stranger) = (
        token("proxy", PROXY),
        token("clinician", "0c4f1e2a-0000-4000-8000-0000000000e5"),
    );
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let family = format!("missed{}", nanos());
        let made = server
            .post("/api/patients")
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "patient": { "names": [{ "family": family, "given": [family] }], "birth_date": dob() },
                           "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        for (subject, kind) in [(DOCTOR, "care-team"), (CLINIC, "care-team"), (SELF, "self")] {
            let rel = server
                .post(&format!("/api/patients/{pid}/relationships"))
                .add_header(admin.0.clone(), admin.1.clone())
                .json(&json!({ "relationship": { "subject": subject, "kind": kind, "status": "active" }, "reason": "test" }))
                .await;
            assert_eq!(rel.status_code(), StatusCode::CREATED, "{}", rel.text());
        }
        let expires = i64::try_from(nanos() / 1_000_000_000).unwrap() + 3600;
        let rel = server
            .post(&format!("/api/patients/{pid}/relationships"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "relationship": { "subject": PROXY, "kind": "proxy", "status": "active",
                "proxy": { "basis": "patient-request", "scopes": ["identity"], "expires_at": expires } },
                "reason": "test" }))
            .await;
        assert_eq!(rel.status_code(), StatusCode::CREATED, "{}", rel.text());
        let glass = server
            .post(&format!("/api/patients/{pid}/break-glass"))
            .add_header(stranger.0.clone(), stranger.1.clone())
            .json(&json!({ "reason": "collapsed", "emergency": { "threat": "life", "time_to_harm": "minutes", "can_be_asked": "no" } }))
            .await;
        assert_eq!(glass.status_code(), StatusCode::CREATED, "{}", glass.text());
        let base = format!("/api/patients/{pid}/referrals");
        let sent = server
            .post(&base)
            .add_header(doctor.0.clone(), doctor.1.clone())
            .json(&json!({ "referral": { "recipient": "Clinic", "reason": "r", "question": "q", "priority": "routine" } }))
            .await;
        assert_eq!(sent.status_code(), StatusCode::CREATED, "{}", sent.text());
        let rid = sent.json::<Value>()["id"].as_str().unwrap().to_string();
        let step = async |event: &str, version: i32, reason: Value| {
            let r = server
                .post(&format!("{base}/{rid}/events"))
                .add_header(clinic.0.clone(), clinic.1.clone())
                .json(&json!({ "event": event, "expected_version": version, "reason": reason }))
                .await;
            (r.status_code(), r.text())
        };
        assert_eq!(step("accept", 1, Value::Null).await.0, StatusCode::OK);
        let (status, text) = step("book", 2, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let booked: Value = serde_json::from_str(&text).unwrap();
        let next = booked["next"].as_array().unwrap();
        let offered = next.iter().find(|n| n["event"] == "record-no-show").unwrap();
        assert_eq!(offered["reasons"].as_array().unwrap().len(), 302);
        assert_eq!(offered["reasons"][1], json!({ "code": "scared", "words": WORDS }));
        assert!(next.iter().all(|n| n["event"] == "record-no-show" || n.get("reasons").is_none()));
        // Required; and the built-in list is not in force.
        for reason in [Value::Null, json!(""), json!("not-brought")] {
            let (status, text) = step("record-no-show", 3, reason).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{text}");
        }
        let (status, text) = step("record-no-show", 3, json!("scared")).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert!(text.contains(WORDS));
        let missed: Value = serde_json::from_str(&text).unwrap();
        let past = format!("{base}/as-at?time={}", missed["recorded_at"].as_str().unwrap());

        let read = async |who: &(HeaderName, HeaderValue), purpose: &'static str, url: String| {
            let r = server
                .get(&url)
                .add_header(who.0.clone(), who.1.clone())
                .add_header(
                    HeaderName::from_static("x-purpose-of-use"),
                    HeaderValue::from_static(purpose),
                )
                .await;
            assert_eq!(r.status_code(), StatusCode::OK, "{url}: {}", r.text());
            r.text()
        };
        // The past read hides it from the same readers.
        for url in [base.clone(), format!("{base}/{rid}"), past] {
            let seen = read(&doctor, "treatment", url.clone()).await;
            assert!(seen.contains("\"code\":\"scared\""), "{seen}");
            let theirs = read(&own, "patient-access", url.clone()).await;
            assert!(theirs.contains("\"code\":\"scared\""), "their own: {theirs}");
            // A proxy reads no referral: there is no such scope.
            let refused = server
                .get(&url)
                .add_header(proxy.0.clone(), proxy.1.clone())
                .add_header(
                    HeaderName::from_static("x-purpose-of-use"),
                    HeaderValue::from_static("patient-access"),
                )
                .await;
            assert_eq!(refused.status_code(), StatusCode::FORBIDDEN, "{}", refused.text());
            // The list on offer is the same for everyone; what was recorded is not there.
            let emergency = read(&stranger, "treatment", url).await;
            assert!(
                emergency.contains("no-show") && !emergency.contains("\"missed\":{"),
                "in an emergency: {emergency}"
            );
        }
        let rows = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1")
            .bind(format!("Patient/{pid}"))
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert!(rows.len() > 5);
        for row in rows {
            let d: Option<String> = row.try_get("d").unwrap();
            if let Some(d) = d {
                assert!(!d.contains("scared") && !d.contains("quokka"), "{d}");
            }
        }
    })
    .await;
    std::fs::remove_dir_all(&dir).unwrap();
}

/// CQ-76 (H-020): a merge hides no referral. One made on a record that is now merged into another is on the surviving
/// chart, with its history, its next step and its suspicion; what is written there goes on the referral's own record, so an
/// unmerge leaves the two charts as if each had been used alone. From any other chart it is still a miss.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_referral_follows_a_merge_and_goes_back_with_an_unmerge() {
    use electronic_patient_record::referral::{Actor, Event};
    use electronic_patient_record::{links, referrals_store};
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let person = json!({ "names": [{ "family": format!("Mergedreferral{}", nanos()), "given": ["R"] }], "birth_date": dob() });
        let mut people = Vec::new();
        for _ in 0..3 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "referral merge test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, gone, other) = (&people[0], &people[1], &people[2]);
        let send = async |patient: &str, recipient: &str, replaces: Option<&str>| {
            let mut referral = json!({ "recipient": recipient, "reason": "r", "question": "q", "priority": "urgent" });
            if let Some(old) = replaces {
                referral["replaces"] = json!(old);
            }
            server
                .post(&format!("/api/patients/{patient}/referrals"))
                .json(&json!({ "referral": referral }))
                .await
        };
        let sent = async |patient: &str, recipient: &str| {
            let r = send(patient, recipient, None).await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
            r.json::<Value>()["id"].as_str().unwrap().to_string()
        };
        let on = async |patient: &str| -> Vec<(String, String)> {
            let r = server.get(&format!("/api/patients/{patient}/referrals")).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            let mut found: Vec<_> = r.json::<Value>()["referrals"].as_array().unwrap().iter()
                .map(|r| (r["id"].as_str().unwrap().to_string(), r["patient_id"].as_str().unwrap().to_string()))
                .collect();
            found.sort();
            found
        };
        let own = sent(kept, "Own clinic").await;
        let theirs = sent(gone, "Their clinic").await;
        let redirected = sent(gone, "Wrong clinic").await;
        let sorted = |mut v: Vec<(String, String)>| { v.sort(); v };
        let of = |id: &str, patient: &str| (id.to_string(), patient.to_string());
        assert_eq!(on(kept).await, [of(&own, kept)], "apart");

        links::merge(&ctx.pool(), kept, gone, "admin", "same person").await.expect("merge");
        // All three are on the surviving chart, each naming the record it was made on; the old chart has its own only.
        assert_eq!(on(kept).await, sorted(vec![of(&own, kept), of(&theirs, gone), of(&redirected, gone)]));
        assert_eq!(on(gone).await, sorted(vec![of(&theirs, gone), of(&redirected, gone)]));
        assert!(on(other).await.is_empty());

        // Its history and its next step, from the surviving chart and from no other.
        let at = |patient: &str, rest: &str| format!("/api/patients/{patient}/referrals/{theirs}{rest}");
        let step = json!({ "event": "request-cancel", "expected_version": 1, "note": "sent twice" });
        let suspicion = json!({
            "condition": "Suspected heart failure", "point_of_suspicion": "2026-11-09T09:30:00Z",
            "source": "clinician", "by": "Dr Gwen Hughes", "patient_told": "not-told",
            "grounds": { "kind": "criterion", "detail": "breathless" },
            "pathway": "suspected-cancer-wales", "pathway_version": 1
        });
        assert_eq!(server.get(&at(other, "")).await.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(server.post(&at(other, "/events")).json(&step).await.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(server.get(&at(other, "/suspicion")).await.status_code(), StatusCode::NOT_FOUND);
        let r = server.post(&at(other, "/suspicion")).json(&json!({ "suspicion": suspicion })).await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND, "{}", r.text());
        let r = server.post(&at(kept, "/events")).json(&step).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["patient_id"], json!(gone), "a step goes on the referral's own record");
        let r = server.get(&at(kept, "")).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["versions"].as_array().unwrap().len(), 2);

        // Its suspicion: raised, amended, ended and reopened from the surviving chart, and kept with the referral.
        let r = server.post(&at(kept, "/suspicion")).json(&json!({ "suspicion": suspicion })).await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        assert_eq!(r.json::<Value>()["patient_id"], json!(gone));
        let mut earlier = suspicion.clone();
        earlier["point_of_suspicion"] = json!("2026-11-02T09:30:00Z");
        let r = server
            .put(&at(kept, "/suspicion"))
            .json(&json!({ "suspicion": earlier, "expected_version": 1, "reason": "seen a week before" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["patient_id"], json!(gone));
        let r = server
            .post(&at(kept, "/suspicion/outcome"))
            .json(&json!({ "outcome": { "kind": "ruled-out", "by": "Dr Owen", "detail": "normal echocardiogram" }, "expected_version": 2 }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let r = server
            .post(&at(kept, "/suspicion/outcome/entered-in-error"))
            .json(&json!({ "seq": 1, "reason": "wrong patient's echo" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["open"], json!(true));
        for table in ["referral_suspicion_versions", "referral_suspicion_outcomes", "referral_suspicion_outcome_errors"] {
            let owners: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT DISTINCT patient_id::text FROM {table} WHERE referral_id = $1::uuid"
            )))
            .bind(&theirs)
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
            assert_eq!(owners, [gone.as_str()], "{table}");
        }

        // A redirected referral of the old record can be replaced from the surviving chart, and from no other.
        referrals_store::advance(
            &ctx.pool(),
            &redirected,
            1,
            referrals_store::Step {
                actor: Actor::Recipient,
                by: "recipient",
                event: Event::Redirect,
                note: Some("not ours"),
                missed: None,
            },
            jiff::Timestamp::now(),
        )
        .await
        .expect("redirect");
        let r = send(other, "Right clinic", Some(&redirected)).await;
        assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
        let r = send(kept, "Right clinic", Some(&redirected)).await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let replacement = r.json::<Value>()["id"].as_str().unwrap().to_string();

        // Audited as the chart that was opened, naming the record that contributed (AG-6).
        let rows: Vec<Value> = sqlx::query_scalar(
            "SELECT detail FROM audit_events WHERE patient_ref = $1 AND outcome = 0 AND detail->'records' = $2",
        )
        .bind(format!("Patient/{kept}"))
        .bind(json!([gone]))
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        let has = |key: &str| rows.iter().any(|d| d.get(key).is_some());
        for key in ["referrals", "versions", "event", "changed", "ended", "outcome_entered_in_error"] {
            assert!(has(key), "no row with {key}: {rows:?}");
        }

        links::unmerge(&ctx.pool(), kept, gone, "admin", "different people").await.expect("unmerge");
        assert_eq!(on(kept).await, sorted(vec![of(&own, kept), of(&replacement, kept)]));
        assert_eq!(on(gone).await, sorted(vec![of(&theirs, gone), of(&redirected, gone)]));
        assert_eq!(server.get(&at(kept, "")).await.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(server.get(&at(kept, "/suspicion")).await.status_code(), StatusCode::NOT_FOUND);
        let r = server.get(&at(gone, "/suspicion")).await;
        assert_eq!(r.json::<Value>()["current"]["version"], json!(2));
    })
    .await;
}

/// EH-2: which referrals were on the record at a past time, and where each was **then**. One stepped since reads as it did,
/// one sent later is not there, and the merges are those that stood then. Every time here is the database's own.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_referrals_as_at_a_time_are_where_they_were_then() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let person = json!({ "names": [{ "family": format!("Referralsthen{}", nanos()), "given": ["R"] }], "birth_date": dob() });
        let mut people = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "referral route test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>());
        }
        let (kept, gone) = (people[0]["id"].as_str().unwrap(), people[1]["id"].as_str().unwrap());
        let registered = crate::db_clock::now(&ctx.pool()).await;
        let list = format!("/api/patients/{kept}/referrals");
        let then = async |time: &str| {
            let r = server.get(&format!("{list}/as-at?time={time}")).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            r.json::<Value>()
        };
        let send = async |patient: &str, recipient: &str| {
            let r = server
                .post(&format!("/api/patients/{patient}/referrals"))
                .json(&json!({ "referral": { "recipient": recipient, "reason": REASON, "question": QUESTION, "priority": "urgent" } }))
                .await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
            r.json::<Value>()
        };
        let sent = send(kept, "Own clinic").await;
        let id = sent["id"].as_str().unwrap();
        let stepped = server
            .post(&format!("{list}/{id}/events"))
            .json(&json!({ "event": "request-cancel", "expected_version": 1, "note": NOTE }))
            .await;
        assert_eq!(stepped.status_code(), StatusCode::OK, "{}", stepped.text());
        let stepped = stepped.json::<Value>();
        let theirs = send(gone, "Their clinic").await;
        let at = |v: &Value| v["recorded_at"].as_str().unwrap().to_string();

        assert_eq!(then(&registered).await["referrals"], json!([]), "not sent yet");
        let past = then(&at(&sent)).await;
        assert_eq!((&past["basis"], &past["as_at"]), (&json!("reconstruction-of-stored-versions"), &sent["recorded_at"]));
        let all = past["referrals"].as_array().unwrap();
        assert_eq!(all.len(), 1);
        let one = &all[0];
        assert_eq!((&one["version"], &one["state"], &one["last_event"]["event"]), (&json!(1), &json!("requested"), &json!("request")));
        assert_eq!((&one["changed_since"], &one["from_merged_record"]), (&json!(true), &json!(false)));
        assert!(one.get("next").is_none(), "a past referral offers no step: {one}");
        let one = then(&at(&stepped)).await["referrals"][0].clone();
        assert_eq!((&one["version"], &one["state"], &one["changed_since"]), (&json!(2), &json!("cancel-requested"), &json!(false)));

        // One on another record: on this one only while the two were merged.
        let pool = ctx.pool();
        let merge = electronic_patient_record::links::merge(&pool, kept, gone, "admin", "same person").await.expect("merge");
        let apart = electronic_patient_record::links::unmerge(&pool, kept, gone, "admin", "different people").await.expect("unmerge");
        let others = |answer: &Value| -> Vec<Value> {
            answer["referrals"].as_array().unwrap().iter()
                .filter(|r| r["id"] == theirs["id"])
                .map(|r| r["from_merged_record"].clone())
                .collect()
        };
        assert!(others(&then(&at(&theirs)).await).is_empty(), "not merged yet");
        assert_eq!(others(&then(&merge.recorded_at).await), [json!(true)], "merged then");
        assert!(others(&then(&apart.recorded_at).await).is_empty(), "apart again");

        for bad in ["", "?time=2026-01-01", "?time=2999-01-01T00:00:00Z"] {
            let r = server.get(&format!("{list}/as-at{bad}")).await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }
        let r = server
            .get(&format!("/api/patients/00000000-0000-4000-8000-000000000000/referrals/as-at?time={registered}"))
            .await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND);

        // The audit row says which time was asked for, and none of the referral's words.
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT detail::text FROM audit_events WHERE patient_ref = $1 AND detail->>'as_at' = $2",
        )
        .bind(format!("Patient/{kept}"))
        .bind(at(&stepped))
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(rows.len(), 1);
        for secret in [REASON, QUESTION, NOTE, "clinic"] {
            assert!(!rows[0].contains(secret), "{}", rows[0]);
        }
    })
    .await;
}

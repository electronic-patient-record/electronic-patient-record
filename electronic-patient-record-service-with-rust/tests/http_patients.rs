//! DB-gated, through the real router (`controllers::all_routes()`, the route gate and the audit
//! chain, booted by `axa-test` with login off): the shapes of the duplicate refusal and
//! of the FHIR refusals (CQ-16). Not covered here: consent masking of candidates and the
//! break-glass flag (both are in `http_roles.rs`).
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_patients:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};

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

fn patient(family: &str, dob: &str) -> serde_json::Value {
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

/// CQ-53: a read says the latest photo record version, so that a photo can follow a withdrawn one.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_photo_can_be_added_again_after_a_withdrawal_with_the_version_the_read_gives() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let png: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        let body = serde_json::json!({ "patient": patient(&tag("photo"), &dob()) });
        let made = server.post("/api/patients").json(&body).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<serde_json::Value>()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let read = async || {
            let r = server.get(&format!("/api/patients/{id}")).await;
            let v = r.json::<serde_json::Value>();
            (
                v["photo_version"].clone(),
                v["photo_record_version"].clone(),
            )
        };
        let put = async |expected: i64| {
            server
                .put(&format!(
                    "/api/patients/{id}/photo?expected_version={expected}"
                ))
                .bytes(png.to_vec().into())
                .await
                .status_code()
        };
        let none = serde_json::Value::Null;
        assert_eq!(read().await, (none.clone(), none.clone()));
        assert_eq!(put(0).await, StatusCode::OK);
        assert_eq!(read().await, (1.into(), 1.into()));
        let withdrawn = server
            .post(&format!(
                "/api/patients/{id}/photo/withdraw?expected_version=1"
            ))
            .await;
        assert_eq!(
            withdrawn.status_code(),
            StatusCode::OK,
            "{}",
            withdrawn.text()
        );
        assert_eq!(read().await, (none, 2.into()));
        // A writer who has not read since is still refused.
        assert_eq!(put(0).await, StatusCode::CONFLICT);
        assert_eq!(put(2).await, StatusCode::OK);
        assert_eq!(read().await, (3.into(), 3.into()));
    })
    .await;
}

/// The log, kept in memory: sqlx writes each statement it runs.
#[derive(Clone, Default)]
struct Statements(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Statements {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// AD-63: a read asks which version the photo is at, and does not load the photo to learn it.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn reading_a_patient_does_not_load_the_photo() {
    let log = Statements::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let png: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        let body = serde_json::json!({ "patient": patient(&tag("version"), &dob()) });
        let made = server.post("/api/patients").json(&body).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<serde_json::Value>()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let put = server
            .put(&format!("/api/patients/{id}/photo?expected_version=0"))
            .bytes(png.to_vec().into())
            .await;
        assert_eq!(put.status_code(), StatusCode::OK, "{}", put.text());
        log.0.lock().unwrap().clear();
        let read = server.get(&format!("/api/patients/{id}")).await;
        assert_eq!(read.json::<serde_json::Value>()["photo_version"], 1);
        let text = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();
        let photo: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("patient_photo_current"))
            .collect();
        assert!(
            !photo.is_empty(),
            "the photo question was not seen in the log"
        );
        assert!(
            !photo.iter().any(|l| l.contains("content_type, bytes")),
            "a read loaded the photo"
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_likely_duplicate_is_409_with_candidates_and_an_override_needs_a_reason() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("dup");
        let born = dob();
        let body = serde_json::json!({ "patient": patient(&family, &born) });
        let first = server.post("/api/patients").json(&body).await;
        assert_eq!(first.status_code(), StatusCode::CREATED, "{}", first.text());

        let again = server.post("/api/patients").json(&body).await;
        assert_eq!(again.status_code(), StatusCode::CONFLICT);
        let json: serde_json::Value = again.json();
        let candidates = json["candidates"]
            .as_array()
            .expect("candidates in the 409");
        assert!(!candidates.is_empty());
        assert!(candidates[0].get("score").is_some());

        let blank = serde_json::json!({
            "patient": patient(&family, &born), "override_reason": "  "
        });
        let refused = server.post("/api/patients").json(&blank).await;
        assert_eq!(refused.status_code(), StatusCode::CONFLICT);

        let with_reason = serde_json::json!({
            "patient": patient(&family, &born), "override_reason": "twins"
        });
        let ok = server.post("/api/patients").json(&with_reason).await;
        assert_eq!(ok.status_code(), StatusCode::CREATED, "{}", ok.text());
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_search_for_a_birth_date_written_another_way_is_refused_and_never_finds_nobody() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("written");
        let made = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": patient(&family, "1980-03-14"), "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        for unreadable in ["14/03/1980", "19800314", "1980-3-14", "1980-02-30", "14.03.1980"] {
            for (path, name) in [("/api/patients", "birth_date"), ("/fhir/R4/Patient", "birthdate")] {
                let answer = server
                    .get(path)
                    .add_query_param("family", &family)
                    .add_query_param(name, unreadable)
                    .await;
                assert_eq!(answer.status_code(), StatusCode::BAD_REQUEST, "{path} {unreadable}");
                assert!(!answer.text().contains(unreadable), "the value is quoted");
                if path == "/api/patients" {
                    let body: serde_json::Value = answer.json();
                    assert_eq!(body["error_codes"], serde_json::json!(["birth_date_invalid"]));
                    assert_eq!(body["errors"].as_array().unwrap().len(), 1);
                }
            }
        }
        for (written, found) in [("1980-03-14", 1), (" 1980-03-14 ", 1), ("1980", 1), ("1981", 0), ("", 1)] {
            let answer = server
                .get("/api/patients")
                .add_query_param("family", &family)
                .add_query_param("birth_date", written)
                .await;
            assert_eq!(answer.status_code(), StatusCode::OK, "{written:?}");
            let body: serde_json::Value = answer.json();
            assert_eq!(body["results"].as_array().unwrap().len(), found, "{written:?}");
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_whole_birth_date_finds_a_record_that_holds_the_year_and_in_fhir_the_year_has_to_be_asked_for()
 {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("onlyyear");
        let made = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": patient(&family, "1980"), "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let found = async |path: &str, name: &str, typed: &str| {
            let answer = server
                .get(path)
                .add_query_param("family", &family)
                .add_query_param(name, typed)
                .await;
            assert_eq!(answer.status_code(), StatusCode::OK, "{}", answer.text());
            answer.text().contains(&family)
        };
        for (typed, rest, fhir) in [("1980-03-14", true, false), ("1980", true, true), ("1981-03-14", false, false)] {
            assert_eq!(found("/api/patients", "birth_date", typed).await, rest, "{typed}");
            assert_eq!(found("/fhir/R4/Patient", "birthdate", typed).await, fhir, "{typed}");
        }
        // A request cannot ask to leave the less exact ones out: what it does not know is ignored.
        assert!(found("/api/patients?only_as_exact=true", "birth_date", "1980-03-14").await);
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn fhir_refusals_are_operation_outcomes_and_never_carry_candidates() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("fhir");
        let created = server
            .post("/api/patients")
            // Setup, not the thing under test: a long-lived test database can hold a record this one
            // resembles by chance (a birth date repeats), which would answer 409, so the override is given.
            .json(&serde_json::json!({
                "patient": patient(&family, &dob()),
                "override_reason": "test setup; earlier runs may have left a similar record"
            }))
            .await;
        assert_eq!(
            created.status_code(),
            StatusCode::CREATED,
            "{}",
            created.text()
        );
        let id = created.json::<serde_json::Value>()["id"]
            .as_str()
            .expect("id")
            .to_string();

        // The read carries the site's time zone for the banner's age (RC-9): UTC unless `EPR_SITE_TIME_ZONE` is set.
        let view = server.get(&format!("/api/patients/{id}")).await;
        assert_eq!(view.status_code(), StatusCode::OK);
        assert_eq!(view.json::<serde_json::Value>()["site_time_zone"], "UTC");
        assert_eq!(view.json::<serde_json::Value>()["site_time_zone_set"], false);

        // Update without If-Match: 428 OperationOutcome.
        let read = server.get(&format!("/fhir/R4/Patient/{id}")).await;
        assert_eq!(read.status_code(), StatusCode::OK);
        assert_eq!(read.header("etag"), "W/\"1\"");
        let resource: serde_json::Value = read.json();

        // A read is never 304, even holding the current tag (H-105): the tag is the version, and the answer says more
        // (a merge's `link`). It was 304 from `axa`'s stack (0.7) until 2026-12-14. A stale tag is a full 200 too.
        let fresh = server
            .get(&format!("/fhir/R4/Patient/{id}"))
            .add_header("if-none-match", "W/\"1\"")
            .await;
        assert_eq!(fresh.status_code(), StatusCode::OK);
        assert_eq!(fresh.header("etag"), "W/\"1\"");
        assert!(!fresh.text().is_empty());
        let older = server
            .get(&format!("/fhir/R4/Patient/{id}"))
            .add_header("if-none-match", "W/\"0\"")
            .await;
        assert_eq!(older.status_code(), StatusCode::OK);
        let put = server
            .put(&format!("/fhir/R4/Patient/{id}"))
            .json(&resource)
            .await;
        assert_eq!(put.status_code(), StatusCode::PRECONDITION_REQUIRED);
        assert_eq!(
            put.json::<serde_json::Value>()["resourceType"],
            "OperationOutcome"
        );

        // A stale If-Match: 412.
        let stale = server
            .put(&format!("/fhir/R4/Patient/{id}"))
            .add_header(
                HeaderName::from_static("if-match"),
                HeaderValue::from_static("W/\"7\""),
            )
            .json(&resource)
            .await;
        assert_eq!(stale.status_code(), StatusCode::PRECONDITION_FAILED);

        // A search parameter the facade does not read is a 400 naming it, never a silently
        // unfiltered list (IO-1); result-shaping `_count` still passes.
        for url in [
            format!("/fhir/R4/Patient?family={family}&gender=female"),
            format!("/fhir/R4/AllergyIntolerance?patient={id}&category=food"),
            "/fhir/R4/AuditEvent?_id=1".to_string(),
        ] {
            let refused = server.get(&url).await;
            assert_eq!(refused.status_code(), StatusCode::BAD_REQUEST, "{url}");
            let body: serde_json::Value = refused.json();
            assert_eq!(body["resourceType"], "OperationOutcome", "{url}");
            assert!(body.to_string().contains("not supported"), "{url}: {body}");
        }
        // RV-58, H-002: in FHIR a comma means "or". It is refused, not searched for as part of one name, which finds
        // nobody and reads as no such patient.
        for url in [
            format!("/fhir/R4/Patient?family={family},Other"),
            format!("/fhir/R4/Patient?family={family}%2COther"),
            format!("/fhir/R5/Patient?family={family},Other"),
            format!("/fhir/R4/AllergyIntolerance?patient={id},{id}"),
        ] {
            let refused = server.get(&url).await;
            assert_eq!(refused.status_code(), StatusCode::BAD_REQUEST, "{url}: {}", refused.text());
            let body: serde_json::Value = refused.json();
            assert_eq!(body["issue"][0]["code"], "not-supported", "{url}: {body}");
        }
        let counted = server
            .get(&format!("/fhir/R4/Patient?family={family}&_count=5"))
            .await;
        assert_eq!(counted.status_code(), StatusCode::OK);

        // What was entered in error is asked for by name (AG-3): it is not in the plain list, and is in both releases.
        let words = tag("substance");
        let allergy = |status: &str| serde_json::json!({ "substance": words, "status": status });
        let made = server
            .post(&format!("/api/patients/{id}/allergies"))
            .json(&serde_json::json!({ "allergy": allergy("active") }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let allergy_id = made.json::<serde_json::Value>()["id"]
            .as_str()
            .expect("id")
            .to_string();
        let retracted_url = |r: &str| {
            format!("/fhir/{r}/AllergyIntolerance?patient={id}&verification-status=entered-in-error")
        };
        let before = server.get(&retracted_url("R4")).await.text();
        assert!(!before.contains(&allergy_id), "it stands: {before}");
        let mistake = server
            .put(&format!("/api/patients/{id}/allergies/{allergy_id}"))
            .json(&serde_json::json!({
                "allergy": allergy("entered-in-error"), "expected_version": 1, "reason": "wrong patient"
            }))
            .await;
        assert_eq!(mistake.status_code(), StatusCode::OK, "{}", mistake.text());
        for release in ["R4", "R5"] {
            let plain = server
                .get(&format!("/fhir/{release}/AllergyIntolerance?patient={id}"))
                .await
                .text();
            assert!(!plain.contains(&allergy_id), "{release}: {plain}");
            let asked = server.get(&retracted_url(release)).await;
            assert_eq!(asked.status_code(), StatusCode::OK, "{release}: {}", asked.text());
            let body: serde_json::Value = asked.json();
            let sent = &body["entry"][0]["resource"];
            assert_eq!(sent["id"], allergy_id, "{release}: {body}");
            assert_eq!(sent["meta"]["versionId"], "2");
            assert_eq!(
                sent["verificationStatus"]["coding"][0]["code"],
                "entered-in-error"
            );
            assert!(!body.to_string().contains(&words), "{release}: {body}");
            let vitals = server
                .get(&format!(
                    "/fhir/{release}/Observation?patient={id}&status=entered-in-error"
                ))
                .await;
            assert_eq!(vitals.status_code(), StatusCode::OK, "{}", vitals.text());
        }
        let other = server
            .get(&format!(
                "/fhir/R4/AllergyIntolerance?patient={id}&verification-status=confirmed"
            ))
            .await;
        assert_eq!(other.status_code(), StatusCode::BAD_REQUEST);

        // Problems the same way (EH-15): how sure, a cause that is pointed at, and a mistake only when asked for.
        let title = tag("problem");
        let record = |certainty: &str, status: &str, due_to: Option<&str>| {
            let mut r = serde_json::json!({ "title": title, "certainty": certainty, "status": status });
            if let Some(cause) = due_to {
                r["due_to"] = serde_json::json!(cause);
            }
            r
        };
        let mut problems = Vec::new();
        for r in [record("confirmed", "active", None), record("differential", "active", None)] {
            let mut r = r;
            if let Some(first) = problems.first() {
                r["due_to"] = serde_json::json!(first);
            }
            let made = server
                .post(&format!("/api/patients/{id}/problems"))
                .json(&serde_json::json!({ "record": r }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            let made: serde_json::Value = made.json();
            problems.push(made["id"].as_str().expect("id").to_string());
        }
        let conditions = |r: &str, more: &str| format!("/fhir/{r}/Condition?patient={id}{more}");
        for release in ["R4", "R5"] {
            let body: serde_json::Value = server.get(&conditions(release, "")).await.json();
            let sent: Vec<&serde_json::Value> =
                body["entry"].as_array().expect("entries").iter().map(|e| &e["resource"]).collect();
            assert_eq!(sent.len(), 2, "{release}: {body}");
            for (r, certainty) in sent.iter().zip(["confirmed", "differential"]) {
                assert_eq!(r["verificationStatus"]["coding"][0]["code"], certainty, "{release}");
                assert_eq!(r["code"]["text"], title);
            }
            assert_eq!(
                sent[1]["extension"][0]["valueReference"]["reference"],
                format!("Condition/{}", problems[0])
            );
            // One by its id is the same resource, cause included, whatever the case of the id (EH-15).
            for (n, pid) in problems.iter().enumerate() {
                for asked in [pid.clone(), pid.to_uppercase()] {
                    let one = server.get(&format!("/fhir/{release}/Condition/{asked}")).await;
                    assert_eq!(one.status_code(), StatusCode::OK, "{release}: {}", one.text());
                    assert_eq!(&one.json::<serde_json::Value>(), sent[n], "{release}");
                }
            }
            for missing in ["00000000-0000-4000-8000-000000000000", "not-an-id", &id] {
                let none = server.get(&format!("/fhir/{release}/Condition/{missing}")).await;
                assert_eq!(none.status_code(), StatusCode::NOT_FOUND, "{release} {missing}: {}", none.text());
                assert_eq!(none.json::<serde_json::Value>()["resourceType"], "OperationOutcome");
            }
        }
        let mistake = server
            .put(&format!("/api/patients/{id}/problems/{}", problems[1]))
            .json(&serde_json::json!({
                "record": record("differential", "entered-in-error", Some(&problems[0])),
                "expected_version": 1, "reason": "wrong patient"
            }))
            .await;
        assert_eq!(mistake.status_code(), StatusCode::OK, "{}", mistake.text());
        for release in ["R4", "R5"] {
            let plain = server.get(&conditions(release, "")).await.text();
            assert!(plain.contains(&problems[0]) && !plain.contains(&problems[1]), "{release}: {plain}");
            let asked = server
                .get(&conditions(release, "&verification-status=entered-in-error"))
                .await;
            assert_eq!(asked.status_code(), StatusCode::OK, "{release}: {}", asked.text());
            let body: serde_json::Value = asked.json();
            assert_eq!(body["entry"][0]["resource"]["id"], problems[1], "{release}: {body}");
            assert!(!body.to_string().contains(&title), "{release}: {body}");
            // A receiver that holds its id is told that it is withdrawn, and nothing more.
            let one = server.get(&format!("/fhir/{release}/Condition/{}", problems[1])).await;
            assert_eq!(one.status_code(), StatusCode::OK, "{release}: {}", one.text());
            assert_eq!(one.json::<serde_json::Value>(), body["entry"][0]["resource"], "{release}");
        }
        for (more, status) in [
            ("&verification-status=confirmed", StatusCode::BAD_REQUEST),
            ("&clinical-status=active", StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(server.get(&conditions("R4", more)).await.status_code(), status, "{more}");
        }

        // A duplicate through FHIR: 409, an OperationOutcome, no candidates.
        let mut dup = resource.clone();
        dup.as_object_mut().unwrap().remove("id");
        let conflict = server.post("/fhir/R4/Patient").json(&dup).await;
        assert_eq!(conflict.status_code(), StatusCode::CONFLICT);
        let outcome: serde_json::Value = conflict.json();
        assert_eq!(outcome["resourceType"], "OperationOutcome");
        assert!(!outcome.to_string().contains(&family));

        // An element the record cannot hold: 422, not stored with it dropped.
        let mut marital = dup;
        marital["maritalStatus"] = serde_json::json!({ "text": "married" });
        marital["name"][0]["family"] = serde_json::json!(tag("fhir2"));
        let unprocessable = server.post("/fhir/R4/Patient").json(&marital).await;
        assert_eq!(
            unprocessable.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    })
    .await;
}

/// A problem written on a record that was then merged away reads, by its id, as the search of the surviving record gives
/// it: the same subject, and a cause on either record.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn one_condition_by_its_id_is_on_the_surviving_record_after_a_merge() {
    request_with::<App, _, _>(&settings(), |server, ctx| async move {
        let mut people = Vec::new();
        // The same person registered twice: the matcher refuses to merge two who do not look alike.
        let person = patient(&tag("merged"), &dob());
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&serde_json::json!({ "patient": person, "override_reason": "test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<serde_json::Value>()["id"].as_str().expect("id").to_string());
        }
        let (kept, gone) = (&people[0], &people[1]);
        let made = server
            .post(&format!("/api/patients/{gone}/problems"))
            .json(&serde_json::json!({ "record": { "title": "t", "certainty": "confirmed", "status": "active" } }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<serde_json::Value>()["id"].as_str().expect("id").to_string();
        let subject = async |expected: &str| {
            for release in ["R4", "R5"] {
                let one = server.get(&format!("/fhir/{release}/Condition/{id}")).await;
                assert_eq!(one.status_code(), StatusCode::OK, "{release}: {}", one.text());
                assert_eq!(
                    one.json::<serde_json::Value>()["subject"]["reference"],
                    format!("Patient/{expected}"),
                    "{release}"
                );
            }
        };
        subject(gone).await;
        electronic_patient_record::links::merge(&ctx.pool(), kept, gone, "admin", "same person")
            .await
            .expect("merge");
        subject(kept).await;
        electronic_patient_record::links::unmerge(&ctx.pool(), kept, gone, "admin", "different people")
            .await
            .expect("unmerge");
        subject(gone).await;
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refused_patient_carries_an_error_code_for_each_problem() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let mut bad = patient(&tag("codes"), "1980-02-30");
        bad["names"][0]["family"] = serde_json::json!("  ");
        let response = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": bad }))
            .await;
        assert_eq!(response.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let body: serde_json::Value = response.json();
        assert_eq!(
            body["error_codes"],
            serde_json::json!(["family_name_required", "birth_date_invalid"])
        );
        assert_eq!(body["errors"].as_array().unwrap().len(), 2);
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_request_id_is_echoed_and_written_into_the_audit_row() {
    request_with::<App, _, _>(&settings(), |server, ctx| async move {
        let family = tag("rid");
        let body = serde_json::json!({ "patient": patient(&family, &dob()) });
        // A caller's id is kept, minus characters outside `[\w-@]`. Unique per run: the database persists.
        let supplied = format!("trace-{}drop", tag("id"));
        let response = server
            .post("/api/patients")
            .add_header(
                HeaderName::from_static("x-request-id"),
                HeaderValue::from_str(&supplied.replace("drop", ";drop")).unwrap(),
            )
            .json(&body)
            .await;
        assert_eq!(response.status_code(), StatusCode::CREATED);
        assert_eq!(response.header("x-request-id"), supplied.as_str());
        let rows = sqlx::query("SELECT detail->>'request_id' AS rid FROM audit_events WHERE detail->>'request_id' = $1")
.bind(supplied.clone())
.fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 1, "the registration's audit row carries the id");

        // With none supplied the middleware makes one, and the row has the same.
        let made = server.post("/api/patients").json(&serde_json::json!({
            "patient": patient(&tag("rid2"), &dob())
        })).await;
        let id = made.header("x-request-id").to_str().unwrap().to_string();
        assert!(!id.is_empty());
        let rows = sqlx::query("SELECT 1 FROM audit_events WHERE detail->>'request_id' = $1")
.bind(id)
.fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
    })
    .await;
}

/// TT-1: the flag is stored, shown in FHIR, and survives every writer that replaces the whole
/// record, until a person gives a reason.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_temporary_identity_stays_until_a_person_gives_a_reason() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("Whisky");
        let born = dob();
        let mut body = patient(&family, &born);
        body["temporary_identity"] = true.into();
        let made = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": body }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let made: serde_json::Value = made.json();
        assert_eq!(made["patient"]["temporary_identity"], true);
        let id = made["id"].as_str().unwrap().to_string();

        // A second record with the same name and date is not a duplicate of it, and not linked to it.
        let same = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": patient(&family, &born) }))
            .await;
        assert_eq!(same.status_code(), StatusCode::CREATED, "{}", same.text());

        // A writer that does not know the flag, with no reason, is refused and changes nothing.
        let plain = server
            .put(&format!("/api/patients/{id}"))
            .json(&serde_json::json!({
                "patient": patient(&family, &born), "expected_version": 1 }))
            .await;
        assert_eq!(plain.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let refused: serde_json::Value = plain.json();
        assert_eq!(
            refused["error_codes"][0],
            "temporary_identity_reason_required"
        );

        // A FHIR read shows it, and writing that resource back keeps it.
        let read: serde_json::Value = server.get(&format!("/fhir/R4/Patient/{id}")).await.json();
        assert_eq!(read["meta"]["tag"][0]["code"], "temporary-identity");
        let kept = server
            .put(&format!("/fhir/R4/Patient/{id}"))
            .add_header(
                HeaderName::from_static("if-match"),
                HeaderValue::from_static("W/\"1\""),
            )
            .json(&read)
            .await;
        assert_eq!(kept.status_code(), StatusCode::OK, "{}", kept.text());
        let mut untagged = read.clone();
        untagged["meta"].as_object_mut().unwrap().remove("tag");
        let refused = server
            .put(&format!("/fhir/R4/Patient/{id}"))
            .add_header(
                HeaderName::from_static("if-match"),
                HeaderValue::from_static("W/\"2\""),
            )
            .json(&untagged)
            .await;
        assert_eq!(refused.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            refused.json::<serde_json::Value>()["resourceType"],
            "OperationOutcome"
        );

        // With a reason, it ends.
        let cleared = server
            .put(&format!("/api/patients/{id}"))
            .json(&serde_json::json!({
                "patient": patient(&family, &born),
                "expected_version": 2,
                "reason": "identified by a relative" }))
            .await;
        assert_eq!(cleared.status_code(), StatusCode::OK, "{}", cleared.text());
        let cleared: serde_json::Value = cleared.json();
        assert!(cleared["patient"].get("temporary_identity").is_none());
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_drill_registration_is_kept_apart_from_real_patients() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let family = tag("drill");
        let born = dob();
        let real = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": patient(&family, &born) }))
            .await;
        assert_eq!(real.status_code(), StatusCode::CREATED, "{}", real.text());
        let real: serde_json::Value = real.json();
        assert_eq!(real["drill"], false);

        // The same person as a drill record is not a duplicate of the real one.
        let drill = server
            .post("/api/patients")
            .json(&serde_json::json!({ "patient": patient(&family, &born), "drill": true }))
            .await;
        assert_eq!(drill.status_code(), StatusCode::CREATED, "{}", drill.text());
        let drill: serde_json::Value = drill.json();
        assert_eq!(drill["drill"], true);

        let ids = |v: &serde_json::Value| -> Vec<String> {
            v["results"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["id"].as_str().unwrap().to_string())
                .collect()
        };
        let ordinary: serde_json::Value = server
            .get(&format!("/api/patients?family={family}"))
            .await
            .json();
        assert_eq!(ids(&ordinary), vec![real["id"].as_str().unwrap()]);
        let drills: serde_json::Value = server
            .get(&format!("/api/patients?family={family}&drill=true"))
            .await
            .json();
        assert_eq!(ids(&drills), vec![drill["id"].as_str().unwrap()]);

        // The FHIR facade lists real patients only, and a drill read says what it is.
        let bundle: serde_json::Value = server
            .get(&format!("/fhir/R4/Patient?family={family}"))
            .await
            .json();
        let in_bundle = bundle["entry"].as_array().map_or(0, Vec::len);
        assert_eq!(in_bundle, 1, "{bundle}");
        let read = server
            .get(&format!(
                "/fhir/R4/Patient/{}",
                drill["id"].as_str().unwrap()
            ))
            .await;
        let read: serde_json::Value = read.json();
        assert_eq!(read["meta"]["tag"][0]["code"], "drill");
    })
    .await;
}

/// `axa` 0.6, with its standard stack applied outside the service's own layers: an unmatched path and a
/// wrong method are problems that quote nothing the caller sent, and an answer from inside the service's layers carries the
/// stack's security headers and the request id.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_refusal_from_the_framework_is_a_problem_with_the_stacks_headers() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        for (response, status) in [
            (
                server.get("/api/no-such-thing").await,
                StatusCode::NOT_FOUND,
            ),
            (
                server
                    .method(axum::http::Method::DELETE, "/api/patients")
                    .await,
                StatusCode::METHOD_NOT_ALLOWED,
            ),
        ] {
            assert_eq!(response.status_code(), status);
            assert_eq!(response.header("content-type"), "application/problem+json");
            let body: serde_json::Value = response.json();
            assert_eq!(body["status"], status.as_u16());
            // A fixed sentence for a 404, nothing for a 405, and never the caller's path.
            let detail = (status == StatusCode::NOT_FOUND)
                .then(|| serde_json::json!("Resource was not found"));
            assert_eq!(body.get("detail").cloned(), detail, "{body}");
            assert!(!body.to_string().contains("no-such-thing"), "{body}");
            assert_eq!(response.header("x-content-type-options"), "nosniff");
            assert!(!response.header("x-request-id").is_empty());
        }
        let answered = server.get("/api/patients?family=Nobody").await;
        assert_eq!(answered.header("x-content-type-options"), "nosniff");
        assert_eq!(answered.header("x-frame-options"), "DENY");
    })
    .await;
}

/// `axa::extract` in place of Axum's: a body that is not JSON, one sent as something else, and one of the
/// wrong shape are each a problem with its own status and `code`, saying what was wrong without quoting
/// what the caller sent.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_bad_body_is_a_problem_that_says_what_was_wrong_and_quotes_nothing() {
    request_with::<App, _, _>(&settings(), |server, _ctx| async move {
        let secret = "SecretFamilyName";
        let json = HeaderValue::from_static("application/json");
        let cases = [
            (
                "{\"patient\": SecretFamilyName",
                json.clone(),
                StatusCode::BAD_REQUEST,
                "bad_request",
            ),
            (
                "{\"patient\": {}}",
                HeaderValue::from_static("text/plain"),
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
            ),
            (
                "{\"patient\": \"SecretFamilyName\"}",
                json,
                StatusCode::UNPROCESSABLE_ENTITY,
                "unprocessable_entity",
            ),
        ];
        for (body, content_type, status, code) in cases {
            let response = server
                .post("/api/patients")
                .content_type(content_type.to_str().unwrap())
                .bytes(body.as_bytes().to_vec().into())
                .await;
            assert_eq!(response.status_code(), status, "{body}");
            assert_eq!(response.header("content-type"), "application/problem+json");
            let problem: serde_json::Value = response.json();
            assert_eq!(problem["code"], code, "{problem}");
            assert!(
                problem["detail"].is_string(),
                "says what was wrong: {problem}"
            );
            assert!(!problem.to_string().contains(secret), "{problem}");
        }
    })
    .await;
}

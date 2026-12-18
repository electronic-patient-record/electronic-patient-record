//! DB-gated, through the real router with login **on** (PA-6): anyone who meets patients may read and
//! record an adjustment, a patient, a proxy and an auditor have none of it, the author is the token, a
//! stale version is 409, ending is final and stays in the history, an overdue review shows, the audit
//! trail holds no code, note or reason, and the table refuses change. A patient reads and corrects their
//! own needs and nobody else's, and a proxy reads only with the scope (PX-1). The app is booted with its own settings, so this file runs inside `main.rs`.
//!
//! ```text
//! TEST_DB_PORT=5543 podman compose -f compose.test.yaml up -d --wait
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_adjustments:: -- --ignored --test-threads=1
//! ```

use crate::birth_dates::unshared as dob;
use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use electronic_patient_record_matcher::{HumanName, Patient};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row};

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

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn who_may_record_review_and_end_an_adjustment() {
    let idp = TestIdp::start().await;
    let roles = [
        "nurse",
        "receptionist",
        "patient",
        "auditor",
        "proxy",
        "clinical-admin",
    ];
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
    let nurse = token("nurse", "0c4f1e2a-0000-4000-8000-0000000000e1");
    const RECEPTION: &str = "0c4f1e2a-0000-4000-8000-0000000000e2";
    let reception = token("receptionist", RECEPTION);
    const OWN: &str = "0c4f1e2a-0000-4000-8000-0000000000e3";
    let patient = token("patient", OWN);
    let admin = token("clinical-admin", "0c4f1e2a-0000-4000-8000-0000000000e6");
    let auditor = token("auditor", "0c4f1e2a-0000-4000-8000-0000000000e4");
    const PROXY: &str = "0c4f1e2a-0000-4000-8000-0000000000e5";
    let proxy = token("proxy", PROXY);

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let purpose = HeaderName::from_static("x-purpose-of-use");
        let ops = HeaderValue::from_static("operations");

        let (h, v) = bearer(&reception);
        let made = server
            .post("/api/patients")
            .add_header(h, v)
            .add_header(purpose.clone(), ops.clone())
            .json(&json!({ "patient": Patient {
                names: vec![HumanName {
                    family: Some("Adjusttest".into()),
                    given: vec![format!("N{}", nanos())],
                }],
                birth_date: Some(dob()),
                ..Patient::default()
            }, "override_reason": "adjustment route test" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let id = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let path = format!("/api/patients/{id}/adjustments");

        let get = |t: String| {
            let (h, v) = bearer(&t);
            server
                .get(&path)
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
        };
        let post = |t: String, body: Value| {
            let (h, v) = bearer(&t);
            server
                .post(&path)
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
                .json(&body)
        };

        // Nothing yet, and the people with no route are refused.
        let empty = get(reception.clone()).await;
        assert_eq!(empty.status_code(), StatusCode::OK, "{}", empty.text());
        assert_eq!(empty.json::<Value>()["adjustments"], json!([]));
        for who in [&patient, &auditor, &proxy] {
            let refused = get(who.clone()).await;
            assert_eq!(
                refused.status_code(),
                StatusCode::FORBIDDEN,
                "{}",
                refused.text()
            );
            // Nor as at a time: who may not see the list now may not see the one of then.
            let (h, v) = bearer(who);
            let now = electronic_patient_record::clock::rfc3339_micros(jiff::Timestamp::now());
            let past = server
                .get(&format!("{path}/as-at?time={now}"))
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
                .await;
            assert_eq!(past.status_code(), StatusCode::FORBIDDEN, "{}", past.text());
            let refused = post(who.clone(), json!({ "code": "braille", "reason": "x" })).await;
            assert_eq!(
                refused.status_code(),
                StatusCode::FORBIDDEN,
                "{}",
                refused.text()
            );
        }

        // Reception records one. The author is the token, not the body.
        let body = json!({ "code": "interpreter-spoken", "note": "Polish",
            "review_by": "2099-01-01", "reason": "the daughter telephoned" });
        let made = post(reception.clone(), body.clone()).await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let made: Value = made.json();
        assert_eq!(made["author"], RECEPTION);
        assert_eq!(made["display"], "Spoken language interpreter");
        assert_eq!(made["category"], "interpreting");
        assert_eq!(made["overdue"], false);
        let one = format!("{path}/{}", made["id"].as_str().unwrap());

        // The same need twice is refused, a second language is not, and the rules reach the route.
        let twice = post(reception.clone(), body).await;
        assert_eq!(
            twice.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            twice.text()
        );
        let welsh = post(
            reception.clone(),
            json!({ "code": "interpreter-spoken", "note": "Welsh", "reason": "they asked" }),
        )
        .await;
        assert_eq!(welsh.status_code(), StatusCode::CREATED, "{}", welsh.text());
        for bad in [
            json!({ "code": "interpreter-spoken", "reason": "no language" }),
            json!({ "code": "not-a-code", "reason": "unknown" }),
            json!({ "code": "braille", "reason": "  " }),
            json!({ "code": "braille", "review_by": "2001-01-01", "reason": "past" }),
        ] {
            let refused = post(nurse.clone(), bad).await;
            assert_eq!(
                refused.status_code(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{}",
                refused.text()
            );
        }

        let put = |t: String, body: Value| {
            let (h, v) = bearer(&t);
            server
                .put(&one)
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
                .json(&body)
        };

        // A nurse reviews it; a stale version is a conflict.
        let reviewed = put(
            nurse.clone(),
            json!({ "expected_version": 1, "action": "review",
                "review_by": "2100-01-01", "reason": "checked with them" }),
        )
        .await;
        assert_eq!(
            reviewed.status_code(),
            StatusCode::OK,
            "{}",
            reviewed.text()
        );
        let reviewed: Value = reviewed.json();
        assert_eq!(reviewed["version"], 2);
        assert_eq!(reviewed["adjustment"]["review_by"], "2100-01-01");
        assert_eq!(
            reviewed["adjustment"]["note"], "Polish",
            "a review keeps the note"
        );
        let stale = put(
            nurse.clone(),
            json!({ "expected_version": 1, "action": "end", "reason": "stale" }),
        )
        .await;
        assert_eq!(
            stale.status_code(),
            StatusCode::CONFLICT,
            "{}",
            stale.text()
        );

        // Ending is final, and it stays in the list.
        let ended = put(
            nurse.clone(),
            json!({ "expected_version": 2, "action": "end", "reason": "no longer needed" }),
        )
        .await;
        assert_eq!(ended.status_code(), StatusCode::OK, "{}", ended.text());
        let again = put(
            nurse.clone(),
            json!({ "expected_version": 3, "action": "review", "reason": "too late" }),
        )
        .await;
        assert_eq!(
            again.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            again.text()
        );
        let listed: Value = get(nurse.clone()).await.json();
        let rows = listed["adjustments"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r["adjustment"]["status"] == "ended"));

        // A review date that has passed shows as overdue. The route refuses to write one, so the test
        // puts it in the table, as time would.
        sqlx::query("INSERT INTO adjustment_versions
                   (adjustment_id, version, patient_id, author, status, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, 'test', 'active', $2)")
.bind(id.clone())
.bind(json!({ "code": "braille", "note": null, "status": "active",
                        "review_by": "2020-01-01", "reason": "set long ago" })
                    )
.execute(&ctx.pool())
            .await
            .unwrap();
        let listed: Value = get(nurse.clone()).await.json();
        let old = listed["adjustments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["adjustment"]["code"] == "braille")
            .unwrap();
        assert_eq!(old["overdue"], true);

        // The same list as FHIR, in both releases, with the same refusals.
        let fhir = |t: String, base: &str| {
            let (h, v) = bearer(&t);
            server
                .get(&format!("/fhir/{base}/Flag?patient={id}"))
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
        };
        for base in ["R4", "R5"] {
            let got = fhir(nurse.clone(), base).await;
            assert_eq!(got.status_code(), StatusCode::OK, "{}", got.text());
            let got: Value = got.json();
            let flags = got["entry"].as_array().unwrap();
            assert_eq!(flags.len(), 3, "{got}");
            assert!(flags.iter().any(|e| e["resource"]["status"] == "inactive"));
            assert!(!got.to_string().contains("daughter"), "a reason went out");
            let refused = fhir(patient.clone(), base).await;
            assert_eq!(
                refused.status_code(),
                StatusCode::FORBIDDEN,
                "{}",
                refused.text()
            );
        }

        // CA-9: one written down after a downtime keeps when it was said, in UTC, and a review keeps it; a time after
        // the writing is refused with the field named, and nothing is written.
        let late = post(
            nurse.clone(),
            json!({ "code": "large-print", "reason": "from the paper",
                "late_entry": { "occurred_at": "2026-12-13T22:15:00+01:00", "source": "downtime" } }),
        )
        .await;
        assert_eq!(late.status_code(), StatusCode::CREATED, "{}", late.text());
        let late: Value = late.json();
        assert_eq!(
            late["adjustment"]["late_entry"],
            json!({ "occurred_at": "2026-12-13T21:15:00.000000Z", "source": "downtime" })
        );
        // And says so in FHIR, in both releases.
        for base in ["R4", "R5"] {
            let got: Value = fhir(nurse.clone(), base).await.json();
            let flag = got["entry"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["resource"]["id"] == late["id"])
                .unwrap_or_else(|| panic!("no flag for the late need: {got}"));
            assert_eq!(
                flag["resource"]["extension"][0]["extension"],
                json!([
                    { "url": "occurredAt", "valueDateTime": "2026-12-13T21:15:00.000000Z" },
                    { "url": "source", "valueCode": "downtime" },
                ])
            );
        }
        let (h, v) = bearer(&nurse);
        let reviewed = server
            .put(&format!("{path}/{}", late["id"].as_str().unwrap()))
            .add_header(h, v)
            .add_header(purpose.clone(), ops.clone())
            .json(&json!({ "expected_version": 1, "action": "review", "reason": "checked" }))
            .await;
        assert_eq!(reviewed.status_code(), StatusCode::OK, "{}", reviewed.text());
        assert_eq!(reviewed.json::<Value>()["adjustment"]["late_entry"], late["adjustment"]["late_entry"]);
        let before = get(nurse.clone()).await.json::<Value>()["adjustments"].as_array().unwrap().len();
        let future = post(
            nurse.clone(),
            json!({ "code": "audio", "reason": "from the paper",
                "late_entry": { "occurred_at": "2999-01-01T00:00:00Z", "source": "downtime" } }),
        )
        .await;
        assert_eq!(future.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", future.text());
        assert!(future.text().contains("late_entry.occurred_at"), "{}", future.text());
        let after = get(nurse.clone()).await.json::<Value>()["adjustments"].as_array().unwrap().len();
        assert_eq!(before, after);

        // A patient: refused with no relationship to this record, so never another person's needs.
        let portal = HeaderValue::from_static("patient-access");
        let own_get = |t: String, url: String| {
            let (h, v) = bearer(&t);
            server.get(&url).add_header(h, v).add_header(purpose.clone(), portal.clone())
        };
        let own_post = |t: String, body: Value| {
            let (h, v) = bearer(&t);
            server
                .post(&path)
                .add_header(h, v)
                .add_header(purpose.clone(), portal.clone())
                .json(&body)
        };
        assert_eq!(
            own_get(patient.clone(), path.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        let refused = own_post(patient.clone(), json!({ "code": "audio", "reason": "x" })).await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN, "{}", refused.text());

        // With the relationship, the patient reads and corrects their own, as themselves.
        let relate = |body: Value| {
            let (h, v) = bearer(&admin);
            server
                .post(&format!("/api/patients/{id}/relationships"))
                .add_header(h, v)
                .add_header(purpose.clone(), ops.clone())
                .json(&body)
        };
        let own = relate(json!({ "relationship": { "subject": OWN, "kind": "self", "status": "active" },
            "reason": "seen" }))
        .await;
        assert_eq!(own.status_code(), StatusCode::CREATED, "{}", own.text());
        let read = own_get(patient.clone(), path.clone()).await;
        assert_eq!(read.status_code(), StatusCode::OK, "{}", read.text());
        // CA-9: a patient writes as themselves, now; a late entry from them is refused.
        let late_own = own_post(
            patient.clone(),
            json!({ "code": "audio", "reason": "I asked",
                "late_entry": { "occurred_at": "2026-12-13T22:15:00Z", "source": "retrospective" } }),
        )
        .await;
        assert_eq!(late_own.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", late_own.text());
        assert!(late_own.text().contains("late_entry is for staff"), "{}", late_own.text());
        let mine = own_post(patient.clone(), json!({ "code": "audio", "reason": "I asked" })).await;
        assert_eq!(mine.status_code(), StatusCode::CREATED, "{}", mine.text());
        let mine: Value = mine.json();
        assert_eq!(mine["author"], OWN);
        let (h, v) = bearer(&patient);
        let corrected = server
            .put(&format!("{path}/{}", mine["id"].as_str().unwrap()))
            .add_header(h, v)
            .add_header(purpose.clone(), portal.clone())
            .json(&json!({ "expected_version": 1, "action": "end", "reason": "I no longer need this" }))
            .await;
        assert_eq!(corrected.status_code(), StatusCode::OK, "{}", corrected.text());

        // A proxy with no such scope is refused; with it, they read and cannot write.
        let expires = i64::try_from(nanos() / 1_000_000_000).unwrap() + 3600;
        let scoped = |scopes: Value| {
            relate(json!({ "relationship": { "subject": PROXY, "kind": "proxy", "status": "active",
                "proxy": { "basis": "parental-responsibility", "scopes": scopes, "expires_at": expires } },
                "reason": "seen" }))
        };
        let related = scoped(json!(["identity"])).await;
        assert_eq!(related.status_code(), StatusCode::CREATED, "{}", related.text());
        assert_eq!(
            own_get(proxy.clone(), path.clone()).await.status_code(),
            StatusCode::FORBIDDEN
        );
        // A second one beside it is refused (ending one would leave the other); its own terms are changed instead.
        let first: Value = related.json();
        let second = scoped(json!(["adjustments"])).await;
        assert_eq!(second.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", second.text());
        assert!(second.text().contains("already has this relationship"), "{}", second.text());
        let mut wider = first["relationship"].clone();
        wider["proxy"]["scopes"] = json!(["adjustments"]);
        let (h, v) = bearer(&admin);
        let changed = server
            .put(&format!("/api/patients/{id}/relationships/{}", first["id"].as_str().unwrap()))
            .add_header(h, v)
            .json(&json!({ "relationship": wider, "expected_version": 1, "reason": "seen" }))
            .await;
        assert_eq!(changed.status_code(), StatusCode::OK, "{}", changed.text());
        let read = own_get(proxy.clone(), path.clone()).await;
        assert_eq!(read.status_code(), StatusCode::OK, "{}", read.text());
        let refused = own_post(proxy.clone(), json!({ "code": "braille", "reason": "x" })).await;
        assert_eq!(refused.status_code(), StatusCode::FORBIDDEN, "{}", refused.text());

        // The audit trail says something happened, and nothing of what the person needs.
        let audited = sqlx::query("SELECT detail::text AS detail FROM audit_events_all
                 WHERE resource_ref = 'Adjustment' AND patient_ref = $1")
.bind(format!("Patient/{id}"))
.fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert!(audited.len() >= 5, "only {} audit rows", audited.len());
        for row in audited {
            let detail: String = row.try_get("detail").unwrap();
            for secret in ["Polish", "interpreter", "daughter", "no longer needed"] {
                assert!(!detail.contains(secret), "{secret} in {detail}");
            }
        }

        // The table refuses change.
        let change = sqlx::raw_sql(AssertSqlSafe(format!(
                "UPDATE adjustment_versions SET author = 'x' WHERE patient_id = '{id}'"
            )))
.execute(&ctx.pool())
            .await;
        assert!(change.is_err(), "an adjustment was edited");
    })
    .await;
}

/// EH-2: what the record said a person needed at a past time, for example on the day of a visit. One ended since is there
/// as it was, one written later is not, the merges are those that stood then, and a check is overdue if it was so then.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_adjustments_as_at_a_time_are_those_stored_by_then_with_the_merges_of_then() {
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let settings: Vec<(&str, &str)> = vec![("DB_URL", &db_url), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let person = json!({ "names": [{ "family": format!("Needsthen{}", nanos()), "given": ["N"] }], "birth_date": dob() });
        let mut people = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "adjustment route test" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, gone) = (&people[0], &people[1]);
        let list = format!("/api/patients/{kept}/adjustments");
        let then = async |time: &str| {
            let r = server.get(&format!("{list}/as-at?time={time}")).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            r.json::<Value>()
        };
        let now = || electronic_patient_record::clock::rfc3339_micros(jiff::Timestamp::now());

        let made = server
            .post(&list)
            .json(&json!({ "code": "interpreter-spoken", "note": "Polish", "reason": "their daughter said" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let made = made.json::<Value>();
        let (id, written) = (made["id"].as_str().unwrap(), made["recorded_at"].as_str().unwrap());
        assert_eq!(then(written).await["adjustments"][0]["changed_since"], false);
        let ended = server
            .put(&format!("{list}/{id}"))
            .json(&json!({ "expected_version": 1, "action": "end", "reason": "speaks English now" }))
            .await;
        assert_eq!(ended.status_code(), StatusCode::OK, "{}", ended.text());

        let past = then(written).await;
        assert_eq!((&past["basis"], &past["as_at"]), (&json!("reconstruction-of-stored-versions"), &json!(written)));
        let one = &past["adjustments"][0];
        assert_eq!((&one["version"], &one["changed_since"], &one["from_merged_record"]), (&json!(1), &json!(true), &json!(false)));
        assert_eq!((&one["adjustment"]["status"], &one["adjustment"]["note"]), (&json!("active"), &json!("Polish")));
        assert_eq!(then("2020-01-01T00:00:00Z").await["adjustments"], json!([]));

        // One written in January 2024, to be checked by 1 February: overdue in March, and not yet in January.
        sqlx::query(
            "INSERT INTO adjustment_versions (adjustment_id, version, patient_id, recorded_at, author, status, body)
             SELECT gen_random_uuid(), 1, patient_id, '2024-01-10T00:00:00Z', author, status,
                    body || '{\"code\": \"braille\", \"note\": null, \"review_by\": \"2024-02-01\"}'
             FROM adjustment_versions WHERE adjustment_id = $1::uuid AND version = 1",
        )
        .bind(id)
        .execute(&ctx.pool())
        .await
        .unwrap();
        for (time, overdue) in [("2024-01-20T12:00:00Z", false), ("2024-03-01T12:00:00Z", true)] {
            let found = then(time).await;
            assert_eq!(found["adjustments"].as_array().unwrap().len(), 1, "{time}: {found}");
            assert_eq!(found["adjustments"][0]["overdue"], overdue, "{time}");
        }

        // One on another record: on this one only while the two were merged.
        let r = server
            .post(&format!("/api/patients/{gone}/adjustments"))
            .json(&json!({ "code": "hoist", "reason": "seen in clinic" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let apart = now();
        let merge = electronic_patient_record::links::merge(&ctx.pool(), kept, gone, "admin", "same person")
            .await
            .expect("merge");
        electronic_patient_record::links::unmerge(&ctx.pool(), kept, gone, "admin", "different people")
            .await
            .expect("unmerge");
        let others = |answer: &Value| -> Vec<Value> {
            answer["adjustments"].as_array().unwrap().iter()
                .filter(|a| a["adjustment"]["code"] == "hoist")
                .map(|a| a["from_merged_record"].clone())
                .collect()
        };
        assert!(others(&then(&apart).await).is_empty(), "not merged yet");
        assert_eq!(others(&then(&merge.recorded_at).await), [json!(true)], "merged then");
        assert!(others(&then(&now()).await).is_empty(), "apart again");

        for bad in ["", "?time=2026-01-01", "?time=2999-01-01T00:00:00Z"] {
            let r = server.get(&format!("{list}/as-at{bad}")).await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }
        let r = server
            .get(&format!("/api/patients/00000000-0000-4000-8000-000000000000/adjustments/as-at?time={written}"))
            .await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND);

        // The audit rows say which time was asked for, and neither the need nor why.
        let rows = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1 AND detail->>'as_at' = $2")
            .bind(format!("Patient/{kept}"))
            .bind(written)
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            let detail = row.get::<String, _>("d");
            assert!(!["Polish", "interpreter", "daughter"].iter().any(|s| detail.contains(s)), "{detail}");
        }
    })
    .await;
}

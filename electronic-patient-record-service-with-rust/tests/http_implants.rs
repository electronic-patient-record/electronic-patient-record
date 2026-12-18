//! DB-gated, through the real router (OM-8): an implant is recorded whole or refused; a change is a new version; the list
//! says `none-recorded` when nothing stands, never that there is nothing, and names the implants in place that are MR
//! unsafe or not known; the patient reads their own; the audit trail holds no word of the device.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_implants:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::pool::Pool;
use serde_json::{Value, json};
use sqlx::Row;

fn letters() -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let mut s = String::new();
    while n > 0 {
        s.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}

fn db_url() -> &'static str {
    Box::leak(
        std::env::var("DB_URL")
            .expect("DB_URL must be set for --ignored tests")
            .into_boxed_str(),
    )
}

fn pacemaker() -> Value {
    json!({ "device": "QUOKKA pacemaker", "udi": "(01)00643169001763", "site": "left chest", "implanted_on": "2024-03-14",
        "mri": "conditional", "mri_conditions": "1.5 T only, MRI mode", "source": "implant card" })
}

fn clip() -> Value {
    json!({ "device": "WOMBAT aneurysm clip", "site": "brain", "implanted_on_not_known_because": "fitted abroad",
        "mri": "not-known", "source": "the patient's word" })
}

fn stimulator() -> Value {
    json!({ "device": "older nerve stimulator", "site": "lower back", "implanted_on": "2010-01-01",
        "mri": "unsafe", "source": "operation note" })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn implants_are_recorded_whole_changed_as_versions_and_none_recorded_is_not_none() {
    let settings = vec![("DB_URL", db_url()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": { "names": [{ "family": format!("im{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" },
                "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let list = format!("/api/patients/{pid}/implants");

        let empty = server.get(&list).await.json::<Value>();
        assert_eq!(empty["implants"], json!([]));
        assert_eq!(empty["summary"]["state"], "none-recorded");
        let none = server.get(&format!("/fhir/R4/Device?patient={pid}")).await.json::<Value>();
        assert_eq!(none["entry"][0]["search"]["mode"], "outcome");
        let none = server.get(&format!("/fhir/R5/DeviceAssociation?patient={pid}")).await.json::<Value>();
        assert_eq!(none["issues"]["issue"][0]["severity"], "warning");
        assert!(none.to_string().contains("does not mean the patient has none"));

        // Conditional with no conditions; no day in and no reason: each refused, nothing kept.
        let mut bare = pacemaker();
        bare["mri_conditions"] = Value::Null;
        let mut undated = stimulator();
        undated["implanted_on"] = Value::Null;
        for bad in [bare, undated] {
            let r = server.post(&list).json(&json!({ "implant": bad })).await;
            assert_eq!(r.status_code(), StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
        }

        let mut ids = Vec::new();
        for i in [pacemaker(), clip(), stimulator()] {
            let r = server.post(&list).json(&json!({ "implant": i })).await;
            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
            ids.push(r.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let shown = server.get(&list).await.json::<Value>();
        assert_eq!(shown["summary"]["state"], "recorded");
        assert_eq!(shown["summary"]["in_place"].as_array().unwrap().len(), 3);
        assert_eq!(shown["summary"]["mri_not_known_in_place"], json!([ids[1]]));
        assert_eq!(shown["summary"]["mri_unsafe_in_place"], json!([ids[2]]));

        // The stimulator comes out: a new version; it is no longer in place, and a stale version is a 409.
        let mut out = stimulator();
        out["removed_on"] = json!("2026-11-01");
        let one = format!("{list}/{}", ids[2]);
        let r = server.put(&one).json(&json!({ "implant": out, "expected_version": 1 })).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["version"], 2);
        assert_eq!(server.put(&one).json(&json!({ "implant": out, "expected_version": 1 })).await.status_code(), StatusCode::CONFLICT);
        let shown = server.get(&list).await.json::<Value>();
        assert_eq!(shown["summary"]["mri_unsafe_in_place"], json!([]));
        assert_eq!(shown["summary"]["in_place"].as_array().unwrap().len(), 2);

        // Entered in error needs a reason, and then counts for nothing.
        let clip_at = format!("{list}/{}", ids[1]);
        let eie = |reason: Value| json!({ "implant": clip(), "expected_version": 1, "state": "entered-in-error", "reason": reason });
        assert_eq!(server.put(&clip_at).json(&eie(json!(" "))).await.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        let r = server.put(&clip_at).json(&eie(json!("the wrong patient"))).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        let shown = server.get(&list).await.json::<Value>();
        assert_eq!(shown["summary"]["mri_not_known_in_place"], json!([]));
        assert_eq!(shown["implants"].as_array().unwrap().len(), 3, "an entry in error stays listed");

        // The same list as FHIR R4 Device: removed is inactive, in error says so, the MRI status goes in safety.
        let fhir = server.get(&format!("/fhir/R4/Device?patient={pid}")).await;
        assert_eq!(fhir.status_code(), StatusCode::OK, "{}", fhir.text());
        let bundle = fhir.json::<Value>();
        let by_id = |id: &str| {
            bundle["entry"].as_array().unwrap().iter().find(|e| e["resource"]["id"] == id).unwrap()["resource"].clone()
        };
        assert_eq!(by_id(&ids[0])["status"], "active");
        assert_eq!(by_id(&ids[0])["safety"][0]["coding"][0]["code"], "conditional");
        assert_eq!(by_id(&ids[1])["status"], "entered-in-error");
        assert_eq!(by_id(&ids[2])["status"], "inactive");
        assert!(!bundle.to_string().contains("implant card"));

        // And as FHIR R5 (decided 2026-12-09): each implant a DeviceAssociation to the patient, its Device included.
        let r5 = server.get(&format!("/fhir/R5/DeviceAssociation?patient={pid}")).await;
        assert_eq!(r5.status_code(), StatusCode::OK, "{}", r5.text());
        let r5 = r5.json::<Value>();
        let of = |kind: &str, id: &str| {
            r5["entry"].as_array().unwrap().iter()
                .find(|e| e["resource"]["resourceType"] == kind && e["resource"]["id"] == id)
                .unwrap()["resource"].clone()
        };
        assert_eq!(of("DeviceAssociation", &ids[0])["status"]["coding"][0]["code"], "implanted");
        assert_eq!(of("DeviceAssociation", &ids[0])["subject"]["reference"], format!("Patient/{pid}"));
        assert_eq!(of("DeviceAssociation", &ids[1])["status"]["coding"][0]["code"], "entered-in-error");
        assert_eq!(of("DeviceAssociation", &ids[2])["status"]["coding"][0]["code"], "explanted");
        assert_eq!(of("Device", &ids[0])["safety"][0]["coding"][0]["code"], "conditional");
        assert!(of("Device", &ids[0]).get("patient").is_none());
        assert!(!r5.to_string().contains("implant card"));

        // The table refuses a change made around the service.
        let changed = sqlx::query("UPDATE implant_versions SET author = 'x' WHERE implant_id = $1::uuid")
            .bind(&ids[0])
            .execute(&ctx.pool())
            .await;
        assert!(changed.is_err());

        // The audit trail holds ids, version, MRI status and state; never the device or where it is known from.
        let rows: Vec<String> = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1 AND detail IS NOT NULL")
            .bind(format!("Patient/{pid}"))
            .fetch_all(&ctx.pool())
            .await
            .unwrap()
            .iter()
            .map(|r| r.get("d"))
            .collect();
        let all = rows.join("\n");
        for secret in ["QUOKKA", "WOMBAT", "implant card", "1.5 T", "wrong patient"] {
            assert!(!all.contains(secret), "{secret}: {all}");
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn those_who_treat_record_a_pharmacist_and_the_patient_read_and_reception_does_not() {
    let idp = TestIdp::start().await;
    let map: Value = [
        "clinical-admin",
        "clinician",
        "nurse",
        "pharmacist",
        "patient",
        "receptionist",
    ]
    .iter()
    .map(|r| ((*r).to_string(), json!({ "role": [r] })))
    .collect();
    let db_url = db_url();
    let role_map = map.to_string();
    let settings: Vec<(&str, &str)> = vec![
        ("DB_URL", db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &role_map),
    ];
    let sub = |n: u8| format!("0c4f1e2a-0000-4000-8000-00000000f8{n:02x}");
    let token = |role: &str, n: u8| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub(n));
        })
    };
    let (admin, doctor, nurse, chemist, own, desk) = (
        token("clinical-admin", 0),
        token("clinician", 1),
        token("nurse", 2),
        token("pharmacist", 4),
        token("patient", 3),
        token("receptionist", 5),
    );
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let server = &server;
        let call = |token: &str, purpose: &'static str, method: &'static str, path: String, body: Option<Value>| {
            let auth = HeaderValue::from_str(&format!("Bearer {token}")).unwrap();
            async move {
                let r = match (method, &body) {
                    ("PUT", Some(b)) => server.put(&path).json(b),
                    (_, Some(b)) => server.post(&path).json(b),
                    _ => server.get(&path),
                };
                let r = r
                    .add_header(HeaderName::from_static("authorization"), auth)
                    .add_header(HeaderName::from_static("x-purpose-of-use"), HeaderValue::from_static(purpose))
                    .await;
                (r.status_code(), r.text())
            }
        };
        let (status, text) = call(&admin, "operations", "POST", "/api/patients".into(), Some(json!({
            "patient": { "names": [{ "family": format!("im{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" },
            "override_reason": "test setup" }))).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let pid = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        for (n, kind) in [(1, "care-team"), (2, "care-team"), (4, "care-team"), (5, "care-team"), (3, "self")] {
            let (status, text) = call(&admin, "operations", "POST", format!("/api/patients/{pid}/relationships"),
                Some(json!({ "relationship": { "subject": sub(n), "kind": kind, "status": "active" }, "reason": "test" }))).await;
            assert_eq!(status, StatusCode::CREATED, "{text}");
        }
        let list = format!("/api/patients/{pid}/implants");
        let body = json!({ "implant": pacemaker() });
        assert_eq!(call(&chemist, "treatment", "POST", list.clone(), Some(body.clone())).await.0, StatusCode::FORBIDDEN);
        assert_eq!(call(&own, "patient-access", "POST", list.clone(), Some(body.clone())).await.0, StatusCode::FORBIDDEN);
        let (status, text) = call(&nurse, "treatment", "POST", list.clone(), Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        // A nurse changes one but does not mark it entered in error; a clinician does.
        let eie = json!({ "implant": pacemaker(), "expected_version": 1, "state": "entered-in-error", "reason": "duplicate" });
        assert_eq!(call(&nurse, "treatment", "PUT", format!("{list}/{id}"), Some(eie.clone())).await.0, StatusCode::FORBIDDEN);
        for (token, purpose) in [(&doctor, "treatment"), (&chemist, "treatment"), (&own, "patient-access")] {
            let (status, text) = call(token, purpose, "GET", list.clone(), None).await;
            assert_eq!(status, StatusCode::OK, "{text}");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["implants"].as_array().unwrap().len(), 1);
        }
        assert_eq!(call(&desk, "operations", "GET", list.clone(), None).await.0, StatusCode::FORBIDDEN);
        // As at a time, the same people: the patient their own, and reception none.
        let now = electronic_patient_record::clock::rfc3339_micros(jiff::Timestamp::now());
        let past = format!("{list}/as-at?time={now}");
        for (token, purpose, expected) in [
            (&doctor, "treatment", StatusCode::OK),
            (&own, "patient-access", StatusCode::OK),
            (&desk, "operations", StatusCode::FORBIDDEN),
        ] {
            assert_eq!(call(token, purpose, "GET", past.clone(), None).await.0, expected, "{purpose}");
        }
        // One device by its id, in R4 and R5: the same gate as the list; reception is refused, and says nothing of it.
        for release in ["R4", "R5"] {
            let one = format!("/fhir/{release}/Device/{id}");
            let (status, text) = call(&doctor, "treatment", "GET", one.clone(), None).await;
            assert_eq!(status, StatusCode::OK, "{one}: {text}");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["id"], id.as_str());
            let (status, text) = call(&desk, "operations", "GET", one, None).await;
            assert_eq!(status, StatusCode::FORBIDDEN);
            assert!(!text.contains("QUOKKA"), "{text}");
        }
        let (status, text) = call(&doctor, "treatment", "PUT", format!("{list}/{id}"), Some(eie)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
    })
    .await;
}

/// With `EPR_PUBLIC_BASE_URL` set, every search set's `fullUrl` is absolute on that base, as base FHIR requires, in R4
/// and in R5; a reference inside a resource stays relative.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn with_a_public_base_every_full_url_is_absolute() {
    let settings = vec![
        ("DB_URL", db_url()),
        ("EPR_REQUIRE_AUTH", "false"),
        ("EPR_PUBLIC_BASE_URL", "https://epr.example.org/"),
    ];
    request_with::<App, _, _>(&settings, |server, _ctx| async move {
        let family = format!("im{}", letters());
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": { "names": [{ "family": family, "given": ["G"] }], "birth_date": "1970-01-01" },
                "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let r = server
            .post(&format!("/api/patients/{pid}/implants"))
            .json(&json!({ "implant": pacemaker() }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        for (path, kinds) in [
            (format!("/fhir/R4/Patient?family={family}"), vec![("Patient", "/fhir/R4/")]),
            (format!("/fhir/R5/Patient?family={family}"), vec![("Patient", "/fhir/R5/")]),
            (format!("/fhir/R4/Device?patient={pid}"), vec![("Device", "/fhir/R4/")]),
            (
                format!("/fhir/R5/DeviceAssociation?patient={pid}"),
                vec![("DeviceAssociation", "/fhir/R5/"), ("Device", "/fhir/R5/")],
            ),
        ] {
            let r = server.get(&path).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{path}: {}", r.text());
            let b = r.json::<Value>();
            for (kind, release) in kinds {
                let entry = b["entry"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["resource"]["resourceType"] == kind)
                    .unwrap_or_else(|| panic!("{path}: no {kind}"));
                let id = entry["resource"]["id"].as_str().unwrap();
                assert_eq!(
                    entry["fullUrl"],
                    format!("https://epr.example.org{release}{kind}/{id}"),
                    "{path}"
                );
            }
        }
        let r5 = server.get(&format!("/fhir/R5/DeviceAssociation?patient={pid}")).await.json::<Value>();
        assert_eq!(r5["entry"][0]["resource"]["subject"]["reference"], format!("Patient/{pid}"));
    })
    .await;
}

/// One implant read by id, in R4 and R5: R4 names the patient, R5 does not (its link is the `DeviceAssociation`); an id on
/// no record, or not an id at all, is 404; the read is audited as a read of the patient's list.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn one_device_is_read_by_its_id_in_r4_and_r5() {
    let settings = vec![("DB_URL", db_url()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let made = server
            .post("/api/patients")
            .json(&json!({ "patient": { "names": [{ "family": format!("im{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" },
                "override_reason": "test setup" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let r = server
            .post(&format!("/api/patients/{pid}/implants"))
            .json(&json!({ "implant": pacemaker() }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let id = r.json::<Value>()["id"].as_str().unwrap().to_string();
        let r4 = server.get(&format!("/fhir/R4/Device/{id}")).await;
        assert_eq!(r4.status_code(), StatusCode::OK, "{}", r4.text());
        let r4 = r4.json::<Value>();
        assert_eq!(r4["resourceType"], "Device");
        assert_eq!(r4["id"], id.as_str());
        assert_eq!(r4["patient"]["reference"], format!("Patient/{pid}"));
        let r5 = server.get(&format!("/fhir/R5/Device/{id}")).await;
        assert_eq!(r5.status_code(), StatusCode::OK, "{}", r5.text());
        let r5 = r5.json::<Value>();
        assert_eq!(r5["resourceType"], "Device");
        assert_eq!(r5["id"], id.as_str());
        assert!(r5.get("patient").is_none(), "{r5}");
        assert_eq!(r5["name"][0]["value"], "QUOKKA pacemaker");
        for missing in ["00000000-0000-4000-8000-000000000000", "not-an-id"] {
            for release in ["R4", "R5"] {
                let r = server.get(&format!("/fhir/{release}/Device/{missing}")).await;
                assert_eq!(r.status_code(), StatusCode::NOT_FOUND, "{release} {missing}: {}", r.text());
                assert_eq!(r.json::<Value>()["resourceType"], "OperationOutcome");
            }
        }
        let reads: i64 = sqlx::query(
            "SELECT count(*) AS n FROM audit_events WHERE patient_ref = $1 AND action = 'R' AND resource_ref LIKE 'Implant%'",
        )
        .bind(format!("Patient/{pid}"))
        .fetch_one(&ctx.pool())
        .await
        .unwrap()
        .get("n");
        assert_eq!(reads, 2, "one audited read for each release");
    })
    .await;
}

/// An implant recorded on a record that was then merged away reads, by its id, on the surviving record, as the search of
/// that record gives it.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn one_device_by_its_id_is_on_the_surviving_record_after_a_merge() {
    let settings = vec![("DB_URL", db_url()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        // The same person registered twice: the matcher refuses to merge two who do not look alike.
        let person = json!({ "names": [{ "family": format!("mg{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" });
        let mut people = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "test setup" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, gone) = (&people[0], &people[1]);
        let r = server
            .post(&format!("/api/patients/{gone}/implants"))
            .json(&json!({ "implant": pacemaker() }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let id = r.json::<Value>()["id"].as_str().unwrap().to_string();
        let on = async |expected: &str| {
            let one = server.get(&format!("/fhir/R4/Device/{id}")).await;
            assert_eq!(one.status_code(), StatusCode::OK, "{}", one.text());
            let one = one.json::<Value>();
            assert_eq!(one["patient"]["reference"], format!("Patient/{expected}"));
            let all = server.get(&format!("/fhir/R4/Device?patient={expected}")).await;
            assert_eq!(all.json::<Value>()["entry"][0]["resource"], one, "as the search gives it");
            let r5 = server.get(&format!("/fhir/R5/Device/{id}")).await;
            assert_eq!(r5.status_code(), StatusCode::OK, "{}", r5.text());
        };
        on(gone).await;
        electronic_patient_record::links::merge(&ctx.pool(), kept, gone, "admin", "same person")
            .await
            .expect("merge");
        on(kept).await;
        electronic_patient_record::links::unmerge(&ctx.pool(), kept, gone, "admin", "different people")
            .await
            .expect("unmerge");
        on(gone).await;
    })
    .await;
}

/// EH-2: what the record said about implants at a past time, for example when a scan was done. One entered in error or
/// taken out since is there as it was, one written later is not, and the merges are those that stood then.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_implants_as_at_a_time_are_those_stored_by_then_with_the_merges_of_then() {
    let settings = vec![("DB_URL", db_url()), ("EPR_REQUIRE_AUTH", "false")];
    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let person = json!({ "names": [{ "family": format!("ia{}", letters()), "given": ["G"] }], "birth_date": "1970-01-01" });
        let mut people = Vec::new();
        for _ in 0..2 {
            let made = server
                .post("/api/patients")
                .json(&json!({ "patient": person, "override_reason": "test setup" }))
                .await;
            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
            people.push(made.json::<Value>()["id"].as_str().unwrap().to_string());
        }
        let (kept, gone) = (&people[0], &people[1]);
        let list = format!("/api/patients/{kept}/implants");
        let then = async |id: &str, time: &str| {
            let r = server.get(&format!("/api/patients/{id}/implants/as-at?time={time}")).await;
            assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
            r.json::<Value>()
        };
        let now = || electronic_patient_record::clock::rfc3339_micros(jiff::Timestamp::now());

        let r = server.post(&list).json(&json!({ "implant": stimulator() })).await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let id = r.json::<Value>()["id"].as_str().unwrap().to_string();
        let first = then(kept, &now()).await;
        assert_eq!(first["implants"][0]["changed_since"], false);
        let written = first["implants"][0]["recorded_at"].as_str().unwrap().to_string();
        // Taken out since: in place then, with its MRI status, and not now.
        let mut out = stimulator();
        out["removed_on"] = json!("2026-11-01");
        let r = server
            .put(&format!("{list}/{id}"))
            .json(&json!({ "implant": out, "expected_version": 1 }))
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(server.get(&list).await.json::<Value>()["summary"]["mri_unsafe_in_place"], json!([]));

        let past = then(kept, &written).await;
        assert_eq!((&past["basis"], &past["as_at"]), (&json!("reconstruction-of-stored-versions"), &json!(written)));
        assert_eq!(past["summary"]["mri_unsafe_in_place"], json!([id]));
        let one = &past["implants"][0];
        assert_eq!((&one["version"], &one["changed_since"], &one["from_merged_record"]), (&json!(1), &json!(true), &json!(false)));
        assert!(one["implant"]["removed_on"].is_null(), "{one}");
        let before = then(kept, "2020-01-01T00:00:00Z").await;
        assert_eq!((&before["implants"], &before["summary"]["state"]), (&json!([]), &json!("none-recorded")));

        // One on another record: on this one only while the two were merged.
        let r = server
            .post(&format!("/api/patients/{gone}/implants"))
            .json(&json!({ "implant": pacemaker() }))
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
            answer["implants"].as_array().unwrap().iter()
                .filter(|i| i["implant"]["device"] == "QUOKKA pacemaker")
                .map(|i| i["from_merged_record"].clone())
                .collect()
        };
        assert!(others(&then(kept, &apart).await).is_empty(), "not merged yet");
        assert_eq!(others(&then(kept, &merge.recorded_at).await), [json!(true)], "merged then");
        assert!(others(&then(kept, &now()).await).is_empty(), "apart again");

        for bad in ["", "?time=2026-01-01", "?time=2999-01-01T00:00:00Z"] {
            let r = server.get(&format!("{list}/as-at{bad}")).await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }
        let r = server
            .get(&format!("/api/patients/00000000-0000-4000-8000-000000000000/implants/as-at?time={written}"))
            .await;
        assert_eq!(r.status_code(), StatusCode::NOT_FOUND);

        // The audit row says which time was asked for, and no word of the device.
        let rows = sqlx::query("SELECT detail::text AS d FROM audit_events WHERE patient_ref = $1 AND detail->>'as_at' = $2")
            .bind(format!("Patient/{kept}"))
            .bind(&written)
            .fetch_all(&ctx.pool())
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].get::<String, _>("d").contains("stimulator"));
    })
    .await;
}

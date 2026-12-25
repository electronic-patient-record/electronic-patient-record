//! DB-gated, through the real router with login **on** (OM-4, H-090): the list across patients of disclosures the
//! patient was not told of whose day to look again has come. The app is booted with its own settings, so this file
//! runs inside `main.rs`.
//!
//! Covered: a disclosure not told with a day passed shows, oldest day first; one with a day ahead, one told, and one
//! entered in error do not; telling the patient takes one off; the item is a pointer with no words; the count; only the
//! clinical administrator reads it (403 for every other role tried, the patient included); the audit rows hold the count
//! and no words; the day comes on the site's day, not the UTC day.
//! Both steps follow active merges. A cut list keeps the oldest entries and resolves repeated patients.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_disclosure_reviews:: -- --ignored --test-threads=1
//! ```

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

const SECRET: &str = "Secret-words-shoebill";

/// Kept from the patient until `review_on`.
fn withheld(review_on: &str) -> Value {
    json!({ "disclosure": { "what": SECRET, "to": SECRET, "why": SECRET, "basis": "public-interest",
        "compelled": false, "decided_by": "Dr F", "disclosed_at": "2026-12-01T09:00:00Z",
        "told": "not-yet", "not_told_because": SECRET, "review_on": review_on } })
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_clinical_administrator_alone_sees_disclosures_due_a_look() {
    let idp = TestIdp::start().await;
    let roles = [
        "clinical-admin",
        "clinician",
        "nurse",
        "on-duty-clinician",
        "receptionist",
        "auditor",
        "patient",
    ];
    let map: Value = roles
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
            c["sub"] = json!(format!("0c4f1e2a-0000-4000-8000-0000000002{n:02}"));
        })
    };
    let admin = bearer(&token("clinical-admin", 10));
    // The treating team records a disclosure not told (decided 2026-12-09): a clinician on the care team.
    let doctor = bearer(&token("clinician", 11));
    let refused = [
        bearer(&token("clinician", 11)),
        bearer(&token("nurse", 12)),
        bearer(&token("on-duty-clinician", 13)),
        bearer(&token("receptionist", 14)),
        bearer(&token("auditor", 15)),
        bearer(&token("patient", 16)),
    ];

    request_with::<App, _, _>(&settings, |server, ctx| async move {
        let n = nanos();
        let family = format!("disclosurereviews{n}");
        let born = crate::birth_dates::unshared();
        let made = server
            .post("/api/patients")
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "drill": true, "patient": {
                "names": [{ "family": family, "given": [family] }], "birth_date": born },
                "override_reason": "test setup: a repeat run on one database" }))
            .await;
        assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
        let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
        let r = server
            .post(&format!("/api/patients/{pid}/relationships"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "relationship": { "subject": "0c4f1e2a-0000-4000-8000-000000000211",
                "kind": "care-team", "status": "active" }, "reason": "test" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
        let path = format!("/api/patients/{pid}/disclosures");
        let record = |body: Value| {
            let (server, doctor, path) = (&server, doctor.clone(), path.clone());
            async move {
                let r = server.post(&path).add_header(doctor.0, doctor.1).json(&body).await;
                assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
                r.json::<Value>()["id"].as_str().unwrap().to_string()
            }
        };
        // Days that sort before any other test's, so a long list cannot cut them off.
        let newer = record(withheld("2001-02-01")).await;
        let older = record(withheld("2001-01-01")).await;
        let ahead = record(withheld("2999-01-01")).await;
        let mistaken = record(withheld("2001-01-15")).await;
        let mut told = withheld("2001-01-01");
        told["disclosure"]["told"] = json!("yes");
        told["disclosure"]["told_at"] = json!("2026-12-02T09:00:00Z");
        told["disclosure"]["not_told_because"] = Value::Null;
        told["disclosure"]["review_on"] = Value::Null;
        let told = record(told).await;
        let r = server
            .post(&format!("{path}/{mistaken}/entered-in-error"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "expected_version": 1, "reason": "the wrong patient" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());

        let list = || {
            let (server, admin) = (&server, admin.clone());
            async move {
                let r = server.get("/api/disclosure-reviews").add_header(admin.0, admin.1).await;
                assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
                assert!(!r.text().contains(SECRET), "a pointer, with no words");
                r.json::<Value>()
            }
        };
        let mine = |body: &Value| -> Vec<String> {
            body["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["patient_id"] == json!(pid))
                .map(|i| i["disclosure_id"].as_str().unwrap().to_string())
                .collect()
        };
        let body = list().await;
        assert_eq!(mine(&body), vec![older.clone(), newer.clone()], "oldest day first; not ahead, told or in error");
        for id in [&ahead, &mistaken, &told] {
            assert!(!mine(&body).contains(id));
        }
        let item = body["items"].as_array().unwrap().iter().find(|i| i["disclosure_id"] == json!(older)).unwrap();
        assert_eq!(item["review_on"], "2001-01-01");
        assert_eq!(item["drill"], true, "the patient is a drill record, and the entry says so (EC-10)");
        assert_eq!(item["told"], "not-yet");
        assert_eq!(item["version"], 1);

        let count = server
            .get("/api/disclosure-reviews/count")
            .add_header(admin.0.clone(), admin.1.clone())
            .await;
        assert_eq!(count.status_code(), StatusCode::OK);
        assert!(count.json::<Value>()["open"].as_i64().unwrap() >= 2);

        for who in &refused {
            for route in ["/api/disclosure-reviews", "/api/disclosure-reviews/count"] {
                let r = server.get(route).add_header(who.0.clone(), who.1.clone()).await;
                assert_eq!(r.status_code(), StatusCode::FORBIDDEN, "{route}: {}", r.text());
            }
        }

        // Telling the patient takes it off.
        let r = server
            .post(&format!("{path}/{older}/told"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({ "expected_version": 1, "told_at": "2026-12-05T09:00:00Z" }))
            .await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(mine(&list().await), vec![newer.clone()]);

        // AD-39. A worklist points at the survivor, while the disclosure stays on its source.
        use electronic_patient_record::{links, patients_store};
        let db = ctx.pool();
        let person = patients_store::current(&db, &pid).await.unwrap().patient;
        let copy = async || patients_store::create_as(&db, "test", None, &person, true).await.unwrap().id;
        let middle = copy().await;
        let live = copy().await;
        let mark = async |chart: &str| server.post(&format!("/api/patients/{chart}/disclosures/{newer}/entered-in-error"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({"expected_version": 1, "reason": "wrong entry"})).await.status_code();
        assert_eq!(mark(&live).await, StatusCode::NOT_FOUND);
        let mut tx = db.begin().await.unwrap();
        links::merge(&mut *tx, &middle, &pid, "admin", "same person").await.unwrap();
        links::merge(&mut *tx, &live, &middle, "admin", "same person").await.unwrap();
        tx.commit().await.unwrap();
        let page = list().await;
        assert!(page["items"].as_array().unwrap().iter().any(|i|
            i["disclosure_id"] == newer && i["patient_id"] == live));
        let before = electronic_patient_record::disclosures_store::due_count(&db, electronic_patient_record::site::today()).await.unwrap();
        let r = server.post(&format!("/api/patients/{live}/disclosures/{newer}/told"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({"expected_version": 1, "told_at": "2026-12-05T09:00:00Z"})).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["patient_id"], pid);
        assert_eq!(mark(&live).await, StatusCode::CONFLICT);
        assert_eq!(electronic_patient_record::disclosures_store::due_count(&db, electronic_patient_record::site::today()).await.unwrap(), before - 1);
        let detail: Value = sqlx::query_scalar("SELECT detail FROM audit_events_all WHERE patient_ref = $1 AND detail->>'disclosure' = $2 AND action = 'U' AND outcome = 0")
            .bind(format!("Patient/{live}")).bind(&newer).fetch_one(&db).await.unwrap();
        assert_eq!(detail["records"], json!([pid]));
        let mut tx = db.begin().await.unwrap();
        links::unmerge(&mut *tx, &live, &middle, "admin", "different people").await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(mark(&live).await, StatusCode::NOT_FOUND);
        let r = server.post(&format!("/api/patients/{middle}/disclosures/{ahead}/entered-in-error"))
            .add_header(admin.0.clone(), admin.1.clone())
            .json(&json!({"expected_version": 1, "reason": "wrong entry"})).await;
        assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
        assert_eq!(r.json::<Value>()["patient_id"], pid);

        let rows = sqlx::query(
            "SELECT detail::text AS d FROM audit_events_all WHERE resource_ref = 'DisclosureReviews'",
        )
        .fetch_all(&ctx.pool())
        .await
        .unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            let d = row.get::<String, _>("d");
            assert!(d.contains("\"due\""), "{d}");
            assert!(!d.contains(SECRET));
        }
    })
    .await;
}

/// Today is the site's day (`EPR_SITE_TIME_ZONE`), not the UTC day. Kiritimati (UTC+14) and Pago Pago (UTC-11) are
/// 25 hours apart, so their days always differ: a day to look again that is today at Kiritimati has come there and is
/// still ahead at Pago Pago, whatever the hour the test runs.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_day_to_look_again_comes_on_the_site_s_day() {
    let idp = TestIdp::start().await;
    let role_map = json!({ "clinical-admin": { "role": ["clinical-admin"] }, "clinician": { "role": ["clinician"] } })
        .to_string();
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let admin = bearer(&idp.token(|c| {
        c["realm_access"] = json!({ "roles": ["clinical-admin"] });
        c["sub"] = json!("0c4f1e2a-0000-4000-8000-000000000230");
    }));
    const DOCTOR: &str = "0c4f1e2a-0000-4000-8000-000000000231";
    let doctor = bearer(&idp.token(|c| {
        c["realm_access"] = json!({ "roles": ["clinician"] });
        c["sub"] = json!(DOCTOR);
    }));
    let east_today = jiff::tz::TimeZone::get("Pacific/Kiritimati")
        .unwrap()
        .to_datetime(jiff::Timestamp::now())
        .date()
        .to_string();
    let settings = |zone: &'static str| -> Vec<(String, String)> {
        vec![
            ("DB_URL".into(), db_url.clone()),
            ("EPR_REQUIRE_AUTH".into(), "true".into()),
            ("EPR_KEYCLOAK_URL".into(), idp.base_url.clone()),
            ("EPR_KEYCLOAK_REALM".into(), REALM.into()),
            ("EPR_KEYCLOAK_AUDIENCES".into(), AUDIENCE.into()),
            ("EPR_KEYCLOAK_ROLE_MAP".into(), role_map.clone()),
            ("EPR_SITE_TIME_ZONE".into(), zone.into()),
        ]
    };
    let listed = |zone: &'static str, pid: Option<String>| {
        let owned = settings(zone);
        let (admin, doctor, east_today) = (admin.clone(), doctor.clone(), east_today.clone());
        async move {
            let pairs: Vec<(&str, &str)> = owned
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let found = std::sync::Arc::new(std::sync::Mutex::new((String::new(), false)));
            let out = found.clone();
            request_with::<App, _, _>(&pairs, |server, _ctx| async move {
                let pid =
                    match pid {
                        Some(p) => p,
                        None => {
                            let n = nanos();
                            let family = format!("disclosurezone{n}");
                            let made = server
                                .post("/api/patients")
                                .add_header(admin.0.clone(), admin.1.clone())
                                .json(&json!({ "patient": {
                                "names": [{ "family": family, "given": [family] }],
                                "birth_date": crate::birth_dates::unshared() },
                                "override_reason": "test setup: a repeat run on one database" }))
                                .await;
                            assert_eq!(made.status_code(), StatusCode::CREATED, "{}", made.text());
                            let pid = made.json::<Value>()["id"].as_str().unwrap().to_string();
                            let r = server
                            .post(&format!("/api/patients/{pid}/relationships"))
                            .add_header(admin.0.clone(), admin.1.clone())
                            .json(&json!({ "relationship": { "subject": DOCTOR, "kind": "care-team",
                                "status": "active" }, "reason": "test" }))
                            .await;
                            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
                            let r = server
                                .post(&format!("/api/patients/{pid}/disclosures"))
                                .add_header(doctor.0.clone(), doctor.1.clone())
                                .json(&withheld(&east_today))
                                .await;
                            assert_eq!(r.status_code(), StatusCode::CREATED, "{}", r.text());
                            pid
                        }
                    };
                let r = server
                    .get("/api/disclosure-reviews")
                    .add_header(admin.0, admin.1)
                    .await;
                assert_eq!(r.status_code(), StatusCode::OK, "{}", r.text());
                let body = r.json::<Value>();
                let here = body["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["patient_id"] == json!(pid));
                assert!(
                    here || body["more"] == json!(false),
                    "a list cut short cannot say"
                );
                *out.lock().unwrap() = (pid, here);
            })
            .await;
            found.lock().unwrap().clone()
        }
    };
    let (pid, at_kiritimati) = listed("Pacific/Kiritimati", None).await;
    assert!(at_kiritimati, "today at Kiritimati: the day has come there");
    let (_, at_pago_pago) = listed("Pacific/Pago_Pago", Some(pid)).await;
    assert!(!at_pago_pago, "a day or two ahead at Pago Pago: not yet");
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_full_page_resolves_repeated_sources_and_keeps_each_disclosure() {
    use electronic_patient_record::{MIGRATOR, disclosures_store};
    let pool = sqlx::PgPool::connect(&std::env::var("DB_URL").unwrap())
        .await
        .unwrap();
    MIGRATOR.run(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let ids: Vec<String> =
        sqlx::query_scalar("SELECT gen_random_uuid()::text FROM generate_series(1,4)")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    for pair in ids[..3].windows(2) {
        sqlx::query("INSERT INTO patient_link_versions(link_id, version, author, reason, source_patient_id, target_patient_id, status)
                     VALUES (gen_random_uuid(), 1, 'fixture', 'same person', $1::uuid, $2::uuid, 'active')")
            .bind(&pair[0]).bind(&pair[1]).execute(&mut *tx).await.unwrap();
    }
    sqlx::query("INSERT INTO disclosure_versions(disclosure_id, patient_id, version, author, state, basis, told, body)
        SELECT gen_random_uuid(), CASE WHEN n % 2 = 0 THEN $1::uuid ELSE $2::uuid END, 1, 'fixture', 'recorded', 'law', 'no',
            jsonb_build_object('review_on', to_char(date '0001-01-01' + n, 'YYYY-MM-DD'))
        FROM generate_series(1,51) AS n")
        .bind(&ids[0]).bind(&ids[3]).execute(&mut *tx).await.unwrap();
    let page = disclosures_store::due(&mut *tx, jiff::civil::date(1, 3, 1))
        .await
        .unwrap();
    assert!(page.more);
    assert_eq!(page.len(), 50);
    assert_eq!(
        page.iter()
            .map(|i| &i.disclosure_id)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        50
    );
    for (index, item) in page.iter().enumerate() {
        let expected = if index % 2 == 0 { &ids[3] } else { &ids[2] };
        assert_eq!(&item.patient_id, expected);
    }
    assert!(page.windows(2).all(|w| w[0].review_on < w[1].review_on));
    tx.rollback().await.unwrap();
}

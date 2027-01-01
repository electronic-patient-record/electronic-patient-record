//! DB-gated, through the real router with login on (OF-4, decided 2026-12-09): a large export is queued, encrypted,
//! expires and is logged. An auditor asks for an export of the trail and is answered at once with a job; the worker
//! writes it sealed; the auditor who asked fetches it, the same bytes the job's digest names; nobody else sees the job;
//! at expiry the file is deleted and a fetch is told it is gone; each step is an audit row. With no export key nothing
//! is queued.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_exports:: -- --ignored --test-threads=1
//! ```

use authentication_verifier::test_idp::{AUDIENCE, REALM, TestIdp};
use axa_test::prelude::request_with;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use electronic_patient_record::app::App;
use electronic_patient_record::exports;
use electronic_patient_record::pool::Pool;
use electronic_patient_record::runtime::{Runtime, Settings};
use serde_json::{Value, json};
use sqlx::Row;
use std::sync::Arc;

const KEY: &str = "5f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn bearer(token: &str) -> (HeaderName, HeaderValue) {
    (
        HeaderName::from_static("authorization"),
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    )
}

fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_export_is_queued_sealed_fetched_by_its_asker_alone_expires_and_each_step_is_logged() {
    let idp = TestIdp::start().await;
    let map = json!({ "auditor": { "role": ["auditor"] }, "clinician": { "role": ["clinician"] } })
        .to_string();
    let db_url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let base: Vec<(&str, &str)> = vec![
        ("DB_URL", &db_url),
        ("EPR_REQUIRE_AUTH", "true"),
        ("EPR_KEYCLOAK_URL", &idp.base_url),
        ("EPR_KEYCLOAK_REALM", REALM),
        ("EPR_KEYCLOAK_AUDIENCES", AUDIENCE),
        ("EPR_KEYCLOAK_ROLE_MAP", &map),
    ];
    let n = stamp();
    let asker_sub = format!("0e7a0000-0000-4000-8000-{:012x}", n % 0xffff_ffff_ffff);
    let other_sub = format!("0e7b0000-0000-4000-8000-{:012x}", n % 0xffff_ffff_ffff);
    let token = |role: &str, sub: &str| {
        idp.token(|c| {
            c["realm_access"] = json!({ "roles": [role] });
            c["sub"] = json!(sub);
        })
    };
    let asker = bearer(&token("auditor", &asker_sub));
    let other = bearer(&token("auditor", &other_sub));
    let clinician = bearer(&token("clinician", "0e7c0000-0000-4000-8000-000000000001"));
    let purpose = (
        HeaderName::from_static("x-purpose-of-use"),
        HeaderValue::from_static("audit"),
    );

    // With no export key, nothing is queued.
    request_with::<App, _, _>(&base, |server, _ctx| {
        let (asker, purpose) = (asker.clone(), purpose.clone());
        async move {
            let r = server
                .post("/api/audit/exports?format=ndjson")
                .add_header(asker.0, asker.1)
                .add_header(purpose.0, purpose.1)
                .await;
            assert_eq!(r.status_code(), StatusCode::NOT_FOUND, "{}", r.text());
            assert!(r.text().contains("not offered"), "{}", r.text());
        }
    })
    .await;

    let mut keyed = base.clone();
    keyed.push(("EPR_EXPORT_KEY", KEY));
    let runtime = Arc::new(Runtime::with_settings(Settings::from_pairs(&keyed)));
    request_with::<App, _, _>(&keyed, |server, ctx| async move {
        let get = |path: String, who: (HeaderName, HeaderValue)| {
            let (server, purpose) = (&server, purpose.clone());
            async move {
                server
                    .get(&path)
                    .add_header(who.0, who.1)
                    .add_header(purpose.0, purpose.1)
                    .await
            }
        };
        // Rows for the asker to export: three searches of the trail, each an audit row in their name.
        for _ in 0..3 {
            assert_eq!(get("/api/audit".into(), asker.clone()).await.status_code(), StatusCode::OK);
        }
        let ask = format!("/api/audit/exports?agent={asker_sub}&format=ndjson");
        let r = server
            .post(&ask)
            .add_header(clinician.0.clone(), clinician.1.clone())
            .add_header(purpose.0.clone(), purpose.1.clone())
            .await;
        assert_eq!(r.status_code(), StatusCode::FORBIDDEN, "a clinician may not export the trail");
        let r = server
            .post(&ask)
            .add_header(asker.0.clone(), asker.1.clone())
            .add_header(purpose.0.clone(), purpose.1.clone())
            .await;
        assert_eq!(r.status_code(), StatusCode::ACCEPTED, "{}", r.text());
        let job = r.json::<Value>();
        let id = job["id"].as_str().unwrap().to_string();
        assert_eq!(job["state"], "queued");
        assert!(job["expires_at"].as_str().unwrap() > job["requested_at"].as_str().unwrap());
        let job_path = format!("/api/audit/exports/{id}");
        let file_path = format!("{job_path}/file");
        // Nobody else sees it, not even another auditor; the asker cannot have it before it is written.
        assert_eq!(get(job_path.clone(), other.clone()).await.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(get(file_path.clone(), other.clone()).await.status_code(), StatusCode::NOT_FOUND);
        let early = get(file_path.clone(), asker.clone()).await.status_code();
        assert!(matches!(early, StatusCode::CONFLICT | StatusCode::OK), "{early}");

        // The worker writes it (the service's own worker may have got there first).
        let pass = Runtime::scope(runtime.clone(), exports::run_once(&ctx.pool())).await.unwrap();
        assert_eq!(pass.failed, 0);
        let job = get(job_path.clone(), asker.clone()).await.json::<Value>();
        assert_eq!(job["state"], "ready", "{job}");
        // The three searches, and the request itself, which is an audit row in the asker's name written before the job
        // ran.
        assert_eq!(job["rows"], 4, "{job}");
        assert_eq!(job["truncated"], false);

        // Sealed at rest: the stored file does not hold the asker's id in the clear.
        let sealed: Vec<u8> = sqlx::query("SELECT ciphertext FROM export_files WHERE job_id = $1::uuid")
            .bind(&id)
            .fetch_one(&ctx.pool())
            .await
            .unwrap()
            .get("ciphertext");
        assert!(!sealed.windows(asker_sub.len()).any(|w| w == asker_sub.as_bytes()));

        // Fetched, it is the rows asked for, and the bytes the job's digest names.
        let file = get(file_path.clone(), asker.clone()).await;
        assert_eq!(file.status_code(), StatusCode::OK, "{}", file.text());
        assert_eq!(file.header("cache-control"), "no-store");
        let body = file.text();
        let lines: Vec<Value> = body.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 4);
        assert!(lines.iter().all(|l| l["agent"] == asker_sub.as_str()), "{body}");
        use sha2::Digest as _;
        let digest: String = sha2::Sha256::digest(body.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(job["sha256"], digest.as_str());

        // A date that is no date, or an unknown action, is refused when asked for, not after it is queued (AD-59).
        for bad in ["from=yesterday", "action=Z", "outcome=3"] {
            let r = server
                .post(&format!("/api/audit/exports?{bad}"))
                .add_header(asker.0.clone(), asker.1.clone())
                .add_header(purpose.0.clone(), purpose.1.clone())
                .await;
            assert_eq!(r.status_code(), StatusCode::BAD_REQUEST, "{bad}: {}", r.text());
        }

        // At expiry the file is deleted, the job says so, and a fetch is told it is gone.
        sqlx::query("UPDATE export_jobs SET expires_at = requested_at + interval '1 microsecond' WHERE id = $1::uuid")
            .bind(&id)
            .execute(&ctx.pool())
            .await
            .unwrap();
        // Before the worker has run, too: a file is not served past its time (AD-58).
        assert_eq!(get(file_path.clone(), asker.clone()).await.status_code(), StatusCode::GONE);
        Runtime::scope(runtime.clone(), exports::run_once(&ctx.pool())).await.unwrap();
        let job = get(job_path.clone(), asker.clone()).await.json::<Value>();
        assert_eq!(job["state"], "expired", "{job}");
        assert_eq!(get(file_path.clone(), asker.clone()).await.status_code(), StatusCode::GONE);
        let files: i64 = sqlx::query("SELECT count(*) AS n FROM export_files WHERE job_id = $1::uuid")
            .bind(&id)
            .fetch_one(&ctx.pool())
            .await
            .unwrap()
            .get("n");
        assert_eq!(files, 0);
        // A job is never deleted.
        assert!(sqlx::query("DELETE FROM export_jobs WHERE id = $1::uuid").bind(&id).execute(&ctx.pool()).await.is_err());

        // Each step is an audit row: asked, written, fetched, expired.
        let steps: Vec<(String, String, Value)> = sqlx::query(
            "SELECT action::text AS action, agent, detail FROM audit_events WHERE resource_ref = $1 ORDER BY id",
        )
        .bind(format!("ExportJob/{id}"))
        .fetch_all(&ctx.pool())
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get("action"), r.get("agent"), r.get("detail")))
        .collect();
        let shape: Vec<(&str, &str, &str)> = steps
            .iter()
            .map(|(a, who, d)| (a.as_str(), who.as_str(), d["state"].as_str().unwrap_or("asked")))
            .collect();
        assert_eq!(
            shape,
            vec![
                ("C", asker_sub.as_str(), "asked"),
                ("C", asker_sub.as_str(), "ready"),
                ("R", asker_sub.as_str(), "asked"),
                ("D", exports::WORKER_AGENT, "expired"),
            ],
            "{steps:?}"
        );
        assert_eq!(steps[0].2["criteria"], json!(["agent"]), "the names of the criteria, not their values");
        assert!(!steps.iter().any(|(_, _, d)| d.to_string().contains(&asker_sub)));
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn only_the_current_unexpired_export_claim_can_publish_or_fail() {
    // An audit-refusal test can queue an unrelated export on the shared database.
    // Compete for exactly one job even when those tests run in the same half of the suite.
    let scratch = crate::scratch::Scratch::new().await;
    let db = scratch.db.clone();
    let ask = async || {
        exports::request(&db, "audit", "csv", &json!([]), &[], "test", "audit")
            .await
            .unwrap()
    };
    let job = ask().await;
    let (left, right) = tokio::join!(exports::take(&db), exports::take(&db));
    let mut claims: Vec<_> = [left.unwrap(), right.unwrap()]
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(claims.len(), 1);
    let first = claims.pop().unwrap();
    assert_eq!(first.id, job.id);
    sqlx::query(
        "UPDATE export_jobs SET started_at = now() - interval '16 minutes' WHERE id = $1::uuid",
    )
    .bind(&job.id)
    .execute(&db)
    .await
    .unwrap();
    let mut next = exports::take(&db).await.unwrap().unwrap();
    assert_eq!(next.id, job.id);
    assert_ne!(first.started_at, next.started_at);
    assert_eq!((first.attempt, next.attempt), (1, 2));
    // The current claim can be renewed, so a long build keeps it; the overtaken one cannot (AD-59).
    let mut overtaken = first.clone();
    assert!(!exports::renew(&db, &mut overtaken).await.unwrap());
    let claimed = next.started_at;
    assert!(exports::renew(&db, &mut next).await.unwrap());
    assert_ne!(claimed, next.started_at);
    let file = || exports::Written {
        body: b"test".to_vec(),
        rows: 1,
        truncated: false,
        next_before: None,
    };
    let key = exports::key_from_hex(KEY).unwrap();
    assert!(exports::finish(&db, &key, &first, file()).await.is_err());
    assert!(!exports::fail(&db, &first, "stale").await.unwrap());
    assert!(exports::sealed_file(&db, &job.id).await.unwrap().is_none());
    exports::finish(&db, &key, &next, file()).await.unwrap();
    assert!(!exports::fail(&db, &next, "already ready").await.unwrap());
    let expired = ask().await;
    let claim = exports::take(&db).await.unwrap().unwrap();
    sqlx::query("UPDATE export_jobs SET expires_at = requested_at + interval '1 microsecond' WHERE id = $1::uuid")
        .bind(&expired.id).execute(&db).await.unwrap();
    exports::expire(&db).await.unwrap();
    assert!(exports::finish(&db, &key, &claim, file()).await.is_err());
    assert!(!exports::fail(&db, &claim, "late").await.unwrap());
    let failed = ask().await;
    let claim = exports::take(&db).await.unwrap().unwrap();
    assert!(exports::fail(&db, &claim, "fixture").await.unwrap());
    assert!(!exports::fail(&db, &claim, "twice").await.unwrap());
    for (id, state) in [
        (job.id, "ready"),
        (expired.id, "expired"),
        (failed.id, "failed"),
    ] {
        let events: Vec<String> = sqlx::query_scalar(
            "SELECT detail->>'state' FROM audit_events_all
            WHERE resource_ref = $1 AND detail->>'state' IN ('ready','expired','failed')",
        )
        .bind(format!("ExportJob/{id}"))
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(events, [state]);
    }
    scratch.finish().await;
}

/// AD-59: a job that has been claimed three times without an end, as when writing it stops the process, is failed.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn an_export_that_never_finishes_is_failed_after_three_attempts() {
    let scratch = crate::scratch::Scratch::new().await;
    let db = scratch.db.clone();
    let job = exports::request(&db, "audit", "csv", &json!([]), &[], "test", "audit")
        .await
        .unwrap();
    for _ in 0..3 {
        assert_eq!(exports::take(&db).await.unwrap().unwrap().id, job.id);
        sqlx::query(
            "UPDATE export_jobs SET started_at = now() - interval '16 minutes' WHERE id = $1::uuid",
        )
        .bind(&job.id)
        .execute(&db)
        .await
        .unwrap();
    }
    let keyed = Arc::new(Runtime::with_settings(Settings::from_pairs(&[(
        "EPR_EXPORT_KEY",
        KEY,
    )])));
    let pass = Runtime::scope(keyed, exports::run_once(&db)).await.unwrap();
    assert_eq!((pass.ready, pass.failed), (0, 1));
    let now = exports::get(&db, &job.id).await.unwrap().unwrap();
    assert_eq!(now.state, exports::State::Failed);
    scratch.finish().await;
}

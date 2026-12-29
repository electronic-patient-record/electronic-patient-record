//! Request limits (OS-2): the limit trips, `Retry-After` is set, the body says so, a request with no
//! subject is not counted, the compare call has its own limit, and the first refusal in a window is an
//! audit row. The router tests need no database (a disconnected connection fails the audit write, which
//! is counted, not fatal); the audit test is database-gated.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main http_rate_limit:: -- --ignored --test-threads=1
//! ```

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::middleware::{self, Next};
use axum::routing::{get, post};
use electronic_patient_record::auth::Agent;
use electronic_patient_record::authz::request_id_mw;
use electronic_patient_record::metrics;
use electronic_patient_record::rate_limit::{self, Limiters, Limits};
use sqlx::{PgPool, Row};
use std::num::NonZeroU32;
use tower::ServiceExt;

/// A router whose caller is the subject named in `X-Test-Subject` (none when absent), as the
/// authentication middleware would have set it.
fn app(db: PgPool, general: u32, compare: u32) -> Router {
    let limiters = Limiters::new(Limits {
        general: NonZeroU32::new(general).unwrap(),
        compare: NonZeroU32::new(compare).unwrap(),
    });
    let routes = Router::new()
        .route("/api/things", get(|| async { "ok" }))
        .route("/fhir/R4/Patient", get(|| async { "ok" }))
        .route("/api/patients/compare", post(|| async { "ok" }));
    rate_limit::layer(routes, limiters, db).layer(middleware::from_fn(
        |mut req: Request<Body>, next: Next| async move {
            if let Some(s) = req
                .headers()
                .get("x-test-subject")
                .and_then(|v| v.to_str().ok())
            {
                let agent = Agent(s.to_string());
                req.extensions_mut().insert(agent);
            }
            next.run(req).await
        },
    ))
}

fn request(method: Method, path: &str, subject: Option<&str>) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(path);
    if let Some(s) = subject {
        b = b.header("x-test-subject", s);
    }
    b.body(Body::empty()).unwrap()
}

#[tokio::test]
async fn a_subject_past_its_limit_gets_429_with_retry_after() {
    let app = app(
        sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(100))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .unwrap(),
        2,
        2,
    );
    let before = metrics::RATE_LIMITED.get();
    for _ in 0..2 {
        let res = app
            .clone()
            .oneshot(request(Method::GET, "/api/things", Some("dr-limit")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }
    let res = app
        .clone()
        .oneshot(request(Method::GET, "/api/things", Some("dr-limit")))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait: u64 = res.headers()[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    assert_eq!(res.headers()["ratelimit-limit"], "2");
    assert_eq!(res.headers()["ratelimit-remaining"], "0");
    assert_eq!(res.headers()["content-type"], "application/problem+json");
    let body = axum::body::to_bytes(res.into_body(), 1 << 16)
        .await
        .unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("too many requests"), "{text}");
    assert!(text.contains("retry_after_seconds"), "{text}");
    assert!(metrics::RATE_LIMITED.get() > before);
    // Another subject is not affected.
    let other = app
        .oneshot(request(Method::GET, "/api/things", Some("dr-other")))
        .await
        .unwrap();
    assert_eq!(other.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_request_with_no_subject_is_not_counted() {
    let app = app(
        sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(100))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .unwrap(),
        1,
        1,
    );
    for _ in 0..5 {
        let res = app
            .clone()
            .oneshot(request(Method::GET, "/api/things", None))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }
}

#[tokio::test]
async fn compare_has_its_own_limit_and_counts_apart_from_the_rest() {
    let app = app(
        sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(100))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .unwrap(),
        100,
        1,
    );
    let first = app
        .clone()
        .oneshot(request(
            Method::POST,
            "/api/patients/compare",
            Some("dr-cmp"),
        ))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let second = app
        .clone()
        .oneshot(request(
            Method::POST,
            "/api/patients/compare",
            Some("dr-cmp"),
        ))
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
    // The general limit is still open for the same subject.
    let other = app
        .oneshot(request(Method::GET, "/api/things", Some("dr-cmp")))
        .await
        .unwrap();
    assert_eq!(other.status(), StatusCode::OK);
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_first_refusal_in_a_window_is_one_audit_row() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let db = PgPool::connect(&url).await.expect("connect");
    electronic_patient_record::MIGRATOR
        .run(&db)
        .await
        .expect("migrate");
    let subject = format!(
        "dr-audit-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let app = app(db.clone(), 1, 1).layer(middleware::from_fn(request_id_mw));
    for (id, expected) in [
        ("allowed", StatusCode::OK),
        ("first;refusal", StatusCode::TOO_MANY_REQUESTS),
        ("later-2", StatusCode::TOO_MANY_REQUESTS),
        ("later-3", StatusCode::TOO_MANY_REQUESTS),
    ] {
        let mut req = request(Method::GET, "/api/things", Some(&subject));
        req.headers_mut()
            .insert("x-request-id", id.parse().unwrap());
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), expected);
    }
    let rows = sqlx::query(
        "SELECT detail->>'request_id' AS request_id FROM audit_events
             WHERE agent = $1 AND resource_ref = 'rate-limit' AND outcome = 4",
    )
    .bind(subject)
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(rows.len(), 1, "three refusals, one audit row");
    assert_eq!(
        rows[0].get::<Option<String>, _>("request_id").as_deref(),
        Some("firstrefusal")
    );
}

#[tokio::test]
async fn a_counted_answer_says_what_is_left_and_a_fhir_refusal_is_an_operation_outcome() {
    let app = app(
        sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(100))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .unwrap(),
        1,
        1,
    );
    let first = app
        .clone()
        .oneshot(request(Method::GET, "/fhir/R4/Patient", Some("dr-fhir")))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers()["ratelimit-limit"], "1");
    assert_eq!(first.headers()["ratelimit-remaining"], "0");
    let refused = app
        .clone()
        .oneshot(request(Method::GET, "/fhir/R4/Patient", Some("dr-fhir")))
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(refused.headers().contains_key(header::RETRY_AFTER));
    assert_eq!(refused.headers()["content-type"], "application/fhir+json");
    let body = axum::body::to_bytes(refused.into_body(), 1 << 16)
        .await
        .unwrap();
    let outcome: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(outcome["resourceType"], "OperationOutcome");
    // An uncounted request gets no headers.
    let anonymous = app
        .oneshot(request(Method::GET, "/api/things", None))
        .await
        .unwrap();
    assert!(!anonymous.headers().contains_key("ratelimit-limit"));
}

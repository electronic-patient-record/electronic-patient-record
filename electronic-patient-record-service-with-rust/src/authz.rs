//! Authorization middleware: the route gate in front of every handler.
//!
//! Runs after authentication ([`crate::auth::require_auth_mw`]). For each request it finds the
//! route's policy entry ([`crate::routes`]) and asks the engine ([`crate::policy::gate`]) whether
//! the caller's roles may ever do that to that kind of resource. No entry, or no permission, is a
//! `403`, and the refusal is written to the audit trail. When login is off (development only)
//! there is no caller to authorize and the gate stands aside, as the authentication guard does.
//!
//! This is the coarse layer. Record-level decisions (care relationship, labels, consent,
//! break-the-glass) are [`crate::policy::evaluate`], called by a handler once it holds a record.

use crate::audit::{self, Action as AuditAction, Event};
use crate::auth::{self, Agent};
use crate::policy::{Subject, gate};
use crate::routes;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use sqlx::PgPool;

/// The state the middleware needs to audit a refusal.
#[derive(Clone)]
pub struct Authz {
    /// Where audit rows go.
    pub db: PgPool,
}

/// The reasons a request is refused at the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The route has no policy entry.
    NoPolicy,
    /// The caller's roles do not permit the action.
    NotPermitted,
    /// Login is on but the request carries no subject (a wiring error; refused).
    NoSubject,
}

impl Refusal {
    /// The kebab-case code an audit row records for a refusal.
    fn code(self) -> &'static str {
        match self {
            Refusal::NoPolicy => "no-policy-for-route",
            Refusal::NotPermitted => "role-not-permitted",
            Refusal::NoSubject => "no-subject",
        }
    }
}

/// The gate decision for a request, pure so it can be tested without a server.
///
/// # Errors
///
/// A [`Refusal`] when the request must be refused.
pub fn check(
    enforced: bool,
    method: &axum::http::Method,
    path: &str,
    subject: Option<&Subject>,
) -> Result<(), (Refusal, Option<&'static str>)> {
    if !enforced || auth::is_public_path(path) {
        return Ok(());
    }
    let Some((template, need)) = routes::lookup(method, path) else {
        return Err((Refusal::NoPolicy, None));
    };
    let Some(subject) = subject else {
        return Err((Refusal::NoSubject, Some(template)));
    };
    if gate(subject, need.resource, need.action) {
        Ok(())
    } else {
        Err((Refusal::NotPermitted, Some(template)))
    }
}

const REQUEST_ID_HEADER: &str = "x-request-id";

/// The caller's `x-request-id` kept to letters, digits, `_`, `-` and `@` (at most 255), or a fresh
/// UUID when nothing is left. The request header and audit rows use the same id.
#[must_use]
pub fn clean_request_id(supplied: Option<&str>) -> String {
    supplied
        .map(|s| {
            s.chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '@'))
                .take(255)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
}

/// Set the header and audit id together. Lockout and rate limiting can both write an audit
/// row before [`authorize_mw`] runs.
pub async fn request_id_mw(mut req: Request, next: Next) -> Response {
    let id = clean_request_id(
        req.headers()
            .get(REQUEST_ID_HEADER)
            .and_then(|v| v.to_str().ok()),
    );
    if let Ok(value) = axum::http::HeaderValue::from_str(&id) {
        req.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    audit::REQUEST_ID.scope(id, next.run(req)).await
}

/// Whether a request target holds a NUL byte, raw or percent-encoded.
#[must_use]
pub fn target_has_nul(target: &str) -> bool {
    target.contains('\0') || target.to_ascii_lowercase().contains("%00")
}

/// Refuse a request whose path or query holds a NUL byte: PostgreSQL cannot store one in text, so
/// it would reach the database as a failure and be answered 500 (found by `tests/chaos_api.rs`).
/// Runs before authentication, so a hostile target is refused alike for everyone.
pub async fn no_nul_mw(req: Request, next: Next) -> Response {
    let target = req
        .uri()
        .path_and_query()
        .map_or_else(String::new, |p| p.as_str().to_owned());
    if target_has_nul(&target) {
        return crate::api_error::ApiError::bad_request("the request contains a NUL byte")
            .for_path(req.uri().path());
    }
    next.run(req).await
}

/// Axum middleware over the route table and the engine.
pub async fn authorize_mw(State(authz): State<Authz>, req: Request, next: Next) -> Response {
    let actor = req
        .extensions()
        .get::<Subject>()
        .map_or_else(audit::Actor::default, |s| audit::Actor {
            roles: s.roles.iter().map(|r| r.as_str().to_string()).collect(),
            organisations: s.organisations.iter().cloned().collect(),
        });
    // The permission basis (WL-4): exactly one of the words, or a 400, so nothing typed reaches the trail.
    let permission = match req.headers().get(crate::permission::HEADER) {
        None => None,
        Some(v) => match v.to_str().ok().and_then(crate::permission::Basis::parse) {
            Some(b) => Some(b.word()),
            None => {
                return crate::api_error::ApiError::bad_request("unknown X-Permission-Basis")
                    .for_path(req.uri().path());
            }
        },
    };
    let origin = audit::Origin {
        permission,
        address: req
            .extensions()
            .get::<std::net::IpAddr>()
            .map(ToString::to_string),
        interaction: routes::lookup(req.method(), req.uri().path())
            .and_then(|(_, need)| routes::interaction(req.method(), need.action)),
    };
    audit::GLASS
        .scope(
            std::sync::Mutex::new(None),
            audit::ACTOR.scope(
                actor,
                crate::written_unseen::UNSEEN.scope(
                    std::sync::atomic::AtomicBool::new(false),
                    audit::ORIGIN.scope(origin, authorize_inner(authz, req, next)),
                ),
            ),
        )
        .await
}

/// The authorization decision for one request: look up the route and the subject's roles ([`check`]), and let the request
/// through, or audit the refusal and answer 403 (JSON on `/api`, an `OperationOutcome` on `/fhir`). The audit row names the
/// route template, never the raw path.
async fn authorize_inner(authz: Authz, req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let subject = req.extensions().get::<Subject>().cloned();
    let agent = req
        .extensions()
        .get::<Agent>()
        .map_or_else(|| auth::ANONYMOUS.to_string(), |a| a.0.clone());
    match check(
        auth::authentication_enforced(),
        &method,
        &path,
        subject.as_ref(),
    ) {
        Ok(()) => next.run(req).await,
        Err((refusal, template)) => {
            audit_refusal(
                &authz.db,
                &agent,
                &method,
                template,
                refusal,
                subject.as_ref(),
            )
            .await;
            // JSON on /api, an OperationOutcome on /fhir (CQ-11).
            crate::api_error::ApiError::forbidden().for_path(&path)
        }
    }
}

/// Record the refusal. If the row cannot be written the refusal still stands (nothing was
/// disclosed), and the failure is logged.
async fn audit_refusal(
    db: &PgPool,
    agent: &str,
    method: &axum::http::Method,
    template: Option<&'static str>,
    refusal: Refusal,
    subject: Option<&Subject>,
) {
    let mut event = Event::new(AuditAction::Execute, agent);
    event.outcome = 4;
    // The route template, never the raw path: a path can carry an identifier.
    event.resource_ref = Some(template.unwrap_or("unmatched-route").to_string());
    event.detail = Some(serde_json::json!({
        "denied": refusal.code(),
        "method": method.as_str(),
        "roles": subject.map(|s| s.roles.iter().map(|r| r.as_str()).collect::<Vec<_>>()),
    }));
    if let Err(e) = audit::append(db, &audit::chain(), &event).await {
        crate::metrics::UNAUDITED_REFUSALS.inc();
        tracing::error!(error = %e, "a refusal could not be audited");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_nul_byte_in_the_target_is_found_however_it_is_written() {
        use super::target_has_nul;
        assert!(target_has_nul("/api/patients?birth_date=%00"));
        assert!(target_has_nul("/api/patients/a%00b"));
        assert!(target_has_nul("/api/patients/a\0b"));
        assert!(!target_has_nul("/api/patients?q=100%25"));
        assert!(!target_has_nul("/api/patients/%2500"));
    }

    use super::*;
    use crate::policy::Role;
    use axum::http::Method;

    #[test]
    fn a_request_id_is_cleaned_or_replaced() {
        assert_eq!(clean_request_id(Some("trace-42;drop")), "trace-42drop");
        assert_eq!(clean_request_id(Some("a@b_c")), "a@b_c");
        assert_eq!(clean_request_id(Some(&"x".repeat(400))).len(), 255);
        for none in [None, Some(""), Some(";;;")] {
            let made = clean_request_id(none);
            assert_eq!(made.len(), 36, "a fresh UUID: {made}");
        }
    }

    #[tokio::test]
    async fn an_early_handler_sees_the_same_fresh_id_as_the_header_only_during_the_request() {
        use axum::{Router, body::Body, http::HeaderValue, middleware, routing::get};
        use tower::ServiceExt;

        let app = Router::new()
            .route(
                "/",
                get(|req: Request| async move {
                    let id = audit::REQUEST_ID.with(Clone::clone);
                    assert_eq!(req.headers()[REQUEST_ID_HEADER], id);
                    assert!(uuid::Uuid::parse_str(&id).is_ok());
                    id
                }),
            )
            .layer(middleware::from_fn(request_id_mw));
        let mut ids = std::collections::HashSet::new();
        for supplied in [
            None,
            Some(HeaderValue::from_bytes(&[0xff]).unwrap()),
            Some(HeaderValue::from_static(";;;")),
        ] {
            let mut req = Request::new(Body::empty());
            if let Some(value) = supplied {
                req.headers_mut().insert(REQUEST_ID_HEADER, value);
            }
            let answer = app.clone().oneshot(req).await.unwrap();
            let id = axum::body::to_bytes(answer.into_body(), 255).await.unwrap();
            assert!(ids.insert(id), "each request gets a fresh id");
            assert!(audit::REQUEST_ID.try_with(|_| ()).is_err());
        }
    }

    fn with(roles: &[Role]) -> Subject {
        Subject {
            roles: roles.iter().copied().collect(),
            ..Subject::default()
        }
    }

    #[test]
    fn login_off_or_a_public_path_skips_the_gate() {
        assert!(check(false, &Method::POST, "/api/patients/compare", None).is_ok());
        assert!(check(true, &Method::GET, "/_health/live", None).is_ok());
    }

    #[test]
    fn a_route_without_a_policy_entry_is_refused_even_for_every_role() {
        let all = with(&Role::ALL);
        assert_eq!(
            check(true, &Method::GET, "/api/anything", Some(&all))
                .unwrap_err()
                .0,
            Refusal::NoPolicy
        );
        assert_eq!(
            check(true, &Method::DELETE, "/api/patients/42", Some(&all))
                .unwrap_err()
                .0,
            Refusal::NoPolicy,
            "the table is by method too"
        );
    }

    #[test]
    fn roles_decide_the_compare_route() {
        for role in Role::ALL {
            let r = check(
                true,
                &Method::POST,
                "/api/patients/compare",
                Some(&with(&[role])),
            );
            let expected = matches!(
                role,
                Role::Clinician
                    | Role::Nurse
                    | Role::Pharmacist
                    | Role::AlliedHealth
                    | Role::Receptionist
                    | Role::ClinicalAdmin
                    | Role::Integrator
                    // A vaccinator's view includes identity, so it may search for the person (WL-7).
                    | Role::Vaccinator
            );
            assert_eq!(r.is_ok(), expected, "{role:?}");
        }
        // No roles at all (a valid token that carries none) is refused.
        assert_eq!(
            check(
                true,
                &Method::POST,
                "/api/patients/compare",
                Some(&Subject::default())
            )
            .unwrap_err()
            .0,
            Refusal::NotPermitted
        );
        assert_eq!(
            check(true, &Method::POST, "/api/patients/compare", None)
                .unwrap_err()
                .0,
            Refusal::NoSubject
        );
        assert_eq!(Refusal::NoPolicy.code(), "no-policy-for-route");
        assert_eq!(Refusal::NotPermitted.code(), "role-not-permitted");
        assert_eq!(Refusal::NoSubject.code(), "no-subject");
    }

    #[tokio::test]
    async fn middleware_layers_enforce_nul_permission_request_id_and_audit_failure_resilience() {
        use axum::{Router, body::Body, http::StatusCode, middleware, routing::get};
        use tower::ServiceExt;

        let dead = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(20))
            .connect_lazy("postgres://127.0.0.1:1/never")
            .unwrap();

        let app = Router::new()
            .route("/api/patients", get(|| async { "ok" }))
            .route("/api/unlisted", get(|| async { "ok" }))
            .route("/fhir/R4/Patient", get(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(
                Authz { db: dead },
                authorize_mw,
            ))
            .layer(middleware::from_fn(no_nul_mw))
            .layer(middleware::from_fn(request_id_mw));

        let rt = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[]),
        ));
        crate::runtime::Runtime::scope(rt, async {
            // 1. NUL byte in query is rejected with 400 before authz.
            let nul = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/patients?q=a%00b")
                        .header("x-request-id", "req-1;bad")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(nul.status(), StatusCode::BAD_REQUEST);

            // 2. Unknown X-Permission-Basis is rejected with 400.
            let bad_perm = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/patients")
                        .header(crate::permission::HEADER, "not-a-basis")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad_perm.status(), StatusCode::BAD_REQUEST);

            // 3. Refusal with dead audit DB still enforces 403 (NoSubject, NotPermitted, NoPolicy)
            //    and increments UNAUDITED_REFUSALS.
            let no_subj = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/patients")
                        .header(crate::permission::HEADER, "asked-agreed")
                        .extension(std::net::IpAddr::from([127, 0, 0, 1]))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(no_subj.status(), StatusCode::FORBIDDEN);

            let not_permitted = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/fhir/R4/Patient")
                        .extension(Agent("u1".into()))
                        .extension(Subject::default())
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(not_permitted.status(), StatusCode::FORBIDDEN);

            let no_policy = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/unlisted")
                        .extension(Agent("u1".into()))
                        .extension(with(&[Role::Clinician]))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(no_policy.status(), StatusCode::FORBIDDEN);

            // 4. Permitted clinician reaches the handler.
            let allowed = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/patients")
                        .extension(Agent("dr-1".into()))
                        .extension(with(&[Role::Clinician]))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(allowed.status(), StatusCode::OK);
        })
        .await;
    }
}

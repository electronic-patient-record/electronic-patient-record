//! Idempotent creates (task OF-1), run by `axa-idempotency`.
//!
//! A `POST` under `/api` that carries an `Idempotency-Key` header is run once. A retry (a double
//! click, a client that timed out) with the same key and the same request gets the kept answer,
//! with `Idempotent-Replayed: true`, and writes nothing. The same key with a different method, path,
//! query or body is a 422; a key whose first request is still running, or ended without its answer
//! being kept, is a 409. A request without the header behaves as before.
//!
//! Only a `2xx` or `3xx` answer is kept. A refusal or failure releases the key, so the client can fix
//! the request and send it again with the same key. Keys are per token subject and expire after a day;
//! the kept answer can hold patient data, so [`run_loop`] sweeps expired rows. A replay is audited (it
//! discloses the answer again), and if that row cannot be written the replay is refused. For an answer about a
//! patient (one named in the path, or the one a create made) the record decision is made again first, so a
//! caller who has since lost the right to read it gets a refusal and not the kept answer (CQ-55). A closed task names its
//! patient in its answer, and the patient's refusal is asked about again (RV-17).
//!
//! **A run holds its key for the key's whole life.** A run lost to a crash, or one that wrote the record
//! and then could not keep its answer, may have written; a retry under its key is a 409 until the key
//! expires, never a second write (H-043). That is `axa-idempotency`'s default from 0.2.0, and this
//! service never calls `rerun_abandoned_after`, which would let a retry run the write again after a
//! shorter lease; a unit test pins that.
//!
//! Not covered: `/fhir/` creates, other methods, `POST /api/tokens` (its answer holds the token, shown
//! once: TL-11), `POST /api/patients/confirm` (its answer holds only for now: DR-20),
//! `POST /api/patients/{id}/break-glass` (the same, and it gives a repeated request the grant it has: RV-18), and a request whose first run wrote the record and then
//! failed with a non-success answer (the key is released, so a retry can write again).

use crate::api_error::ApiError;
use crate::audit::{self, Action, Event};
use crate::auth::Agent;
use crate::controllers::{authorize_replay, authorize_task_replay};
use crate::policy::Subject;
use axa::idempotency::{ConfigError, Idempotency, REPLAYED, idempotent};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::Method,
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
};
use sqlx::PgPool;
use std::time::Duration;

/// The request header.
pub const HEADER: &str = "idempotency-key";
/// How long a key and its answer are kept: one day.
pub const TTL: Duration = Duration::from_hours(24);
/// The most request body bytes read for a keyed request.
const MAX_REQUEST: usize = 1 << 20;
/// The most response body bytes kept for a replay.
const MAX_RESPONSE: usize = 4 << 20;

/// The routes whose answer holds a secret shown once (TL-11). Their answer is never kept: a kept answer
/// would hold the secret in clear for a day and give it again on a replay.
pub const SHOWN_ONCE: &[&str] = &["/api/tokens"];

/// The routes whose answer holds only for now. Whether the caller treats the patient (DR-20): it writes nothing, and a kept
/// answer would still say so when they no longer do, and names no patient that a replay could ask about again. Emergency
/// access: a kept answer would still say that it is open once its hours are over or a review has ended it, and the route
/// itself gives whoever asks twice the grant that they hold, under a lock.
pub const ASKED_EACH_TIME: &[&str] = &["/api/patients/confirm", "/api/patients/{id}/break-glass"];

/// Whether `path` is a path of the route `template`, whose `{…}` parts stand for any one part.
fn is_route(template: &str, path: &str) -> bool {
    let (mut wanted, mut given) = (template.split('/'), path.split('/'));
    loop {
        match (wanted.next(), given.next()) {
            (None, None) => return true,
            (Some(w), Some(g)) if w == g || w.starts_with('{') => {}
            _ => return false,
        }
    }
}

/// Whether a request is one this layer runs once: a `POST` under `/api/`, except a [`SHOWN_ONCE`] or an
/// [`ASKED_EACH_TIME`] route.
#[must_use]
pub fn covered(method: &Method, path: &str) -> bool {
    method == Method::POST
        && path.starts_with("/api/")
        && ![SHOWN_ONCE, ASKED_EACH_TIME]
            .concat()
            .iter()
            .any(|template| is_route(template, path))
}

/// The keys, in `db`, per token subject and caller authorisation envelope (roles + integration scopes)
/// so a caller whose roles or token scopes were narrowed cannot replay a broader cached answer.
///
/// # Errors
///
/// [`ConfigError`] when [`TTL`] is not a valid lifetime for a key (a mistake in code, found at boot).
pub fn keys(db: PgPool) -> Result<Idempotency, ConfigError> {
    Ok(Idempotency::new(db, |req: &Request| {
        let agent = req.extensions().get::<Agent>().map(|a| a.0.as_str())?;
        let suffix = req
            .extensions()
            .get::<electronic_patient_record_domain::policy::Subject>()
            .map(|s| {
                let mut roles: Vec<&str> = s.roles.iter().map(|r| r.as_str()).collect();
                roles.sort_unstable();
                let scopes = s.scopes.as_ref().map(|set| {
                    let mut v: Vec<&str> = set.iter().map(String::as_str).collect();
                    v.sort_unstable();
                    v.join(",")
                });
                format!(
                    "|r={}|s={}",
                    roles.join(","),
                    scopes.as_deref().unwrap_or("*")
                )
            })
            .unwrap_or_else(String::new);
        Some(format!("{agent}{suffix}"))
    })
    .only(covered)
    .ttl(TTL)?
    .max_request_bytes(MAX_REQUEST)
    .max_response_bytes(MAX_RESPONSE))
}

/// The audit layer's state.
#[derive(Clone)]
struct Gate {
    /// For the audit row.
    db: PgPool,
}

/// Run each keyed `POST` on `router` once. Add it inside authorization, so a refused request never
/// takes a key and a replay reaches only a caller the gate let through.
pub fn layer(router: Router, keys: Idempotency, db: PgPool) -> Router {
    router
        .layer(from_fn_with_state(keys, idempotent))
        .layer(from_fn_with_state(Gate { db }, audit_replay_mw))
}

/// The patient a kept answer names in `field`, for a route that names none in its path: the one a `POST /api/patients`
/// made, or whose task was closed. The answer comes back with it, whole. `None` when the answer cannot be read as JSON.
async fn patient_in(res: Response, field: &str) -> Option<(Response, Option<String>)> {
    let (parts, body) = res.into_parts();
    let bytes = to_bytes(body, MAX_RESPONSE).await.ok()?;
    let id = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()?
        .get(field)
        .and_then(serde_json::Value::as_str)
        .and_then(crate::ids::uuid)
        .map(|id| id.to_string());
    Some((Response::from_parts(parts, Body::from(bytes)), id))
}

/// Outside the keys: a replay discloses its answer again, so who may have it is decided again (CQ-55), it is
/// an audit row, and a replay that cannot be decided or audited is refused. The key is not touched: the write
/// is never run a second time.
async fn audit_replay_mw(State(gate): State<Gate>, req: Request, next: Next) -> Response {
    if !covered(req.method(), req.uri().path()) || !req.headers().contains_key(HEADER) {
        return next.run(req).await;
    }
    let method = req.method().clone();
    let raw_path = req.uri().path().to_owned();
    let route_template = crate::routes::lookup(&method, &raw_path)
        .map_or("unknown", |r| r.0)
        .to_owned();
    let requirement = crate::routes::lookup(&method, &raw_path);
    let mut patient = raw_path
        .strip_prefix("/api/patients/")
        .and_then(|rest| rest.split('/').next())
        .and_then(crate::ids::uuid)
        .map(|id| id.to_string());
    let agent = req.extensions().get::<Agent>().cloned();
    // With login on and no subject, a subject with no role: refused.
    let subject = req
        .extensions()
        .get::<Subject>()
        .cloned()
        .unwrap_or_else(Subject::default);
    let headers = req.headers().clone();
    let mut res = next.run(req).await;
    let (true, Some(agent)) = (res.headers().contains_key(REPLAYED), agent) else {
        return res;
    };
    if raw_path == "/api/patients" {
        let Some((kept, Some(id))) = patient_in(res, "id").await else {
            tracing::error!("refusing to replay: the kept answer names no patient");
            return ApiError::internal().into_response();
        };
        res = kept;
        patient = Some(id);
    }
    if is_route("/api/tasks/{task_id}/close", &raw_path) {
        let Some((kept, id)) = patient_in(res, "patient_id").await else {
            tracing::error!("refusing to replay: the kept answer cannot be read");
            return ApiError::internal().into_response();
        };
        res = kept;
        // None where the patient refused when it was closed: that answer says nothing of them.
        if let Some(id) = &id
            && let Err(refused) =
                authorize_task_replay(&gate.db, &headers, &agent, &subject, id).await
        {
            return refused.with("already_written", true).into_response();
        }
        patient = id;
    } else if let (Some(id), Some((template, requirement))) = (&patient, requirement)
        && let Err(refused) = authorize_replay(
            &gate.db,
            &headers,
            &agent,
            &subject,
            template,
            requirement,
            id,
        )
        .await
    {
        // The write was done, by this caller, under this key. Not saying so would have staff write it a second time.
        return refused.with("already_written", true).into_response();
    }
    let patient_ref = patient.map(|id| format!("Patient/{id}"));
    let agent = agent.0;
    let mut event = Event::new(Action::Read, agent);
    event.resource_ref = Some("IdempotentReplay".to_string());
    event.patient_ref = patient_ref;
    event.detail = Some(serde_json::json!({ "method": method.as_str(), "route": route_template }));
    if let Err(e) = audit::append(&gate.db, &audit::chain(), &event).await {
        tracing::error!(error = %e, "refusing to replay: it could not be audited");
        return ApiError::internal().into_response();
    }
    res
}

/// Sweep expired keys every hour, for the life of the process.
pub async fn run_loop(keys: Idempotency) {
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        match keys.sweep().await {
            Ok(0) => {}
            Ok(n) => tracing::info!(removed = n, "idempotency keys expired"),
            Err(e) => tracing::error!(error = %e, "idempotency keys could not be swept"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_post_under_api_is_covered() {
        assert!(covered(&Method::POST, "/api/patients"));
        for (m, p) in [
            (Method::POST, "/fhir/R4/Patient"),
            (Method::PUT, "/api/patients/x"),
            (Method::PATCH, "/api/patients/x"),
            (Method::GET, "/api/patients"),
            (Method::POST, "/api/tokens"),
            (Method::POST, "/api/patients/confirm"),
            (Method::POST, "/api/patients/x/break-glass"),
            (Method::POST, "/api/patients/{id}/break-glass"),
        ] {
            assert!(!covered(&m, p), "{m} {p}");
        }
        for p in [
            "/api/patients/x/break-glass/more",
            "/api/break-glass/reviews/x",
            "/api/patients/x/allergies",
        ] {
            assert!(covered(&Method::POST, p), "{p}");
        }
    }

    #[test]
    fn the_migration_makes_the_table_axa_idempotency_expects() {
        let sql = include_str!("../migrations/20261107000027_axa_idempotency.sql");
        let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let migration = squash(sql);
        for statement in axa::idempotency::SETUP_STATEMENTS {
            assert!(
                migration.contains(&squash(statement)),
                "the migration has drifted from axa-idempotency: {statement}"
            );
        }
    }

    #[tokio::test]
    async fn a_run_that_may_have_written_is_never_taken_over_while_its_key_lives() {
        // `axa-idempotency` holds a run's key for its whole `ttl` unless `rerun_abandoned_after` is set.
        let db = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
        let settings = format!("{:?}", keys(db).unwrap());
        assert!(
            settings.contains("rerun_abandoned_after: None"),
            "a retry must never run a write again: {settings}"
        );
        assert!(settings.contains(&format!("ttl: {TTL:?}")), "{settings}");
    }
}

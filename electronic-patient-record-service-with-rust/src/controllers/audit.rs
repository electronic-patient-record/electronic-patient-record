//! Audit trail endpoints (task AU-1 acceptance: a verify endpoint that detects a tampered row).
//!
//! `GET /api/audit/verify` recomputes the hash chain and reports whether it is intact. It is for
//! the `auditor` role. Verifying is itself an access to the audit log, so it writes its own audit
//! row (and answers 500 without a result if it cannot).
//!
//! `GET /api/audit` searches the trail (task AU-2), newest first, 50 per page. Auditor only. A
//! search is an access to the audit log, so it writes its own row naming which criteria were used
//! and how many rows came back, not their values.
//!
//! `POST /api/audit/exports` queues an export of the trail (OF-4, decided 2026-12-09: a large export is queued,
//! encrypted, expires and is logged); `GET /api/audit/exports/{id}` says where it stands and
//! `GET /api/audit/exports/{id}/file` fetches it until it expires. Only the auditor who asked sees the job.

use super::common::authorize;
use crate::api_error::ApiError;
use crate::audit::{self, Action, Chain, Event, Head, Verdict};
use crate::auth::Agent;
use crate::policy::{self, Purpose, Resource, Subject};
use crate::pool::Pool;
use axa::prelude::*;
use axum::{
    Extension,
    extract::{Path, Query, rejection::QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use sqlx::PgPool;

/// What the chain can and cannot show, by whether it is keyed and whether a checkpoint was given.
fn assurance(keyed: bool, checkpointed: bool) -> String {
    let key = if keyed {
        "keyed: a row cannot be edited or removed and the chain recomputed without the key."
    } else {
        "unkeyed (EPR_INTEGRITY_MAC_KEY is not set): an edited row is detected, but someone who \
         can write to the database can recompute a consistent chain."
    };
    let tail = if checkpointed {
        "Rows up to the checkpoint you supplied are confirmed present; rows removed after it are \
         not detected until you publish a newer one."
    } else {
        "Removing the newest rows is not detected unless you supply a checkpoint published earlier \
         (`head` in a previous answer, stored where the database's owner cannot write)."
    };
    format!("{key} {tail}")
}

/// A checkpoint the caller published from an earlier answer's `head`.
#[derive(Debug, serde::Deserialize)]
pub struct CheckpointQuery {
    /// The head row's id.
    pub checkpoint_id: Option<i64>,
    /// The head row's digest.
    pub checkpoint_digest: Option<String>,
}

impl CheckpointQuery {
    /// Both parts or neither; one alone is a malformed request.
    ///
    /// # Errors
    ///
    /// When only one of the two parts is given.
    pub fn head(self) -> Result<Option<Head>, &'static str> {
        match (self.checkpoint_id, self.checkpoint_digest) {
            (None, None) => Ok(None),
            (Some(id), Some(digest)) => Ok(Some(Head { id, digest })),
            _ => Err("checkpoint_id and checkpoint_digest go together"),
        }
    }
}

/// Verify the chain and audit the verification, returning the HTTP status and body. A broken chain
/// is `409`, not `200`, so a monitor that only looks at the status still notices.
///
/// # Errors
///
/// When the rows cannot be read or the audit row cannot be written.
pub async fn verify_audited(
    db: &PgPool,
    chain: &Chain,
    agent: &Agent,
    checkpoint: Option<&Head>,
) -> Result<(StatusCode, serde_json::Value), audit::AuditError> {
    let (live, head) = audit::verify_against(db, chain, audit::VERIFY_BATCH, checkpoint).await?;
    // The archived partitions are checked against their anchors too (OS-13). Damage there outranks a
    // finding in the live rows' key; a live break is reported as before.
    let archive = audit::verify_archive(db, chain, audit::VERIFY_BATCH).await?;
    let archive_rows = match &archive {
        Verdict::Intact { rows } | Verdict::Unchecked { rows, .. } => *rows,
        Verdict::Broken { .. } => 0,
    };
    let verdict = match (archive, live) {
        (broken @ Verdict::Broken { .. }, _) => broken,
        (_, broken @ Verdict::Broken { .. }) => broken,
        (unchecked @ Verdict::Unchecked { .. }, Verdict::Intact { .. }) => unchecked,
        (_, other) => other,
    };
    let assurance = assurance(chain.keyed(), checkpoint.is_some());
    let (status, body) = match &verdict {
        Verdict::Intact { rows } => (
            StatusCode::OK,
            serde_json::json!({
                "intact": true,
                "rows": rows,
                "archive_rows": archive_rows,
                "keyed": chain.keyed(),
                "head": head,
                "checkpoint_confirmed": checkpoint.is_some(),
                "assurance": assurance,
            }),
        ),
        Verdict::Unchecked {
            rows,
            unchecked,
            first_id,
            causes,
        } => (
            // Not 409: nothing was found wrong, so a monitor must not read this as tampering. Not
            // 200 either: the chain was not fully checked.
            StatusCode::FAILED_DEPENDENCY,
            serde_json::json!({
                "intact": false,
                "tampering_found": false,
                "error": "key-not-held",
                "rows": rows,
                "unchecked": unchecked,
                "first_unchecked_id": first_id,
                "causes": causes,
                "keyed": chain.keyed(),
                "head": head,
                "assurance": "No row was found altered, but the rows listed could not be checked because this service does not hold the key that made their digest. This is a key problem, not evidence of tampering: configure the missing key (EPR_INTEGRITY_MAC_KEY, or EPR_INTEGRITY_MAC_KEYS_RETIRED for an old one) or upgrade the service, then verify again.",
            }),
        ),
        Verdict::Broken { id, reason } => (
            StatusCode::CONFLICT,
            serde_json::json!({
                "intact": false,
                "first_broken_id": id,
                "reason": reason,
                "keyed": chain.keyed(),
                "assurance": assurance,
            }),
        ),
    };
    let mut event = Event::new(Action::Execute, agent.0.clone());
    event.resource_ref = Some("AuditLog/$verify".to_string());
    event.purpose_of_use = Some(Purpose::Audit.code().to_string());
    event.detail = Some(match &verdict {
        Verdict::Intact { rows } => serde_json::json!({ "intact": true, "rows": rows }),
        Verdict::Broken { id, .. } => serde_json::json!({ "intact": false, "first_broken_id": id }),
        Verdict::Unchecked {
            unchecked,
            first_id,
            ..
        } => serde_json::json!({
            "intact": false,
            "tampering_found": false,
            "unchecked": unchecked,
            "first_unchecked_id": first_id,
        }),
    });
    audit::append(db, chain, &event).await?;
    Ok((status, body))
}

/// Search the audit trail and audit the search. Shared by the JSON and FHIR endpoints, which only
/// differ in how the rows are shown.
pub(super) async fn search_audited(
    db: &PgPool,
    agent: &Agent,
    query: &audit::AuditQuery,
) -> Result<(Vec<audit::AuditRow>, Option<i64>), Result<String, audit::AuditError>> {
    let query = &query.normalized();
    let mut rows = audit::search(db, query).await.map_err(|e| match e {
        audit::SearchError::BadQuery(m) => Ok(m),
        audit::SearchError::Audit(a) => Err(a),
    })?;
    let page = usize::try_from(audit::SEARCH_LIMIT).unwrap_or(usize::MAX);
    let more = rows.len() > page;
    rows.truncate(page);
    let next = if more {
        rows.last().map(|r| r.id)
    } else {
        None
    };
    let mut event = Event::new(Action::Read, agent.0.clone());
    event.resource_ref = Some("AuditLog".to_string());
    event.purpose_of_use = Some(Purpose::Audit.code().to_string());
    event.detail = Some(serde_json::json!({ "search": query.used(), "results": rows.len() }));
    audit::append(db, &audit::chain(), &event)
        .await
        .map_err(Err)?;
    Ok((rows, next))
}

/// `GET /api/audit`: search the trail, newest first, 50 per page, with `next` to continue. Auditor only. The search is
/// itself an access, so it writes a row naming the criteria used and the count, not their values. A criterion of the
/// wrong type is a JSON 400.
async fn search(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    query: Result<Query<audit::AuditQuery>, QueryRejection>,
) -> Response {
    let Query(query) = match query {
        Ok(q) => q,
        Err(_) => {
            return ApiError::bad_request(
                "a criterion has the wrong type: outcome and before are whole numbers, break_glass is true or false",
            )
            .into_response();
        }
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::AuditLog,
        policy::Action::Search,
        Purpose::Audit,
        None,
    )
    .await
    {
        return r.into_response();
    }
    match search_audited(&ctx.pool(), &agent, &query).await {
        Ok((rows, next)) => {
            axum::Json(serde_json::json!({ "events": rows, "next": next })).into_response()
        }
        Err(Ok(message)) => {
            ApiError::new(StatusCode::BAD_REQUEST, message.to_string()).into_response()
        }
        Err(Err(e)) => super::common::audit_failed(&e).into_response(),
    }
}

/// One CSV cell. Quoted when it holds a comma, quote or line break; a cell that starts with `=`,
/// `+`, `-`, `@`, a tab or a carriage return gets a leading apostrophe so a spreadsheet will not
/// run it as a formula (audit values such as an agent or a free-text reason can be chosen by an
/// attacker). The guard changes what a spreadsheet shows, so a guarded cell no longer equals the
/// stored value: re-verify the chain from the NDJSON export, whose values are exact.
pub(super) fn csv_cell(value: &str) -> String {
    let guarded = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// How long an export may run, in place of the service's request limit. **A guess:** no export of a real size
/// has been timed. An export is capped in rows and carries on from `x-next-before`, so this is one file.
const EXPORT_LIMIT: std::time::Duration = std::time::Duration::from_mins(10);

const CSV_HEADER: &str = "id,at,action,outcome,agent,patient,resource,purpose,break_glass,network_address,detail,digest,prev_digest\n";

/// The rows as CSV, header first.
/// A CSV cell for an optional text: absent is an empty cell, as a CSV has no null.
fn cell(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").to_string()
}

/// The rows as CSV, with the header: the synchronous export and the export job write the same file.
pub(crate) fn to_csv(rows: &[audit::AuditRow]) -> String {
    let mut out = String::from(CSV_HEADER);
    for r in rows {
        let cells = [
            r.id.to_string(),
            r.at.clone(),
            r.action.clone(),
            r.outcome.to_string(),
            r.agent.clone(),
            cell(&r.patient),
            cell(&r.resource),
            cell(&r.purpose),
            r.break_glass.to_string(),
            cell(&r.network_address),
            r.detail
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            cell(&r.digest),
            cell(&r.prev_digest),
        ];
        out.push_str(
            &cells
                .iter()
                .map(|c| csv_cell(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

/// The rows as newline-delimited JSON, one object per line. A row that cannot be written is an
/// error: an export that drops a row looks complete and breaks the chain for whoever re-verifies it.
pub(crate) fn to_ndjson<T: serde::Serialize>(rows: &[T]) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    for r in rows {
        out.push_str(&serde_json::to_string(r)?);
        out.push('\n');
    }
    Ok(out)
}

/// Export the trail (task AU-2): the same criteria as the search, up to 10,000 rows, with the
/// digests so the chain can be re-verified elsewhere. The answer is a file; when there are more
/// rows the header `x-next-before` carries the `before` for the next file. The export is itself
/// audited (`AuditLog/$export`): the criteria names and how many rows left, not their values.
async fn export(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    Query(pairs): Query<Vec<(String, String)>>,
) -> Response {
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::AuditLog,
        policy::Action::Export,
        Purpose::Audit,
        None,
    )
    .await
    {
        return r.into_response();
    }
    let criteria = match audit::AuditQuery::from_pairs(&pairs) {
        Ok(c) => c.normalized(),
        Err(m) => {
            return ApiError::new(StatusCode::BAD_REQUEST, m.to_string()).into_response();
        }
    };
    let format = pairs
        .iter()
        .find(|(k, _)| k == "format")
        .map_or("csv", |(_, v)| v.as_str());
    if !matches!(format, "csv" | "ndjson") {
        return ApiError::new(StatusCode::BAD_REQUEST, "format must be csv or ndjson")
            .into_response();
    }
    let mut rows = match audit::export(&ctx.pool(), &criteria).await {
        Ok(r) => r,
        Err(audit::SearchError::BadQuery(m)) => {
            return ApiError::new(StatusCode::BAD_REQUEST, m.to_string()).into_response();
        }
        Err(audit::SearchError::Audit(e)) => {
            return super::common::audit_failed(&e).into_response();
        }
    };
    let page = usize::try_from(audit::EXPORT_LIMIT).unwrap_or(usize::MAX);
    let more = rows.len() > page;
    rows.truncate(page);
    let next = if more {
        rows.last().map(|r| r.id)
    } else {
        None
    };
    // Rendered before the export is audited: a row that cannot be written fails the export, and
    // nothing is recorded as having left.
    let (content_type, body, ext) = if format == "csv" {
        ("text/csv; charset=utf-8", to_csv(&rows), "csv")
    } else {
        match to_ndjson(&rows) {
            Ok(body) => ("application/x-ndjson", body, "ndjson"),
            Err(e) => {
                tracing::error!(error = %e, "audit export could not render a row");
                return ApiError::internal().into_response();
            }
        }
    };
    let mut event = Event::new(Action::Read, agent.0.clone());
    event.resource_ref = Some("AuditLog/$export".to_string());
    event.purpose_of_use = Some(Purpose::Audit.code().to_string());
    event.detail = Some(serde_json::json!({
        "export": criteria.used(), "format": format, "rows": rows.len(), "truncated": more,
    }));
    if let Err(e) = audit::append(&ctx.pool(), &audit::chain(), &event).await {
        return super::common::audit_failed(&e).into_response();
    }
    let mut response = (StatusCode::OK, body).into_response();
    let h = response.headers_mut();
    h.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static(content_type),
    );
    h.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_str(&format!("attachment; filename=\"audit-export.{ext}\""))
            .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment")),
    );
    h.insert(
        axum::http::header::HeaderName::from_static("x-content-type-options"),
        axum::http::HeaderValue::from_static("nosniff"),
    );
    if let Some(id) = next
        && let Ok(v) = axum::http::HeaderValue::from_str(&id.to_string())
    {
        h.insert(
            axum::http::header::HeaderName::from_static("x-next-before"),
            v,
        );
    }
    response
}

/// `POST /api/audit/exports?…`: queue an export of the trail, with the criteria and `format` of the synchronous export
/// and no cap but the job's. Answers 202 with the job and its address. With no export key it answers 404 (not offered)
/// and queues nothing; the request and its audit row are one transaction.
async fn request_export(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    Query(pairs): Query<Vec<(String, String)>>,
) -> Response {
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::AuditLog,
        policy::Action::Export,
        Purpose::Audit,
        None,
    )
    .await
    {
        return r.into_response();
    }
    let format = pairs
        .iter()
        .find(|(k, _)| k == "format")
        .map_or("csv", |(_, v)| v.as_str())
        .to_string();
    if !crate::exports::FORMATS.contains(&format.as_str()) {
        return ApiError::bad_request("format must be csv or ndjson").into_response();
    }
    let criteria: Vec<(String, String)> =
        pairs.into_iter().filter(|(k, _)| k != "format").collect();
    let asked = match audit::AuditQuery::from_pairs(&criteria) {
        Ok(c) => c.normalized(),
        Err(m) => return ApiError::bad_request(m).into_response(),
    };
    // Refused now: a queued job with a bad date would fail later with no reason given (AD-59).
    if let Err(e) = audit::check_criteria(&ctx.pool(), &asked).await {
        return match e {
            audit::SearchError::BadQuery(m) => ApiError::bad_request(m).into_response(),
            other => {
                tracing::error!(error = ?other, "the export's criteria could not be checked");
                ApiError::internal().into_response()
            }
        };
    }
    let used = asked.used();
    match crate::exports::key() {
        Ok(Some(_)) => {}
        // Not offered, as if the route were not there: no export key is set (no route answers 5xx to a request it
        // was never going to serve).
        Ok(None) | Err(_) => {
            return ApiError::new(
                StatusCode::NOT_FOUND,
                "export jobs are not offered by this service: no export key is set",
            )
            .into_response();
        }
    }
    let job = match crate::exports::request(
        &ctx.pool(),
        "audit",
        &format,
        &serde_json::json!(criteria),
        &used,
        &agent.0,
        Purpose::Audit.code(),
    )
    .await
    {
        Ok(job) => job,
        Err(e) => return ApiError::from(&e).into_response(),
    };
    let mut response = (StatusCode::ACCEPTED, Json(&job)).into_response();
    if let Ok(v) = axum::http::HeaderValue::from_str(&format!("/api/audit/exports/{}", job.id)) {
        response
            .headers_mut()
            .insert(axum::http::header::CONTENT_LOCATION, v);
    }
    response
}

/// The job, if it exists, is an audit export, and was asked for by this caller; otherwise 404, the same for each, so
/// one auditor learns nothing of another's jobs.
async fn own_job(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    id: &str,
) -> Result<crate::exports::Job, Box<Response>> {
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::AuditLog,
        policy::Action::Export,
        Purpose::Audit,
        None,
    )
    .await
    .map_err(|r| Box::new(r.into_response()))?;
    match crate::exports::get(&ctx.pool(), id).await {
        Ok(Some(job)) if job.kind == "audit" && job.requested_by == agent.0 => Ok(job),
        Ok(_) => Err(Box::new(ApiError::not_found().into_response())),
        Err(e) => Err(Box::new(ApiError::from(&e).into_response())),
    }
}

/// `GET /api/audit/exports/{id}`: where the caller's export job stands. Not audited: it says nothing of the trail.
async fn export_job(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    Path(id): Path<String>,
) -> Response {
    match own_job(&ctx, &agent, &subject, &id).await {
        Ok(job) => (StatusCode::OK, Json(&job)).into_response(),
        Err(r) => *r,
    }
}

/// `GET /api/audit/exports/{id}/file`: the caller's export, decrypted, while it is ready. 409 before it is, 410 once it
/// has failed or expired. Every fetch is an audit row, written before the file leaves; a file that does not open under
/// the key is a 500 and is not sent.
async fn export_file(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    Path(id): Path<String>,
) -> Response {
    let job = match own_job(&ctx, &agent, &subject, &id).await {
        Ok(job) => job,
        Err(r) => return *r,
    };
    match job.state {
        crate::exports::State::Ready => {}
        crate::exports::State::Queued | crate::exports::State::Running => {
            return ApiError::conflict("the export is not ready yet").into_response();
        }
        crate::exports::State::Failed | crate::exports::State::Expired => {
            return ApiError::new(
                StatusCode::GONE,
                "the export has failed or expired: ask again",
            )
            .into_response();
        }
    }
    // A ready job with no key to open it: the key was taken away after it was written. The service's fault, and it
    // passes when the key is put back.
    let Ok(Some(master)) = crate::exports::key() else {
        return ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "export jobs are not configured on this service: no export key",
        )
        .into_response();
    };
    let (nonce, sealed) = match crate::exports::sealed_file(&ctx.pool(), &job.id).await {
        Ok(Some(f)) => f,
        // Expired between the two reads.
        Ok(None) => {
            return ApiError::new(
                StatusCode::GONE,
                "the export has failed or expired: ask again",
            )
            .into_response();
        }
        Err(e) => return ApiError::from(&e).into_response(),
    };
    let body = match crate::exports::open(&master, &job.id, &nonce, sealed) {
        Ok(b) => b,
        Err(e) => {
            tracing::error!(job = %job.id, error = %e, "an export file does not open");
            return ApiError::internal().into_response();
        }
    };
    let mut event = Event::new(Action::Read, agent.0.clone());
    event.resource_ref = Some(format!("ExportJob/{}", job.id));
    event.purpose_of_use = Some(Purpose::Audit.code().to_string());
    event.detail = Some(serde_json::json!({
        "export": job.kind, "rows": job.rows, "bytes": body.len(),
    }));
    if let Err(e) = audit::append(&ctx.pool(), &audit::chain(), &event).await {
        return super::common::audit_failed(&e).into_response();
    }
    let (content_type, ext) = if job.format == "csv" {
        ("text/csv; charset=utf-8", "csv")
    } else {
        ("application/x-ndjson", "ndjson")
    };
    let mut response = (StatusCode::OK, body).into_response();
    let h = response.headers_mut();
    h.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static(content_type),
    );
    h.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_str(&format!("attachment; filename=\"audit-export.{ext}\""))
            .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment")),
    );
    h.insert(
        axum::http::header::HeaderName::from_static("x-content-type-options"),
        axum::http::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

/// `GET /api/audit/verify`: recompute the hash chain and report whether it is intact. Auditor only. Verifying is itself
/// an access and writes its own audit row; if that cannot be written the answer is a 500 with no result.
async fn verify(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    query: Result<Query<CheckpointQuery>, QueryRejection>,
) -> Response {
    let Query(query) = match query {
        Ok(q) => q,
        Err(_) => {
            return ApiError::bad_request("checkpoint_id must be a whole number").into_response();
        }
    };
    let checkpoint = match query.head() {
        Ok(c) => c,
        Err(m) => return ApiError::new(StatusCode::BAD_REQUEST, m.to_string()).into_response(),
    };
    // Verifying the audit trail is, by its nature, for the purpose `audit`.
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::AuditLog,
        policy::Action::Read,
        Purpose::Audit,
        None,
    )
    .await
    {
        return r.into_response();
    }
    match verify_audited(&ctx.pool(), &audit::chain(), &agent, checkpoint.as_ref()).await {
        Ok((status, body)) => (status, axum::Json(body)).into_response(),
        Err(e) => super::common::audit_failed(&e).into_response(),
    }
}

/// Routes under `/api/audit`.
#[must_use]
pub fn routes() -> Routes {
    Routes::new()
        .prefix("api/audit")
        .add("/", get(search))
        .add_with_timeout("/export", get(export), EXPORT_LIMIT)
        .add("/verify", get(verify))
        .add("/exports", post(request_export))
        .add("/exports/{id}", get(export_job))
        .add_with_timeout("/exports/{id}/file", get(export_file), EXPORT_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(agent: &str) -> audit::AuditRow {
        audit::AuditRow {
            id: 1,
            at: "2026-10-21T09:00:00.000000Z".into(),
            action: "R".into(),
            outcome: 0,
            agent: agent.into(),
            patient: None,
            resource: Some("Patient".into()),
            purpose: None,
            break_glass: false,
            network_address: None,
            detail: Some(serde_json::json!({"a": "x,y"})),
            digest: Some("sha256:ab".into()),
            prev_digest: None,
        }
    }

    #[test]
    fn a_cell_that_could_run_as_a_formula_is_defused_and_odd_characters_are_quoted() {
        for lead in ["=", "+", "-", "@"] {
            assert_eq!(csv_cell(&format!("{lead}cmd")), format!("'{lead}cmd"));
        }
        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_cell("two\nlines"), "\"two\nlines\"");
        assert_eq!(csv_cell("=1,2"), "\"'=1,2\"");
    }

    #[test]
    fn csv_has_a_header_one_line_per_row_and_the_digests() {
        let csv = to_csv(&[row("=HYPERLINK(\"x\")"), row("sub-2")]);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("id,at,action,outcome,agent,"));
        assert!(
            lines[1].contains("\"'=HYPERLINK(\"\"x\"\")\""),
            "{}",
            lines[1]
        );
        assert!(lines[2].ends_with(",sha256:ab,"), "{}", lines[2]);
        assert!(
            lines[2].contains("\"{\"\"a\"\":\"\"x,y\"\"}\""),
            "{}",
            lines[2]
        );
    }

    #[test]
    fn ndjson_is_one_json_object_per_line_with_the_digests() {
        let out = to_ndjson(&[row("a"), row("b")]).unwrap();
        let lines: Vec<serde_json::Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["digest"], "sha256:ab");
        assert!(lines[0].get("prev_digest").is_none());
    }

    #[test]
    fn ndjson_fails_instead_of_dropping_a_row() {
        struct Unwritable;
        impl serde::Serialize for Unwritable {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("no"))
            }
        }
        assert!(to_ndjson(&[Unwritable]).is_err());
    }

    #[test]
    fn export_criteria_read_numbers_and_booleans_from_a_query_string() {
        let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
            v.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
        };
        let q = audit::AuditQuery::from_pairs(&pairs(&[
            ("outcome", "0"),
            ("break_glass", "true"),
            ("before", "90"),
            ("action", "R"),
            ("after", "2026-10-01"),
            ("format", "ndjson"),
        ]))
        .unwrap();
        assert_eq!(
            (q.outcome, q.break_glass, q.before),
            (Some(0), Some(true), Some(90))
        );
        assert_eq!(
            (q.action.as_deref(), q.after.as_deref()),
            (Some("R"), Some("2026-10-01"))
        );
        // Each key is read into its own criterion, and the search's own audit row names the ones used.
        let text = [
            "agent", "patient", "action", "purpose", "from", "to", "after", "through",
        ];
        let all = audit::AuditQuery::from_pairs(&pairs(&text.map(|k| (k, k)))).unwrap();
        let read = [
            &all.agent,
            &all.patient,
            &all.action,
            &all.purpose,
            &all.from,
            &all.to,
            &all.after,
            &all.through,
        ];
        assert_eq!(read.map(|v| v.as_deref()), text.map(Some));
        assert_eq!(all.used(), text);
        assert_eq!(
            q.used(),
            ["action", "outcome", "break_glass", "after", "before"]
        );
        let none = audit::AuditQuery::from_pairs(&pairs(&[("break_glass", "")])).unwrap();
        assert_eq!(none.break_glass, None);
        // An empty form field is no criterion; a bad value names its key.
        let blank =
            audit::AuditQuery::from_pairs(&pairs(&[("outcome", ""), ("before", "")])).unwrap();
        assert_eq!((blank.outcome, blank.before), (None, None));
        for bad in [("outcome", "x"), ("break_glass", "maybe"), ("before", "x")] {
            let e = audit::AuditQuery::from_pairs(&pairs(&[bad])).unwrap_err();
            assert!(e.contains(bad.0), "{e}");
        }
    }
}

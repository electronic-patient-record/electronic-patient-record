//! Reasonable adjustment routes (PA-6). The rules are in [`crate::adjustments`], the store in
//! [`crate::adjustments_store`], and the spec is `spec/reasonable-adjustments/index.md`.
//!
//! - `GET  /api/patients/{id}/adjustments`: every adjustment, ended ones included.
//! - `GET  /api/patients/{id}/adjustments/as-at?time=`: those on the record at a past time (EH-2).
//! - `POST /api/patients/{id}/adjustments`: record one, `{code, note?, review_by?, reason}`.
//! - `PUT  /api/patients/{id}/adjustments/{adjustment_id}`: review or end one,
//!   `{expected_version, action, review_by?, reason}`.
//! - `GET  /api/overdue-reviews`: every check that has passed its date, across patients, oldest first.
//! - `GET  /api/overdue-reviews/count`: how many.
//!
//! Any member of staff who meets patients may read and write these, with no care relationship, because
//! reception needs to know before the person arrives. A patient reads and corrects their own, and a
//! proxy with the `adjustments` scope reads, each only through their own relationship. **Who is
//! acting is the token, never the body.** A write and its audit row are one transaction; the audit row
//! holds ids, versions and statuses, never a code, a note or a reason.

use super::common::{
    Access, AsAtQuery, LEFT_OUT, RECONSTRUCTION, audit_resource, authorize, begin, commit,
    purpose_of, with_records,
};
use crate::adjustments::{self, Change};
use crate::adjustments_store::{self as store, StoredAdjustment};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::patients_store::{self, StoreError};
use crate::policy::{self, Purpose, Resource, Role, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};

/// Record an adjustment.
#[derive(Debug, Deserialize)]
pub struct RecordRequest {
    /// A code from the catalogue.
    pub code: String,
    /// A short note. A spoken interpreter needs the language here.
    pub note: Option<String>,
    /// The day by which to check it with the person again.
    pub review_by: Option<String>,
    /// Why it is being recorded, such as who said so. Required.
    pub reason: String,
    /// When it was said, for one written down later (CA-9).
    #[serde(default)]
    pub late_entry: Option<crate::late_entry::LateEntry>,
}

/// What a change does.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeAction {
    /// It was checked with the person and still applies.
    Review,
    /// It no longer applies.
    End,
}

/// One change to an adjustment.
#[derive(Debug, Deserialize)]
pub struct ChangeRequest {
    /// The version this change is made on.
    pub expected_version: i32,
    /// What it does.
    pub action: ChangeAction,
    /// For a review, the next date, if one is set.
    pub review_by: Option<String>,
    /// Why. Required.
    pub reason: String,
}

/// Every adjustment for a patient.
#[derive(Debug, Serialize)]
pub struct AdjustmentList {
    /// Newest first, ended ones included.
    pub adjustments: Vec<StoredAdjustment>,
}

/// A store error as this route's answer: a refusal is a 422 saying what to fix; anything else keeps its
/// own status (a miss is 404, a stale version 409).
fn failure(e: StoreError) -> ApiError {
    match e {
        StoreError::BadQuery(m) => ApiError::invalid(vec![m]),
        other => ApiError::from(&other),
    }
}

/// Audit a refusal of a write or a read (a miss, a stale version, a refused change).
async fn refused(
    ctx: &AppContext,
    agent: &Agent,
    purpose: Purpose,
    action: Action,
    e: &StoreError,
) -> Option<ApiError> {
    if !matches!(
        e,
        StoreError::NotFound | StoreError::Conflict { .. } | StoreError::BadQuery(_)
    ) {
        return None;
    }
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action,
            outcome: 4,
            purpose,
            resource: "Adjustment",
            patient_id: None,
        },
        serde_json::json!({ "refused": e.refusal_kind() }),
    )
    .await
    .err()
}

/// The list, as a value, for the JSON route and the FHIR search: one decision, one audit row.
pub(super) async fn list_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    patient: &str,
) -> Result<AdjustmentList, ApiError> {
    let purpose = purpose_of(headers)?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::Adjustment,
        policy::Action::Search,
        purpose,
        Some(patient),
    )
    .await?;
    let today = crate::site::today();
    let adjustments = match store::list(&ctx.pool(), patient, today).await {
        Ok(a) => a,
        Err(e) => {
            if let Some(r) = refused(ctx, agent, purpose, Action::Read, &e).await {
                return Err(r);
            }
            return Err(failure(e));
        }
    };
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "Adjustment",
            patient_id: Some(patient),
        },
        with_records(
            serde_json::json!({ "adjustments": adjustments.len() }),
            patient,
            adjustments.iter().map(|a| a.patient_id.as_str()),
        ),
    )
    .await?;
    Ok(AdjustmentList { adjustments })
}

/// `GET /api/patients/{id}/adjustments`: every adjustment, newest first. Audited.
pub(super) async fn list(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
) -> Response {
    match list_service(&ctx, &agent, &subject, &headers, &patient).await {
        Ok(list) => Json(list).into_response(),
        Err(e) => e.into_response(),
    }
}

/// One adjustment as it stood at a past time, and whether it was on a record that was merged into this one then.
#[derive(Debug, Serialize)]
pub struct ListedAt {
    /// The adjustment as it stood.
    #[serde(flatten)]
    pub then: store::AdjustmentAt,
    /// True when it is recorded on a record that was merged into this one then.
    pub from_merged_record: bool,
}

/// A patient's adjustments as they stood at a past time.
#[derive(Debug, Serialize)]
pub struct AdjustmentsAsAt {
    /// What this is: rebuilt from stored versions, never what was shown (AG-7).
    pub basis: &'static str,
    /// What it leaves out.
    pub left_out: [&'static str; 5],
    /// The time asked for (UTC).
    pub as_at: String,
    /// When this was read (UTC). It is not the record as it stands now.
    pub read_at: String,
    /// Every adjustment that had been written by then, at its version of then, newest first. None is what had been
    /// stored, never that the person needed nothing.
    pub adjustments: Vec<ListedAt>,
}

/// `GET /api/patients/{id}/adjustments/as-at?time=`: what the record said a person needed at a past time, for example on
/// the day of a visit (EH-2). The access decision is today's, and the same as for the list. Audited with the time and the
/// count.
pub(super) async fn as_at(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
    Query(query): Query<AsAtQuery>,
) -> Response {
    let read = async {
        let purpose = purpose_of(&headers)?;
        authorize(
            &ctx.pool(),
            &agent,
            &subject,
            Resource::Adjustment,
            policy::Action::Search,
            purpose,
            Some(&patient),
        )
        .await?;
        let now = jiff::Timestamp::now();
        let at = query.instant(now)?;
        let known = match patients_store::current(&ctx.pool(), &patient).await {
            Ok(p) => p,
            Err(e) => {
                if let Some(r) = refused(&ctx, &agent, purpose, Action::Read, &e).await {
                    return Err(r);
                }
                return Err(failure(e));
            }
        };
        let day = crate::site::zone().to_datetime(at).date();
        let found = store::list_at(&ctx.pool(), &known.id, at, day)
            .await
            .map_err(failure)?;
        let as_at = crate::clock::rfc3339_micros(at);
        audit_resource(
            &ctx.pool(),
            &agent,
            Access {
                action: Action::Read,
                outcome: 0,
                purpose,
                resource: "Adjustment",
                patient_id: Some(&known.id),
            },
            with_records(
                serde_json::json!({ "adjustments": found.len(), "as_at": as_at }),
                &known.id,
                found.iter().map(|a| a.stored.patient_id.as_str()),
            ),
        )
        .await?;
        Ok(Json(AdjustmentsAsAt {
            basis: RECONSTRUCTION,
            left_out: LEFT_OUT,
            as_at,
            read_at: crate::clock::rfc3339_micros(now),
            adjustments: found
                .into_iter()
                .map(|then| ListedAt {
                    from_merged_record: then.stored.patient_id != known.id,
                    then,
                })
                .collect(),
        })
        .into_response())
    };
    read.await.unwrap_or_else(|e: ApiError| e.into_response())
}

/// `POST /api/patients/{id}/adjustments`: record one. The author is the token.
pub(super) async fn create(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
    Json(request): Json<RecordRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Adjustment,
        policy::Action::Create,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    // CA-9: a late entry is staff writing down what was said earlier. A patient or a proxy writes as themselves,
    // now, and never sends one; the screen leaves the option out, and this refuses it.
    let on_their_own_behalf = !subject.roles.is_empty()
        && subject
            .roles
            .iter()
            .all(|r| matches!(r, policy::Role::Patient | policy::Role::Proxy));
    if on_their_own_behalf && request.late_entry.is_some() {
        return ApiError::invalid(vec![
            "late_entry is for staff writing down what was said earlier".to_string(),
        ])
        .into_response();
    }
    let today = crate::site::today();
    let made = adjustments::record(
        &request.code,
        request.note.as_deref(),
        request.review_by.as_deref(),
        &request.reason,
        today,
    )
    .and_then(|made| match &request.late_entry {
        Some(late) => adjustments::with_late_entry(made, late, jiff::Timestamp::now()),
        None => Ok(made),
    })
    .map_err(store::refused);
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    let written = match made {
        Ok(adjustment) => store::record(&mut *tx, &patient, &agent.0, &adjustment, today).await,
        Err(e) => Err(e),
    };
    match written {
        Ok(stored) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Create,
                    outcome: 0,
                    purpose,
                    resource: "Adjustment",
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "adjustment": stored.id,
                    "version": stored.version,
                    "status": stored.adjustment.status.word(),
                }),
            )
            .await
            {
                return r.into_response();
            }
            if let Err(r) = commit(tx).await {
                return r.into_response();
            }
            (StatusCode::CREATED, Json(stored)).into_response()
        }
        Err(e) => {
            let _ = tx.rollback().await;
            if let Some(r) = refused(&ctx, &agent, purpose, Action::Create, &e).await {
                return r.into_response();
            }
            failure(e).into_response()
        }
    }
}

/// `PUT /api/patients/{id}/adjustments/{adjustment_id}`: review or end one. A stale `expected_version`
/// is a 409.
pub(super) async fn update(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, adjustment_id)): Path<(String, String)>,
    Json(request): Json<ChangeRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Adjustment,
        policy::Action::Update,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let what = match request.action {
        ChangeAction::Review => Change::Reviewed {
            review_by: request.review_by,
        },
        ChangeAction::End => Change::End,
    };
    let today = crate::site::today();
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::change(
        &mut *tx,
        &patient,
        &adjustment_id,
        request.expected_version,
        &agent.0,
        &what,
        &request.reason,
        today,
    )
    .await
    {
        Ok(stored) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Update,
                    outcome: 0,
                    purpose,
                    resource: "Adjustment",
                    patient_id: Some(&patient),
                },
                with_records(
                    serde_json::json!({
                        "adjustment": stored.id,
                        "version": stored.version,
                        "status": stored.adjustment.status.word(),
                    }),
                    &patient,
                    [stored.patient_id.as_str()],
                ),
            )
            .await
            {
                return r.into_response();
            }
            if let Err(r) = commit(tx).await {
                return r.into_response();
            }
            Json(stored).into_response()
        }
        Err(e) => {
            let _ = tx.rollback().await;
            if let Some(r) = refused(&ctx, &agent, purpose, Action::Update, &e).await {
                return r.into_response();
            }
            failure(e).into_response()
        }
    }
}

/// The role that owns the list of overdue checks (PX-2).
const ACCOUNTABLE: Role = Role::OnDutyClinician;

/// Read the purpose and authorise the list, with no patient named: it holds pointers, so a refused consent
/// does not hide a check from the person who owns the list. Opening the record is still subject to consent.
async fn overdue_guard(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
) -> Result<Purpose, ApiError> {
    let purpose = purpose_of(headers)?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::OverdueReviews,
        policy::Action::Search,
        purpose,
        None,
    )
    .await?;
    Ok(purpose)
}

/// Audit a look at the list, with the count and never an id of a patient.
async fn audit_overdue(
    ctx: &AppContext,
    agent: &Agent,
    purpose: Purpose,
    overdue: i64,
) -> Result<(), ApiError> {
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "OverdueReviews",
            patient_id: None,
        },
        serde_json::json!({ "overdue": overdue }),
    )
    .await
}

/// `GET /api/overdue-reviews`: the checks that have passed their date, oldest first. Audited with the count.
pub(super) async fn overdue(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
) -> Response {
    let purpose = match overdue_guard(&ctx, &agent, &subject, &headers).await {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    let page = match store::overdue(&ctx.pool(), crate::site::today()).await {
        Ok(p) => p,
        Err(e) => return failure(e).into_response(),
    };
    let seen = i64::try_from(page.len()).unwrap_or(i64::MAX);
    let items =
        match crate::patients_store::mark_drills(&ctx.pool(), page.rows, |i| &i.patient_id).await {
            Ok(i) => i,
            Err(e) => return failure(e).into_response(),
        };
    if let Err(r) = audit_overdue(&ctx, &agent, purpose, seen).await {
        return r.into_response();
    }
    Json(serde_json::json!({
        "items": items, "limit": store::OVERDUE_LIMIT, "more": page.more,
        "accountable_role": ACCOUNTABLE.as_str()
    }))
    .into_response()
}

/// `GET /api/overdue-reviews/count`: how many. Audited like the list.
pub(super) async fn overdue_count(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
) -> Response {
    let purpose = match overdue_guard(&ctx, &agent, &subject, &headers).await {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    let open = match store::overdue_count(&ctx.pool(), crate::site::today()).await {
        Ok(n) => n,
        Err(e) => return failure(e).into_response(),
    };
    if let Err(r) = audit_overdue(&ctx, &agent, purpose, open).await {
        return r.into_response();
    }
    Json(serde_json::json!({ "open": open })).into_response()
}

/// The routes that name no patient. The rest are mounted with the patient's routes.
#[must_use]
pub fn routes() -> Routes {
    Routes::new()
        .add("/api/overdue-reviews", get(overdue))
        .add("/api/overdue-reviews/count", get(overdue_count))
}

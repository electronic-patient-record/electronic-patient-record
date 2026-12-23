//! Assessment routes (WL-3): completed assessments, each under the form version it was made with.
//!
//! - `GET  /api/patients/{id}/assessments`: the form catalogue (every version, each saying whether it is
//!   approved) and the patient's assessments, newest first, each shown with its own form version's
//!   questions.
//! - `POST /api/patients/{id}/assessments`: record one against a named form version.
//!
//! - `POST /api/patients/{id}/assessments/{assessment_id}/entered-in-error`: say that one was recorded by mistake. It stays in
//!   the list, marked; its answers are never changed, and a correct one is recorded anew.
//!
//! Assessments are clinical content: the role, a care relationship, the purpose and the patient's consent
//! apply. The write and its audit row are one transaction; the row holds ids and the form version, never
//! an answer or a reason.

use super::common::{Access, audit_resource, authorize, begin, commit, purpose_of, with_records};
use crate::api_error::ApiError;
use crate::assessments::{self, AssessmentRecord, Form};
use crate::assessments_store as store;
use crate::audit::Action;
use crate::auth::Agent;
use crate::patients_store::StoreError;
use crate::policy::{self, Purpose, Resource, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// Record an assessment.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    /// The completed assessment.
    pub assessment: AssessmentRecord,
}

/// Marking an assessment entered in error.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnteredInErrorRequest {
    /// The version this was decided from; anything else is a 409.
    pub expected_version: i32,
    /// Why. Required.
    pub reason: String,
}

/// The catalogue and a patient's assessments.
#[derive(Debug, Serialize)]
pub struct AssessmentList {
    /// Every form version, by id then version.
    pub forms: &'static [Form],
    /// Newest first.
    pub assessments: Vec<store::StoredAssessment>,
}

const RESOURCE: &str = "QuestionnaireResponse";

fn failure(e: StoreError) -> ApiError {
    match e {
        StoreError::BadQuery(m) => ApiError::invalid(vec![m]),
        other => ApiError::from(&other),
    }
}

async fn refused(
    ctx: &AppContext,
    agent: &Agent,
    purpose: Purpose,
    action: Action,
    e: &StoreError,
) -> Option<ApiError> {
    // The refusal is named by kind only: the store's words can quote a question id, never an answer.
    let kind = match e {
        StoreError::BadQuery(_) if matches!(action, Action::Create) => "answers_refused",
        StoreError::NotFound | StoreError::Conflict { .. } | StoreError::BadQuery(_) => {
            e.refusal_kind()
        }
        _ => return None,
    };
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action,
            outcome: 4,
            purpose,
            resource: RESOURCE,
            patient_id: None,
        },
        serde_json::json!({ "refused": kind }),
    )
    .await
    .err()
}

/// `GET /api/patients/{id}/assessments`. Audited with the count.
pub(super) async fn list(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::QuestionnaireResponse,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let all = match store::list(&ctx.pool(), &patient).await {
        Ok(a) => a,
        Err(e) => {
            if let Some(r) = refused(&ctx, &agent, purpose, Action::Read, &e).await {
                return r.into_response();
            }
            return failure(e).into_response();
        }
    };
    if let Err(r) = audit_resource(
        &ctx.pool(),
        &agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: RESOURCE,
            patient_id: Some(&patient),
        },
        with_records(
            serde_json::json!({ "assessments": all.len() }),
            &patient,
            all.iter().map(|a| a.patient_id.as_str()),
        ),
    )
    .await
    {
        return r.into_response();
    }
    Json(AssessmentList {
        forms: assessments::catalogue(),
        assessments: all,
    })
    .into_response()
}

/// `POST /api/patients/{id}/assessments`: 201 with the stored assessment, shown under its form version.
pub(super) async fn create(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
    Json(request): Json<CreateRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::QuestionnaireResponse,
        policy::Action::Create,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    // A late entry is checked against now and kept in UTC (CA-9); a bad one is refused, and audited, as refused answers are.
    let mut assessment = request.assessment;
    if let Some(late) = assessment.late_entry.as_ref() {
        match crate::late_entry::normalize(late, jiff::Timestamp::now()) {
            Ok(utc) => assessment.late_entry = Some(utc),
            Err(problem) => {
                let e = StoreError::BadQuery(problem);
                if let Some(r) = refused(&ctx, &agent, purpose, Action::Create, &e).await {
                    return r.into_response();
                }
                return failure(e).into_response();
            }
        }
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::record(&mut *tx, &patient, &agent.0, &assessment).await {
        Ok(stored) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Create,
                    outcome: 0,
                    purpose,
                    resource: RESOURCE,
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "assessment": stored.id,
                    "version": stored.version,
                    "form": stored.form.id,
                    "form_version": stored.form.version,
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

/// `POST /api/patients/{id}/assessments/{assessment_id}/entered-in-error`: 200 with the assessment, now marked. The audit row
/// says which, never why.
pub(super) async fn entered_in_error(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, assessment_id)): Path<(String, String)>,
    Json(request): Json<EnteredInErrorRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::QuestionnaireResponse,
        policy::Action::MarkEnteredInError,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::mark_entered_in_error(
        &mut *tx,
        &patient,
        &assessment_id,
        request.expected_version,
        &agent.0,
        &request.reason,
    )
    .await
    {
        Ok(stored) => {
            // As the store spells it, for the audit row.
            let patient = patient.to_ascii_lowercase();
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Update,
                    outcome: 0,
                    purpose,
                    resource: RESOURCE,
                    patient_id: Some(&patient),
                },
                with_records(
                    serde_json::json!({
                        "assessment": stored.id,
                        "version": stored.version,
                        "entered_in_error": true,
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

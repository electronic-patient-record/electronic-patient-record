//! Observation routes (task RC-6, first store slice): vital signs.
//!
//! - `GET  /api/patients/{id}/observations`: every observation (all statuses), newest measurement
//!   first, each with its computed flag.
//! - `GET  /api/patients/{id}/observations/as-at?time=`: those on the record at a past time (EH-2).
//! - `POST /api/patients/{id}/observations`: record one.
//! - `GET  /api/patients/{id}/observations/{observation_id}/versions`: every version, oldest first.
//! - `PUT  /api/patients/{id}/observations/{observation_id}`: correct it, or mark it entered in error.
//!
//! Observations are clinical content, so the record-level decision applies in full: the role, a care
//! relationship (or a break-the-glass grant, for a read), the purpose of use and the patient's consent. A
//! proxy has no scope for them yet, so a proxy is refused (PA-5). A write and its audit row are one
//! transaction. The audit row records ids, versions, statuses and counts, never a value, a unit or a
//! range.
//!
//! A refused record is 422 `{errors, error_codes}` and the refusal is audited like any other.

use super::common::{
    Access, AsAtQuery, LEFT_OUT, RECONSTRUCTION, audit_resource, authorize, begin, commit,
    purpose_of, with_records,
};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::observations_store::{self as store, ObservationRecord, Status};
use crate::patients_store::{self, StoreError};
use crate::policy::{self, Purpose, Resource, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// Record an observation.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The observation.
    pub observation: ObservationRecord,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Change an observation: a new version.
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    /// The whole new record.
    pub observation: ObservationRecord,
    /// The version this change was made from; anything else is a 409.
    pub expected_version: i32,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A patient's observations.
#[derive(Debug, Serialize)]
pub struct ObservationList {
    /// Every observation in every status, newest measurement first.
    pub observations: Vec<store::StoredObservation>,
    /// What a reader must be told about each observation that has an amendment request (RC-4), by
    /// observation id, newest request first. An observation with none has no key. Never left out
    /// when it cannot be read: the list fails instead.
    pub amendment_notices: std::collections::BTreeMap<String, Vec<crate::amendment::Notice>>,
}

/// One observation's versions.
#[derive(Debug, Serialize)]
pub struct VersionList {
    /// Oldest first.
    pub versions: Vec<store::ObservationVersion>,
}

/// A store error as this route's answer: a refused record is a 422 listing what to fix; anything else keeps its own
/// status through `ApiError::from` (a miss is 404, a stale version 409).
fn failure(e: StoreError) -> ApiError {
    match e {
        // A refused record is the writer's to fix, like a refused identity record.
        StoreError::BadQuery(m) => ApiError::invalid(vec![m.to_string()]),
        other => ApiError::from(&other),
    }
}

/// Audit a refusal of a write (a miss, a stale version, a refused record).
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
            resource: "Observation",
            patient_id: None,
        },
        // The kind and not the words (EH-16).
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
) -> Result<ObservationList, ApiError> {
    let purpose = purpose_of(headers)?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::Observation,
        policy::Action::Read,
        purpose,
        Some(patient),
    )
    .await?;
    let all = match store::list(&ctx.pool(), patient).await {
        Ok(a) => a,
        Err(e) => {
            if let Some(r) = refused(ctx, agent, purpose, Action::Read, &e).await {
                return Err(r);
            }
            return Err(failure(e));
        }
    };
    // Audit before the clinical content leaves.
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "Observation",
            patient_id: Some(patient),
        },
        with_records(
            serde_json::json!({ "observations": all.len() }),
            patient,
            all.iter().map(|o| o.patient_id.as_str()),
        ),
    )
    .await?;
    let amendment_notices =
        crate::amendments_store::notices_by_target(&ctx.pool(), patient, "Observation")
            .await
            .map_err(failure)?;
    Ok(ObservationList {
        observations: all,
        amendment_notices,
    })
}

/// `GET /api/patients/{id}/observations`: every observation in every status, newest measurement first, each with its
/// computed flag. Audited with the count.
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

/// One observation as it stood at a past time, and whether it was on a record that was merged into this one then.
#[derive(Debug, Serialize)]
pub struct ListedAt {
    /// The observation as it stood.
    #[serde(flatten)]
    pub then: store::ObservationAt,
    /// True when it is recorded on a record that was merged into this one then.
    pub from_merged_record: bool,
}

/// A patient's observations as they stood at a past time.
#[derive(Debug, Serialize)]
pub struct ObservationsAsAt {
    /// What this is: rebuilt from stored versions, never what was shown (AG-7).
    pub basis: &'static str,
    /// What it leaves out.
    pub left_out: [&'static str; 5],
    /// The time asked for (UTC).
    pub as_at: String,
    /// When this was read (UTC). It is not the record as it stands now.
    pub read_at: String,
    /// Every observation that had been **written** by then, at its version of then, newest measurement first. None is what
    /// had been stored, never that nothing was measured.
    pub observations: Vec<ListedAt>,
}

/// `GET /api/patients/{id}/observations/as-at?time=`: which readings were on the record at a past time, for example when a
/// decision was made (EH-2). The access decision is today's, and the same as for the list. Audited with the time and the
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
            Resource::Observation,
            policy::Action::Read,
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
        let found = store::list_at(&ctx.pool(), &known.id, at)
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
                resource: "Observation",
                patient_id: Some(&known.id),
            },
            with_records(
                serde_json::json!({ "observations": found.len(), "as_at": as_at }),
                &known.id,
                found.iter().map(|o| o.stored.patient_id.as_str()),
            ),
        )
        .await?;
        Ok(Json(ObservationsAsAt {
            basis: RECONSTRUCTION,
            left_out: LEFT_OUT,
            as_at,
            read_at: crate::clock::rfc3339_micros(now),
            observations: found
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

/// Every version of one observation, oldest first, each with the reason it was written. A read of
/// clinical content: the same access decision as the list, and an audit row (ids and a count, never a
/// value) before anything leaves.
pub(super) async fn versions(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, observation_id)): Path<(String, String)>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Observation,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let all = match store::history(&ctx.pool(), &patient, &observation_id).await {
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
            resource: "Observation",
            patient_id: Some(&patient),
        },
        with_records(
            serde_json::json!({ "observation": observation_id, "versions": all.len() }),
            &patient,
            all.iter().map(|v| v.stored.patient_id.as_str()),
        ),
    )
    .await
    {
        return r.into_response();
    }
    Json(VersionList { versions: all }).into_response()
}

/// `POST /api/patients/{id}/observations`: record one. A refused record is a 422 `{errors, error_codes}` and the
/// refusal is audited. The audit row holds ids, versions and statuses, never a value, unit or range.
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
        Resource::Observation,
        policy::Action::Create,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let now = jiff::Timestamp::now();
    // Check the record first so the 422 carries codes; the store checks again.
    if let Some(invalid) = store::refusal(&request.observation, now) {
        let as_store = StoreError::BadQuery("the observation was refused".into());
        if let Some(r) = refused(&ctx, &agent, purpose, Action::Create, &as_store).await {
            return r.into_response();
        }
        return invalid.into_response();
    }
    // Against this patient: a time never before birth, a reason if it is old, and an earlier score that is theirs.
    match store::patient_refusal(
        &ctx.pool(),
        &patient,
        None,
        &request.observation,
        request.reason.as_deref(),
        now,
    )
    .await
    {
        Ok(None) => {}
        Ok(Some(invalid)) => {
            let as_store = StoreError::BadQuery("the observation was refused".into());
            if let Some(r) = refused(&ctx, &agent, purpose, Action::Create, &as_store).await {
                return r.into_response();
            }
            return invalid.into_response();
        }
        Err(e) => return failure(e).into_response(),
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::create(
        &mut *tx,
        &patient,
        &agent.0,
        request.reason.as_deref(),
        &request.observation,
        &crate::site::time_zone(),
        now,
    )
    .await
    {
        Ok(stored) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Create,
                    outcome: 0,
                    purpose,
                    resource: "Observation",
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "observation": stored.id,
                    "version": stored.version,
                    "status": stored.record.status.as_str(),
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

/// `PUT /api/patients/{id}/observations/{observation_id}`: correct an observation or mark it entered in error, as a new
/// version. Marking entered in error is its own permission. A stale `expected_version` is a 409.
pub(super) async fn update(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, observation_id)): Path<(String, String)>,
    Json(request): Json<UpdateRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    // Marking a mistake is its own permission: a nurse may correct an observation but not retract one.
    let needed = if request.observation.status == Status::EnteredInError {
        policy::Action::MarkEnteredInError
    } else {
        policy::Action::Update
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Observation,
        needed,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let now = jiff::Timestamp::now();
    if let Some(invalid) = store::refusal(&request.observation, now) {
        let as_store = StoreError::BadQuery("the observation was refused".into());
        if let Some(r) = refused(&ctx, &agent, purpose, Action::Update, &as_store).await {
            return r.into_response();
        }
        return invalid.into_response();
    }
    match store::patient_refusal(
        &ctx.pool(),
        &patient,
        Some(&observation_id),
        &request.observation,
        request.reason.as_deref(),
        now,
    )
    .await
    {
        Ok(None) => {}
        Ok(Some(invalid)) => {
            let as_store = StoreError::BadQuery("the observation was refused".into());
            if let Some(r) = refused(&ctx, &agent, purpose, Action::Update, &as_store).await {
                return r.into_response();
            }
            return invalid.into_response();
        }
        Err(e) => return failure(e).into_response(),
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::update(
        &mut *tx,
        &patient,
        &observation_id,
        request.expected_version,
        &agent.0,
        request.reason.as_deref(),
        &request.observation,
        &crate::site::time_zone(),
        now,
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
                    resource: "Observation",
                    patient_id: Some(&patient),
                },
                with_records(
                    serde_json::json!({
                        "observation": stored.id,
                        "version": stored.version,
                        "status": stored.record.status.as_str(),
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

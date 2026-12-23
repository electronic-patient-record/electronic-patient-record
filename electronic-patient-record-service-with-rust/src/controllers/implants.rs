//! Implant endpoints (OM-8): record an implantable device, list them with what matters before a scan, and change one as a
//! new version. Registered by `patients::routes` under `/api/patients/{id}/implants`.
//!
//! A list with nothing in it says `none-recorded`, never that the patient has none. The summary names the implants still
//! in place whose MRI status is unsafe or not known, by id; it decides nothing about a scan. Audit rows carry ids, the
//! version, the MRI status and the state, never the words.

use super::common::{
    Access, AsAtQuery, LEFT_OUT, RECONSTRUCTION, audit_resource, authorize, begin, commit,
    purpose_of, store_failure, with_records,
};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::implant::{self, Implant, MriSafety};
use crate::implants_store::{self as store, State as EntryState};
use crate::patients_store::{self, StoreError};
use crate::policy::{self, Resource, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// A new entry.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The implant.
    pub implant: Implant,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A change to an entry: a new version.
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    /// The whole new implant.
    pub implant: Implant,
    /// The version this change was made from; anything else is a 409.
    pub expected_version: i32,
    /// `stands`, or `entered-in-error` (a clinician's act, with a reason).
    #[serde(default = "stands")]
    pub state: EntryState,
    /// Why, for the version history; required to mark one entered in error.
    #[serde(default)]
    pub reason: Option<String>,
}

fn stands() -> EntryState {
    EntryState::Stands
}

/// One entry in a list.
#[derive(Debug, Serialize)]
pub struct Listed<'a> {
    /// The entry.
    #[serde(flatten)]
    pub stored: &'a store::StoredImplant,
    /// True when it is recorded on a record merged into this one.
    pub from_merged_record: bool,
}

/// Whether anything is recorded. `NoneRecorded` is not "none": nobody has recorded one, which is not the same as the
/// patient having none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Recorded {
    /// No implant stands on the record.
    NoneRecorded,
    /// At least one does.
    Recorded,
}

/// What the implants that stand amount to, by id. It decides nothing about a scan.
#[derive(Debug, Serialize)]
pub struct Summary {
    /// Whether anything is recorded.
    pub state: Recorded,
    /// Implants still in place.
    pub in_place: Vec<String>,
    /// Implants in place recorded as MR unsafe.
    pub mri_unsafe_in_place: Vec<String>,
    /// Implants in place whose MRI status nobody has found out.
    pub mri_not_known_in_place: Vec<String>,
}

fn summary(found: &[store::StoredImplant]) -> Summary {
    let standing: Vec<&store::StoredImplant> = found
        .iter()
        .filter(|s| s.state == EntryState::Stands)
        .collect();
    let in_place = |m: Option<MriSafety>| -> Vec<String> {
        standing
            .iter()
            .filter(|s| s.implant.in_place() && m.is_none_or(|m| s.implant.mri == m))
            .map(|s| s.id.clone())
            .collect()
    };
    Summary {
        state: if standing.is_empty() {
            Recorded::NoneRecorded
        } else {
            Recorded::Recorded
        },
        in_place: in_place(None),
        mri_unsafe_in_place: in_place(Some(MriSafety::Unsafe)),
        mri_not_known_in_place: in_place(Some(MriSafety::NotKnown)),
    }
}

fn invalid(problems: &[String]) -> Response {
    ApiError::invalid(problems.to_vec()).into_response()
}

fn detail(stored: &store::StoredImplant) -> serde_json::Value {
    serde_json::json!({
        "implant": stored.id, "version": stored.version,
        "mri": stored.implant.mri.as_str(), "state": stored.state.as_str(),
    })
}

async fn guard(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    action: policy::Action,
    patient: &str,
) -> Result<policy::Purpose, Box<Response>> {
    let purpose = purpose_of(headers).map_err(|e| Box::new(e.into_response()))?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::Implant,
        action,
        purpose,
        Some(patient),
    )
    .await
    .map_err(|e| Box::new(e.into_response()))?;
    Ok(purpose)
}

/// `POST /api/patients/{id}/implants`: record an implantable device.
pub(super) async fn create(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
    Json(request): Json<CreateRequest>,
) -> Response {
    let purpose = match guard(
        &ctx,
        &agent,
        &subject,
        &headers,
        policy::Action::Create,
        &patient,
    )
    .await
    {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let problems = implant::validate(&request.implant, crate::site::today());
    if !problems.is_empty() {
        return invalid(&problems);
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
        &request.implant,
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
                    resource: "Implant",
                    patient_id: Some(&stored.patient_id),
                },
                detail(&stored),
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
            refused(&ctx, &agent, purpose, Action::Create, &e).await
        }
    }
}

/// What a list read found: the record asked for, after merges, and every implant on it and on records merged into it.
pub(super) struct Found {
    /// The record's id.
    pub known_id: String,
    /// The implants.
    pub implants: Vec<store::StoredImplant>,
}

/// The list, as a value, for the JSON route and the FHIR search: one decision, one audit row.
pub(super) async fn list_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    patient: &str,
) -> Result<Found, ApiError> {
    let purpose = purpose_of(headers)?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::Implant,
        policy::Action::Read,
        purpose,
        Some(patient),
    )
    .await?;
    let known = match patients_store::current(&ctx.pool(), patient).await {
        Ok(p) => p,
        Err(e) => {
            audit_refusal(ctx, agent, purpose, Action::Read, &e).await?;
            return Err(ApiError::from(&e));
        }
    };
    let implants = store::list_with_merged(&ctx.pool(), &known.id)
        .await
        .map_err(|e| ApiError::from(&e))?;
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "Implant",
            patient_id: Some(&known.id),
        },
        super::common::with_records(
            serde_json::json!({ "implants": implants.len() }),
            &known.id,
            implants.iter().map(|s| s.patient_id.as_str()),
        ),
    )
    .await?;
    Ok(Found {
        known_id: known.id,
        implants,
    })
}

/// `GET /api/patients/{id}/implants`: every implant on the record and on records merged into it, with what those that
/// stand amount to. Audited with the count.
pub(super) async fn list(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
) -> Response {
    match list_service(&ctx, &agent, &subject, &headers, &patient).await {
        Ok(found) => {
            let implants: Vec<Listed<'_>> = found
                .implants
                .iter()
                .map(|stored| Listed {
                    stored,
                    from_merged_record: stored.patient_id != found.known_id,
                })
                .collect();
            Json(serde_json::json!({ "implants": implants, "summary": summary(&found.implants) }))
                .into_response()
        }
        Err(e) => e.into_response(),
    }
}

/// One implant as it stood at a past time, and whether it was on a record that was merged into this one then.
#[derive(Debug, Serialize)]
pub struct ListedAt {
    /// The implant as it stood.
    #[serde(flatten)]
    pub then: store::ImplantAt,
    /// True when it is recorded on a record that was merged into this one then.
    pub from_merged_record: bool,
}

/// A patient's implants, with what they amounted to, as they stood at a past time.
#[derive(Debug, Serialize)]
pub struct ImplantsAsAt {
    /// What this is: rebuilt from stored versions, never what was shown (AG-7).
    pub basis: &'static str,
    /// What it leaves out.
    pub left_out: [&'static str; 5],
    /// The time asked for (UTC).
    pub as_at: String,
    /// When this was read (UTC). It is not the record as it stands now.
    pub read_at: String,
    /// Every implant that had been written by then, at its version of then.
    pub implants: Vec<ListedAt>,
    /// What those that stood then amounted to. `none-recorded` is what had been stored, never that there were none.
    pub summary: serde_json::Value,
}

/// `GET /api/patients/{id}/implants/as-at?time=`: what the record said about implants at a past time, for example when a
/// scan was done (EH-2). The access decision is today's, and the same as for the list. Audited with the time and the count.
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
            Resource::Implant,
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
                audit_refusal(&ctx, &agent, purpose, Action::Read, &e).await?;
                return Err(ApiError::from(&e));
            }
        };
        let found = store::list_at(&ctx.pool(), &known.id, at)
            .await
            .map_err(|e| ApiError::from(&e))?;
        let as_at = crate::clock::rfc3339_micros(at);
        audit_resource(
            &ctx.pool(),
            &agent,
            Access {
                action: Action::Read,
                outcome: 0,
                purpose,
                resource: "Implant",
                patient_id: Some(&known.id),
            },
            with_records(
                serde_json::json!({ "implants": found.len(), "as_at": as_at }),
                &known.id,
                found.iter().map(|i| i.stored.patient_id.as_str()),
            ),
        )
        .await?;
        let then: Vec<store::StoredImplant> = found.iter().map(|i| i.stored.clone()).collect();
        Ok(Json(ImplantsAsAt {
            basis: RECONSTRUCTION,
            left_out: LEFT_OUT,
            as_at,
            read_at: crate::clock::rfc3339_micros(now),
            summary: serde_json::json!(summary(&then)),
            implants: found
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

/// `PUT /api/patients/{id}/implants/{implant_id}`: change an implant as a new version (a removal, an MRI status found),
/// or mark it entered in error (a clinician's act, with a reason). A stale `expected_version` is a 409.
pub(super) async fn update(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, implant_id)): Path<(String, String)>,
    Json(request): Json<UpdateRequest>,
) -> Response {
    let needed = if request.state == EntryState::EnteredInError {
        policy::Action::MarkEnteredInError
    } else {
        policy::Action::Update
    };
    let purpose = match guard(&ctx, &agent, &subject, &headers, needed, &patient).await {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let problems = implant::validate(&request.implant, crate::site::today());
    if !problems.is_empty() {
        return invalid(&problems);
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    let change = store::Change {
        expected_version: request.expected_version,
        author: &agent.0,
        reason: request.reason.as_deref(),
        implant: &request.implant,
        state: request.state,
    };
    match store::update(&mut *tx, &patient, &implant_id, &change).await {
        Ok(stored) => {
            // The chart that was opened, as the store spells it; the record the row is on is named beside it (AD-15).
            let opened = patient.to_ascii_lowercase();
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Update,
                    outcome: 0,
                    purpose,
                    resource: "Implant",
                    patient_id: Some(&opened),
                },
                super::common::with_records(detail(&stored), &opened, [stored.patient_id.as_str()]),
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
            refused(&ctx, &agent, purpose, Action::Update, &e).await
        }
    }
}

/// Audit a refused request, for a refusal the caller caused (not found, stale, bad).
async fn audit_refusal(
    ctx: &AppContext,
    agent: &Agent,
    purpose: policy::Purpose,
    action: Action,
    e: &StoreError,
) -> Result<(), ApiError> {
    if matches!(
        e,
        StoreError::NotFound | StoreError::Conflict { .. } | StoreError::BadQuery(_)
    ) {
        audit_resource(
            &ctx.pool(),
            agent,
            Access {
                action,
                outcome: 4,
                purpose,
                resource: "Implant",
                patient_id: None,
            },
            serde_json::json!({ "refused": e.refusal_kind() }),
        )
        .await?;
    }
    Ok(())
}

async fn refused(
    ctx: &AppContext,
    agent: &Agent,
    purpose: policy::Purpose,
    action: Action,
    e: &StoreError,
) -> Response {
    if let Err(r) = audit_refusal(ctx, agent, purpose, action, e).await {
        return r.into_response();
    }
    match e {
        StoreError::BadQuery(m) => invalid(std::slice::from_ref(m)),
        other => store_failure(other),
    }
}

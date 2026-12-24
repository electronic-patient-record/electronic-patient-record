//! Consent endpoints (task SE-2): record, list and change a patient's consent.
//!
//! The handlers hang off `/api/patients/{id}/consents` and are registered by
//! `patients::routes`, because loco allows one `Routes` per prefix. Every change is a new version;
//! withdrawing a consent is an update to `status: inactive`. Audit rows carry ids, versions and
//! counts, never the provisions.

use super::common::{Access, audit_resource, authorize, begin, commit, purpose_of, store_failure};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::consent::{self, ConsentRecord};
use crate::consents_store as store;
use crate::patients_store::{self, StoreError};
use crate::policy::{self, Resource, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// A new consent.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The consent record.
    pub consent: ConsentRecord,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A change to a consent: a new version.
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    /// The whole new record.
    pub consent: ConsentRecord,
    /// The version this change was made from; anything else is a 409.
    pub expected_version: i32,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A consent in a patient's list.
#[derive(Debug, Serialize)]
pub struct Listed {
    /// The consent. Its `patient_id` is the record it is on, and a change is sent to that record.
    #[serde(flatten)]
    pub stored: store::StoredConsent,
    /// Whether it is on another record of the same person, joined to this one by a merge.
    pub from_merged_record: bool,
}

/// A list of problems as a 422 answer.
fn invalid(problems: &[String]) -> Response {
    ApiError::invalid(problems.to_vec()).into_response()
}

/// `POST /api/patients/{id}/consents`: record a consent as version 1. Clinical administrators and the patient create
/// them. Audit rows carry ids, versions and counts, never the provisions.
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
        Resource::Consent,
        policy::Action::Create,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let problems = consent::validate(&request.consent);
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
        &request.consent,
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
                    resource: "Consent",
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "consent": stored.id,
                    "version": stored.version,
                    "status": stored.consent.status.as_str(),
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
            // Nothing was written; end the transaction before the refusal is audited.
            let _ = tx.rollback().await;
            refused(&ctx, &agent, purpose, Action::Create, &e).await
        }
    }
}

/// `GET /api/patients/{id}/consents`: every consent record with its current version, those on records joined to this one
/// by a merge included. Audited with the count.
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
        Resource::Consent,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    // A patient that does not exist is a 404, not an empty list.
    let known = match patients_store::current(&ctx.pool(), &patient).await {
        Ok(p) => p,
        Err(e) => return refused(&ctx, &agent, purpose, Action::Read, &e).await,
    };
    // A refusal stands on every record of a person that merges join, so staff are given those of each (AD-17): one that
    // closes this record and is not listed here could not be found, or withdrawn. A patient or a proxy is given this
    // record's and those merged into it: a link to a record merged away does not reach the surviving one, which may be
    // another person's if the merge was a mistake (RV-8).
    let joined = if super::common::speaks_as_patient(&subject, purpose) {
        crate::links::linked_ids(&ctx.pool(), &known.id).await
    } else {
        crate::links::component_of_many(&ctx.pool(), std::slice::from_ref(&known.id))
            .await
            .map(|mut joined| {
                let mut all = joined.remove(&known.id).unwrap_or_else(Vec::new);
                all.push(known.id.clone());
                all
            })
    };
    let records = match joined {
        Ok(records) => records,
        Err(e) => return store_failure(&e),
    };
    match store::list_of(&ctx.pool(), &records).await {
        Ok(consents) => {
            if let Err(r) = audit_resource(
                &ctx.pool(),
                &agent,
                Access {
                    action: Action::Read,
                    outcome: 0,
                    purpose,
                    resource: "Consent",
                    patient_id: Some(&known.id),
                },
                super::common::with_records(
                    serde_json::json!({ "consents": consents.len() }),
                    &known.id,
                    consents.iter().map(|c| c.patient_id.as_str()),
                ),
            )
            .await
            {
                return r.into_response();
            }
            let listed: Vec<Listed> = consents
                .into_iter()
                .map(|stored| Listed {
                    from_merged_record: !stored.patient_id.eq_ignore_ascii_case(&known.id),
                    stored,
                })
                .collect();
            Json(serde_json::json!({ "consents": listed })).into_response()
        }
        Err(e) => store_failure(&e),
    }
}

/// `PUT /api/patients/{id}/consents/{consent_id}`: change a consent as a new version; withdrawing one is an update to
/// `status: inactive`. A stale `expected_version` is a 409.
pub(super) async fn update(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, consent_id)): Path<(String, String)>,
    Json(request): Json<UpdateRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Consent,
        policy::Action::Update,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let mut problems = consent::validate(&request.consent);
    // A record from before a rule may still be marked as explained to the patient (RV-15). A stale version is refused below.
    if !problems.is_empty()
        && let Ok(before) = store::current(&ctx.pool(), &patient, &consent_id).await
    {
        problems = consent::validate_change(&request.consent, &before.consent);
    }
    if !problems.is_empty() {
        return invalid(&problems);
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::update(
        &mut *tx,
        &patient,
        &consent_id,
        request.expected_version,
        &agent.0,
        request.reason.as_deref(),
        &request.consent,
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
                    resource: "Consent",
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "consent": stored.id,
                    "version": stored.version,
                    "status": stored.consent.status.as_str(),
                }),
            )
            .await
            {
                return r.into_response();
            }
            // A change here can open or close the record that this one was merged into, whose log would not say so (RV-9).
            let survivor = match crate::links::merged_into(&mut *tx, &stored.patient_id).await {
                Ok(survivor) => survivor,
                Err(e) => return store_failure(&e),
            };
            if let Some(survivor) = survivor
                && let Err(r) = audit_resource(
                    &mut *tx,
                    &agent,
                    Access {
                        action: Action::Update,
                        outcome: 0,
                        purpose,
                        resource: "Consent",
                        patient_id: Some(&survivor),
                    },
                    super::common::with_records(
                        serde_json::json!({
                            "consent": stored.id,
                            "version": stored.version,
                            "status": stored.consent.status.as_str(),
                        }),
                        &survivor,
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
            // Nothing was written; end the transaction before the refusal is audited.
            let _ = tx.rollback().await;
            refused(&ctx, &agent, purpose, Action::Update, &e).await
        }
    }
}

/// A store failure as a response; a miss or a stale version is also an audited refusal.
async fn refused(
    ctx: &AppContext,
    agent: &Agent,
    purpose: policy::Purpose,
    action: Action,
    e: &StoreError,
) -> Response {
    if matches!(
        e,
        StoreError::NotFound | StoreError::Conflict { .. } | StoreError::BadQuery(_)
    ) && let Err(r) = audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action,
            outcome: 4,
            purpose,
            resource: "Consent",
            patient_id: None,
        },
        serde_json::json!({ "refused": e.refusal_kind() }),
    )
    .await
    {
        return r.into_response();
    }
    match e {
        StoreError::BadQuery(m) => invalid(std::slice::from_ref(m)),
        other => store_failure(other),
    }
}

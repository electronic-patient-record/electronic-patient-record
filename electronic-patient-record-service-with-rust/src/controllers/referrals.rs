//! Referral routes (task CA-3, second slice): the closed loop of `spec/interoperability/closed-loop-referral.md`.
//!
//! - `GET  /api/patients/{id}/referrals`: the patient's referrals, current version of each.
//! - `GET  /api/patients/{id}/referrals/as-at?time=`: those on the record at a past time, each where it was then (EH-2).
//! - `POST /api/patients/{id}/referrals`: send one.
//! - `GET  /api/patients/{id}/referrals/{referral_id}`: the whole history of one loop, oldest first.
//! - `POST /api/patients/{id}/referrals/{referral_id}/events`: the next step, `{event, expected_version, note}`.
//!
//! A referral is clinical content, so the record-level decision applies in full: role, care relationship
//! (or a break-the-glass grant, for a read), purpose of use and consent. Every step is an append; the state
//! table (`referral.rs`) decides which step may follow which.
//!
//! **Who is the referrer and who the recipient (OQ-PC2, assumed).** The service has no model of an
//! organisation that receives referrals, so the role is taken from the history: the subject that sent the
//! referral acts as the referrer, anyone else with the update permission and a care relationship acts as the
//! recipient. The store then refuses an event sent by the wrong role, so the referrer can only *request* a
//! cancellation and only another subject can confirm it. This does not prove that the recipient is the team
//! the referral names. The audit row records ids, versions, states and the role, never the reason, the
//! question or a note.

use super::common::{
    Access, AsAtQuery, LEFT_OUT, RECONSTRUCTION, audit_resource, authorize, begin, commit,
    purpose_of, with_records,
};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::patients_store::{self, StoreError};
use crate::policy::{self, Purpose, Resource, Subject};
use crate::pool::Db;
use crate::pool::Pool;
use crate::referral::{Actor, Event};
use crate::referrals_store::{self as store, Referral, Step, StoredReferral};
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// Send a referral.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The referral.
    pub referral: Referral,
}

/// The next step of a referral.
#[derive(Debug, Deserialize)]
pub struct EventRequest {
    /// The event, as the state table spells it (`accept`, `request-cancel`, …).
    pub event: String,
    /// The version this step was made from; anything else is a 409.
    pub expected_version: i32,
    /// Why or what, for the events that need one.
    #[serde(default)]
    pub note: Option<String>,
    /// For `record-no-show`, why: a code of `next[].reasons`. Required for it, and refused for every other event.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A patient's referrals.
#[derive(Debug, Serialize)]
pub struct ReferralList {
    /// Current version of each, newest first.
    pub referrals: Vec<StoredReferral>,
}

/// One referral's history.
#[derive(Debug, Serialize)]
pub struct ReferralHistory {
    /// Every version, oldest first.
    pub versions: Vec<StoredReferral>,
}

/// A store error as an API error: a refused request is a 422 listing what to fix; anything else keeps its own status
/// (a miss is 404, a stale version 409).
fn failure(e: StoreError) -> ApiError {
    match e {
        StoreError::BadQuery(m) => ApiError::invalid(vec![m]),
        other => ApiError::from(&other),
    }
}

/// Audit a refusal of a write (a miss, a stale version, a refused step).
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
            resource: "Referral",
            patient_id: None,
        },
        // The kind and not the words (EH-16).
        serde_json::json!({ "refused": e.refusal_kind() }),
    )
    .await
    .err()
}

/// Whether this reader may have why an appointment was missed (OQ-XP1, decided 2026-11-25): the care team, and the patient
/// for their own. So not a proxy, who may be the person who did not bring them, and not someone reading in an emergency
/// with no relationship. "The care team" is a treating relationship: the care team's, or an active encounter's.
async fn sees_reasons(db: &PgPool, agent: &Agent, patient: &str) -> Result<bool, ApiError> {
    if !crate::auth::authentication_enforced() {
        return Ok(true);
    }
    // No scope is asked for, so a proxy has no relationship here.
    let now = super::common::time_now();
    let relationship =
        crate::relationships::lookup(db, patient, &agent.0, now, None, policy::Purpose::Treatment)
            .await
            .map_err(|e| ApiError::from(&e))?;
    Ok(relationship.treating() || relationship == policy::Relationship::SelfPatient)
}

/// One referral's versions, when it is on this patient's chart: made on this record, or on one merged into it. A referral
/// id from any other record is a miss, never a disclosure.
async fn on_this_chart(
    db: impl Into<Db<'_>>,
    patient: &str,
    referral_id: &str,
) -> Result<Vec<StoredReferral>, StoreError> {
    let mut conn = db
        .into()
        .acquire()
        .await
        .map_err(|e| crate::store::db_err("referrals", e))?;
    let versions = store::history(&mut *conn, referral_id).await?;
    let first = versions.first().ok_or(StoreError::NotFound)?;
    if !store::on_chart(&mut *conn, patient, &first.patient_id).await? {
        return Err(StoreError::NotFound);
    }
    Ok(versions)
}

/// The referrals as this reader may have them ([`sees_reasons`]).
fn for_reader(reasons: bool, mut referrals: Vec<StoredReferral>) -> Vec<StoredReferral> {
    for r in &mut referrals {
        reason_for_reader(reasons, &mut r.last_event);
    }
    referrals
}

/// What happened last, without why an appointment was missed for a reader who may not have it.
fn reason_for_reader(reasons: bool, last_event: &mut serde_json::Value) {
    if !reasons && let Some(event) = last_event.as_object_mut() {
        event.remove("missed");
    }
}

/// One referral as it stood at a past time, and whether it was on a record that was merged into this one then.
#[derive(Debug, Serialize)]
pub struct ListedAt {
    /// The referral as it stood.
    #[serde(flatten)]
    pub then: store::ReferralAt,
    /// True when it was made on a record that was merged into this one then.
    pub from_merged_record: bool,
}

/// A patient's referrals as they stood at a past time.
#[derive(Debug, Serialize)]
pub struct ReferralsAsAt {
    /// What this is: rebuilt from stored versions, never what was shown (AG-7).
    pub basis: &'static str,
    /// What it leaves out.
    pub left_out: [&'static str; 5],
    /// The time asked for (UTC).
    pub as_at: String,
    /// When this was read (UTC). It is not the record as it stands now.
    pub read_at: String,
    /// Every referral written by then, where it was then, newest written first. None is what had been stored, never that
    /// the patient had been referred nowhere.
    pub referrals: Vec<ListedAt>,
}

/// `GET /api/patients/{id}/referrals/as-at?time=`: which referrals were on the record at a past time, and where each was
/// (EH-2). The access decision is today's, and the same as for the list, and so is who may have why an appointment was
/// missed. Audited with the time and the count.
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
            Resource::Referral,
            policy::Action::Read,
            purpose,
            Some(&patient),
        )
        .await?;
        let reasons = sees_reasons(&ctx.pool(), &agent, &patient).await?;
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
                resource: "Referral",
                patient_id: Some(&known.id),
            },
            with_records(
                serde_json::json!({ "referrals": found.len(), "as_at": as_at }),
                &known.id,
                found.iter().map(|r| r.patient_id.as_str()),
            ),
        )
        .await?;
        Ok(Json(ReferralsAsAt {
            basis: RECONSTRUCTION,
            left_out: LEFT_OUT,
            as_at,
            read_at: crate::clock::rfc3339_micros(now),
            referrals: found
                .into_iter()
                .map(|mut then| {
                    reason_for_reader(reasons, &mut then.last_event);
                    ListedAt {
                        from_merged_record: then.patient_id != known.id,
                        then,
                    }
                })
                .collect(),
        })
        .into_response())
    };
    read.await.unwrap_or_else(|e: ApiError| e.into_response())
}

/// `GET /api/patients/{id}/referrals`: the patient's referrals, current version of each, newest first.
///
/// Authorised as a read of `Referral` for the patient (role, care relationship, purpose, consent), and audited with
/// the count before the content leaves.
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
        Resource::Referral,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let reasons = match sees_reasons(&ctx.pool(), &agent, &patient).await {
        Ok(seen) => seen,
        Err(r) => return r.into_response(),
    };
    let referrals = match store::for_patient(&ctx.pool(), &patient).await {
        Ok(r) => r,
        Err(e) => return failure(e).into_response(),
    };
    // Audit before the clinical content leaves.
    if let Err(r) = audit_resource(
        &ctx.pool(),
        &agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "Referral",
            patient_id: Some(&patient),
        },
        with_records(
            serde_json::json!({ "referrals": referrals.len() }),
            &patient,
            referrals.iter().map(|r| r.patient_id.as_str()),
        ),
    )
    .await
    {
        return r.into_response();
    }
    let referrals = for_reader(reasons, referrals);
    Json(ReferralList { referrals }).into_response()
}

/// `GET /api/patients/{id}/referrals/{referral_id}`: every version of one referral, oldest first.
///
/// A referral id that belongs to another patient is a 404, never a disclosure. The read is audited.
pub(super) async fn history(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, referral_id)): Path<(String, String)>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Referral,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let reasons = match sees_reasons(&ctx.pool(), &agent, &patient).await {
        Ok(seen) => seen,
        Err(r) => return r.into_response(),
    };
    let versions = match on_this_chart(&ctx.pool(), &patient, &referral_id).await {
        Ok(v) => v,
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
            resource: "Referral",
            patient_id: Some(&patient),
        },
        with_records(
            serde_json::json!({ "referral": referral_id, "versions": versions.len() }),
            &patient,
            versions.iter().map(|v| v.patient_id.as_str()),
        ),
    )
    .await
    {
        return r.into_response();
    }
    let versions = for_reader(reasons, versions);
    Json(ReferralHistory { versions }).into_response()
}

/// `POST /api/patients/{id}/referrals`: send a referral. The sender (the token subject) becomes the referrer.
///
/// The write and its audit row are one transaction; the audit row holds the id, version, state and priority, never
/// the reason or question. 201 with the first version.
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
        Resource::Referral,
        policy::Action::Create,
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
    match store::request(
        &mut *tx,
        &agent.0,
        &patient,
        &request.referral,
        jiff::Timestamp::now(),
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
                    resource: "Referral",
                    patient_id: Some(&stored.patient_id),
                },
                serde_json::json!({
                    "referral": stored.id,
                    "version": stored.version,
                    "state": stored.state.as_str(),
                    "priority": request.referral.priority,
                    "replaces": stored.referral.replaces,
                }),
            )
            .await
            {
                return r.into_response();
            }
            // A replacement for a redirected referral takes its suspicion with it (RS-2), in this
            // transaction, so the new referral never exists without the reason it is urgent.
            if let Some(old) = stored.referral.replaces.as_deref() {
                match crate::suspicions_store::carry(
                    &mut *tx,
                    &stored.patient_id,
                    old,
                    &stored.id,
                    &agent.0,
                    jiff::Timestamp::now(),
                )
                .await
                {
                    Ok(None) => {}
                    Ok(Some(carried)) => {
                        if let Err(r) = audit_resource(
                            &mut *tx,
                            &agent,
                            Access {
                                action: Action::Create,
                                outcome: 0,
                                purpose,
                                resource: "Condition",
                                patient_id: Some(&stored.patient_id),
                            },
                            serde_json::json!({
                                "suspicion": true,
                                "referral": stored.id,
                                "version": carried.version,
                                "carried_from": old,
                            }),
                        )
                        .await
                        {
                            return r.into_response();
                        }
                    }
                    Err(e) => {
                        let _ = tx.rollback().await;
                        return failure(e).into_response();
                    }
                }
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

/// `POST /api/patients/{id}/referrals/{referral_id}/events`: take the next step of a referral.
///
/// The role is worked out from the history by [`step`] (OQ-PC2, assumed); the state table decides whether the event
/// may follow. 422 for a refused step, 409 for a stale `expected_version`. The step and its audit row are one
/// transaction.
pub(super) async fn advance(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, referral_id)): Path<(String, String)>,
    Json(request): Json<EventRequest>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Referral,
        policy::Action::Update,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let Some(event) = Event::parse(&request.event) else {
        return ApiError::invalid(vec![format!("unknown event {:?}", request.event)])
            .into_response();
    };
    // As the store spells it, for the audit row.
    let patient = patient.to_ascii_lowercase();
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match step(&mut *tx, &patient, &referral_id, &agent.0, event, &request).await {
        Ok((stored, actor)) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Update,
                    outcome: 0,
                    purpose,
                    resource: "Referral",
                    patient_id: Some(&patient),
                },
                with_records(
                    serde_json::json!({
                        "referral": stored.id,
                        "version": stored.version,
                        "event": event.as_str(),
                        "role": match actor { Actor::Referrer => "referrer", Actor::Recipient => "recipient" },
                        "state": stored.state.as_str(),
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

/// Work out who is acting from the history, then take the step.
async fn step(
    tx: impl Into<Db<'_>>,
    patient: &str,
    referral_id: &str,
    by: &str,
    event: Event,
    request: &EventRequest,
) -> Result<(StoredReferral, Actor), StoreError> {
    let mut conn = tx
        .into()
        .acquire()
        .await
        .map_err(|e| StoreError::Db(e.to_string()))?;
    let tx = &mut *conn;
    let versions = on_this_chart(&mut *tx, patient, referral_id).await?;
    let first = versions.first().ok_or(StoreError::NotFound)?;
    let actor = if first.author == by {
        Actor::Referrer
    } else {
        Actor::Recipient
    };
    let stored = store::advance(
        &mut *tx,
        referral_id,
        request.expected_version,
        Step {
            actor,
            by,
            event,
            note: request.note.as_deref(),
            missed: request.reason.as_deref(),
        },
        jiff::Timestamp::now(),
    )
    .await?;
    Ok((stored, actor))
}

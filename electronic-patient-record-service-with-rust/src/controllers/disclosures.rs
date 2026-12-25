//! Endpoints for disclosures to bodies outside the organisation (OM-4, DR-9): record one, list them, record that the
//! patient was told, and mark one entered in error. Registered by `patients::routes` under
//! `/api/patients/{id}/disclosures`. Across patients, [`routes`] serves `GET /api/disclosure-reviews` and its count: those
//! not told whose day to look again has come.
//!
//! A disclosure is never changed. The patient reads their own, but only those they were told about: one kept from them
//! (`told` is `no` or `not-yet`), or marked entered in error, is not in their list, and nothing in the answer says it
//! exists. Audit rows carry ids, the version, the state, the basis and `told`, never the words.

use super::common::{Access, audit_resource, authorize, begin, commit, purpose_of, store_failure};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::disclosure::{self, Disclosure};
use crate::disclosures_store::{self as store, Step};
use crate::patients_store::{self, StoreError};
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

/// A new disclosure.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The disclosure.
    pub disclosure: Disclosure,
}

/// Recording that the patient was told.
#[derive(Debug, Deserialize)]
pub struct ToldRequest {
    /// The version this was decided from; anything else is a 409.
    pub expected_version: i32,
    /// When they were told (RFC 3339).
    pub told_at: String,
}

/// Marking a disclosure entered in error.
#[derive(Debug, Deserialize)]
pub struct EnteredInErrorRequest {
    /// The version this was decided from; anything else is a 409.
    pub expected_version: i32,
    /// Why. Required.
    pub reason: String,
}

/// One disclosure in a list: the stored version, and whether it is on another record merged into this one.
#[derive(Debug, Serialize)]
pub struct Listed<'a> {
    /// The disclosure.
    #[serde(flatten)]
    pub stored: &'a store::StoredDisclosure,
    /// True when it is recorded on a record merged into this one.
    pub from_merged_record: bool,
}

fn invalid(problems: &[String]) -> Response {
    ApiError::invalid(problems.to_vec()).into_response()
}

fn detail(stored: &store::StoredDisclosure) -> serde_json::Value {
    serde_json::json!({ "disclosure": stored.id, "version": stored.version, "state": stored.state.as_str(),
        "basis": stored.disclosure.basis.as_str(), "told": stored.disclosure.told.as_str() })
}

/// Whether the caller is shown the list as the patient is: only the disclosures they were told about. So is one who is
/// staff as well, whatever purpose they give, when the record is their own or that of someone they are a proxy for
/// (AD-14, H-090).
async fn as_patient(
    db: &sqlx::PgPool,
    agent: &Agent,
    subject: &Subject,
    purpose: Purpose,
    patient: &str,
) -> Result<bool, ApiError> {
    if super::common::speaks_as_patient(subject, purpose) {
        return Ok(true);
    }
    // A record merged into this one is part of the same list.
    let mut records = crate::links::sources_of(db, patient)
        .await
        .map_err(|e| ApiError::from(&e))?;
    records.push(patient.to_string());
    crate::relationships::is_patient_or_proxy(db, &agent.0, &records, super::common::time_now())
        .await
        .map_err(|e| ApiError::from(&e))
}

/// Whether this caller is on the patient's treating team, who alone decide not to tell the patient (`told` is `no` or
/// `not-yet`; decided by the maintainer 2026-12-09, H-090): a role that treats, with a treating relationship to this
/// patient (the care team's, or an active encounter's). A proxy's scopes are not asked for, so a proxy is never one.
/// With login off (development only) everyone is.
async fn treating_team(
    db: &sqlx::PgPool,
    agent: &Agent,
    subject: &Subject,
    patient: &str,
) -> Result<bool, ApiError> {
    if !crate::auth::authentication_enforced() {
        return Ok(true);
    }
    if !subject.roles.iter().any(|r| r.treats()) {
        return Ok(false);
    }
    let relationship = crate::relationships::lookup(
        db,
        patient,
        &agent.0,
        super::common::time_now(),
        None,
        Purpose::Treatment,
    )
    .await
    .map_err(|e| ApiError::from(&e))?;
    Ok(relationship.treating())
}

/// The refusal of a disclosure not told, from someone not on the treating team: a 403 that says why, audited with the
/// kind and no words.
async fn not_treating(
    ctx: &AppContext,
    agent: &Agent,
    purpose: Purpose,
    patient: &str,
) -> Response {
    if let Err(r) = audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Create,
            outcome: 4,
            purpose,
            resource: "Disclosure",
            patient_id: Some(patient),
        },
        serde_json::json!({ "refused": "not-treating-team" }),
    )
    .await
    {
        return r.into_response();
    }
    ApiError::new(
        StatusCode::FORBIDDEN,
        "only the patient's treating team decides not to tell them",
    )
    .into_response()
}

/// `POST /api/patients/{id}/disclosures`: record a disclosure to a body outside the organisation. One the patient was
/// not told of is recorded only by their treating team ([`treating_team`]).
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
        Resource::Disclosure,
        policy::Action::Create,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let problems = disclosure::validate(&request.disclosure, jiff::Timestamp::now());
    if !problems.is_empty() {
        return invalid(&problems);
    }
    if request.disclosure.told != disclosure::Told::Yes {
        match treating_team(&ctx.pool(), &agent, &subject, &patient).await {
            Ok(true) => {}
            Ok(false) => return not_treating(&ctx, &agent, purpose, &patient).await,
            Err(e) => return e.into_response(),
        }
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::create(&mut *tx, &patient, &agent.0, &request.disclosure).await {
        Ok(stored) => {
            if let Err(r) = audit_resource(
                &mut *tx,
                &agent,
                Access {
                    action: Action::Create,
                    outcome: 0,
                    purpose,
                    resource: "Disclosure",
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

/// `GET /api/patients/{id}/disclosures`: every disclosure on the patient record and on records merged into it, newest
/// disclosed first. A patient reads only those they were told about, and not one marked entered in error. Audited with the
/// count shown.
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
        Resource::Disclosure,
        policy::Action::Read,
        purpose,
        Some(&patient),
    )
    .await
    {
        return r.into_response();
    }
    let known = match patients_store::current(&ctx.pool(), &patient).await {
        Ok(p) => p,
        Err(e) => return refused(&ctx, &agent, purpose, Action::Read, &e).await,
    };
    match store::list_with_merged(&ctx.pool(), &known.id).await {
        Ok(mut found) => {
            let told_only =
                match as_patient(&ctx.pool(), &agent, &subject, purpose, &known.id).await {
                    Ok(yes) => yes,
                    Err(r) => return r.into_response(),
                };
            if told_only {
                found.retain(|s| {
                    s.disclosure.patient_sees()
                        && s.state == crate::decision_ability::State::Recorded
                });
            }
            if let Err(r) = audit_resource(
                &ctx.pool(),
                &agent,
                Access {
                    action: Action::Read,
                    outcome: 0,
                    purpose,
                    resource: "Disclosure",
                    patient_id: Some(&known.id),
                },
                super::common::with_records(
                    serde_json::json!({ "disclosures": found.len() }),
                    &known.id,
                    found.iter().map(|s| s.patient_id.as_str()),
                ),
            )
            .await
            {
                return r.into_response();
            }
            let disclosures: Vec<Listed<'_>> = found
                .iter()
                .map(|stored| Listed {
                    stored,
                    from_merged_record: stored.patient_id != known.id,
                })
                .collect();
            Json(serde_json::json!({ "disclosures": disclosures })).into_response()
        }
        Err(e) => store_failure(&e),
    }
}

/// Write one step of a disclosure, with its own policy action and audit action.
#[expect(
    clippy::too_many_arguments,
    reason = "the two step routes share one body; each argument is an extractor's value"
)]
async fn write_step(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    patient: &str,
    disclosure_id: &str,
    expected_version: i32,
    step: Step<'_>,
    action: policy::Action,
) -> Response {
    let purpose = match purpose_of(headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::Disclosure,
        action,
        purpose,
        Some(patient),
    )
    .await
    {
        return r.into_response();
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return r.into_response(),
    };
    match store::step(
        &mut *tx,
        patient,
        disclosure_id,
        expected_version,
        &agent.0,
        &step,
    )
    .await
    {
        Ok(stored) => {
            let opened = patient.to_ascii_lowercase();
            if let Err(r) = audit_resource(
                &mut *tx,
                agent,
                Access {
                    action: Action::Update,
                    outcome: 0,
                    purpose,
                    resource: "Disclosure",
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
            refused(ctx, agent, purpose, Action::Update, &e).await
        }
    }
}

/// `POST /api/patients/{id}/disclosures/{disclosure_id}/told`: record that the patient was told, when they had not been.
/// From then on the patient reads it.
pub(super) async fn told(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, disclosure_id)): Path<(String, String)>,
    Json(request): Json<ToldRequest>,
) -> Response {
    write_step(
        &ctx,
        &agent,
        &subject,
        &headers,
        &patient,
        &disclosure_id,
        request.expected_version,
        Step::Told(&request.told_at),
        policy::Action::Update,
    )
    .await
}

/// `POST /api/patients/{id}/disclosures/{disclosure_id}/entered-in-error`: mark a disclosure recorded by mistake. The
/// clinical administrator's act; the disclosure stays as made.
pub(super) async fn entered_in_error(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path((patient, disclosure_id)): Path<(String, String)>,
    Json(request): Json<EnteredInErrorRequest>,
) -> Response {
    write_step(
        &ctx,
        &agent,
        &subject,
        &headers,
        &patient,
        &disclosure_id,
        request.expected_version,
        Step::EnteredInError(&request.reason),
        policy::Action::MarkEnteredInError,
    )
    .await
}

/// A store failure as a response; a miss, a stale version or a refused rule is also an audited refusal.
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
            resource: "Disclosure",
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

/// Read the purpose and authorise the list across patients, with no patient named: it holds pointers and days.
async fn due_guard(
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
        Resource::DisclosureReviews,
        policy::Action::Search,
        purpose,
        None,
    )
    .await?;
    Ok(purpose)
}

/// Audit a look at the list, with the count and never an id of a patient.
async fn audit_due(
    ctx: &AppContext,
    agent: &Agent,
    purpose: Purpose,
    due: i64,
) -> Result<(), ApiError> {
    audit_resource(
        &ctx.pool(),
        agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "DisclosureReviews",
            patient_id: None,
        },
        serde_json::json!({ "due": due }),
    )
    .await
}

/// `GET /api/disclosure-reviews`: disclosures not told whose day to look again has come, the oldest day first. Today
/// is the site's day (`EPR_SITE_TIME_ZONE`), as for tasks and the watch list. Audited with the count.
pub(super) async fn due(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
) -> Response {
    let purpose = match due_guard(&ctx, &agent, &subject, &headers).await {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    let page = match store::due(&ctx.pool(), crate::site::today()).await {
        Ok(p) => p,
        Err(e) => return store_failure(&e),
    };
    let seen = i64::try_from(page.len()).unwrap_or(i64::MAX);
    let items =
        match crate::patients_store::mark_drills(&ctx.pool(), page.rows, |i| &i.patient_id).await {
            Ok(i) => i,
            Err(e) => return store_failure(&e),
        };
    if let Err(r) = audit_due(&ctx, &agent, purpose, seen).await {
        return r.into_response();
    }
    Json(serde_json::json!({ "items": items, "limit": store::DUE_LIMIT, "more": page.more }))
        .into_response()
}

/// `GET /api/disclosure-reviews/count`: how many. Audited like the list.
pub(super) async fn due_count(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
) -> Response {
    let purpose = match due_guard(&ctx, &agent, &subject, &headers).await {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    let open = match store::due_count(&ctx.pool(), crate::site::today()).await {
        Ok(n) => n,
        Err(e) => return store_failure(&e),
    };
    if let Err(r) = audit_due(&ctx, &agent, purpose, open).await {
        return r.into_response();
    }
    Json(serde_json::json!({ "open": open })).into_response()
}

/// The routes that name no patient. The rest are mounted with the patient's routes.
#[must_use]
pub fn routes() -> Routes {
    Routes::new()
        .add("/api/disclosure-reviews", get(due))
        .add("/api/disclosure-reviews/count", get(due_count))
}

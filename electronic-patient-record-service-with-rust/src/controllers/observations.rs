//! Observation routes (task RC-6, first store slice): vital signs.
//!
//! - `GET  /api/patients/{id}/observations`: every observation (all statuses), newest measurement
//!   first, each with its computed flag.
//! - `GET  /api/patients/{id}/observations/as-at?time=`: those on the record at a past time (EH-2).
//! - `GET  /api/patients/{id}/observations/average?rule=&readings=`: an average of the readings named (OM-10).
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
use electronic_patient_record_domain::derived_average::{
    self, AverageRule, Dropped, NoValue, Reading, average,
};
use electronic_patient_record_domain::ids;
use electronic_patient_record_domain::source_attributes::SourceAttributes;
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

/// The most readings one average may name: a week of three a day, morning and evening, both pressures, is 84.
const AVERAGE_LIMIT: usize = 100;

/// What an average cannot say for itself, sent with every one.
pub const AVERAGE_NOT_CHECKED: [&str; 2] = ["where-taken", "how-taken"];

/// The query of an average.
#[derive(Debug, Deserialize)]
pub(super) struct AverageQuery {
    /// The rule's id. Required: there is no default rule.
    rule: Option<String>,
    /// The ids of the readings to average, separated by commas. Required: the service chooses none.
    readings: Option<String>,
}

/// One reading that was averaged, as it was read.
#[derive(Debug, Serialize)]
pub struct AverageInput {
    /// The observation.
    pub id: String,
    /// Its version: a later correction does not change what was averaged here.
    pub version: i32,
    /// Its value.
    pub value: Option<f64>,
    /// When it was taken (UTC).
    pub effective_at: String,
}

/// One reading that was named and not averaged.
#[derive(Debug, Serialize)]
pub struct AverageDropped {
    /// The reading.
    #[serde(flatten)]
    pub reading: AverageInput,
    /// Why.
    pub why: Dropped,
}

/// The average of one quantity.
#[derive(Debug, Serialize)]
pub struct Average {
    /// The LOINC code averaged.
    pub code: String,
    /// The mean, not rounded, or `null` with `no_value`. Never zero for none.
    pub value: Option<f64>,
    /// Its unit.
    pub unit: &'static str,
    /// Why there is no value.
    pub no_value: Option<NoValue>,
    /// The local days with a reading, the first included.
    pub days: usize,
    /// The readings averaged, by time.
    pub used: Vec<AverageInput>,
    /// The readings named and not averaged, with why.
    pub dropped: Vec<AverageDropped>,
}

/// Averages of the readings somebody named, with everything needed to compute them again.
#[derive(Debug, Serialize)]
pub struct Averages {
    /// The rule, as `id@version`.
    pub rule: String,
    /// The fewest local days it needs.
    pub min_days: usize,
    /// Whether it discards the first day's readings.
    pub drop_first_day: bool,
    /// Where the rule comes from, with its known limits.
    pub rule_source: SourceAttributes,
    /// What nobody checked: the record does not say where or how a reading was taken.
    pub not_checked: [&'static str; 2],
    /// The zone the days are counted in.
    pub site_time_zone: String,
    /// Whether the operator set that zone. False means it is only the default.
    pub site_time_zone_set: bool,
    /// When this was computed (UTC). It is not stored.
    pub computed_at: String,
    /// One for each quantity the rule averages, also when no reading of it was named.
    pub averages: Vec<Average>,
}

/// The ids named: at least one, at most [`AVERAGE_LIMIT`], each a UUID and named once.
fn named_readings(text: Option<&str>) -> Result<Vec<String>, ApiError> {
    let ids: Option<Vec<String>> = text
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.split(',').map(|id| ids::uuid(id.trim())).collect())
        .ok_or_else(|| ApiError::bad_request("readings is required: the ids of the readings"))?;
    let ids = ids.ok_or_else(|| ApiError::bad_request("readings must be ids, with commas"))?;
    if ids.len() > AVERAGE_LIMIT {
        return Err(ApiError::bad_request(format!(
            "readings names more than {AVERAGE_LIMIT}"
        )));
    }
    let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
    if distinct.len() != ids.len() {
        return Err(ApiError::bad_request("readings names a reading twice"));
    }
    Ok(ids)
}

/// The averages of `chosen` under `rule`. Each quantity is averaged on its own.
fn averages(rule: &AverageRule, chosen: &[store::StoredObservation]) -> Vec<Average> {
    let zone = crate::site::zone();
    rule.codes
        .iter()
        .map(|code| {
            let of_code: std::collections::BTreeMap<&str, &store::StoredObservation> = chosen
                .iter()
                .filter(|o| o.record.code == *code)
                .map(|o| (o.id.as_str(), o))
                .collect();
            let readings: Vec<Reading> = of_code
                .values()
                .map(|o| Reading {
                    id: o.id.clone(),
                    value: o.record.value,
                    taken_at: o.record.effective_at.clone(),
                })
                .collect();
            let derived = average(rule, &readings, &zone);
            let input = |id: &String| {
                of_code.get(id.as_str()).map(|o| AverageInput {
                    id: o.id.clone(),
                    version: o.version,
                    value: o.record.value,
                    effective_at: o.record.effective_at.clone(),
                })
            };
            Average {
                code: (*code).to_string(),
                value: derived.value,
                unit: crate::observations::supported(code).map_or("", |s| s.unit),
                no_value: derived.no_value,
                days: derived.days,
                used: derived.used.iter().filter_map(input).collect(),
                dropped: derived
                    .dropped
                    .iter()
                    .filter_map(|(id, why)| {
                        input(id).map(|reading| AverageDropped { reading, why: *why })
                    })
                    .collect(),
            }
        })
        .collect()
}

/// `GET /api/patients/{id}/observations/average?rule=&readings=`: an average of readings the caller names, under a rule
/// the caller names (OM-10, H-091). The record does not say where a reading was taken, so the service cannot choose the
/// home readings and does not try. Nothing is stored. Off unless `EPR_CALCULATORS` is set (OQ-6). The access decision is the list's. Audited with the rule and the
/// counts, never a value.
pub(super) async fn average_of(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(patient): Path<String>,
    Query(query): Query<AverageQuery>,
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
        super::calculators::require_on()?;
        let rule = query
            .rule
            .as_deref()
            .and_then(derived_average::rule)
            .ok_or_else(|| ApiError::bad_request("rule must be the id of an averaging rule"))?;
        let named = named_readings(query.readings.as_deref())?;
        let all = match store::list(&ctx.pool(), &patient).await {
            Ok(a) => a,
            Err(e) => {
                if let Some(r) = refused(&ctx, &agent, purpose, Action::Read, &e).await {
                    return Err(r);
                }
                return Err(failure(e));
            }
        };
        let chosen: Vec<store::StoredObservation> =
            all.into_iter().filter(|o| named.contains(&o.id)).collect();
        // A reading that cannot be averaged is refused, never left out in silence: the average would be of other
        // readings than the ones asked for.
        let mut problems = Vec::new();
        for id in &named {
            match chosen.iter().find(|o| o.id == *id) {
                None => problems.push(format!("{id} is not a reading of this patient")),
                Some(o) if o.record.status == Status::EnteredInError => {
                    problems.push(format!("{id} was entered in error"));
                }
                Some(o) if !rule.codes.contains(&o.record.code.as_str()) => {
                    problems.push(format!("{id} is not a quantity this rule averages"));
                }
                Some(_) => {}
            }
        }
        audit_resource(
            &ctx.pool(),
            &agent,
            Access {
                action: Action::Read,
                outcome: if problems.is_empty() { 0 } else { 4 },
                purpose,
                resource: "Observation",
                patient_id: Some(&patient),
            },
            with_records(
                serde_json::json!({ "average": rule.named(), "readings": named.len(), "refused": problems.len() }),
                &patient,
                chosen.iter().map(|o| o.patient_id.as_str()),
            ),
        )
        .await?;
        if !problems.is_empty() {
            return Err(ApiError::invalid(problems));
        }
        Ok(Json(Averages {
            rule: rule.named(),
            min_days: rule.min_days,
            drop_first_day: rule.drop_first_day,
            averages: averages(&rule, &chosen),
            rule_source: rule.source,
            not_checked: AVERAGE_NOT_CHECKED,
            site_time_zone: crate::site::time_zone(),
            site_time_zone_set: crate::site::time_zone_set(),
            computed_at: crate::clock::rfc3339_micros(jiff::Timestamp::now()),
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

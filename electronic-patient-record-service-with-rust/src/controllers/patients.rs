//! Patient identity endpoints. The request and response bodies are the
//! matcher's own types: there is no adapter layer.

use super::common::{
    Access, audit_resource, authorize, begin, commit, consent_verdicts, purpose_of,
};
use crate::api_error::ApiError;
use crate::audit::{self, Action, AuditError, Chain, Event};
use crate::auth::Agent;
use crate::links;
use crate::patients_store::{self as store, Search, StoreError};
use crate::policy::{self, Consent, Purpose, Resource, Subject};
use crate::pool::Db;
use crate::pool::Pool;
use crate::problem::ProblemRecord;
use crate::relative_history::RelativeHistoryRecord;
use crate::typing::TypingRecord;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use electronic_patient_record_matcher::{MatchResult, Patient};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// Two patients to compare.
#[derive(Debug, Serialize, Deserialize)]
pub struct CompareRequest {
    /// First patient.
    pub a: Patient,
    /// Second patient.
    pub b: Patient,
}

/// Compare two supplied patients with the default configuration. Pure: it
/// reads nothing from the database, so there is nothing to audit yet.
#[must_use]
pub fn compare_patients(request: &CompareRequest) -> MatchResult {
    crate::packs::engine().compare(&request.a, &request.b)
}

/// Compare, and audit the access **before** returning the result. The audit detail records the
/// decision and score, never the demographics supplied. If the audit cannot be written, no
/// result is returned: an access that cannot be audited does not happen.
///
/// # Errors
///
/// When the audit row cannot be appended.
pub async fn compare_audited(
    db: &PgPool,
    chain: &Chain,
    agent: &Agent,
    request: &CompareRequest,
) -> Result<MatchResult, AuditError> {
    let result = compare_patients(request);
    let mut event = Event::new(Action::Execute, agent.0.clone());
    event.resource_ref = Some("Patient/$compare".to_string());
    event.detail = Some(serde_json::json!({
        "decision": result.decision,
        "score": result.score,
    }));
    audit::append(db, chain, &event).await?;
    Ok(result)
}

/// `POST /api/patients/compare`: compare two patient identity records the caller supplies with the matcher and answer
/// the decision with its reasons. It reads no stored record; the comparison is audited.
async fn compare(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    headers: HeaderMap,
    Json(request): Json<CompareRequest>,
) -> Result<Response> {
    if let Err(r) = purpose_of(&headers) {
        return Ok(r.into_response());
    }
    // Compare takes what the caller sends, and a date of death comes only from an assertion (OQ-BV3).
    if request.a.death_date.is_some() || request.b.death_date.is_some() {
        return Ok(ApiError::invalid(vec![
            "a date of death is not part of an identity".to_string(),
        ])
        .into_response());
    }
    match compare_audited(&ctx.pool(), &audit::chain(), &agent, &request).await {
        Ok(result) => format::json(result),
        Err(e) => Ok(super::common::audit_failed(&e).into_response()),
    }
}

/// A new patient.
#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// The identity record. Any `id` is ignored: the server assigns one.
    pub patient: Patient,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
    /// Register anyway although the matcher found likely duplicates. A reason is required and is
    /// kept in the version history.
    #[serde(default)]
    pub override_reason: Option<String>,
    /// Register a drill or test record (EC-10): it is compared only with other drill records, kept out
    /// of ordinary search and never merged with a real patient. Only a clinical administrator may.
    #[serde(default)]
    pub drill: bool,
}

/// A change to a patient: a new version.
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    /// The whole new identity record.
    pub patient: Patient,
    /// The version this change was made from; anything else is a 409.
    pub expected_version: i32,
    /// Why, for the version history.
    #[serde(default)]
    pub reason: Option<String>,
}

/// An existing patient the new record may duplicate, with the matcher's explanation.
#[derive(Debug, Serialize)]
pub struct Candidate {
    /// The existing patient.
    pub existing: store::Stored,
    /// The matcher's result for (new, existing).
    #[serde(flatten)]
    pub result: MatchResult,
}

/// The existing patients the matcher would send to review, or would link automatically, ordered
/// by score (highest first). A `NonMatch` is not a candidate.
#[must_use]
pub fn likely_duplicates(new: &Patient, existing: Vec<store::Stored>) -> Vec<Candidate> {
    let engine = crate::packs::engine();
    let mut found: Vec<Candidate> = existing
        .into_iter()
        .filter_map(|e| {
            let result = engine.compare(new, &e.patient);
            (result.decision != electronic_patient_record_matcher::Decision::NonMatch).then_some(
                Candidate {
                    existing: e,
                    result,
                },
            )
        })
        .collect();
    found.sort_by(|a, b| {
        b.result
            .score
            .total_cmp(&a.result.score)
            .then_with(|| a.existing.id.cmp(&b.existing.id))
    });
    found
}

/// Write the audit row for a completed access to a patient. Never put demographics in `detail`.
async fn audit_access(
    db: impl Into<Db<'_>>,
    agent: &Agent,
    action: Action,
    outcome: i16,
    purpose: Purpose,
    patient_id: Option<&str>,
    detail: serde_json::Value,
) -> Result<(), ApiError> {
    let mut conn = db
        .into()
        .acquire()
        .await
        .map_err(super::common::acquire_failed)?;
    let db = &mut *conn;
    let access = Access {
        action,
        outcome,
        purpose,
        resource: "Patient",
        patient_id,
    };
    audit_resource(&mut *db, agent, access, detail).await
}

/// A patient as read: the stored version, whether there is a photo to fetch, and merge status
/// (ID-5). A record merged away says where it went; a surviving record says what was merged into it.
#[derive(Debug, Serialize)]
pub struct PatientView {
    /// The current version.
    #[serde(flatten)]
    pub stored: store::Stored,
    /// The photo's version, `None` when there is none or it was withdrawn.
    pub photo_version: Option<i32>,
    /// The latest photo record's version, a withdrawal included: what `expected_version` must be
    /// when a photo is written (CQ-53). `None` when no photo was ever recorded.
    pub photo_record_version: Option<i32>,
    /// The surviving record, when this one was merged away.
    pub replaced_by: Option<String>,
    /// The records merged into this one.
    pub replaces: Vec<String>,
    /// The merges behind `replaces`, link by link: what can be undone (CQ-51).
    pub merges: Vec<links::DirectLink>,
    /// The site's time zone (`EPR_SITE_TIME_ZONE`), whose calendar day the banner's age is counted on.
    pub site_time_zone: String,
    /// Whether the operator set that zone. False means `site_time_zone` is only the default (CQ-48).
    pub site_time_zone_set: bool,
}

/// Register a patient: the duplicate check, the new version and its audit row are one transaction.
pub(super) async fn create_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    request: &CreateRequest,
) -> Result<store::Stored, ApiError> {
    let purpose = match purpose_of(headers) {
        Ok(p) => p,
        Err(r) => return Err(r),
    };
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::PatientIdentity,
        policy::Action::Create,
        purpose,
        None,
    )
    .await?;
    // A drill record is hidden from ordinary search for good, so fewer people may make one (EC-10, H-033).
    if request.drill {
        authorize(
            &ctx.pool(),
            agent,
            subject,
            Resource::DrillRecord,
            policy::Action::Create,
            purpose,
            None,
        )
        .await?;
    }
    if let Some(refused) = store::refusal(&request.patient) {
        return Err(refused);
    }
    let override_reason = request
        .override_reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());
    // The duplicate check, the new version and its audit row are one transaction under the
    // registration lock (CQ-7): two registrations of one person can never both pass the check, and
    // if the audit row cannot be written the patient is not created.
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return Err(r),
    };
    if let Err(e) = store::lock_registration(&mut *tx).await {
        return Err(ApiError::from(&e));
    }
    // More matches than the limit: only the strongest were compared, and the answer says so (CQ-36).
    let (duplicates, candidates_cut) =
        match store::candidates_in(&mut *tx, &request.patient, request.drill).await {
            Ok((pool, cut)) => (likely_duplicates(&request.patient, pool), cut),
            // An unchecked registration is how duplicates happen: fail rather than skip the check.
            Err(e) => return Err(ApiError::from(&e)),
        };
    let ids: Vec<&str> = duplicates.iter().map(|c| c.existing.id.as_str()).collect();
    // A duplicate must still stop the registration, but a patient who refuses disclosure to this
    // subject is not shown to them: the candidate is reported as restricted, with no record,
    // score or breakdown.
    let existing_ids: Vec<String> = duplicates.iter().map(|c| c.existing.id.clone()).collect();
    // On the transaction: it holds a connection, and the development pool has only one.
    let verdicts = match consent_verdicts(
        &mut *tx,
        subject,
        purpose,
        Resource::PatientIdentity,
        &existing_ids,
    )
    .await
    {
        Ok(v) => v,
        Err(r) => return Err(r),
    };
    let restricted = |id: &str| {
        verdicts
            .get(&id.to_lowercase())
            .is_some_and(|v| v.consent == Consent::Deny)
    };
    let may_view_candidates = !crate::auth::authentication_enforced()
        || policy::gate(subject, Resource::PatientIdentity, policy::Action::Search)
        || policy::gate(subject, Resource::PatientIdentity, policy::Action::Read);
    let shown: Vec<serde_json::Value> = duplicates
        .iter()
        .map(|c| {
            if !may_view_candidates || restricted(&c.existing.id) {
                serde_json::json!({ "restricted": true })
            } else {
                serde_json::to_value(c).unwrap_or(serde_json::Value::Null)
            }
        })
        .collect();
    if !duplicates.is_empty() && override_reason.is_none() {
        // Showing the candidates discloses them, so this is an audited access. The row is written on
        // the transaction (nothing else has been written to it) and committed before the refusal.
        audit_access(
            &mut *tx,
            agent,
            Action::Create,
            4,
            purpose,
            None,
            serde_json::json!({
                "refused": "possible duplicate",
                "candidates": ids,
                "candidates_cut": candidates_cut,
            }),
        )
        .await?;
        commit(tx).await?;
        return Err(ApiError::conflict(
            "possible duplicate; resend with override_reason to register anyway",
        )
        .with("candidates", shown)
        .with("candidates_cut", candidates_cut));
    }
    let kept_reason = match (override_reason, request.reason.as_deref()) {
        (Some(o), Some(r)) => Some(format!("{r}; duplicate override: {o}")),
        (Some(o), None) => Some(format!("duplicate override: {o}")),
        (None, r) => r.map(str::to_string),
    };
    let stored = match store::create_as(
        &mut *tx,
        &agent.0,
        kept_reason.as_deref(),
        &request.patient,
        request.drill,
    )
    .await
    {
        Ok(s) => s,
        Err(e) => return Err(ApiError::from(&e)),
    };
    audit_access(
        &mut *tx,
        agent,
        Action::Create,
        0,
        purpose,
        Some(&stored.id),
        // The override reason is free text and stays in the version history, not here.
        serde_json::json!({
            "version": stored.version,
            "drill": stored.drill,
            "duplicate_override": !ids.is_empty(),
            "candidates": ids,
            "candidates_cut": candidates_cut,
        }),
    )
    .await?;
    commit(tx).await?;
    Ok(stored)
}

/// `POST /api/patients`: register a patient. A possible duplicate is refused (409) unless an `override_reason` is given;
/// the work is [`create_service`], which the FHIR route also calls. 201 with the stored patient.
pub(super) async fn create(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Json(request): Json<CreateRequest>,
) -> Response {
    match create_service(&ctx, &agent, &subject, &headers, &request).await {
        Ok(stored) => (StatusCode::CREATED, Json(stored)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// The read behind `GET /api/patients/{id}`, shared with the FHIR route: authorise the read (role, care relationship or
/// break-the-glass grant, purpose, consent), load the record, say where a merged record went, and audit before the
/// content leaves.
///
/// # Errors
///
/// An `ApiError` for a refused purpose or decision (403), a missing record (404) or a failed audit write (500).
pub(super) async fn read_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    id: &str,
) -> Result<PatientView, ApiError> {
    let purpose = match purpose_of(headers) {
        Ok(p) => p,
        Err(r) => return Err(r),
    };
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::PatientIdentity,
        policy::Action::Read,
        purpose,
        Some(id),
    )
    .await?;
    match store::current(&ctx.pool(), id).await {
        Ok(stored) => {
            // Audit before the data leaves.
            audit_access(
                &ctx.pool(),
                agent,
                Action::Read,
                0,
                purpose,
                Some(&stored.id),
                serde_json::json!({"version": stored.version}),
            )
            .await?;
            // Whether there is a photo to fetch, so the banner does not ask for one that is not
            // there. A failed lookup fails the read: a banner must not quietly lose its photo.
            // The latest photo record's own version is given too, a withdrawal included, so that the
            // next write can say what it last saw (CQ-53).
            let photo = match crate::photos_store::current_version(&ctx.pool(), &stored.id).await {
                Ok(p) => p,
                Err(e) => return Err(ApiError::from(&e)),
            };
            let photo_record_version = photo.map(|(version, _)| version);
            let photo_version = photo.and_then(|(version, held)| held.then_some(version));
            // Merge status (ID-5): a record merged away says where it went; a surviving record
            // says what was merged into it. A failed lookup fails the read.
            let replaced_by = match links::merged_into(&ctx.pool(), &stored.id).await {
                Ok(r) => r,
                Err(e) => return Err(ApiError::from(&e)),
            };
            let replaces = match links::sources_of(&ctx.pool(), &stored.id).await {
                Ok(r) => r,
                Err(e) => return Err(ApiError::from(&e)),
            };
            let merges = match links::merges_under(&ctx.pool(), &stored.id).await {
                Ok(r) => r,
                Err(e) => return Err(ApiError::from(&e)),
            };
            Ok(PatientView {
                stored,
                photo_version,
                photo_record_version,
                replaced_by,
                replaces,
                merges,
                site_time_zone: crate::site::time_zone(),
                site_time_zone_set: crate::site::time_zone_set(),
            })
        }
        Err(StoreError::NotFound) => {
            // A miss is an access too. Only a well-formed id is recorded as the patient reference.
            audit_access(
                &ctx.pool(),
                agent,
                Action::Read,
                4,
                purpose,
                None,
                serde_json::json!({"found": false}),
            )
            .await?;
            Err(ApiError::from(&StoreError::NotFound))
        }
        Err(e) => Err(ApiError::from(&e)),
    }
}

/// `GET /api/patients/{id}`: one patient with, for a merged record, where it went and, for a survivor, what it replaced.
pub(super) async fn read(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    match read_service(&ctx, &agent, &subject, &headers, &id).await {
        Ok(view) => Json(view).into_response(),
        Err(e) => e.into_response(),
    }
}

/// The update behind `PUT /api/patients/{id}`, shared with the FHIR route: authorise the update, check the
/// `expected_version`, store the change as a new version and write the audit row in one transaction.
///
/// # Errors
///
/// An `ApiError`: 403 for a refused decision, 404 for a missing record, 409 for a stale version, 422 for a refused record.
pub(super) async fn update_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    id: &str,
    request: &UpdateRequest,
) -> Result<store::Stored, ApiError> {
    let purpose = match purpose_of(headers) {
        Ok(p) => p,
        Err(r) => return Err(r),
    };
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::PatientIdentity,
        policy::Action::Update,
        purpose,
        Some(id),
    )
    .await?;
    if let Some(refused) = store::refusal(&request.patient) {
        return Err(refused);
    }
    let mut tx = match begin(&ctx.pool()).await {
        Ok(t) => t,
        Err(r) => return Err(r),
    };
    match store::update(
        &mut *tx,
        id,
        request.expected_version,
        &agent.0,
        request.reason.as_deref(),
        &request.patient,
    )
    .await
    {
        Ok(stored) => {
            audit_access(
                &mut *tx,
                agent,
                Action::Update,
                0,
                purpose,
                Some(&stored.id),
                serde_json::json!({"version": stored.version}),
            )
            .await?;
            commit(tx).await?;
            Ok(stored)
        }
        Err(
            e @ (StoreError::Conflict { .. }
            | StoreError::NotFound
            | StoreError::NotSamePerson { .. }),
        ) => {
            // Nothing was written; end the transaction before the refusal is audited.
            let _ = tx.rollback().await;
            audit_access(
                &ctx.pool(),
                agent,
                Action::Update,
                4,
                purpose,
                None,
                serde_json::json!({ "refused": e.refusal_kind() }),
            )
            .await?;
            Err(ApiError::from(&e))
        }
        Err(e) => Err(ApiError::from(&e)),
    }
}

/// `PUT /api/patients/{id}`: correct a patient's identity as a new version. A stale `expected_version` is a 409.
pub(super) async fn update(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<UpdateRequest>,
) -> Response {
    match update_service(&ctx, &agent, &subject, &headers, &id, &request).await {
        Ok(stored) => Json(stored).into_response(),
        Err(e) => e.into_response(),
    }
}

/// The search behind `GET /api/patients`, shared with the FHIR route: authorise the search, then fill a page of up to
/// the search limit with what a patient's refusal of disclosure lets this subject see, reading on in batches past what it
/// hides (`CursorPage::fill`, up to [`crate::cursor::SEARCH_MAX_SCAN`] rows), so that a short page does not say how
/// many were hidden. Audit which criteria were used, how many were returned and how many hidden ones were read, not
/// their values. `uri` is the request's, for the page's `limit` and `cursor` and its next link, which holds only for
/// this subject and purpose.
///
/// # Errors
///
/// An `ApiError`: 403 for a refused decision, 400 for a search with none of `family`, `birth_date` or `identifier`, a
/// `birth_date` that is no date (with `errors` and `error_codes`, as a refused record has), or a bad `limit` or
/// `cursor`, or 500 for a failed audit write.
pub(super) async fn search_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    query: &Search,
    uri: &axum::http::Uri,
) -> Result<(Vec<store::Stored>, Option<axum::http::HeaderValue>, u64), ApiError> {
    let purpose = match purpose_of(headers) {
        Ok(p) => p,
        Err(r) => return Err(r),
    };
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::PatientIdentity,
        policy::Action::Search,
        purpose,
        None,
    )
    .await?;
    if !query.any() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "give at least one of family, birth_date, identifier",
        ));
    }
    // Refused and not looked up: "nobody" for a date written another way would lead to a second record (H-002).
    if query.birth_date_unreadable() {
        let (code, words) = store::BIRTH_DATE_INVALID;
        return Err(ApiError::bad_request(words)
            .with("errors", vec![words])
            .with("error_codes", vec![code]));
    }
    let key = crate::cursor::key().map_err(|e| {
        tracing::error!(error = %e, "the cursor key is wrong");
        ApiError::internal()
    })?;
    let page = axa::cursor_pagination::CursorPage::new_in(
        &key,
        crate::cursor::SEARCH_LIMITS,
        uri,
        &crate::cursor::context(&agent.0, purpose),
    )
    .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let pool = ctx.pool();
    let hidden = std::sync::atomic::AtomicUsize::new(0);
    // Each batch with whether the patient's refusal of disclosure hides them from this subject.
    let fetch = async |limit: i64, offset: i64| -> Result<Vec<(store::Stored, bool)>, ApiError> {
        let rows = store::search_page(&pool, query, limit, offset)
            .await
            .map_err(|e| ApiError::from(&e))?;
        let ids: Vec<String> = rows.iter().map(|s| s.id.clone()).collect();
        let verdicts =
            consent_verdicts(&pool, subject, purpose, Resource::PatientIdentity, &ids).await?;
        Ok(rows
            .into_iter()
            .map(|s| {
                let refused = verdicts
                    .get(&s.id.to_lowercase())
                    .is_some_and(|v| v.consent == Consent::Deny);
                (s, refused)
            })
            .collect())
    };
    let filled = page
        .fill(crate::cursor::SEARCH_MAX_SCAN, fetch, |(_, refused)| {
            if *refused {
                hidden.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            !refused
        })
        .await?;
    let found: Vec<store::Stored> = filled.rows.into_iter().map(|(s, _)| s).collect();
    // The criteria are demographics, so only which kinds were used and how many matched.
    let used: Vec<&str> = [
        ("family", &query.family),
        ("birth_date", &query.birth_date),
        ("identifier", &query.identifier),
    ]
    .into_iter()
    .filter(|(_, v)| v.as_deref().is_some_and(|s| !s.trim().is_empty()))
    .map(|(k, _)| k)
    .collect();
    audit_access(
        &pool,
        agent,
        Action::Read,
        0,
        purpose,
        None,
        serde_json::json!({
            "search": used,
            "results": found.len(),
            // Hidden rows this request read, some perhaps read again by the next page: a count of reads, not of people.
            "hidden_by_consent": hidden.load(std::sync::atomic::Ordering::Relaxed),
            "next": filled.next.is_some(),
        }),
    )
    .await?;
    Ok((found, filled.next, page.limit()))
}

/// The most candidates `$match` answers, and how many it answers when `count` is not given (ID-6).
pub const MATCH_LIMIT: usize = 20;

/// `Patient/$match` (ID-6): compare a supplied patient with the stored ones, read-only, through the duplicate
/// check's candidate search and matcher. Gated as a search of patient identity. A candidate whose refusal of
/// disclosure hides them from this subject is left out, as from a search. `only`, when given, keeps only the
/// candidates it accepts (the FHIR route's `onlyCertainMatches`); nothing is linked.
/// One audit row says how many were answered, by id, and never the demographics supplied. Returns the candidates,
/// strongest first, at most `count`, and whether the candidate pool was cut at its limit.
pub(super) async fn match_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    patient: &Patient,
    only: Option<fn(&Candidate) -> bool>,
    count: usize,
) -> Result<(Vec<Candidate>, bool), ApiError> {
    if count == 0 || count > MATCH_LIMIT {
        return Err(ApiError::bad_request(format!(
            "count must be from 1 to {MATCH_LIMIT}"
        )));
    }
    let purpose = purpose_of(headers)?;
    authorize(
        &ctx.pool(),
        agent,
        subject,
        Resource::PatientIdentity,
        policy::Action::Search,
        purpose,
        None,
    )
    .await?;
    let pool = ctx.pool();
    let (pool_found, cut) = store::candidates_in(&pool, patient, false)
        .await
        .map_err(|e| ApiError::from(&e))?;
    let found = likely_duplicates(patient, pool_found);
    let ids: Vec<String> = found.iter().map(|c| c.existing.id.clone()).collect();
    let verdicts =
        consent_verdicts(&pool, subject, purpose, Resource::PatientIdentity, &ids).await?;
    let (hidden, mut shown): (Vec<Candidate>, Vec<Candidate>) = found.into_iter().partition(|c| {
        verdicts
            .get(&c.existing.id.to_lowercase())
            .is_some_and(|v| v.consent == Consent::Deny)
    });
    let hidden = hidden.len();
    if let Some(keep) = only {
        shown.retain(keep);
    }
    let more = shown.len() > count;
    shown.truncate(count);
    let answered: Vec<&str> = shown.iter().map(|c| c.existing.id.as_str()).collect();
    audit_access(
        &pool,
        agent,
        Action::Execute,
        0,
        purpose,
        None,
        serde_json::json!({
            "operation": "Patient/$match",
            "candidates": answered,
            "candidates_cut": cut,
            "hidden_by_consent": hidden,
            "only_certain": only.is_some(),
        }),
    )
    .await?;
    // The list is short of the possible matches where the candidate search was cut, or `count` cut what it found.
    Ok((shown, cut || more))
}

/// `GET /api/patients`: search current versions by `family`, `birth_date` or `identifier`, a page at a time of up to
/// the search limit (`limit`, `cursor`), with `Link: rel="next"` when more may follow. See [`search_service`].
pub(super) async fn search(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    Query(query): Query<Search>,
) -> Response {
    match search_service(&ctx, &agent, &subject, &headers, &query, &uri).await {
        Ok((found, next, limit)) => {
            let mut response =
                Json(serde_json::json!({"results": found, "limit": limit})).into_response();
            if let Some(link) = next {
                response
                    .headers_mut()
                    .insert(axum::http::header::LINK, link);
            }
            response
        }
        Err(e) => e.into_response(),
    }
}

/// Routes under `/api/patients`.
#[must_use]
pub fn routes() -> Routes {
    Routes::new()
        .prefix("api/patients")
        .add("/compare", post(compare))
        .add("/confirm", post(super::confirm::confirm))
        .add("/", post(create))
        .add("/", get(search))
        .add("/{id}", get(read))
        .add("/{id}", put(update))
        .add("/{id}/merge", post(super::links::merge))
        .add("/{id}/unmerge", post(super::links::unmerge))
        .add("/{id}/links", get(super::links::list))
        .add("/{id}/allergies", get(super::allergies::list))
        .add("/{id}/allergies", post(super::allergies::create))
        .add(
            "/{id}/allergies/{allergy_id}",
            put(super::allergies::update),
        )
        .add("/{id}/allergy-statement", put(super::allergies::statement))
        .add("/{id}/allergies/as-at", get(super::allergies::as_at))
        .add("/{id}/problems", get(super::entries::list::<ProblemRecord>))
        .add(
            "/{id}/problems",
            post(super::entries::create::<ProblemRecord>),
        )
        .add(
            "/{id}/problems/as-at",
            get(super::entries::as_at::<ProblemRecord>),
        )
        .add(
            "/{id}/problems/{problem_id}",
            put(super::entries::update::<ProblemRecord>),
        )
        .add(
            "/{id}/problems/{problem_id}/versions",
            get(super::entries::versions::<ProblemRecord>),
        )
        .add(
            "/{id}/problems/{problem_id}/labels",
            get(super::entries::labels::<ProblemRecord>),
        )
        .add(
            "/{id}/problems/{problem_id}/labels",
            post(super::entries::relabel::<ProblemRecord>),
        )
        .add(
            "/{id}/relative-history",
            get(super::entries::list::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history",
            post(super::entries::create::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history/as-at",
            get(super::entries::as_at::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history/{entry_id}",
            put(super::entries::update::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history/{entry_id}/versions",
            get(super::entries::versions::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history/{entry_id}/labels",
            get(super::entries::labels::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/relative-history/{entry_id}/labels",
            post(super::entries::relabel::<RelativeHistoryRecord>),
        )
        .add(
            "/{id}/compatibility-typing",
            get(super::entries::list::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing",
            post(super::entries::create::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing/as-at",
            get(super::entries::as_at::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing/{typing_id}",
            put(super::entries::update::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing/{typing_id}/versions",
            get(super::entries::versions::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing/{typing_id}/labels",
            get(super::entries::labels::<TypingRecord>),
        )
        .add(
            "/{id}/compatibility-typing/{typing_id}/labels",
            post(super::entries::relabel::<TypingRecord>),
        )
        .add("/{id}/referrals", get(super::referrals::list))
        .add("/{id}/referrals/as-at", get(super::referrals::as_at))
        .add("/{id}/referrals", post(super::referrals::create))
        .add(
            "/{id}/referrals/{referral_id}",
            get(super::referrals::history),
        )
        .add(
            "/{id}/referrals/{referral_id}/events",
            post(super::referrals::advance),
        )
        .add(
            "/{id}/referrals/{referral_id}/suspicion",
            get(super::suspicions::history),
        )
        .add(
            "/{id}/referrals/{referral_id}/suspicion",
            post(super::suspicions::raise),
        )
        .add(
            "/{id}/referrals/{referral_id}/suspicion",
            put(super::suspicions::amend),
        )
        .add(
            "/{id}/referrals/{referral_id}/suspicion/outcome",
            post(super::suspicions::end),
        )
        .add(
            "/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
            post(super::suspicions::mark_outcome_in_error),
        )
        .add("/{id}/watch-list", get(super::watch_list::for_patient))
        .add("/{id}/watch-list", post(super::watch_list::add))
        .add("/{id}/watch-list/{entry_id}", put(super::watch_list::end))
        .add("/{id}/observations", get(super::observations::list))
        .add("/{id}/observations/as-at", get(super::observations::as_at))
        .add(
            "/{id}/observations/average",
            get(super::observations::average_of),
        )
        .add("/{id}/observations", post(super::observations::create))
        .add(
            "/{id}/observations/{observation_id}/versions",
            get(super::observations::versions),
        )
        .add(
            "/{id}/observations/{observation_id}",
            put(super::observations::update),
        )
        .add("/{id}/assessments", get(super::assessments::list))
        .add("/{id}/assessments", post(super::assessments::create))
        .add(
            "/{id}/assessments/{assessment_id}/entered-in-error",
            post(super::assessments::entered_in_error),
        )
        .add("/{id}/results", get(super::results::list))
        .add("/{id}/results/as-at", get(super::results::as_at))
        .add("/{id}/results", post(super::results::create))
        .add("/{id}/results/{result_id}", put(super::results::update))
        .add(
            "/{id}/results/{result_id}/sign-off",
            post(super::results::sign_off),
        )
        .add("/{id}/adjustments", get(super::adjustments::list))
        .add("/{id}/adjustments/as-at", get(super::adjustments::as_at))
        .add("/{id}/adjustments", post(super::adjustments::create))
        .add(
            "/{id}/adjustments/{adjustment_id}",
            put(super::adjustments::update),
        )
        .add("/{id}/death", get(super::deaths::answer))
        .add("/{id}/death/assertions", get(super::deaths::list))
        .add("/{id}/death/assertions", post(super::deaths::create))
        .add(
            "/{id}/death/assertions/{assertion_id}",
            put(super::deaths::update),
        )
        .add("/{id}/amendments", get(super::amendments::list))
        .add("/{id}/amendments", post(super::amendments::create))
        .add(
            "/{id}/amendments/{amendment_id}",
            put(super::amendments::update),
        )
        .add("/{id}/photo", get(super::photos::read))
        .add("/{id}/photo", put(super::photos::put))
        .add("/{id}/photo/withdraw", post(super::photos::withdraw))
        .add("/{id}/printed", post(super::prints::printed))
        .add("/{id}/consents", post(super::consents::create))
        .add("/{id}/consents", get(super::consents::list))
        .add("/{id}/consents/{consent_id}", put(super::consents::update))
        .add(
            "/{id}/treatment-refusals",
            post(super::treatment_refusals::create),
        )
        .add(
            "/{id}/treatment-refusals",
            get(super::treatment_refusals::list),
        )
        .add(
            "/{id}/treatment-refusals/as-at",
            get(super::treatment_refusals::as_at),
        )
        .add(
            "/{id}/treatment-refusals/{refusal_id}",
            put(super::treatment_refusals::update),
        )
        .add(
            "/{id}/decision-ability",
            post(super::decision_ability::create),
        )
        .add("/{id}/decision-ability", get(super::decision_ability::list))
        .add(
            "/{id}/declined-refusals",
            post(super::declined_refusals::create),
        )
        .add(
            "/{id}/declined-refusals",
            get(super::declined_refusals::list),
        )
        .add(
            "/{id}/declined-refusals/{decline_id}/entered-in-error",
            post(super::declined_refusals::entered_in_error),
        )
        .add("/{id}/disclosures", post(super::disclosures::create))
        .add("/{id}/disclosures", get(super::disclosures::list))
        .add(
            "/{id}/disclosures/{disclosure_id}/told",
            post(super::disclosures::told),
        )
        .add(
            "/{id}/disclosures/{disclosure_id}/entered-in-error",
            post(super::disclosures::entered_in_error),
        )
        .add("/{id}/implants", post(super::implants::create))
        .add("/{id}/implants", get(super::implants::list))
        .add("/{id}/implants/as-at", get(super::implants::as_at))
        .add("/{id}/implants/{implant_id}", put(super::implants::update))
        .add("/{id}/speakers", post(super::speakers::create))
        .add("/{id}/speakers", get(super::speakers::list))
        .add("/{id}/speakers/{speaker_id}", put(super::speakers::update))
        .add("/{id}/asking-now", post(super::asking_now::create))
        .add("/{id}/asking-now", get(super::asking_now::list))
        .add(
            "/{id}/asking-now/{record_id}/entered-in-error",
            post(super::asking_now::entered_in_error),
        )
        .add(
            "/{id}/decision-ability/{judgement_id}/entered-in-error",
            post(super::decision_ability::entered_in_error),
        )
        .add("/{id}/relationships", post(super::relationships::create))
        .add("/{id}/relationships", get(super::relationships::list))
        .add(
            "/{id}/relationships/{relationship_id}",
            put(super::relationships::update),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use electronic_patient_record_matcher::{
        Decision, HumanName, Identifier, NATIONAL_NUMBER_SYSTEM,
    };

    fn p(family: &str, given: &str, dob: &str) -> Patient {
        Patient {
            names: vec![HumanName {
                family: Some(family.into()),
                given: vec![given.into()],
            }],
            birth_date: Some(dob.into()),
            ..Default::default()
        }
    }

    #[test]
    fn different_people_do_not_match() {
        let r = compare_patients(&CompareRequest {
            a: p("Smith", "John", "1980-03-14"),
            b: p("Okafor", "Chiamaka", "1992-11-30"),
        });
        assert_eq!(r.decision, Decision::NonMatch);
    }

    #[test]
    fn request_deserialises_from_json() {
        let json = r#"{"a":{"names":[{"family":"Smith","given":["John"]}]},"b":{}}"#;
        let request: CompareRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.a.names.len(), 1);
    }

    fn stored(id: &str, patient: Patient) -> store::Stored {
        store::Stored {
            drill: false,
            id: id.into(),
            version: 1,
            author: "a".into(),
            patient,
        }
    }

    #[test]
    fn the_same_person_is_a_candidate_and_a_different_person_is_not() {
        let new = p("Smith", "John", "1980-03-14");
        let found = likely_duplicates(
            &new,
            vec![
                stored("b", p("Okafor", "Chiamaka", "1992-11-30")),
                stored("a", p("Smith", "John", "1980-03-14")),
                stored("c", p("Smith", "Jon", "1980-03-14")),
            ],
        );
        let ids: Vec<&str> = found.iter().map(|c| c.existing.id.as_str()).collect();
        assert_eq!(ids, ["a", "c"], "best match first, the stranger dropped");
        assert!(found[0].result.score >= found[1].result.score);
        assert!(
            !found[1].result.fields.is_empty(),
            "the breakdown is returned"
        );
    }

    #[test]
    fn a_shared_national_number_with_a_different_birth_date_is_still_a_candidate() {
        let mut new = p("Smith", "John", "1980-03-14");
        new.identifiers = vec![Identifier {
            system: NATIONAL_NUMBER_SYSTEM.into(),
            value: "9434765919".into(),
        }];
        let mut other = p("Smith", "John", "1981-03-14");
        other.identifiers = new.identifiers.clone();
        let found = likely_duplicates(&new, vec![stored("a", other)]);
        assert_eq!(
            found.len(),
            1,
            "a data-entry error must not hide a duplicate"
        );
    }

    #[test]
    fn an_identical_record_is_the_strongest_candidate() {
        let new = p("Smith", "John", "1980-03-14");
        let found = likely_duplicates(&new, vec![stored("a", new.clone())]);
        assert_eq!(found.len(), 1);
        // With no identifier in common, a person decides however alike (AG-13); with one, it is as strong as can be.
        assert_eq!(found[0].result.decision, Decision::Review);
        let mut numbered = new;
        numbered.identifiers = vec![Identifier {
            system: NATIONAL_NUMBER_SYSTEM.into(),
            value: "9434765919".into(),
        }];
        let found = likely_duplicates(&numbered, vec![stored("a", numbered.clone())]);
        assert_eq!(found[0].result.decision, Decision::AutoLink);
    }
}

#[cfg(test)]
mod compare_tests {
    use super::*;
    use axa::config::{Config as AppConfig, Defaults};
    use sqlx::postgres::PgPoolOptions;

    /// RV-70: nothing listens on port 1, so the audit row cannot be written. That is the database, not a fault in the
    /// request: 503, so that the caller tries again.
    #[tokio::test]
    async fn compare_says_unavailable_when_the_database_does_not_answer() {
        let pool = PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(50))
            .connect_lazy("postgres://u:p@127.0.0.1:1/nothing")
            .unwrap();
        let defaults = Defaults {
            database: "",
            ..Defaults::default()
        };
        let config = AppConfig::from_lookup(&axa::Environment::Test, &defaults, |_| None).unwrap();
        let ctx = AppContext::new(axa::Environment::Test, pool, config);
        let request = CompareRequest {
            a: Patient::default(),
            b: Patient::default(),
        };
        let answer = compare(
            State(ctx),
            Extension(Agent("someone".into())),
            HeaderMap::new(),
            Json(request),
        )
        .await;
        let status = answer.map_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR, |r| {
            r.status()
        });
        assert_eq!(status, axum::http::StatusCode::SERVICE_UNAVAILABLE);
    }
}

//! `/fhir/R4/Patient` (task ID-3), `/fhir/R4/AllergyIntolerance` (task RC-5, read-only),
//! `/fhir/R4/Observation` (task RC-6, read-only) and `/fhir/R4/AuditEvent` (task AU-2).
//!
//! A thin translation over the JSON handlers in `patients.rs`: each request is turned into the
//! JSON request, the *same handler* runs (so the role gate, relationship, consent, purpose of use
//! and audit row are exactly those of `/api/patients`), and its answer is turned back into FHIR.
//! Nothing here decides access.
//!
//! Supported: `read`, `search-type` (`family`, `birthdate`, `identifier`), `create`, `update`
//! (`If-Match` required) and `metadata`. Not supported: history, delete (there is none), conditional
//! create, `_include`, paging, and any search prefix other than exact dates. A Patient carrying an
//! element the identity record cannot hold is **refused** (422), not stored with the element
//! silently dropped. A possible duplicate is refused (409) without the candidates: override it
//! through `/api/patients`, where the reason is recorded. A Patient read or search says what the
//! caller may be told about a death (`fhir_patient::with_death`); a write cannot report one, because a
//! report has an author and a reason (`spec/bereavement/death-assertion.md`).

use super::audit::search_audited;
use super::common::authorize;
use super::patients::{self, CreateRequest, UpdateRequest};
use crate::allergies::{StoredAllergy, Summary};
use crate::api_error::ApiError;
use crate::auth::{self, Agent};
use crate::death::Answer;
use crate::death_store;
use crate::interop::fhir_patient::{deceased_element, from_fhir_json, to_fhir, with_death};
use crate::interop::{fhir_allergy, fhir_audit, fhir_condition, fhir_observation};
use crate::observations_store::StoredObservation;
use crate::patients_store::{Search, Stored};
use crate::policy::Subject;
use crate::policy::{self, Purpose, Resource};
use crate::pool::Pool;
use axa::prelude::*;
use axa::problem::Problem;
use axum::{
    Extension,
    extract::{FromRequestParts, Path, RawQuery, Request},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{Next, from_fn},
    response::{IntoResponse, Response},
    routing::MethodRouter,
};
use std::collections::HashMap;

/// Extract decoded keys before collecting them into a map, so no filter silently replaces another.
pub(super) struct SearchParams(pub(super) HashMap<String, String>);

impl<S: Send + Sync> FromRequestParts<S> for SearchParams {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _: &S,
    ) -> Result<Self, Self::Rejection> {
        let mut fields = HashMap::new();
        let query = parts.uri.query().unwrap_or(""); // No query string means no filters.
        for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
            // A comma means "or" in FHIR (RV-58). Searched as one value it finds nobody, and reads as no such record.
            if value.contains(',') {
                return Err(outcome(
                    StatusCode::BAD_REQUEST,
                    "not-supported",
                    "a search value with a comma (FHIR \"or\") is not supported: search for each value",
                ));
            }
            if fields
                .insert(name.into_owned(), value.into_owned())
                .is_some()
            {
                return Err(outcome(
                    StatusCode::BAD_REQUEST,
                    "not-supported",
                    "repeated search parameters are not supported",
                ));
            }
        }
        Ok(Self(fields))
    }
}

const FHIR_JSON: &str = "application/fhir+json; charset=utf-8";
const BASE: &str = "/fhir/R4";

/// A FHIR resource as a response, with a weak `ETag` for the version when it is one patient.
pub(super) fn fhir(status: StatusCode, body: &serde_json::Value, version: Option<i32>) -> Response {
    let mut response = (status, body.to_string()).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(FHIR_JSON));
    if let Some(v) = version
        && let Ok(value) = HeaderValue::from_str(&format!("W/\"{v}\""))
    {
        headers.insert(header::ETAG, value);
    }
    response
}

/// An `OperationOutcome` with one issue.
pub(super) fn outcome(status: StatusCode, code: &str, diagnostics: &str) -> Response {
    let severity = if status.is_server_error() {
        "fatal"
    } else {
        "error"
    };
    fhir(
        status,
        &serde_json::json!({
            "resourceType": "OperationOutcome",
            "issue": [{ "severity": severity, "code": code, "diagnostics": diagnostics }],
        }),
        None,
    )
}

/// The FHIR releases a header names in the `fhirVersion` parameter of its media types.
fn releases_named(headers: &HeaderMap, name: header::HeaderName) -> Vec<String> {
    headers
        .get_all(name)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .flat_map(|media| media.split(';').skip(1))
        .filter_map(|p| p.split_once('='))
        .filter(|(k, _)| k.trim().eq_ignore_ascii_case("fhirVersion"))
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .collect()
}

/// A request that names another FHIR release and not this one (`own`, as `4.0`) is refused, never answered or read in
/// this one: 406 when `Accept` names it, 415 when `Content-Type` does. A request that names none is answered.
pub(super) fn other_release(headers: &HeaderMap, own: &str) -> Option<Response> {
    let is_own = |v: &String| v == own || v.strip_prefix(own).is_some_and(|r| r.starts_with('.'));
    [
        (
            header::CONTENT_TYPE,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "sent",
        ),
        (header::ACCEPT, StatusCode::NOT_ACCEPTABLE, "asked for"),
    ]
    .into_iter()
    .find_map(|(name, status, how)| {
        let named = releases_named(headers, name);
        let first = named.first()?;
        if named.iter().any(is_own) {
            return None;
        }
        Some(outcome(
            status,
            "not-supported",
            &format!("this address is FHIR {own}; fhirVersion {first} was {how}"),
        ))
    })
}

/// [`other_release`] in front of every `/fhir/R4` route. It is not in the handlers, because `/fhir/R5` calls them.
async fn r4_only(request: Request, next: Next) -> Response {
    match other_release(request.headers(), "4.0") {
        Some(refused) => refused,
        None => next.run(request).await,
    }
}

/// A refused or failed JSON answer as an `OperationOutcome`. Candidates and other bodies are not
/// copied: only the status and a fixed or error-string diagnostic, so nothing the JSON API
/// withheld can leak through here.
fn error_outcome(problem: &Problem, update: bool) -> Response {
    let status = problem.status_code();
    let text = problem.detail.as_deref();
    match status {
        StatusCode::CONFLICT if problem.extensions.contains_key("candidates") => outcome(
            status,
            "duplicate",
            "possible duplicate; register through /api/patients with an override reason",
        ),
        StatusCode::CONFLICT if update => {
            let current = problem
                .extensions
                .get("current_version")
                .and_then(serde_json::Value::as_i64);
            outcome(
                StatusCode::PRECONDITION_FAILED,
                "conflict",
                &match current {
                    Some(v) => format!("the Patient has changed; its current version is {v}"),
                    None => "the Patient has changed".to_string(),
                },
            )
        }
        StatusCode::BAD_REQUEST => outcome(status, "invalid", text.unwrap_or("bad request")),
        StatusCode::FORBIDDEN => outcome(status, "forbidden", "forbidden"),
        StatusCode::NOT_FOUND => outcome(status, "not-found", "not found"),
        StatusCode::UNPROCESSABLE_ENTITY => {
            let problems: Vec<&str> = problem
                .extensions
                .get("errors")
                .and_then(|e| e.as_array())
                .map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str()).collect());
            outcome(status, "invalid", &problems.join("; "))
        }
        s if s.is_server_error() => outcome(s, "exception", "internal error"),
        s => outcome(s, "processing", text.unwrap_or("not accepted")),
    }
}

/// A stored patient as FHIR JSON.
fn patient_json(stored: &Stored) -> Result<serde_json::Value, String> {
    let resource = to_fhir(stored)?;
    serde_json::to_value(resource).map_err(|e| e.to_string())
}

/// A stored patient that cannot be expressed as FHIR is a 500 `OperationOutcome` that says only `internal error`; the
/// real reason is logged, never sent.
fn internal(why: &str) -> Response {
    tracing::error!(error = %why, "could not express a stored patient as FHIR");
    outcome(
        StatusCode::INTERNAL_SERVER_ERROR,
        "exception",
        "internal error",
    )
}

/// A merged record says where it went, and a surviving one what it replaced (task ID-5): `active`
/// is false and `link` holds `replaced-by` for the old record, `replaces` for the new. The result is
/// checked against the typed R4 model again.
fn with_links(
    mut json: serde_json::Value,
    replaced_by: Option<&str>,
    replaces: &[String],
) -> Result<serde_json::Value, String> {
    let mut links = Vec::new();
    if let Some(to) = replaced_by {
        links.push(serde_json::json!({ "other": { "reference": format!("Patient/{to}") }, "type": "replaced-by" }));
        crate::json::set(&mut json, "active", serde_json::json!(false));
    }
    for from in replaces {
        links.push(serde_json::json!({ "other": { "reference": format!("Patient/{from}") }, "type": "replaces" }));
    }
    if links.is_empty() {
        return Ok(json);
    }
    crate::json::set(&mut json, "link", serde_json::Value::Array(links));
    serde_json::from_value::<fhir::r4::resources::Resource>(json.clone())
        .map_err(|e| e.to_string())?;
    Ok(json)
}

/// What is known of the deaths of `ids`, for those whose answer this caller may be told: a patient and a proxy may not
/// (OQ-BV2), nor may anybody to whom the patient's refusal of disclosure closes it (RV-7), as `GET …/death` would say. A
/// failed look is an error, never an absent answer: that would read as nothing reported.
async fn deaths_of(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    ids: Vec<String>,
) -> Result<HashMap<String, Answer>, String> {
    let may_see = !auth::authentication_enforced()
        || policy::gate(subject, Resource::DeathAssertion, policy::Action::Read);
    if !may_see {
        return Ok(HashMap::new());
    }
    let pool = ctx.pool();
    let open = super::common::not_withheld(
        &pool,
        headers,
        agent,
        subject,
        Resource::DeathAssertion,
        ids,
    )
    .await
    .map_err(|e| format!("{:?}", e.problem()))?;
    death_store::answers_for_many(&pool, &open)
        .await
        .map_err(|e| e.to_string())
}

/// [`deaths_of`] one patient.
async fn death_of(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    id: &str,
) -> Result<Option<Answer>, String> {
    let mut found = deaths_of(ctx, agent, subject, headers, vec![id.to_string()]).await?;
    Ok(found.drain().map(|(_, answer)| answer).next())
}

/// A refusal from the service as an `OperationOutcome`.
fn refusal(e: &ApiError, update: bool) -> Response {
    error_outcome(&e.problem(), update)
}

/// A stored patient, and where it was merged to or what was merged into it, as FHIR, with what
/// this subject may be told about a death.
async fn one(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    result: Result<(Stored, Option<String>, Vec<String>), ApiError>,
    success: StatusCode,
    update: bool,
) -> Response {
    let (stored, replaced_by, replaces) = match result {
        Ok(v) => v,
        Err(e) => return refusal(&e, update),
    };
    let death = match death_of(ctx, agent, subject, headers, &stored.id).await {
        Ok(d) => d,
        Err(e) => return internal(&e),
    };
    let json = patient_json(&stored)
        .and_then(|j| with_links(j, replaced_by.as_deref(), &replaces))
        .and_then(|j| death.iter().try_fold(j, with_death));
    match json {
        Ok(json) => {
            let mut response = fhir(success, &json, Some(stored.version));
            if success == StatusCode::CREATED
                && let Ok(location) =
                    HeaderValue::from_str(&format!("{BASE}/Patient/{}", stored.id))
            {
                response.headers_mut().insert(header::LOCATION, location);
            }
            response
        }
        Err(e) => internal(&e),
    }
}

/// Refuse a search parameter the resource does not read, so a filter is never silently lost: a
/// search for `gender=female` that returned every Smith would look filtered and not be. Only the
/// result-shaping `_count`, `_format` and `_pretty` are let through.
fn refuse_unknown(params: &HashMap<String, String>, known: &[&str]) -> Result<(), String> {
    let mut unknown: Vec<&str> = params
        .keys()
        .map(String::as_str)
        .filter(|k| !known.contains(k) && !matches!(*k, "_count" | "_format" | "_pretty"))
        .collect();
    unknown.sort_unstable();
    match unknown.first() {
        None => Ok(()),
        Some(k) => Err(format!("the search parameter {k} is not supported")),
    }
}

/// FHIR search parameters as the store's criteria. An unknown parameter is refused, not ignored
/// (`refuse_unknown`). A date prefix other than `eq` is refused rather than treated as exact.
fn search_from(params: &HashMap<String, String>) -> Result<Search, String> {
    // `cursor` is this server's own: the next page of a search, from the `next` link it gave.
    refuse_unknown(
        params,
        &["family", "birthdate", "identifier", "cursor", "limit"],
    )?;
    let birth_date = match params.get("birthdate") {
        None => None,
        Some(v) => {
            let v = v.strip_prefix("eq").unwrap_or(v);
            if v.starts_with(|c: char| c.is_ascii_alphabetic()) {
                return Err("only an exact birthdate is supported".to_string());
            }
            Some(v.to_string())
        }
    };
    Ok(Search {
        family: params.get("family").cloned(),
        birth_date,
        identifier: params.get("identifier").cloned(),
        // The FHIR facade shows real patients only (EC-10).
        drill: false,
        // FHIR: the date asked for has to hold the whole of the record's own, so a day does not find a year.
        only_as_exact: true,
    })
}

/// The request's URI with FHIR's `_count` said as the page's `limit`, which is what `CursorPage` reads; the next link then
/// carries `limit`. A `_count` over the search limit is held to it, as FHIR lets a server return fewer; `_count=0` (a count
/// alone), a `_count` that is not a number, and `_count` beside `limit` are refused.
fn with_count(uri: &axum::http::Uri) -> Result<axum::http::Uri, String> {
    let Some(query) = uri.query() else {
        return Ok(uri.clone());
    };
    let pairs: Vec<_> = url::form_urlencoded::parse(query.as_bytes()).collect();
    let mut counts = pairs.iter().filter(|(k, _)| k == "_count");
    let Some((_, count)) = counts.next() else {
        return Ok(uri.clone());
    };
    if counts.next().is_some() || pairs.iter().any(|(k, _)| k == "limit") {
        return Err("give _count once, and not beside limit".into());
    }
    let n: u64 = count.parse().map_err(|_| "_count must be a whole number")?;
    if n == 0 {
        return Err("_count=0 (a count alone) is not supported".into());
    }
    let limit = n.min(crate::cursor::SEARCH_LIMITS.max_limit).to_string();
    let mut rewritten = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in pairs {
        if key == "_count" {
            rewritten.append_pair("limit", &limit);
        } else {
            rewritten.append_pair(&key, &value);
        }
    }
    format!("{}?{}", uri.path(), rewritten.finish())
        .parse()
        .map_err(|_| "the query could not be read".to_string())
}

/// The path in a `Link: <path>; rel="next"` that `CursorPage` wrote, for `Bundle.link`.
fn next_url(link: &axum::http::HeaderValue) -> Option<String> {
    let text = link.to_str().ok()?;
    let path = text.strip_prefix('<')?.split_once('>')?.0;
    path.starts_with("/fhir/").then(|| path.to_string())
}

/// A `searchset` bundle of the patients. `next` is the URL of the next page, when more may follow; `total` is given only
/// for a whole list on one page (`complete`), as a later page, or one that may be followed, does not know it.
fn bundle(
    found: &[Stored],
    next: Option<&str>,
    complete: bool,
    deaths: &HashMap<String, Answer>,
) -> Result<serde_json::Value, String> {
    let entries = found
        .iter()
        .map(|s| {
            let resource = deaths
                .get(&s.id)
                .into_iter()
                .try_fold(patient_json(s)?, with_death)?;
            Ok(serde_json::json!({
                "fullUrl": crate::public_base::full_url(&format!("{BASE}/Patient/{}", s.id)),
                "resource": resource,
                "search": { "mode": "match" },
            }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut b = serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    });
    if let Some(url) = next {
        crate::json::set(
            &mut b,
            "link",
            serde_json::json!([{ "relation": "next", "url": url }]),
        );
    } else if complete {
        crate::json::set(&mut b, "total", serde_json::json!(found.len()));
    }
    Ok(b)
}

/// The version in an `If-Match` header: `W/"3"` or `"3"`.
fn if_match_version(headers: &HeaderMap) -> Result<i32, Box<Response>> {
    let Some(raw) = headers.get(header::IF_MATCH) else {
        return Err(Box::new(outcome(
            StatusCode::PRECONDITION_REQUIRED,
            "processing",
            "send If-Match with the version you are changing, e.g. W/\"2\"",
        )));
    };
    raw.to_str()
        .ok()
        .map(|s| s.trim().trim_start_matches("W/").trim_matches('"'))
        .and_then(|s| s.parse::<i32>().ok())
        .ok_or_else(|| {
            Box::new(outcome(
                StatusCode::BAD_REQUEST,
                "invalid",
                "If-Match must be W/\"<version>\"",
            ))
        })
}

/// Read a Patient body: unreadable or carrying elements the record cannot hold is refused. `written` is `None` for a
/// search (`$match`), which stores nothing, and for a write says whether the record written is a drill record.
fn patient_from(
    body: &str,
    path_id: Option<&str>,
    deceased: Option<&(&str, serde_json::Value)>,
    written: Option<bool>,
) -> Result<electronic_patient_record_matcher::Patient, Box<Response>> {
    if let (Some(path_id), Ok(raw)) = (path_id, serde_json::from_str::<serde_json::Value>(body))
        && let Some(id) = raw.get("id").and_then(|v| v.as_str())
        && !id.eq_ignore_ascii_case(path_id)
    {
        return Err(Box::new(outcome(
            StatusCode::BAD_REQUEST,
            "invalid",
            "the id in the body differs from the id in the URL",
        )));
    }
    let read = from_fhir_json(body).map_err(|u| {
        Box::new(outcome(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid",
            &u.0.join("; "),
        ))
    })?;
    // A death is a report, with an author and a reason, not an element of a demographic update. What
    // this server itself sent on read comes back on an update and changes nothing; anything else is
    // refused, and a retraction by leaving it out is not possible.
    let raw = serde_json::from_str::<serde_json::Value>(body).unwrap_or_default();
    let sent_back = |k: &str| deceased.is_some_and(|(e, v)| *e == k && raw.get(k) == Some(v));
    if read
        .dropped
        .iter()
        .any(|k| k.starts_with("deceased") && !sent_back(k))
    {
        return Err(Box::new(outcome(
            StatusCode::UNPROCESSABLE_ENTITY,
            "not-supported",
            "a death is not recorded by a Patient write: report it at POST /api/patients/{id}/death/assertions",
        )));
    }
    // `text` is generated narrative: it can be rebuilt from the data, so it is not data lost.
    let dropped: Vec<&str> = read
        .dropped
        .iter()
        .map(String::as_str)
        .filter(|k| *k != "text" && !k.starts_with("deceased"))
        .collect();
    let mut dropped = dropped;
    if let Some(drill_record) = written {
        dropped.extend(read.within.iter().map(String::as_str));
        if read.drill && !drill_record {
            dropped.push("meta.tag (drill: a drill record is not made by a Patient write)");
        }
    }
    if !dropped.is_empty() {
        return Err(Box::new(outcome(
            StatusCode::UNPROCESSABLE_ENTITY,
            "not-supported",
            &format!(
                "this server cannot store these Patient elements: {}",
                dropped.join(", ")
            ),
        )));
    }
    Ok(read.patient)
}

/// `GET /fhir/R4/Patient/{id}`: the patient through [`patients::read_service`], so the gate, consent and audit row are
/// the JSON route's. Carries a weak `ETag` for the version.
pub(super) async fn read_patient(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let r = patients::read_service(&ctx, &agent, &subject, &headers, &id)
        .await
        .map(|v| (v.stored, v.replaced_by, v.replaces));
    one(&ctx, &agent, &subject, &headers, r, StatusCode::OK, false).await
}

/// `GET /fhir/R4/Patient`: a search by `family`, `birthdate` or `identifier` through [`patients::search_service`], as a
/// searchset `Bundle`. An unsupported parameter is a 400 `OperationOutcome`.
pub(super) async fn search_patients(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    SearchParams(params): SearchParams,
) -> Response {
    let search = match search_from(&params) {
        Ok(s) => s,
        Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
    };
    let uri = match with_count(&uri) {
        Ok(u) => u,
        Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
    };
    // One page, filled past what a refusal of disclosure hides, with the next page as `Bundle.link`.
    let (found, next) =
        match patients::search_service(&ctx, &agent, &subject, &headers, &search, &uri).await {
            Ok((found, next, _)) => (found, next.as_ref().and_then(next_url)),
            Err(e) => return refusal(&e, false),
        };
    let ids = found.iter().map(|s| s.id.clone()).collect();
    let deaths = match deaths_of(&ctx, &agent, &subject, &headers, ids).await {
        Ok(map) => map,
        Err(e) => return internal(&e),
    };
    match bundle(
        &found,
        next.as_deref(),
        !params.contains_key("cursor"),
        &deaths,
    ) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// `POST /fhir/R4/Patient`: create a patient from a FHIR resource through [`patients::create_service`]. A resource with an
/// element the identity record cannot hold is refused (422), and a possible duplicate is refused (409) without the
/// candidates; there is no override on this route. 201.
async fn create_patient(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let patient = match patient_from(&body, None, None, Some(false)) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let request = CreateRequest {
        patient,
        reason: None,
        override_reason: None,
        drill: false,
    };
    let r = patients::create_service(&ctx, &agent, &subject, &headers, &request)
        .await
        .map(|s| (s, None, Vec::new()));
    one(
        &ctx,
        &agent,
        &subject,
        &headers,
        r,
        StatusCode::CREATED,
        false,
    )
    .await
}

/// The `$match` input parameters (ID-6): the `Patient` to compare, `onlyCertainMatches` and `count`. Any other
/// parameter, a repeated one or a missing resource is refused with the reason.
fn match_parameters(raw: &serde_json::Value) -> Result<(String, bool, usize), String> {
    if raw.get("resourceType").and_then(|v| v.as_str()) != Some("Parameters") {
        return Err("the body must be a Parameters resource".into());
    }
    let parameters = raw
        .get("parameter")
        .and_then(|p| p.as_array())
        .ok_or("the Parameters resource has no parameter")?;
    let (mut resource, mut only_certain, mut count) = (None, None, None);
    for p in parameters {
        let Some(name) = p.get("name").and_then(|n| n.as_str()) else {
            return Err("a parameter has no name".into());
        };
        let repeated = || format!("parameter {name} is given more than once");
        match name {
            "resource" => {
                let r = p
                    .get("resource")
                    .ok_or("parameter resource has no resource")?;
                if r.get("resourceType").and_then(|v| v.as_str()) != Some("Patient") {
                    return Err("parameter resource must be a Patient".into());
                }
                if resource.replace(r.to_string()).is_some() {
                    return Err(repeated());
                }
            }
            "onlyCertainMatches" => {
                let b = p
                    .get("valueBoolean")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or("onlyCertainMatches needs a valueBoolean")?;
                if only_certain.replace(b).is_some() {
                    return Err(repeated());
                }
            }
            "count" => {
                let n = p
                    .get("valueInteger")
                    .and_then(serde_json::Value::as_u64)
                    .filter(|n| *n >= 1)
                    .ok_or("count needs a valueInteger of 1 or more")?;
                let n = usize::try_from(n)
                    .unwrap_or(usize::MAX)
                    .min(patients::MATCH_LIMIT);
                if count.replace(n).is_some() {
                    return Err(repeated());
                }
            }
            "" => return Err("a parameter has no name".into()),
            other => return Err(format!("parameter {other} is not supported")),
        }
    }
    let resource = resource.ok_or("parameter resource (a Patient) is required")?;
    Ok((
        resource,
        only_certain.unwrap_or(false),
        count.unwrap_or(patients::MATCH_LIMIT),
    ))
}

/// Whether the matcher would allow this candidate an automatic link: FHIR's `certain` grade (`onlyCertainMatches`).
fn certain(c: &patients::Candidate) -> bool {
    crate::interop::fhir_patient::match_grade(c.result.decision) == "certain"
}

/// The `$match` answer: a searchset `Bundle` in score order, each entry with `search.score` and the
/// `match-grade` extension.
fn match_bundle(
    found: &[patients::Candidate],
    cut: bool,
    deaths: &HashMap<String, Answer>,
) -> Result<serde_json::Value, String> {
    let stored: Vec<Stored> = found.iter().map(|c| c.existing.clone()).collect();
    let mut b = bundle(&stored, None, !cut, deaths)?;
    if let Some(entries) = b.get_mut("entry").and_then(|e| e.as_array_mut()) {
        for (entry, c) in entries.iter_mut().zip(found) {
            crate::json::set(
                entry,
                "search",
                crate::interop::fhir_patient::match_search(&c.result),
            );
        }
    }
    // RV-57: a caller must not take a cut list for all there is, or an empty one for nobody.
    if cut && let Some(entries) = b.get_mut("entry").and_then(|e| e.as_array_mut()) {
        entries.push(serde_json::json!({
            "resource": {
                "resourceType": "OperationOutcome",
                "issue": [{
                    "severity": "warning",
                    "code": "incomplete",
                    "diagnostics": "The list was cut: there may be more possible matches than are shown. A record that is not here may still be the same person.",
                }],
            },
            "search": { "mode": "outcome" },
        }));
    }
    Ok(b)
}

/// `POST /fhir/R4/Patient/$match` (ID-6): the stored patients the supplied one may be, through
/// [`patients::match_service`], as a searchset `Bundle` with a score and a match grade on each. Nothing is linked
/// or written but the audit row. A body that is not a usable `Parameters` is a 400 `OperationOutcome`.
async fn match_patient(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let Ok(raw) = serde_json::from_str::<serde_json::Value>(&body) else {
        return outcome(StatusCode::BAD_REQUEST, "invalid", "the body is not JSON");
    };
    let (resource, only_certain, count) = match match_parameters(&raw) {
        Ok(p) => p,
        Err(m) => return outcome(StatusCode::BAD_REQUEST, "invalid", &m),
    };
    let patient = match patient_from(&resource, None, None, None) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let (found, cut) = match patients::match_service(
        &ctx,
        &agent,
        &subject,
        &headers,
        &patient,
        only_certain.then_some::<fn(&patients::Candidate) -> bool>(certain),
        count,
    )
    .await
    {
        Ok(found) => found,
        Err(e) => return refusal(&e, false),
    };
    let ids = found.iter().map(|c| c.existing.id.clone()).collect();
    let deaths = match deaths_of(&ctx, &agent, &subject, &headers, ids).await {
        Ok(map) => map,
        Err(e) => return internal(&e),
    };
    match match_bundle(&found, cut, &deaths) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// `PUT /fhir/R4/Patient/{id}`: update a patient from a FHIR resource. `If-Match` (a weak version such as `W/"1"`) is
/// required, and a stale one is a 409. 200 with the new version's `ETag`.
async fn update_patient(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: String,
) -> Response {
    let expected_version = match if_match_version(&headers) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    // Authorise before reading death status so unauthorised callers cannot probe deceased state (unaudited oracle).
    let purpose = match super::common::purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => {
            return one(
                &ctx,
                &agent,
                &subject,
                &headers,
                Err(r),
                StatusCode::OK,
                true,
            )
            .await;
        }
    };
    if let Err(r) = super::common::authorize(
        &ctx.pool(),
        &agent,
        &subject,
        electronic_patient_record_domain::policy::Resource::PatientIdentity,
        electronic_patient_record_domain::policy::Action::Update,
        purpose,
        Some(&id),
    )
    .await
    {
        return one(
            &ctx,
            &agent,
            &subject,
            &headers,
            Err(r),
            StatusCode::OK,
            true,
        )
        .await;
    }
    // Only what this subject could read back is let through. A failed look refuses it, which is safe.
    // So does a refusal of disclosure that closes the answer about a death: a write is not stopped by it, and whether
    // `deceased` is accepted would say what the writer may not read.
    let deceased = death_of(&ctx, &agent, &subject, &headers, &id)
        .await
        .ok()
        .flatten()
        .and_then(|a| deceased_element(&a));
    // The drill tag this server sent on a drill record comes back on its update; on any other it is refused.
    let drill = crate::patients_store::current(&ctx.pool(), &id)
        .await
        .is_ok_and(|held| held.drill);
    let patient = match patient_from(&body, Some(&id), deceased.as_ref(), Some(drill)) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let request = UpdateRequest {
        patient,
        expected_version,
        reason: None,
    };
    let r = patients::update_service(&ctx, &agent, &subject, &headers, &id, &request)
        .await
        .map(|s| (s, None, Vec::new()));
    one(&ctx, &agent, &subject, &headers, r, StatusCode::OK, true).await
}

/// AuditEvent search parameters as audit criteria. `date` may repeat with the `ge`, `gt`, `le` and
/// `lt` prefixes; a bare date covers its whole day (`le2026-10-01` includes all of 1 October,
/// `gt2026-10-01` starts on 2 October), an instant is exact. A date with no prefix is refused
/// (FHIR reads it as `eq`, which this does not support). `patient` takes a bare id or
/// `Patient/<id>`. A search parameter this does not know (a misspelt `agnet`) is refused, not
/// ignored: an audit search that silently loses its filter answers a different question. That
/// includes the `_` filters (`_id`, `_lastUpdated`): only the result-shaping `_count`, `_format` and
/// `_pretty` are ignored.
fn audit_query_from(pairs: &[(String, String)]) -> Result<crate::audit::AuditQuery, String> {
    let mut q = crate::audit::AuditQuery::default();
    let mut seen = std::collections::HashSet::new();
    for (key, value) in pairs {
        let prefix = if key == "date" { value.get(..2) } else { None };
        if !seen.insert((key, prefix)) {
            return Err("repeated search parameters are not supported".into());
        }
        match key.as_str() {
            "agent" => q.agent = Some(value.clone()),
            "patient" => {
                q.patient = Some(value.strip_prefix("Patient/").unwrap_or(value).to_string())
            }
            "action" => q.action = Some(value.clone()),
            "outcome" => {
                q.outcome = Some(
                    value
                        .parse()
                        .map_err(|_| "outcome must be 0, 4, 8 or 12".to_string())?,
                );
            }
            "_before" => {
                q.before = Some(
                    value
                        .parse()
                        .map_err(|_| "_before must be a row id".to_string())?,
                );
            }
            "date" => {
                if let Some(v) = value.strip_prefix("ge") {
                    q.from = Some(v.to_string());
                } else if let Some(v) = value.strip_prefix("lt") {
                    q.to = Some(v.to_string());
                } else if let Some(v) = value.strip_prefix("gt") {
                    q.after = Some(v.to_string());
                } else if let Some(v) = value.strip_prefix("le") {
                    q.through = Some(v.to_string());
                } else {
                    return Err("date supports the ge, gt, le and lt prefixes".to_string());
                }
            }
            "_count" | "_format" | "_pretty" => {}
            k => return Err(format!("the search parameter {k} is not supported")),
        }
    }
    Ok(q)
}

/// `GET /fhir/R4/AuditEvent`: the audit trail as FHIR `AuditEvent`s through the same criteria and gate as `/api/audit`
/// (auditor only). A search parameter this does not know is refused, not ignored.
async fn search_audit_events(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    RawQuery(raw): RawQuery,
) -> Response {
    let raw = raw.as_deref().unwrap_or(""); // no query string is an empty one
    let Ok(pairs) = serde_urlencoded::from_str::<Vec<(String, String)>>(raw) else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "invalid",
            "the query string is not valid",
        );
    };
    let query = match audit_query_from(&pairs) {
        Ok(q) => q,
        Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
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
        return refusal(&r, false);
    }
    match search_audited(&ctx.pool(), &agent, &query).await {
        Ok((rows, next)) => {
            let entries: Result<Vec<_>, String> = rows
                .iter()
                .map(|r| {
                    let resource = fhir_audit::to_fhir(r)?;
                    Ok(serde_json::json!({
                        "fullUrl": crate::public_base::full_url(&format!("{BASE}/AuditEvent/{}", r.id)),
                        "resource": serde_json::to_value(resource).map_err(|e| e.to_string())?,
                        "search": { "mode": "match" },
                    }))
                })
                .collect();
            let Ok(entries) = entries else {
                return internal("an audit row the FHIR model rejects");
            };
            let mut bundle = serde_json::json!({
                "resourceType": "Bundle", "type": "searchset", "entry": entries,
            });
            if let Some(id) = next {
                let kept: Vec<(String, String)> =
                    pairs.into_iter().filter(|(k, _)| k != "_before").collect();
                let mut qs = serde_urlencoded::to_string(&kept).unwrap_or_default();
                if !qs.is_empty() {
                    qs.push('&');
                }
                crate::json::set(
                    &mut bundle,
                    "link",
                    serde_json::json!([{
                        "relation": "next",
                        "url": format!("{BASE}/AuditEvent?{qs}_before={id}"),
                    }]),
                );
            }
            fhir(StatusCode::OK, &bundle, None)
        }
        Err(Ok(message)) => outcome(StatusCode::BAD_REQUEST, "invalid", &message),
        Err(Err(e)) if e.unavailable() => {
            tracing::warn!(error = %e, "audit search: the database is unavailable");
            outcome(
                StatusCode::SERVICE_UNAVAILABLE,
                "transient",
                "the service is temporarily unavailable; try again",
            )
        }
        Err(Err(e)) => {
            tracing::error!(error = %e, "audit search failed");
            outcome(
                StatusCode::INTERNAL_SERVER_ERROR,
                "exception",
                "internal error",
            )
        }
    }
}

/// An `OperationOutcome` entry saying that an empty or partial list is not "none". Allergy data
/// that is missing must never read as an allergy that is absent.
fn not_a_statement_of_none(why: &str) -> serde_json::Value {
    serde_json::json!({
        "resource": {
            "resourceType": "OperationOutcome",
            "issue": [{
                "severity": "warning",
                "code": "incomplete",
                "diagnostics": format!("{why} This does not mean the patient has no allergies."),
            }],
        },
        "search": { "mode": "outcome" },
    })
}

/// The notices in a JSON list's `amendment_notices`, by record id. Absent is none; unreadable is an error,
/// so a dispute is never silently left out of an export.
fn notices_of(
    v: Option<&serde_json::Value>,
) -> Result<std::collections::BTreeMap<String, Vec<crate::amendment::Notice>>, String> {
    v.map_or_else(
        || Ok(Default::default()),
        |v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()),
    )
}

/// Whether a search asks for the records entered in error, and nothing else (AG-3): `name` is `entered-in-error`, alone or
/// with the code system `system` before a `|`. Any other value is refused and never ignored: a search for `confirmed` that
/// returned everything would look filtered and not be.
fn wants_retracted(
    params: &HashMap<String, String>,
    name: &str,
    system: &str,
) -> Result<bool, String> {
    let Some(value) = params.get(name) else {
        return Ok(false);
    };
    let code = value
        .strip_prefix(system)
        .and_then(|rest| rest.strip_prefix('|'))
        .unwrap_or(value);
    if code == "entered-in-error" {
        Ok(true)
    } else {
        Err(format!(
            "the only value of {name} that is supported is entered-in-error"
        ))
    }
}

/// A `searchset` of what was entered in error, for a receiver to take out of its own record. It always carries a warning:
/// it is not the patient's list, and an empty one says nothing about what they have.
fn retracted_bundle(
    kind: &str,
    what: &str,
    found: Vec<(String, fhir::r4::resources::Resource)>,
) -> serde_json::Value {
    let mut entries: Vec<serde_json::Value> = found
        .into_iter()
        .map(|(id, resource)| {
            serde_json::json!({
                "fullUrl": crate::public_base::full_url(&format!("{BASE}/{kind}/{id}")),
                "resource": resource,
                "search": { "mode": "match" },
            })
        })
        .collect();
    entries.push(serde_json::json!({
        "resource": {
            "resourceType": "OperationOutcome",
            "issue": [{
                "severity": "warning",
                "code": "incomplete",
                "diagnostics": format!("Only {what} entered in error, for a receiver to withdraw. This is not a list of what the patient has, and says nothing about what the patient does not have."),
            }],
        },
        "search": { "mode": "outcome" },
    }));
    serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    })
}

/// The allergies entered in error ([`retracted_bundle`]).
fn retracted_allergies(patient: &str, all: &[StoredAllergy]) -> Result<serde_json::Value, String> {
    let mut found = Vec::new();
    for a in all {
        if let Some(r) = fhir_allergy::retracted_to_fhir(a, patient)? {
            found.push((a.id.clone(), r));
        }
    }
    Ok(retracted_bundle("AllergyIntolerance", "allergies", found))
}

/// The observations entered in error ([`retracted_bundle`]).
fn retracted_observations(
    patient: &str,
    all: &[StoredObservation],
) -> Result<serde_json::Value, String> {
    let mut found = Vec::new();
    for o in all {
        if let Some(r) = fhir_observation::retracted_to_fhir(o, patient)? {
            found.push((o.id.clone(), r));
        }
    }
    Ok(retracted_bundle("Observation", "vital signs", found))
}

/// A `searchset` of the patient's allergies, built from the JSON handler's answer.
fn allergy_bundle(patient: &str, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let notices = notices_of(body.get("amendment_notices"))?;
    let all: Vec<StoredAllergy> = serde_json::from_value(
        body.get("allergies")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map_err(|e| e.to_string())?;
    let summary: Summary = serde_json::from_value(
        body.get("summary")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    )
    .map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    for a in &all {
        if let Some(r) =
            fhir_allergy::to_fhir(a, patient, notices.get(&a.id).map_or(&[], Vec::as_slice))?
        {
            entries.push(serde_json::json!({
                "fullUrl": crate::public_base::full_url(&format!("{BASE}/AllergyIntolerance/{}", a.id)),
                "resource": r,
                "search": { "mode": "match" },
            }));
        }
    }
    match &summary {
        Summary::NoKnown { asserted_at, .. } => {
            let version = body
                .pointer("/statement/version")
                .and_then(serde_json::Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .ok_or("a statement of no known allergies has no version")?;
            let r = fhir_allergy::no_known_allergies(patient, asserted_at, version)?;
            entries.push(serde_json::json!({
                "resource": r,
                "search": { "mode": "match" },
            }));
        }
        Summary::NotRecorded => entries.push(not_a_statement_of_none(
            "No allergy information has been recorded.",
        )),
        Summary::NoneActive { .. } => entries.push(not_a_statement_of_none(
            "No allergy is active, but nobody has stated that there are none known.",
        )),
        Summary::Active { .. } => {}
    }
    Ok(serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    }))
}

/// `GET /fhir/R4/AllergyIntolerance?patient=` : the same handler, so the same gate, care
/// relationship, purpose of use, consent and audit row as `/api/patients/{id}/allergies`.
pub(super) async fn search_allergies(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    SearchParams(params): SearchParams,
) -> Response {
    let retracted =
        match refuse_unknown(&params, &["patient", "verification-status"]).and_then(|()| {
            wants_retracted(
                &params,
                "verification-status",
                "http://terminology.hl7.org/CodeSystem/allergyintolerance-verification",
            )
        }) {
            Ok(retracted) => retracted,
            Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
        };
    let Some(patient) = params
        .get("patient")
        .map(|p| p.strip_prefix("Patient/").unwrap_or(p).to_string())
        .filter(|p| !p.is_empty())
    else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "required",
            "the patient search parameter is required",
        );
    };
    let list =
        match super::allergies::list_service(&ctx, &agent, &subject, &headers, &patient).await {
            Ok(list) => list,
            Err(e) => {
                // A refusal, a consent refusal or a failure: say that this is not an empty list.
                if e.status() == StatusCode::FORBIDDEN {
                    return outcome(
                        e.status(),
                        "forbidden",
                        "forbidden. This does not mean the patient has no allergies.",
                    );
                }
                return refusal(&e, false);
            }
        };
    let Ok(body) = serde_json::to_value(&list) else {
        return internal("an allergy list that cannot be written");
    };
    let bundle = if retracted {
        retracted_allergies(&patient, &list.allergies)
    } else {
        allergy_bundle(&patient, &body)
    };
    match bundle {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// A `searchset` of the patient's vital signs, built from the JSON handler's answer. A list with
/// nothing in it carries a warning: no vital signs here is not a normal reading.
fn observation_bundle(
    patient: &str,
    all: &[StoredObservation],
    notices: &std::collections::BTreeMap<String, Vec<crate::amendment::Notice>>,
) -> Result<serde_json::Value, String> {
    let mut entries = Vec::new();
    for o in all {
        if let Some(r) =
            fhir_observation::to_fhir(o, patient, notices.get(&o.id).map_or(&[], Vec::as_slice))?
        {
            entries.push(serde_json::json!({
                "fullUrl": crate::public_base::full_url(&format!("{BASE}/Observation/{}", o.id)),
                "resource": r,
                "search": { "mode": "match" },
            }));
        }
    }
    if entries.is_empty() {
        entries.push(serde_json::json!({
            "resource": {
                "resourceType": "OperationOutcome",
                "issue": [{
                    "severity": "warning",
                    "code": "incomplete",
                    "diagnostics": "No vital sign has been recorded here. This does not mean the patient's readings are normal or that none were taken.",
                }],
            },
            "search": { "mode": "outcome" },
        }));
    }
    Ok(serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    }))
}

type Problems = super::entries::EntryList<crate::problem::ProblemRecord>;

/// A `searchset` of a patient's problems (EH-15), or with `retracted` of those entered in error alone. A list with
/// nothing in it, and one that may not be whole, each carry a warning: neither says what the patient does not have.
fn condition_bundle(
    patient: &str,
    list: &Problems,
    retracted: bool,
) -> Result<serde_json::Value, String> {
    let mut found = Vec::new();
    for p in &list.entries {
        let resource = if retracted {
            fhir_condition::retracted_to_fhir(p, patient)?
        } else {
            fhir_condition::to_fhir(p, patient, &list.entries)?
        };
        if let Some(r) = resource {
            found.push((p.id.clone(), r));
        }
    }
    let warning = |text: String| {
        serde_json::json!({
            "resource": {
                "resourceType": "OperationOutcome",
                "issue": [{ "severity": "warning", "code": "incomplete", "diagnostics": text }],
            },
            "search": { "mode": "outcome" },
        })
    };
    let mut warnings: Vec<serde_json::Value> = list.incomplete().map(warning).into_iter().collect();
    if found.is_empty() && !retracted {
        warnings.push(warning(
            "No problem has been recorded here. This does not mean the patient has none."
                .to_string(),
        ));
    }
    let mut bundle = if retracted {
        retracted_bundle("Condition", "problems", found)
    } else {
        let entries: Vec<serde_json::Value> = found
            .into_iter()
            .map(|(id, resource)| {
                serde_json::json!({
                    "fullUrl": crate::public_base::full_url(&format!("{BASE}/Condition/{id}")),
                    "resource": resource,
                    "search": { "mode": "match" },
                })
            })
            .collect();
        serde_json::json!({ "resourceType": "Bundle", "type": "searchset", "entry": entries })
    };
    if let Some(entries) = bundle
        .get_mut("entry")
        .and_then(serde_json::Value::as_array_mut)
    {
        entries.extend(warnings);
    }
    Ok(bundle)
}

/// `GET /fhir/R4/Condition?patient=` (EH-15): the same service function, so the same gate, care relationship, purpose of
/// use, consent, masking and audit row as `/api/patients/{id}/problems`. A patient or proxy is refused, as there.
pub(super) async fn search_conditions(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    SearchParams(params): SearchParams,
) -> Response {
    let retracted =
        match refuse_unknown(&params, &["patient", "verification-status"]).and_then(|()| {
            wants_retracted(
                &params,
                "verification-status",
                fhir_condition::VERIFICATION_STATUS,
            )
        }) {
            Ok(retracted) => retracted,
            Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
        };
    let Some(patient) = params
        .get("patient")
        .map(|p| p.strip_prefix("Patient/").unwrap_or(p))
        .filter(|p| !p.is_empty())
    else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "required",
            "the patient search parameter is required",
        );
    };
    let list: Problems =
        match super::entries::list_service(&ctx, &agent, &subject, &headers, patient).await {
            Ok(list) => list,
            Err(e) if e.status() == StatusCode::FORBIDDEN => {
                return outcome(
                    e.status(),
                    "forbidden",
                    "forbidden. This does not mean the patient has no problems.",
                );
            }
            Err(e) => return refusal(&e, false),
        };
    match condition_bundle(patient, &list, retracted) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// Audit a read by an id that is on no record (AD-18).
///
/// # Errors
///
/// An unknown purpose of use, or a row that could not be written.
async fn audit_miss(
    ctx: &AppContext,
    agent: &Agent,
    headers: &HeaderMap,
    resource: &str,
) -> Result<(), ApiError> {
    super::common::audit_refused(
        &ctx.pool(),
        agent,
        super::common::purpose_of(headers)?,
        crate::audit::Action::Read,
        resource,
        None,
        &crate::patients_store::StoreError::NotFound,
    )
    .await
}

/// `GET /fhir/R4/Condition/{id}` (EH-15): one problem. The surviving record it is on is looked up by its id, then the list
/// service function decides, withholds and audits as for the search. One entered in error says only that it is withdrawn:
/// a receiver that holds the reference is told so. An id on no record, and one withheld from this reader, are the same 404.
pub(super) async fn read_condition(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    use crate::problem::ProblemRecord;
    let not_found = || outcome(StatusCode::NOT_FOUND, "not-found", "no such Condition");
    let patient = match crate::entries_store::record_of::<ProblemRecord>(&ctx.pool(), &id).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            return match audit_miss(&ctx, &agent, &headers, Resource::Condition.name()).await {
                Ok(()) => not_found(),
                Err(e) => refusal(&e, false),
            };
        }
        Err(e) => return refusal(&ApiError::from(&e), false),
    };
    let list: Problems =
        match super::entries::list_service(&ctx, &agent, &subject, &headers, &patient).await {
            Ok(list) => list,
            Err(e) if e.status() == StatusCode::FORBIDDEN => {
                return outcome(e.status(), "forbidden", "forbidden");
            }
            Err(e) => return refusal(&e, false),
        };
    let Some(one) = list.entries.iter().find(|p| p.id.eq_ignore_ascii_case(&id)) else {
        return not_found();
    };
    let built = match fhir_condition::retracted_to_fhir(one, &patient) {
        Ok(None) => fhir_condition::to_fhir(one, &patient, &list.entries),
        withdrawn => withdrawn,
    };
    match built {
        Ok(Some(c)) => fhir(StatusCode::OK, &serde_json::json!(c), None),
        Ok(None) => not_found(),
        Err(e) => internal(&e),
    }
}

/// A `searchset` of a patient's reasonable adjustments, ended ones included, as `Flag`s. A list with
/// nothing in it carries a warning: none recorded here does not mean the person has no needs.
fn flag_bundle(
    patient: &str,
    all: &[crate::adjustments_store::StoredAdjustment],
) -> Result<serde_json::Value, String> {
    let mut entries = Vec::new();
    for a in all {
        entries.push(serde_json::json!({
            "fullUrl": crate::public_base::full_url(&format!("{BASE}/Flag/{}", a.id)),
            "resource": crate::interop::fhir_flag::to_fhir(a, patient)?,
            "search": { "mode": "match" },
        }));
    }
    if entries.is_empty() {
        entries.push(serde_json::json!({
            "resource": {
                "resourceType": "OperationOutcome",
                "issue": [{
                    "severity": "warning",
                    "code": "incomplete",
                    "diagnostics": "No need or reasonable adjustment has been recorded here. This does not mean the person has none.",
                }],
            },
            "search": { "mode": "outcome" },
        }));
    }
    Ok(serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    }))
}

fn device_bundle(
    patient: &str,
    all: &[crate::implants_store::StoredImplant],
) -> Result<serde_json::Value, String> {
    let mut entries = Vec::new();
    for i in all {
        entries.push(serde_json::json!({
            "fullUrl": crate::public_base::full_url(&format!("{BASE}/Device/{}", i.id)),
            "resource": crate::interop::fhir_device::to_fhir(i, patient)?,
            "search": { "mode": "match" },
        }));
    }
    if entries.is_empty() {
        entries.push(serde_json::json!({
            "resource": {
                "resourceType": "OperationOutcome",
                "issue": [{
                    "severity": "warning",
                    "code": "incomplete",
                    "diagnostics": "No implant has been recorded here. This does not mean the patient has none.",
                }],
            },
            "search": { "mode": "outcome" },
        }));
    }
    Ok(serde_json::json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "entry": entries,
    }))
}

/// `GET /fhir/R4/Device?patient=`: the same service function, so the same gate, care relationship, purpose of use,
/// consent and audit row as `/api/patients/{id}/implants` (OM-8).
pub(super) async fn search_devices(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    SearchParams(params): SearchParams,
) -> Response {
    implants_as(&ctx, &agent, &subject, &headers, &params, device_bundle).await
}

/// `GET /fhir/R5/DeviceAssociation?patient=` (OM-8, decided 2026-12-09): the same service function as the R4 search,
/// written as R5 directly (`fhir_device::r5_bundle`), not converted. `request` is the search set's self link.
pub(super) async fn search_device_associations_r5(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
    request: &str,
) -> Response {
    implants_as(ctx, agent, subject, headers, params, |patient, all| {
        crate::interop::fhir_device::r5_bundle(patient, all, request)
    })
    .await
}

/// `GET /fhir/R4/Device/{id}`: one implant. The record it is on is looked up by its id, then the list service function
/// decides and audits as for the search; an id on no record, or not on the list the caller is given, is 404.
pub(super) async fn read_device(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    implant_as(&ctx, &agent, &subject, &headers, &id, |patient, one| {
        crate::interop::fhir_device::to_fhir(one, patient)
    })
    .await
}

/// `GET /fhir/R5/Device/{id}` (OM-8): as the R4 read, written as R5 directly (`fhir_device::to_fhir_r5`).
pub(super) async fn read_device_r5(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    id: &str,
) -> Response {
    implant_as(ctx, agent, subject, headers, id, |patient, one| {
        crate::interop::fhir_device::to_fhir_r5(one, patient).map(|(device, _)| device)
    })
    .await
}

/// One implant by its id, through the list service function, written by `build`.
async fn implant_as(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    id: &str,
    build: impl FnOnce(&str, &crate::implants_store::StoredImplant) -> Result<serde_json::Value, String>,
) -> Response {
    let not_found = || outcome(StatusCode::NOT_FOUND, "not-found", "no such Device");
    let patient = match crate::implants_store::patient_of(&ctx.pool(), id).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            return match audit_miss(ctx, agent, headers, "Implant").await {
                Ok(()) => not_found(),
                Err(e) => refusal(&e, false),
            };
        }
        Err(e) => return refusal(&ApiError::from(&e), false),
    };
    let found = match super::implants::list_service(ctx, agent, subject, headers, &patient).await {
        Ok(found) => found,
        Err(e) => {
            if e.status() == StatusCode::FORBIDDEN {
                return outcome(e.status(), "forbidden", "forbidden");
            }
            return refusal(&e, false);
        }
    };
    let Some(one) = found
        .implants
        .iter()
        .find(|i| i.id.eq_ignore_ascii_case(id))
    else {
        return not_found();
    };
    match build(&found.known_id, one) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// A patient's implants through the implants service function, written by `build`.
async fn implants_as(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
    build: impl FnOnce(
        &str,
        &[crate::implants_store::StoredImplant],
    ) -> Result<serde_json::Value, String>,
) -> Response {
    if let Err(m) = refuse_unknown(params, &["patient"]) {
        return outcome(StatusCode::BAD_REQUEST, "not-supported", &m);
    }
    let Some(patient) = params
        .get("patient")
        .map(|p| p.strip_prefix("Patient/").unwrap_or(p).to_string())
        .filter(|p| !p.is_empty())
    else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "required",
            "the patient search parameter is required",
        );
    };
    let found = match super::implants::list_service(ctx, agent, subject, headers, &patient).await {
        Ok(found) => found,
        Err(e) => {
            if e.status() == StatusCode::FORBIDDEN {
                return outcome(
                    e.status(),
                    "forbidden",
                    "forbidden. This does not mean the patient has no implants.",
                );
            }
            return refusal(&e, false);
        }
    };
    match build(&patient, &found.implants) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// `GET /fhir/R4/Flag?patient=`: the same service function, so the same gate, purpose of use, consent and
/// audit row as `/api/patients/{id}/adjustments`.
pub(super) async fn search_flags(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    SearchParams(params): SearchParams,
) -> Response {
    if let Err(m) = refuse_unknown(&params, &["patient"]) {
        return outcome(StatusCode::BAD_REQUEST, "not-supported", &m);
    }
    let Some(patient) = params
        .get("patient")
        .map(|p| p.strip_prefix("Patient/").unwrap_or(p).to_string())
        .filter(|p| !p.is_empty())
    else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "required",
            "the patient search parameter is required",
        );
    };
    let list =
        match super::adjustments::list_service(&ctx, &agent, &subject, &headers, &patient).await {
            Ok(list) => list,
            Err(e) => {
                if e.status() == StatusCode::FORBIDDEN {
                    return outcome(
                        e.status(),
                        "forbidden",
                        "forbidden. This does not mean the person has no needs recorded.",
                    );
                }
                return refusal(&e, false);
            }
        };
    match flag_bundle(&patient, &list.adjustments) {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// `GET /fhir/R4/Observation?patient=` : the same service function, so the same gate, care
/// relationship, purpose of use, consent and audit row as `/api/patients/{id}/observations`.
pub(super) async fn search_observations(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    SearchParams(params): SearchParams,
) -> Response {
    let retracted = match refuse_unknown(&params, &["patient", "status"])
        .and_then(|()| wants_retracted(&params, "status", "http://hl7.org/fhir/observation-status"))
    {
        Ok(retracted) => retracted,
        Err(m) => return outcome(StatusCode::BAD_REQUEST, "not-supported", &m),
    };
    let Some(patient) = params
        .get("patient")
        .map(|p| p.strip_prefix("Patient/").unwrap_or(p).to_string())
        .filter(|p| !p.is_empty())
    else {
        return outcome(
            StatusCode::BAD_REQUEST,
            "required",
            "the patient search parameter is required",
        );
    };
    let list =
        match super::observations::list_service(&ctx, &agent, &subject, &headers, &patient).await {
            Ok(list) => list,
            Err(e) => {
                if e.status() == StatusCode::FORBIDDEN {
                    return outcome(
                        e.status(),
                        "forbidden",
                        "forbidden. This does not mean the patient has no vital signs recorded.",
                    );
                }
                return refusal(&e, false);
            }
        };
    let bundle = if retracted {
        retracted_observations(&patient, &list.observations)
    } else {
        observation_bundle(&patient, &list.observations, &list.amendment_notices)
    };
    match bundle {
        Ok(b) => fhir(StatusCode::OK, &b, None),
        Err(e) => internal(&e),
    }
}

/// The interactions `routes` (R4's or R5's) give each resource type (`/Type`, `/Type/{id}`), in the
/// order FHIR lists them. The statement's `interaction` arrays are made from this, so a route
/// cannot be mounted without being stated, nor stated without being mounted (IO-1). A method and
/// path this does not know is listed as `unmapped-<METHOD>`, which is not a FHIR code, so the
/// statement stops parsing and a test fails.
pub(super) fn interactions_of(routes: Routes) -> std::collections::BTreeMap<String, Vec<String>> {
    use std::collections::{BTreeMap, BTreeSet};
    const ORDER: [&str; 4] = ["read", "search-type", "create", "update"];
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for handler in routes.handlers {
        let parts: Vec<&str> = handler.uri.trim_matches('/').split('/').collect();
        let (Some(kind), rest) = (parts.first().copied(), parts.get(1..).unwrap_or(&[])) else {
            continue;
        };
        if kind == "metadata" || rest.first().is_some_and(|p| p.starts_with('$')) {
            continue;
        }
        for method in handler.methods() {
            let code = match (method.as_str(), rest) {
                ("GET", []) => "search-type".to_string(),
                ("POST", []) => "create".to_string(),
                ("GET", ["{id}"]) => "read".to_string(),
                ("PUT", ["{id}"]) => "update".to_string(),
                (m, _) => format!("unmapped-{m}"),
            };
            found.entry(kind.to_string()).or_default().insert(code);
        }
    }
    found
        .into_iter()
        .map(|(kind, codes)| {
            let mut codes: Vec<String> = codes.into_iter().collect();
            codes.sort_by_key(|c| ORDER.iter().position(|o| o == c).unwrap_or(ORDER.len()));
            (kind, codes)
        })
        .collect()
}

/// The operations the mounted routes give each resource type (`POST /Type/$name`), as the statement's `operation`
/// entries, each pointing at FHIR's own definition (ID-6).
fn mounted_operations() -> std::collections::BTreeMap<String, Vec<serde_json::Value>> {
    let mut found: std::collections::BTreeMap<String, Vec<serde_json::Value>> =
        std::collections::BTreeMap::new();
    for handler in routes().handlers {
        let parts: Vec<&str> = handler.uri.trim_matches('/').split('/').collect();
        if let [kind, op] = parts.as_slice()
            && let Some(name) = op.strip_prefix('$')
        {
            found
                .entry((*kind).to_string())
                .or_default()
                .push(serde_json::json!({
                    "name": name,
                    "definition": format!("http://hl7.org/fhir/OperationDefinition/{kind}-{name}"),
                }));
        }
    }
    found
}

/// What the statement says about a resource besides its interactions, which come from the routes:
/// versioning, documentation and search parameters. The types in `NOTED_TYPES` (a test's list of
/// what `resource_notes` has a case for) are those with something to say; a mounted type missing
/// from it is still stated, with only its interactions.
#[cfg(test)]
const NOTED_TYPES: [&str; 7] = [
    "Patient",
    "AllergyIntolerance",
    "Condition",
    "Observation",
    "Flag",
    "Device",
    "AuditEvent",
];

fn resource_notes(kind: &str) -> serde_json::Value {
    match kind {
        "Patient" => serde_json::json!({
            "documentation": "$match (POST, a Parameters with resource, onlyCertainMatches and count) answers up to 20 stored patients the supplied one may be, strongest first, each with search.score and the match-grade extension: certain only where the matcher would allow an automatic link, which this server never makes, otherwise possible. It links nothing; patients whose refusal of disclosure hides them are left out. A search answers a page of up to 50 (_count asks for fewer; more is held to 50; _count=0 is not supported), filled past patients whose refusal of disclosure hides them from the caller. When more may follow, Bundle.link next carries a cursor that holds only for the same caller and purpose of use; total is given only for a whole list on one page.",
            "versioning": "versioned",
            "updateCreate": false,
            "conditionalCreate": false,
            // A read never answers 304: the tag is the version, and the answer says more (H-105).
            "conditionalRead": "not-supported",
            "searchParam": [
                { "name": "family", "type": "string" },
                { "name": "birthdate", "type": "date", "documentation": "YYYY, YYYY-MM or YYYY-MM-DD, with no prefix but eq: finds the birth dates within it. A patient whose record holds only a year or a month is not found by a day in it: ask for the year too" },
                { "name": "identifier", "type": "token" },
            ],
        }),
        "AllergyIntolerance" => serde_json::json!({
            "documentation": "Search by patient only; read-only. Allergies entered in error are not returned, unless verification-status=entered-in-error asks for those alone: each then says only that it is withdrawn. A result with no allergy in it is never a statement that there are none: it carries an OperationOutcome saying so, unless a clinician has stated no known allergies. verificationStatus and type are not recorded, so are not returned.",
            "searchParam": [
                { "name": "patient", "type": "reference", "documentation": "required" },
                { "name": "verification-status", "type": "token", "documentation": "entered-in-error only" },
            ],
        }),
        "Condition" => serde_json::json!({
            "documentation": "The problem list; read by id, and search by patient only; read-only. verificationStatus is always given: a problem that is unconfirmed, provisional, differential or refuted is returned, and is not a diagnosis. Problems entered in error are not returned, unless verification-status=entered-in-error asks for those alone: each then says only that it is withdrawn, as a read of one by its id does. A recorded code is not returned, and a note says so. A recorded cause is the condition-dueTo extension, or a note where it is not on the list returned. A result with no problem in it, or that may not be the whole list, carries an OperationOutcome saying so: it is never a statement that there are none.",
            "searchParam": [
                { "name": "patient", "type": "reference", "documentation": "required" },
                { "name": "verification-status", "type": "token", "documentation": "entered-in-error only" },
            ],
        }),
        "Observation" => serde_json::json!({
            "documentation": "Vital signs only; search by patient only; read-only. Observations entered in error are not returned, unless status=entered-in-error asks for those alone: each then says only that it is withdrawn. A result with no observation is never a normal reading: it carries an OperationOutcome saying so. The critical range is not returned, and a flag the service could not compute is no interpretation, never normal.",
            "searchParam": [
                { "name": "patient", "type": "reference", "documentation": "required" },
                { "name": "status", "type": "token", "documentation": "entered-in-error only" },
            ],
        }),
        "Flag" => serde_json::json!({
            "documentation": "Reasonable adjustments and communication needs; search by patient only; read-only. Codes are this project's own. Ended needs are returned as inactive. A result with none in it carries a warning that this does not mean the person has none.",
            "searchParam": [
                { "name": "patient", "type": "reference", "documentation": "required" },
            ],
        }),
        "Device" => serde_json::json!({
            "documentation": "Implants; read by id, or search by patient; read-only. A read is decided and audited as a read of the patient's list. An implant in place is active, one removed inactive, one entered in error entered-in-error. MRI safety is in safety with this project's own code, as recorded, never inferred; the site and the days in and out are a note. A result with none in it carries a warning that this does not mean the patient has none.",
            "searchParam": [
                { "name": "patient", "type": "reference", "documentation": "required" },
            ],
        }),
        "AuditEvent" => serde_json::json!({
            "documentation": "Auditor role only. Every search is itself audited.",
            "searchParam": [
                { "name": "agent", "type": "token", "documentation": "the token subject, exactly" },
                { "name": "patient", "type": "reference" },
                { "name": "action", "type": "token" },
                { "name": "outcome", "type": "token" },
                { "name": "date", "type": "date", "documentation": "ge, gt, le and lt prefixes; no bare or eq dates" },
            ],
        }),
        _ => serde_json::json!({}),
    }
}

/// The day the R4 statement last changed, which FHIR calls its `date`. A test holds it to the statement's content.
const STATEMENT_DATE: &str = "2026-12-24";

/// A digest of a statement without its date and the software's version, so that a test can tell that it changed.
#[cfg(test)]
pub(super) fn statement_digest(statement: &serde_json::Value) -> String {
    use sha2::{Digest, Sha256};
    let mut rest = statement.clone();
    let fields = rest.as_object_mut().unwrap();
    fields.remove("date").unwrap();
    fields.remove("software").unwrap();
    Sha256::digest(rest.to_string())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What this server does, as a FHIR `CapabilityStatement`. The resource types and their
/// interactions are generated from the mounted routes; the notes on each are written by hand.
fn capability() -> serde_json::Value {
    let operations = mounted_operations();
    let resources: Vec<serde_json::Value> = interactions_of(routes())
        .into_iter()
        .map(|(kind, codes)| {
            let mut resource = resource_notes(&kind);
            crate::json::set(&mut resource, "type", serde_json::json!(kind));
            if let Some(ops) = operations.get(&kind) {
                crate::json::set(&mut resource, "operation", serde_json::json!(ops));
            }
            crate::json::set(
                &mut resource,
                "interaction",
                codes
                    .iter()
                    .map(|c| serde_json::json!({ "code": c }))
                    .collect(),
            );
            resource
        })
        .collect();
    let mut statement = serde_json::json!({
        "resourceType": "CapabilityStatement",
        "status": "draft",
        "experimental": true,
        "date": STATEMENT_DATE,
        "kind": "instance",
        "software": { "name": "electronic-patient-record", "version": env!("CARGO_PKG_VERSION") },
        "fhirVersion": crate::standards::FHIR_VERSION,
        "format": ["json"],
        "description": format!("NOT FOR CLINICAL USE. Patient identity (read, search-type, create and update with If-Match, and $match), allergies, vital signs and needs (search by patient, read-only), problems and implants (read, and search by patient, read-only) and audit events (search-type). No history, delete or conditional create. {}", crate::standards::targets_sentence()),
        "rest": [{ "mode": "server", "resource": resources }],
    });
    // A guide is listed only once claimed (OM-15); FHIR JSON allows no empty array.
    let guides = crate::standards::claimed_guides();
    if !guides.is_empty() {
        crate::json::set(
            &mut statement,
            "implementationGuide",
            serde_json::json!(guides),
        );
    }
    statement
}

async fn metadata() -> Response {
    fhir(StatusCode::OK, &capability(), None)
}

/// Routes under `/fhir/R4`.
#[must_use]
pub fn routes() -> Routes {
    let r4 = |handler: MethodRouter<AppContext>| handler.layer(from_fn(r4_only));
    Routes::new()
        .prefix("fhir/R4")
        .add("/metadata", r4(get(metadata)))
        .add("/Patient", r4(get(search_patients)))
        .add("/Patient", r4(post(create_patient)))
        .add("/Patient/{id}", r4(get(read_patient)))
        .add("/Patient/{id}", r4(put(update_patient)))
        .add("/Patient/$match", r4(post(match_patient)))
        .add("/AllergyIntolerance", r4(get(search_allergies)))
        .add("/Condition", r4(get(search_conditions)))
        .add("/Condition/{id}", r4(get(read_condition)))
        .add("/Observation", r4(get(search_observations)))
        .add("/Flag", r4(get(search_flags)))
        .add("/Device", r4(get(search_devices)))
        .add("/Device/{id}", r4(get(read_device)))
        .add("/AuditEvent", r4(get(search_audit_events)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use electronic_patient_record_matcher::{HumanName, Patient};

    fn stored(id: &str, family: &str) -> Stored {
        Stored {
            drill: false,
            id: id.into(),
            version: 3,
            author: "a".into(),
            patient: Patient {
                id: Some(id.into()),
                names: vec![HumanName {
                    family: Some(family.into()),
                    given: vec!["Ann".into()],
                }],
                birth_date: Some("1980-03-14".into()),
                ..Default::default()
            },
        }
    }

    /// A response's status and JSON body.
    async fn read_back(response: Response) -> (StatusCode, serde_json::Value) {
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 4 << 20)
            .await
            .unwrap_or_default();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    async fn body_of(r: Response) -> serde_json::Value {
        read_back(r).await.1
    }

    fn allergy_body(summary: serde_json::Value, status: &str) -> serde_json::Value {
        serde_json::json!({
            "allergies": [{
                "id": "22222222-2222-4222-8222-222222222222",
                "patient_id": "11111111-1111-4111-8111-111111111111",
                "version": 1, "author": "a", "recorded_at": "2026-10-21T09:30:00.000000Z",
                "allergy": { "substance": "Penicillin", "status": status },
            }],
            "summary": summary,
        })
    }

    fn kinds(b: &serde_json::Value) -> Vec<(String, String)> {
        b["entry"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["resource"]["resourceType"].as_str().unwrap().to_string(),
                    e["search"]["mode"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn a_problem_search_says_when_it_is_empty_or_not_whole_and_never_shows_a_mistake_unasked() {
        use crate::entries_store::Stored as Entry;
        use crate::masking::Completeness;
        let entry = |id: &str, status: &str| {
            Entry {
            id: id.into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "2026-12-18T09:00:00.000000Z".into(),
            reason: None,
            labels: Vec::new(),
            record: serde_json::from_value(
                serde_json::json!({ "title": "angina", "certainty": "confirmed", "status": status }),
            )
            .unwrap(),
        }
        };
        let bundle = |entries, completeness, retracted| {
            let list = Problems {
                entries,
                completeness,
                summary: serde_json::Value::Null,
            };
            condition_bundle("p", &list, retracted).unwrap()
        };
        let shape = |b: &serde_json::Value| -> Vec<String> {
            kinds(b).into_iter().map(|(_, mode)| mode).collect()
        };
        let one = bundle(vec![entry("a", "active")], Completeness::Whole, false);
        assert_eq!(shape(&one), ["match"]);
        // Nothing, or nothing but a mistake: a warning, and not the mistake.
        for entries in [vec![], vec![entry("a", "entered-in-error")]] {
            let b = bundle(entries, Completeness::Whole, false);
            assert_eq!(shape(&b), ["outcome"]);
            assert!(b.to_string().contains("does not mean the patient has none"));
        }
        // Not whole, or the reader is not told: said beside what there is, and beside "none recorded".
        for (c, words) in [
            (Completeness::Partial { withheld: 2 }, "2 more withheld"),
            (Completeness::Unstated, "may not be the whole list"),
        ] {
            let b = bundle(vec![entry("a", "active")], c, false);
            assert_eq!(shape(&b), ["match", "outcome"]);
            assert!(b.to_string().contains(words), "{b}");
            assert_eq!(shape(&bundle(vec![], c, false)), ["outcome", "outcome"]);
            // Asked for what was withdrawn, a reader is told too: a withheld mistake is not in it.
            assert!(bundle(vec![], c, true).to_string().contains(words));
        }
        let b = bundle(
            vec![entry("a", "active"), entry("b", "entered-in-error")],
            Completeness::Whole,
            true,
        );
        assert_eq!(shape(&b), ["match", "outcome"]);
        assert_eq!(b["entry"][0]["resource"]["id"], "b");
        assert!(!b.to_string().contains("angina"), "{b}");
    }

    fn observation(status: crate::observations_store::Status) -> StoredObservation {
        use crate::observations_store::ObservationRecord;
        StoredObservation {
            id: "o1".into(),
            patient_id: "P1".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "2026-10-26T09:31:00Z".into(),
            site_zone: "Europe/London".into(),
            record: ObservationRecord {
                reassesses: None,
                code: "8867-4".into(),
                value: Some(71.0),
                unit: Some("/min".into()),
                absent_reason: None,
                range: None,
                critical: None,
                effective_at: "2026-10-26T09:30:00Z".into(),
                status,
            },
            flag: None,
        }
    }

    #[test]
    fn an_empty_device_search_warns_that_none_recorded_is_not_none() {
        let b = device_bundle("P1", &[]).unwrap();
        assert_eq!(b["entry"][0]["search"]["mode"], "outcome");
        assert!(
            b["entry"][0]["resource"]["issue"][0]["diagnostics"]
                .as_str()
                .unwrap()
                .contains("does not mean the patient has none")
        );
    }

    #[test]
    fn the_capability_statement_claims_only_what_the_standards_table_claims() {
        let c = capability();
        assert_eq!(c["fhirVersion"], crate::standards::FHIR_VERSION);
        // Nothing is claimed, so the field is absent (FHIR JSON allows no empty array).
        assert!(crate::standards::claimed_guides().is_empty());
        assert!(c.get("implementationGuide").is_none());

        assert!(
            c["description"]
                .as_str()
                .unwrap()
                .contains(&crate::standards::targets_sentence())
        );
    }

    #[test]
    fn a_standing_vital_sign_is_a_match_and_an_empty_list_is_a_warning_not_a_normal_reading() {
        use crate::observations_store::Status;
        let b =
            observation_bundle("P1", &[observation(Status::Final)], &Default::default()).unwrap();
        assert_eq!(
            kinds(&b),
            vec![("Observation".to_string(), "match".to_string())]
        );
        // Nothing, or only entries in error: a warning, never an empty (normal-looking) result.
        for list in [vec![], vec![observation(Status::EnteredInError)]] {
            let b = observation_bundle("P1", &list, &Default::default()).unwrap();
            assert_eq!(
                kinds(&b),
                vec![("OperationOutcome".to_string(), "outcome".to_string())]
            );
            assert!(b.to_string().contains("does not mean"));
        }
    }

    #[test]
    fn what_was_entered_in_error_is_sent_alone_and_never_reads_as_the_list() {
        use crate::observations_store::Status;
        let all = [
            observation(Status::Final),
            observation(Status::EnteredInError),
        ];
        let b = retracted_observations("P1", &all).unwrap();
        let outcome = ("OperationOutcome".to_string(), "outcome".to_string());
        assert_eq!(
            kinds(&b),
            vec![
                ("Observation".to_string(), "match".to_string()),
                outcome.clone()
            ]
        );
        let sent = &b["entry"][0]["resource"];
        assert_eq!(sent["status"], "entered-in-error");
        assert!(
            sent.get("valueQuantity").is_none() && sent.get("effectiveDateTime").is_none(),
            "{sent}"
        );
        assert_eq!(
            sent["code"],
            serde_json::json!({ "text": "Entered in error" })
        );
        for (nothing, kind) in [
            (retracted_observations("P1", &all[..1]).unwrap(), "vital"),
            (retracted_allergies("P1", &[]).unwrap(), "allergies"),
        ] {
            assert_eq!(kinds(&nothing), vec![outcome.clone()]);
            assert!(nothing.to_string().contains(kind));
            assert!(nothing.to_string().contains("says nothing about"));
        }
    }

    #[test]
    fn an_active_allergy_is_a_match_and_needs_no_warning() {
        let body = allergy_body(
            serde_json::json!({ "state": "active", "items": [] }),
            "active",
        );
        let b = allergy_bundle("P1", &body).unwrap();
        assert_eq!(b["type"], "searchset");
        assert_eq!(
            kinds(&b),
            vec![("AllergyIntolerance".to_string(), "match".to_string())]
        );
    }

    #[test]
    fn an_empty_or_inactive_list_is_never_a_statement_of_none() {
        for summary in [
            serde_json::json!({ "state": "not-recorded" }),
            serde_json::json!({ "state": "none-active", "inactive": 1 }),
        ] {
            let mut body = allergy_body(summary, "inactive");
            if body["summary"]["state"] == "not-recorded" {
                body["allergies"] = serde_json::json!([]);
            }
            let b = allergy_bundle("P1", &body).unwrap();
            let last = b["entry"].as_array().unwrap().last().unwrap().clone();
            assert_eq!(last["search"]["mode"], "outcome", "{b}");
            let said = last["resource"]["issue"][0]["diagnostics"]
                .as_str()
                .unwrap();
            assert!(said.contains("does not mean"), "{said}");
        }
    }

    #[test]
    fn only_a_standing_statement_becomes_no_known_allergies() {
        let body = serde_json::json!({
            "allergies": [],
            "summary": { "state": "no-known", "asserted_at": "2026-10-21T09:30:00Z", "asserted_by": "x" },
            "statement": { "version": 2 },
        });
        let b = allergy_bundle("P1", &body).unwrap();
        let e = &b["entry"][0]["resource"];
        assert_eq!(e["code"]["coding"][0]["code"], "716186003");
        assert_eq!(e["meta"]["versionId"], "2");
        assert_eq!(kinds(&b).len(), 1);
    }

    #[test]
    fn an_allergy_entered_in_error_is_not_exported() {
        let body = allergy_body(
            serde_json::json!({ "state": "not-recorded" }),
            "entered-in-error",
        );
        let b = allergy_bundle("P1", &body).unwrap();
        assert!(
            kinds(&b).iter().all(|(t, _)| t != "AllergyIntolerance"),
            "{b}"
        );
    }

    #[test]
    fn the_json_handlers_own_answer_round_trips_into_the_bundle() {
        use crate::allergies::{
            AllergyRecord, Criticality, Status, StoredAllergy, Summary, SummaryItem,
        };
        let stored = StoredAllergy {
            id: "22222222-2222-4222-8222-222222222222".into(),
            patient_id: "11111111-1111-4111-8111-111111111111".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "2026-10-21T09:30:00.000000Z".into(),
            allergy: AllergyRecord {
                substance: "Peanut".into(),
                coding: None,
                category: None,
                criticality: Some(Criticality::High),
                reaction: None,
                onset: None,
                status: Status::Active,
                late_entry: None,
            },
        };
        let summary = Summary::Active {
            items: vec![SummaryItem {
                substance: "Peanut".into(),
                criticality: Some(Criticality::High),
            }],
        };
        // Exactly what `allergies::list` puts in its answer.
        let body =
            serde_json::json!({ "allergies": [stored], "statement": null, "summary": summary });
        let b = allergy_bundle("P1", &body).unwrap();
        assert_eq!(b["entry"][0]["resource"]["criticality"], "high");
    }

    #[tokio::test]
    async fn a_patient_response_is_fhir_json_with_a_weak_etag_for_its_version() {
        let json = patient_json(&stored("11111111-1111-4111-8111-111111111111", "Smith")).unwrap();
        let r = fhir(StatusCode::OK, &json, Some(3));
        assert_eq!(r.headers()[header::CONTENT_TYPE], FHIR_JSON);
        assert_eq!(r.headers()[header::ETAG], "W/\"3\"");
        let b = body_of(r).await;
        assert_eq!(b["resourceType"], "Patient");
        assert_eq!(b["meta"]["versionId"], "3");
    }

    #[test]
    fn search_parameters_map_and_a_date_prefix_is_refused() {
        let p = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect()
        };
        let s = search_from(&p(&[
            ("family", "Smi"),
            ("birthdate", "1980-03-14"),
            ("identifier", "urn:x|1"),
            ("_count", "5"),
        ]))
        .unwrap();
        assert_eq!(s.family.as_deref(), Some("Smi"));
        assert_eq!(s.birth_date.as_deref(), Some("1980-03-14"));
        assert_eq!(s.identifier.as_deref(), Some("urn:x|1"));
        assert_eq!(
            search_from(&p(&[("birthdate", "eq1980")]))
                .unwrap()
                .birth_date
                .as_deref(),
            Some("1980")
        );
        for prefix in ["ge", "le", "gt", "lt", "ne", "sa", "eb", "ap"] {
            assert!(
                search_from(&p(&[("birthdate", &format!("{prefix}1980-01-01"))])).is_err(),
                "{prefix}"
            );
        }
    }

    #[test]
    fn count_is_the_pages_limit_held_to_the_search_limit() {
        let read = |s: &str| with_count(&s.parse().unwrap()).map(|u| u.to_string());
        assert_eq!(
            read("/fhir/R4/Patient?family=S").unwrap(),
            "/fhir/R4/Patient?family=S"
        );
        assert_eq!(read("/fhir/R4/Patient").unwrap(), "/fhir/R4/Patient");
        assert_eq!(
            read("/fhir/R4/Patient?family=S&_count=10").unwrap(),
            "/fhir/R4/Patient?family=S&limit=10"
        );
        assert_eq!(
            read("/fhir/R4/Patient?_count=500&family=S").unwrap(),
            "/fhir/R4/Patient?limit=50&family=S"
        );
        assert_eq!(
            read("/fhir/R4/Patient?%5Fcount=%31%30&family=A%2BB&cursor=a%3Db").unwrap(),
            "/fhir/R4/Patient?limit=10&family=A%2BB&cursor=a%3Db"
        );
        for bad in [
            "/fhir/R4/Patient?_count=1&%5fcount=2",
            "/fhir/R4/Patient?%5Fcount=1&_count=2",
            "/fhir/R4/Patient?%5Fcount=1&%5fcount=2",
            "/fhir/R4/Patient?_count=2&l%69mit=1",
            "/fhir/R4/Patient?%5Fcount=0",
            "/fhir/R4/Patient?family=S&_count=0",
            "/fhir/R4/Patient?family=S&_count=ten",
            "/fhir/R4/Patient?family=S&_count=-1",
            "/fhir/R4/Patient?family=S&_count=5&limit=5",
            "/fhir/R4/Patient?family=S&_count=5&_count=6",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_bundle_counts_only_when_it_may_be_complete() {
        let found = vec![stored("11111111-1111-4111-8111-111111111111", "Smith")];
        let b = bundle(&found, None, true, &HashMap::new()).unwrap();
        assert_eq!(b["type"], "searchset");
        assert_eq!(b["total"], 1);
        assert_eq!(b["entry"][0]["resource"]["resourceType"], "Patient");
        assert_eq!(
            b["entry"][0]["fullUrl"],
            "/fhir/R4/Patient/11111111-1111-4111-8111-111111111111"
        );
        // More may follow: a next link, and no total.
        let more = bundle(
            &found,
            Some("/fhir/R4/Patient?family=S&cursor=c1"),
            true,
            &HashMap::new(),
        )
        .unwrap();
        assert!(more.get("total").is_none(), "more may follow");
        assert_eq!(more["link"][0]["relation"], "next");
        assert_eq!(
            more["link"][0]["url"],
            "/fhir/R4/Patient?family=S&cursor=c1"
        );
        // A later page does not know the total either.
        assert!(
            bundle(&found, None, false, &HashMap::new())
                .unwrap()
                .get("total")
                .is_none(),
            "a later page does not know the total"
        );
        // Only a path under /fhir/ is a next URL.
        let link = |s: &str| axum::http::HeaderValue::from_str(s).unwrap();
        assert_eq!(
            next_url(&link("</fhir/R4/Patient?cursor=c1>; rel=\"next\"")).as_deref(),
            Some("/fhir/R4/Patient?cursor=c1")
        );
        assert_eq!(
            next_url(&link("</api/patients?cursor=c1>; rel=\"next\"")),
            None
        );
        assert_eq!(next_url(&link("nonsense")), None);
    }

    #[tokio::test]
    async fn errors_become_operation_outcomes_and_never_carry_the_candidates() {
        let dup = ApiError::conflict("possible duplicate").with(
            "candidates",
            serde_json::json!([{"existing": {"patient": {"names": [{"family": "Secret"}]}}}]),
        );
        let r = error_outcome(&dup.problem(), false);
        assert_eq!(r.status(), StatusCode::CONFLICT);
        let b = body_of(r).await;
        assert_eq!(b["resourceType"], "OperationOutcome");
        assert_eq!(b["issue"][0]["code"], "duplicate");
        assert!(!b.to_string().contains("Secret"));

        let stale = ApiError::conflict("version conflict").with("current_version", 4);
        let r = error_outcome(&stale.problem(), true);
        assert_eq!(r.status(), StatusCode::PRECONDITION_FAILED);
        assert!(
            body_of(r).await["issue"][0]["diagnostics"]
                .as_str()
                .unwrap()
                .contains('4')
        );

        let bad = ApiError::invalid(vec![
            "family name is required".into(),
            "birth date is not a date".into(),
        ]);
        let b = body_of(error_outcome(&bad.problem(), false)).await;
        assert!(
            b["issue"][0]["diagnostics"]
                .as_str()
                .unwrap()
                .contains("family name is required; birth date")
        );

        let wording = ApiError::bad_request("the date cannot be read");
        let b = body_of(error_outcome(&wording.problem(), false)).await;
        assert_eq!(b["issue"][0]["diagnostics"], "the date cannot be read");

        let forbidden = error_outcome(&ApiError::forbidden().problem(), false);
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
        let failed = ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "db password is hunter2");
        let b = body_of(error_outcome(&failed.problem(), false)).await;
        assert_eq!(b["issue"][0]["diagnostics"], "internal error");
    }

    #[test]
    fn if_match_is_required_and_read_as_a_version() {
        let with = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::IF_MATCH, HeaderValue::from_str(v).unwrap());
            h
        };
        assert_eq!(if_match_version(&with("W/\"2\"")).ok(), Some(2));
        assert_eq!(if_match_version(&with("\"7\"")).ok(), Some(7));
        assert_eq!(
            if_match_version(&HeaderMap::new())
                .err()
                .map(|r| r.status()),
            Some(StatusCode::PRECONDITION_REQUIRED)
        );
        assert_eq!(
            if_match_version(&with("W/\"x\"")).err().map(|r| r.status()),
            Some(StatusCode::BAD_REQUEST)
        );
    }

    #[test]
    fn a_patient_body_with_an_unstorable_element_or_a_different_id_is_refused() {
        let ok = r#"{"resourceType":"Patient","text":{"status":"generated","div":"<div/>"},"name":[{"family":"Smith","given":["Ann"]}],"birthDate":"1980-03-14"}"#;
        assert!(
            patient_from(ok, None, None, Some(false)).is_ok(),
            "narrative text is not data"
        );
        let extra = r#"{"resourceType":"Patient","maritalStatus":{"text":"M"},"name":[{"family":"Smith"}]}"#;
        let r = patient_from(extra, None, None, Some(false)).err().unwrap();
        assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
        // A write cannot report a death: that has an author and a reason (BV-2). It can only send back
        // what this server sent, and only if that is still what the record says.
        let back = ("deceasedBoolean", serde_json::json!(true));
        let sent =
            r#"{"resourceType":"Patient","deceasedBoolean":true,"name":[{"family":"Smith"}]}"#;
        assert!(patient_from(sent, None, Some(&back), Some(false)).is_ok());
        let later = ("deceasedDateTime", serde_json::json!("2026-11-04"));
        assert!(patient_from(sent, None, Some(&later), Some(false)).is_err());
        for death in [
            r#""deceasedBoolean":true"#,
            r#""deceasedDateTime":"2026-11-04""#,
        ] {
            let body =
                format!(r#"{{"resourceType":"Patient",{death},"name":[{{"family":"Smith"}}]}}"#);
            let r = patient_from(&body, None, None, Some(false)).err().unwrap();
            assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }
        let other = r#"{"resourceType":"Patient","id":"22222222-2222-4222-8222-222222222222","name":[{"family":"Smith"}]}"#;
        assert_eq!(
            patient_from(
                other,
                Some("11111111-1111-4111-8111-111111111111"),
                None,
                Some(false)
            )
            .err()
            .map(|r| r.status()),
            Some(StatusCode::BAD_REQUEST)
        );
        assert!(
            patient_from(
                other,
                Some("22222222-2222-4222-8222-222222222222"),
                None,
                Some(false)
            )
            .is_ok()
        );
        assert!(patient_from("not json", None, None, Some(false)).is_err());
    }

    #[test]
    fn the_capability_statement_parses_as_fhir_r4() {
        let resource: Result<fhir::r4::resources::Resource, _> =
            serde_json::from_value(capability());
        assert!(resource.is_ok(), "{:?}", resource.err());
    }

    /// IO-1: the mounted routes and the CapabilityStatement say the same thing. A route added
    /// without a statement entry, or an entry without a route, fails here.
    #[test]
    fn the_capability_statement_lists_exactly_the_mounted_routes() {
        use std::collections::BTreeSet;
        let mounted: BTreeSet<String> = routes()
            .handlers
            .iter()
            .flat_map(|h| h.methods().into_iter().map(|m| format!("{m} {}", h.uri)))
            .collect();
        let mut stated: BTreeSet<String> = BTreeSet::from(["GET /metadata".to_string()]);
        let cap = capability();
        for r in cap["rest"][0]["resource"].as_array().unwrap() {
            let t = r["type"].as_str().unwrap();
            for i in r["interaction"].as_array().unwrap() {
                stated.insert(match i["code"].as_str().unwrap() {
                    "read" => format!("GET /{t}/{{id}}"),
                    "search-type" => format!("GET /{t}"),
                    "create" => format!("POST /{t}"),
                    "update" => format!("PUT /{t}/{{id}}"),
                    other => format!("UNMAPPED {other} {t}"),
                });
            }
            // An operation (ID-6) is stated by name and is a POST to `/Type/$name`.
            for o in r["operation"].as_array().into_iter().flatten() {
                stated.insert(format!("POST /{t}/${}", o["name"].as_str().unwrap()));
            }
        }
        assert_eq!(mounted, stated);
    }

    /// IO-1, third slice: the statement is generated from the routes, and its hand-written notes
    /// are not stale or missing.
    #[test]
    fn the_capability_notes_name_exactly_the_mounted_types_that_have_any() {
        let mounted = interactions_of(routes());
        for kind in NOTED_TYPES {
            assert!(
                mounted.contains_key(kind),
                "notes for {kind}, which is not mounted"
            );
        }
        for (kind, codes) in &mounted {
            if codes.iter().any(|c| c == "search-type") {
                assert!(
                    NOTED_TYPES.contains(&kind.as_str()),
                    "{kind} is searchable but its search parameters are not described"
                );
            }
            assert!(
                codes.iter().all(|c| !c.starts_with("unmapped")),
                "{kind}: {codes:?}"
            );
        }
        assert!(routes().handlers.iter().any(|h| h.uri == "/metadata"));
        // FHIR's own order, whatever order the routes are mounted in.
        assert_eq!(
            mounted["Patient"],
            ["read", "search-type", "create", "update"]
        );
    }

    /// IO-1: a client may keep a statement by its date, so a changed statement has a new one.
    #[test]
    fn the_capability_statements_date_is_the_day_it_last_changed() {
        let c = capability();
        assert_eq!(
            (c["date"].as_str().unwrap(), statement_digest(&c).as_str()),
            ("2026-12-24", "2425f1ed57491f75"),
            "the statement changed: set STATEMENT_DATE to today, and both values here"
        );
        let mut other = c.clone();
        other["software"]["version"] = "9.9.9".into();
        assert_eq!(statement_digest(&other), statement_digest(&c));
        other["status"] = "active".into();
        assert_ne!(statement_digest(&other), statement_digest(&c));
    }

    /// ID-6: `$match` is stated as an operation of Patient, not as an interaction, and the grades are FHIR's.
    #[test]
    fn match_is_stated_as_an_operation_and_its_parameters_are_read_strictly() {
        let cap = capability();
        let patient = cap["rest"][0]["resource"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["type"] == "Patient")
            .unwrap();
        assert_eq!(
            patient["operation"],
            serde_json::json!([{ "name": "match", "definition": "http://hl7.org/fhir/OperationDefinition/Patient-match" }])
        );
        use crate::interop::fhir_patient::match_grade;
        use electronic_patient_record_matcher::Decision;
        assert_eq!(match_grade(Decision::AutoLink), "certain");
        assert_eq!(match_grade(Decision::Review), "possible");
        let p = serde_json::json!({ "resourceType": "Patient" });
        let ok = match_parameters(
            &serde_json::json!({ "resourceType": "Parameters", "parameter": [
                { "name": "resource", "resource": p },
                { "name": "count", "valueInteger": 500 },
            ]}),
        )
        .unwrap();
        assert_eq!(
            (ok.1, ok.2),
            (false, patients::MATCH_LIMIT),
            "count is held to the limit"
        );
        let twice = match_parameters(
            &serde_json::json!({ "resourceType": "Parameters", "parameter": [
                { "name": "resource", "resource": p }, { "name": "resource", "resource": p },
            ]}),
        );
        assert!(twice.unwrap_err().contains("more than once"));
        let not_patient = match_parameters(
            &serde_json::json!({ "resourceType": "Parameters", "parameter": [
                { "name": "resource", "resource": { "resourceType": "Practitioner" } },
            ]}),
        );
        assert!(not_patient.unwrap_err().contains("must be a Patient"));
    }

    /// IO-1, second slice: the search parameters the statement lists are the ones the code reads.
    #[test]
    fn the_capability_statement_lists_the_search_parameters_the_code_reads() {
        use std::collections::BTreeSet;
        let cap = capability();
        let stated = |t: &str| -> BTreeSet<String> {
            cap["rest"][0]["resource"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["type"] == t)
                .unwrap()["searchParam"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["name"].as_str().unwrap().to_string())
                .collect()
        };
        let set =
            |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| (*n).into()).collect() };
        let one = |k: &str, v: &str| HashMap::from([(k.to_string(), v.to_string())]);

        // Patient: each stated parameter changes the search; an unstated one changes nothing.
        let patient = set(&["family", "birthdate", "identifier"]);
        assert_eq!(stated("Patient"), patient);
        for name in &patient {
            let s = search_from(&one(name, "1980")).unwrap();
            assert!(
                s.family.is_some() || s.birth_date.is_some() || s.identifier.is_some(),
                "{name} is stated but not read"
            );
        }
        for name in [
            "gender",
            "name",
            "_id",
            "address",
            "phone",
            "active",
            "_lastUpdated",
        ] {
            assert!(
                search_from(&one(name, "x")).is_err(),
                "{name} is accepted but not stated"
            );
        }
        assert!(search_from(&one("_count", "5")).is_ok());

        // AllergyIntolerance and Observation: the patient, and those entered in error (AG-3), which is the only value.
        for (kind, name) in [
            ("AllergyIntolerance", "verification-status"),
            ("Condition", "verification-status"),
            ("Observation", "status"),
        ] {
            assert_eq!(stated(kind), set(&["patient", name]));
            let wants = |v: &str| wants_retracted(&one(name, v), name, "http://x/y");
            assert_eq!(wants_retracted(&HashMap::new(), name, "x"), Ok(false));
            assert_eq!(wants("entered-in-error"), Ok(true));
            assert_eq!(wants("http://x/y|entered-in-error"), Ok(true));
            for other in [
                "",
                "confirmed",
                "final",
                "confirmed,entered-in-error",
                "http://z|entered-in-error",
                "|entered-in-error",
                "Entered-in-error",
            ] {
                assert!(wants(other).is_err(), "{name}={other}");
            }
        }
        assert_eq!(stated("Flag"), set(&["patient"]));
        assert_eq!(stated("Device"), set(&["patient"]));

        // AuditEvent: each stated parameter is accepted; common FHIR ones that are not stated are refused.
        let audit = [
            ("agent", "x"),
            ("patient", "Patient/a"),
            ("action", "R"),
            ("outcome", "4"),
            ("date", "ge2026-10-01"),
        ];
        assert_eq!(
            stated("AuditEvent"),
            audit
                .iter()
                .map(|(k, _)| (*k).into())
                .collect::<BTreeSet<String>>()
        );
        for (k, v) in audit {
            assert!(
                audit_query_from(&[(k.to_string(), v.to_string())]).is_ok(),
                "{k} is stated but refused"
            );
        }
        for name in [
            "_id",
            "type",
            "subtype",
            "entity",
            "source",
            "site",
            "address",
            "policy",
            "_lastUpdated",
        ] {
            assert!(
                audit_query_from(&[(name.to_string(), "x".to_string())]).is_err(),
                "{name} is accepted but not stated"
            );
        }
    }

    #[test]
    fn an_unknown_search_parameter_is_refused_and_result_shaping_ones_are_not() {
        let q = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect()
        };
        assert!(
            refuse_unknown(
                &q(&[("patient", "p"), ("_count", "5"), ("_format", "json")]),
                &["patient"]
            )
            .is_ok()
        );
        let e = refuse_unknown(&q(&[("patient", "p"), ("category", "food")]), &["patient"])
            .unwrap_err();
        assert!(e.contains("category"), "{e}");
    }

    #[test]
    fn audit_search_parameters_map_and_unsupported_date_prefixes_are_refused() {
        let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
            v.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
        };
        let q = audit_query_from(&pairs(&[
            ("agent", "sub-1"),
            ("patient", "Patient/abc"),
            ("action", "R"),
            ("outcome", "4"),
            ("date", "ge2026-10-01"),
            ("date", "lt2026-11-01"),
            ("_before", "90"),
            ("_count", "5"),
        ]))
        .unwrap();
        assert_eq!(q.agent.as_deref(), Some("sub-1"));
        assert_eq!(q.patient.as_deref(), Some("abc"));
        assert_eq!((q.action.as_deref(), q.outcome), (Some("R"), Some(4)));
        assert_eq!(q.from.as_deref(), Some("2026-10-01"));
        assert_eq!(q.to.as_deref(), Some("2026-11-01"));
        assert_eq!(q.before, Some(90));
        for key in ["patient", "agent", "date"] {
            assert!(
                audit_query_from(&pairs(&[(key, "ge2026-10-01"), (key, "ge2026-10-02")])).is_err()
            );
        }
        let both = audit_query_from(&pairs(&[
            ("date", "gt2026-10-01"),
            ("date", "le2026-10-31"),
        ]))
        .unwrap();
        assert_eq!(both.after.as_deref(), Some("2026-10-01"));
        assert_eq!(both.through.as_deref(), Some("2026-10-31"));
        for bad in [
            ("date", "eq2026-10-01"),
            ("date", "2026-10-01"),
            ("outcome", "x"),
            ("_before", "x"),
            ("agnet", "sub-1"),
        ] {
            assert!(audit_query_from(&pairs(&[bad])).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn merge_status_becomes_fhir_links_and_an_inactive_old_record() {
        let base = patient_json(&stored("11111111-1111-4111-8111-111111111111", "Smith")).unwrap();
        // Live and unmerged: unchanged.
        assert_eq!(with_links(base.clone(), None, &[]).unwrap(), base);
        let old = with_links(
            base.clone(),
            Some("22222222-2222-4222-8222-222222222222"),
            &[],
        )
        .unwrap();
        assert_eq!(old["active"], false);
        assert_eq!(old["link"][0]["type"], "replaced-by");
        assert_eq!(
            old["link"][0]["other"]["reference"],
            "Patient/22222222-2222-4222-8222-222222222222"
        );
        let new = with_links(
            base,
            None,
            &["33333333-3333-4333-8333-333333333333".to_string()],
        )
        .unwrap();
        assert!(new.get("active").is_none());
        assert_eq!(new["link"][0]["type"], "replaces");
    }

    /// What `/fhir/R5` serves is these same bodies converted (IO-16). Each must convert with no loss
    /// and no warning, or the route would answer 500 for a real record.
    fn r5_of(r4: &serde_json::Value) -> serde_json::Value {
        match super::super::fhir_r5::to_r5(r4, "/fhir/R5/x") {
            Ok(v) => v,
            Err(e) => panic!("the R4 body does not convert to R5 without loss: {e:?}\n{r4}"),
        }
    }

    #[test]
    fn the_allergy_bundle_converts_to_r5_and_keeps_the_reaction_and_the_status() {
        let body = allergy_body(
            serde_json::json!({ "state": "active", "items": [] }),
            "active",
        );
        let mut body = body;
        body["allergies"][0]["allergy"]["reaction"] = serde_json::json!("rash");
        let b = r5_of(&allergy_bundle("P1", &body).unwrap());
        let a = &b["entry"][0]["resource"];
        assert_eq!(
            a["reaction"][0]["manifestation"][0]["concept"]["text"],
            "rash"
        );
        assert_eq!(a["clinicalStatus"]["coding"][0]["code"], "active");
        assert_eq!(a["code"]["text"], "Penicillin");
    }

    #[test]
    fn the_no_known_allergies_statement_and_the_not_recorded_warning_survive_r5() {
        let none = serde_json::json!({
            "allergies": [],
            "summary": { "state": "no-known", "asserted_at": "2026-10-21T09:30:00Z", "asserted_by": "x" },
            "statement": { "version": 2 },
        });
        let b = r5_of(&allergy_bundle("P1", &none).unwrap());
        assert_eq!(
            b["entry"][0]["resource"]["code"]["coding"][0]["code"],
            "716186003"
        );
        let mut absent = allergy_body(serde_json::json!({ "state": "not-recorded" }), "active");
        absent["allergies"] = serde_json::json!([]);
        let b = r5_of(&allergy_bundle("P1", &absent).unwrap());
        let said =
            b["entry"].as_array().unwrap().last().unwrap()["resource"]["issue"][0]["diagnostics"]
                .as_str()
                .unwrap()
                .to_string();
        assert!(said.contains("does not mean"), "{said}");
    }

    #[test]
    fn an_observation_bundle_converts_to_r5_with_its_value_unit_and_a_warning_when_empty() {
        use crate::observations_store::Status;
        let b = r5_of(
            &observation_bundle("P1", &[observation(Status::Final)], &Default::default()).unwrap(),
        );
        let o = &b["entry"][0]["resource"];
        assert_eq!(o["valueQuantity"]["value"], 71.0);
        assert_eq!(o["valueQuantity"]["unit"], "/min");
        let b = r5_of(&observation_bundle("P1", &[], &Default::default()).unwrap());
        assert!(b.to_string().contains("does not mean"));
    }

    #[test]
    fn a_flag_bundle_converts_to_r5_and_says_so_when_empty() {
        let a = crate::adjustments_store::StoredAdjustment {
            id: "44444444-4444-4444-8444-444444444444".into(),
            patient_id: "P1".into(),
            version: 1,
            author: "a".into(),
            recorded_at: "2026-11-05T09:31:00.123456Z".into(),
            adjustment: crate::adjustments::record(
                "large-print",
                None,
                None,
                "they asked",
                crate::clock::ymd(2026, 11, 5).unwrap(),
            )
            .unwrap(),
            category: "communication".into(),
            display: "Large print".into(),
            overdue: false,
        };
        let b = r5_of(&flag_bundle("P1", &[a]).unwrap());
        assert_eq!(b["entry"][0]["resource"]["resourceType"], "Flag");
        assert_eq!(b["entry"][0]["resource"]["status"], "active");
        let b = r5_of(&flag_bundle("P1", &[]).unwrap());
        assert_eq!(b["entry"][0]["search"]["mode"], "outcome");
    }

    #[test]
    fn a_patient_with_a_merge_link_converts_to_r5() {
        let json = with_links(
            patient_json(&stored("p1", "Smith")).unwrap(),
            Some("p2"),
            &["p0".to_string()],
        )
        .unwrap();
        let r5 = r5_of(&json);
        assert_eq!(r5["active"], false);
        assert_eq!(r5["link"][0]["type"], "replaced-by");
        assert_eq!(r5["name"][0]["family"], "Smith");
    }

    #[test]
    fn a_range_and_an_amendment_notice_survive_the_conversion_to_r5() {
        use crate::amendment::Notice;
        use crate::observations::Range;
        use crate::observations_store::Status;
        let mut o = observation(Status::Final);
        o.record.range = Some(Range {
            low: Some(60.0),
            high: Some(100.0),
        });
        let mut notices = std::collections::BTreeMap::new();
        notices.insert(o.id.clone(), vec![Notice::Pending]);
        let b = r5_of(&observation_bundle("P1", &[o], &notices).unwrap());
        let r = &b["entry"][0]["resource"];
        assert_eq!(r["referenceRange"][0]["low"]["value"], 60.0);
        assert_eq!(r["referenceRange"][0]["high"]["value"], 100.0);
        assert!(
            r.to_string().to_lowercase().contains("amend") || r["note"].is_array(),
            "{r}"
        );
    }

    /// RV-47: a write names the path it would lose; the drill tag is refused but on a drill record's own update; a
    /// search stores nothing and is not refused for what it carries inside an element.
    #[test]
    fn a_write_refuses_what_it_would_lose_inside_an_element() {
        let old = r#"{"resourceType":"Patient","identifier":[{"system":"urn:x","value":"1","use":"old"}]}"#;
        let drill = r#"{"resourceType":"Patient","meta":{"tag":[{"system":"urn:epr:record-kind","code":"drill"}]}}"#;
        for body in [old, drill] {
            let r = patient_from(body, None, None, Some(false)).err().unwrap();
            assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert!(patient_from(body, None, None, None).is_ok(), "{body}");
        }
        assert!(patient_from(drill, None, None, Some(true)).is_ok());
        assert!(patient_from(old, None, None, Some(true)).is_err());
    }
}

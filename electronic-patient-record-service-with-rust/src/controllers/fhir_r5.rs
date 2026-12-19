//! `/fhir/R5`: a read-only FHIR R5 view of the record, derived from the R4 answer (IO-16).
//!
//! R4 is the only shape the service writes or stores. Each route here calls its R4 twin, so it has
//! the same gate, care relationship, purpose of use, consent and audit row, and then converts the
//! body with the `fhir` crate, which reports everything it changed or dropped. A conversion that
//! loses anything on a clinical resource fails the response: a quieter record is not served.

use super::fhir::{self as r4, fhir, outcome};
use crate::auth::Agent;
use crate::policy::Subject;
use axa::prelude::*;
use axum::{
    Extension,
    extract::{OriginalUri, Path, Query, State},
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::Response,
};
use fhir::{convert, r4::R4, r5::R5};
use std::collections::HashMap;

const R4_BASE: &str = "/fhir/R4/";
const R5_BASE: &str = "/fhir/R5/";

/// A conversion that cannot be served: what was lost, never the content.
#[derive(Debug, PartialEq, Eq)]
pub struct Lossy(pub String);

/// An R4 body as R5 JSON, answering `request` (path and query). A resource other than `OperationOutcome` must convert with no loss and no
/// warning (`strict`), including every resource inside a `Bundle`; otherwise the paths that lost
/// something are returned. The paths in the report are element paths, not values.
///
/// # Errors
///
/// [`Lossy`] with the element paths the conversion changed or dropped.
pub fn to_r5(body: &serde_json::Value, request: &str) -> Result<serde_json::Value, Lossy> {
    let mut body = body.clone();
    retype(&mut body);
    let searchset = crate::json::str_is(&body, "resourceType", "Bundle")
        && crate::json::str_is(&body, "type", "searchset");
    // A search set's links (`next`) are this server's own, written as R4 strings; R5 binds `relation` to a code list the
    // converter will not map, so they are taken out, and put back as R5 below.
    let paging = if searchset {
        body.as_object_mut().and_then(|o| o.remove("link"))
    } else {
        None
    };
    let converted = convert::between::<R4, R5>(&body);
    let tolerant = crate::json::str_is(&body, "resourceType", "OperationOutcome");
    if !tolerant && !converted.report.is_lossless() {
        let paths: Vec<String> = converted
            .report
            .iter()
            .map(|l| format!("{} ({})", l.path, l.kind))
            .collect();
        return Err(Lossy(paths.join(", ")));
    }
    let mut value = converted.value;
    rebase(&mut value);
    // R5 requires a self link on a search set (bdl-18); R4 did not, so the R4 body has none. The paging links follow it.
    if searchset {
        let mut links = vec![serde_json::json!({ "relation": "self", "url": request })];
        if let Some(serde_json::Value::Array(old)) = paging {
            links.extend(
                old.into_iter().filter(|l| {
                    !crate::json::str_is(l, "relation", "self") && l.get("url").is_some()
                }),
            );
        }
        let mut links = serde_json::Value::Array(links);
        rebase(&mut links);
        crate::json::set(&mut value, "link", links);
    }
    Ok(value)
}

/// The one retyping this service's R4 output needs. The converter is structural and does not know a
/// retyped element: `AllergyIntolerance.reaction.manifestation` is a `CodeableConcept` in R4 and a
/// `CodeableReference` in R5, whose `concept` holds the R4 value unchanged. Left alone, the text
/// would be reported as dropped and every allergy with a reaction would fail. Any other retyped
/// element is still reported and still fails the response.
fn retype(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Array(items) => items.iter_mut().for_each(retype),
        serde_json::Value::Object(map) => {
            if map.get("resourceType").and_then(|t| t.as_str()) == Some("AllergyIntolerance")
                && let Some(reactions) = map.get_mut("reaction").and_then(|r| r.as_array_mut())
            {
                for reaction in reactions {
                    if let Some(items) = reaction
                        .get_mut("manifestation")
                        .and_then(|m| m.as_array_mut())
                    {
                        for m in items {
                            if m.get("concept").is_none() && m.get("reference").is_none() {
                                *m = serde_json::json!({ "concept": m.take() });
                            }
                        }
                    }
                }
            }
            // R5 requires `clinicalStatus` on a `Condition`, and R4 forbids it on one entered in error (`con-5`), which is
            // the only one this service writes without it. R5 has a word for a status that is not stated.
            if map.get("resourceType").and_then(|t| t.as_str()) == Some("Condition")
                && !map.contains_key("clinicalStatus")
            {
                map.insert(
                    "clinicalStatus".into(),
                    serde_json::json!({ "coding": [{
                        "system": "http://terminology.hl7.org/CodeSystem/condition-clinical",
                        "code": "unknown",
                    }] }),
                );
            }
            map.values_mut().for_each(retype);
        }
        _ => {}
    }
}

/// Point the links and references the R4 handlers wrote at this release without mutating free-text strings. A `fullUrl`
/// on the public base (`EPR_PUBLIC_BASE_URL`) keeps its base.
fn rebase(value: &mut serde_json::Value) {
    let base = crate::public_base::base();
    rebase_on(value, base.as_deref());
}

fn rebase_on(value: &mut serde_json::Value, base: Option<&str>) {
    match value {
        serde_json::Value::Array(items) => items.iter_mut().for_each(|v| rebase_on(v, base)),
        serde_json::Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                if matches!(key.as_str(), "fullUrl" | "url" | "reference")
                    && let serde_json::Value::String(s) = val
                {
                    let (prefix, rest) = match base.and_then(|b| Some((b, s.strip_prefix(b)?))) {
                        Some((b, after)) => (b, after),
                        None => ("", s.as_str()),
                    };
                    if let Some(rest) = rest.strip_prefix(R4_BASE) {
                        *s = format!("{prefix}{R5_BASE}{rest}");
                        continue;
                    }
                }
                rebase_on(val, base);
            }
        }
        _ => {}
    }
}

/// An R4 response as an R5 one: the same status and headers (the weak `ETag`), the converted body.
/// A body that is not FHIR JSON, or that loses something in conversion, becomes a 500 outcome that
/// says nothing about the record.
async fn derive(response: Response, request: &str) -> Response {
    let (parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 4 << 20).await else {
        return failed("the answer could not be read");
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return failed("the answer was not FHIR JSON");
    };
    match to_r5(&value, request) {
        Ok(converted) => {
            let mut out = fhir(parts.status, &converted, None);
            for name in [
                header::ETAG,
                header::LOCATION,
                HeaderName::from_static("vary"),
            ] {
                if let Some(v) = parts.headers.get(&name) {
                    out.headers_mut().insert(name, v.clone());
                }
            }
            out
        }
        Err(Lossy(paths)) => {
            tracing::error!(%paths, "R4 to R5 conversion lost something; not served");
            failed("this record cannot be shown as R5 without losing something")
        }
    }
}

/// The path and query as the client sent them.
fn request_of(uri: &axum::http::Uri) -> String {
    uri.path_and_query()
        .map_or_else(|| uri.path().to_string(), ToString::to_string)
}

/// A conversion failure as a 500 `OperationOutcome` saying why.
fn failed(why: &str) -> Response {
    outcome(StatusCode::INTERNAL_SERVER_ERROR, "exception", why)
}

/// A request that names another release is refused, never answered in this one.
fn wrong_release(headers: &HeaderMap) -> Option<Response> {
    r4::other_release(headers, "5.0")
}

/// `GET /fhir/R5/Patient/{id}`: the R4 read, converted. A request asking for another FHIR release is refused first.
async fn read_patient(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    id: Path<String>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::read_patient(state, agent, subject, headers, id).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/Patient`: the R4 search, converted.
async fn search_patients(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    params: Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::search_patients(
            state,
            agent,
            subject,
            headers,
            OriginalUri(uri.clone()),
            params,
        )
        .await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/AllergyIntolerance`: the R4 search, converted. A conversion that loses anything on a clinical resource
/// fails the response.
async fn search_allergies(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    params: Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::search_allergies(state, agent, subject, headers, params).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/Observation`: the R4 search, converted. A conversion that loses anything on a clinical resource fails
/// the response.
async fn search_observations(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    params: Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::search_observations(state, agent, subject, headers, params).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/Condition/{id}` (EH-15): the R4 read, converted. A conversion that loses anything fails the response.
async fn read_condition(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    id: Path<String>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::read_condition(state, agent, subject, headers, id).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/Condition` (EH-15): the R4 search, converted. A conversion that loses anything fails the response.
async fn search_conditions(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    params: Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::search_conditions(state, agent, subject, headers, params).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/Flag`: the R4 search, converted. A conversion that loses anything fails the response.
async fn search_flags(
    OriginalUri(uri): OriginalUri,
    state: State<AppContext>,
    agent: Extension<Agent>,
    subject: Extension<Subject>,
    headers: HeaderMap,
    params: Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    derive(
        r4::search_flags(state, agent, subject, headers, params).await,
        &request_of(&uri),
    )
    .await
}

/// `GET /fhir/R5/DeviceAssociation?patient=`: a patient's implants (OM-8, decided 2026-12-09). R5 `Device` has no
/// patient, so the link is a `DeviceAssociation`, each with its `Device` included. Written as R5, not converted: the
/// R4 `Device` does not convert without loss.
async fn search_device_associations(
    OriginalUri(uri): OriginalUri,
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    r4::search_device_associations_r5(&ctx, &agent, &subject, &headers, &params, &request_of(&uri))
        .await
}

/// `GET /fhir/R5/Device/{id}`: one implant's device (OM-8), written as R5. Its link to the patient is the
/// `DeviceAssociation` the search returns.
async fn read_device(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    r4::read_device_r5(&ctx, &agent, &subject, &headers, &id).await
}

/// The day the R5 statement last changed. A test holds it to the statement's content.
const STATEMENT_DATE: &str = "2026-12-18";

/// The R5 capability statement: base R5, reads only, no UK Core or US Core claim. Its resource types and interactions are
/// generated from the mounted routes, as R4's are (IO-1).
fn capability() -> serde_json::Value {
    let resources: Vec<serde_json::Value> = r4::interactions_of(routes())
        .into_iter()
        .map(|(kind, codes)| {
            let codes: Vec<_> = codes
                .iter()
                .map(|c| serde_json::json!({ "code": c }))
                .collect();
            serde_json::json!({ "type": kind, "interaction": codes })
        })
        .collect();
    serde_json::json!({
        "resourceType": "CapabilityStatement",
        "status": "active",
        "date": STATEMENT_DATE,
        "kind": "instance",
        "software": { "name": "electronic-patient-record", "version": env!("CARGO_PKG_VERSION") },
        "fhirVersion": "5.0.0",
        "format": ["json"],
        "description": "NOT FOR CLINICAL USE. A read-only R5 view derived from the R4 record: Patient (read, search-type), Condition (read, and search-type by patient), AllergyIntolerance, Observation and Flag (search-type, by patient), DeviceAssociation (search-type, by patient, with each Device included) and Device (read), written as R5 since R5 Device has no patient. Base R5 only: no UK Core or US Core conformance is claimed. A resource that cannot be converted without losing something is not served.",
        "rest": [{ "mode": "server", "resource": resources }],
    })
}

/// `GET /fhir/R5/metadata`: the R5 capability statement.
async fn metadata(headers: HeaderMap) -> Response {
    if let Some(refused) = wrong_release(&headers) {
        return refused;
    }
    fhir(StatusCode::OK, &capability(), None)
}

/// Routes under `/fhir/R5`.
#[must_use]
pub fn routes() -> Routes {
    Routes::new()
        .prefix("fhir/R5")
        .add("/metadata", get(metadata))
        .add("/Patient", get(search_patients))
        .add("/Patient/{id}", get(read_patient))
        .add("/AllergyIntolerance", get(search_allergies))
        .add("/Condition", get(search_conditions))
        .add("/Condition/{id}", get(read_condition))
        .add("/Observation", get(search_observations))
        .add("/Flag", get(search_flags))
        .add("/DeviceAssociation", get(search_device_associations))
        .add("/Device/{id}", get(read_device))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_patient_converts_and_keeps_what_it_said() {
        let r4 = json!({
            "resourceType": "Patient", "id": "p1", "active": true,
            "name": [{ "family": "Smith", "given": ["Ann"] }],
            "birthDate": "1980-03-14", "gender": "female",
        });
        let r5 = to_r5(&r4, "/fhir/R5/x").unwrap();
        assert_eq!(r5["name"][0]["family"], "Smith");
        assert_eq!(r5["birthDate"], "1980-03-14");
    }

    #[test]
    fn a_field_r5_cannot_hold_fails_the_conversion_instead_of_vanishing() {
        let r4 = json!({
            "resourceType": "Patient", "id": "p1",
            "notAnElementOfAnyRelease": "x",
        });
        let Err(Lossy(paths)) = to_r5(&r4, "/fhir/R5/x") else {
            panic!("a dropped element must fail the conversion");
        };
        assert!(paths.contains("notAnElementOfAnyRelease"), "{paths}");
    }

    #[test]
    fn a_loss_inside_a_bundle_entry_fails_the_whole_bundle() {
        let r4 = json!({
            "resourceType": "Bundle", "type": "searchset",
            "entry": [{ "resource": { "resourceType": "Patient", "id": "p1", "bogus": 1 } }],
        });
        assert!(to_r5(&r4, "/fhir/R5/x").is_err());
    }

    #[test]
    fn a_reaction_keeps_its_manifestation_as_a_concept_and_other_retypings_still_fail() {
        let allergy = |reaction: serde_json::Value| {
            json!({ "resourceType": "AllergyIntolerance", "id": "a1",
                "patient": { "reference": "Patient/p1" }, "reaction": [reaction] })
        };
        let r5 = to_r5(
            &allergy(json!({ "manifestation": [{ "text": "rash" }] })),
            "/fhir/R5/x",
        )
        .unwrap();
        assert_eq!(
            r5["reaction"][0]["manifestation"][0]["concept"]["text"],
            "rash"
        );
        // `type` is a code in R4 and a concept in R5: not remapped, so it fails rather than changes.
        let mut typed = allergy(json!({ "manifestation": [{ "text": "rash" }] }));
        typed["type"] = json!("allergy");
        assert!(to_r5(&typed, "/fhir/R5/x").is_err());
    }

    #[test]
    fn a_problem_converts_whole_and_one_withdrawn_gets_the_status_r5_requires() {
        use crate::entries_store::Stored;
        use crate::interop::fhir_condition::{DUE_TO, retracted_to_fhir, to_fhir};
        let stored = |id: &str, record: serde_json::Value| Stored {
            id: id.into(),
            patient_id: "p1".into(),
            version: 2,
            author: "a".into(),
            recorded_at: "2026-12-18T09:00:00.000000Z".into(),
            reason: None,
            labels: Vec::new(),
            record: serde_json::from_value(record).unwrap(),
        };
        let cause = "11111111-1111-4111-8111-111111111112";
        let all = [
            stored(
                cause,
                json!({ "title": "angina", "certainty": "refuted", "status": "inactive" }),
            ),
            stored(
                "c2",
                json!({ "title": "chest pain", "certainty": "differential", "status": "resolved",
                "severity": "mild", "body_site": "chest", "onset": "2019", "abated": "2020-05", "due_to": cause,
                "coding": { "system": "http://snomed.info/sct", "code": "29857009" } }),
            ),
        ];
        for s in &all {
            let r4 = json!(to_fhir(s, "p1", &all).unwrap());
            let r5 = to_r5(&r4, "/fhir/R5/x").unwrap();
            for key in [
                "clinicalStatus",
                "verificationStatus",
                "category",
                "code",
                "severity",
                "bodySite",
                "onsetDateTime",
                "abatementDateTime",
                "note",
                "extension",
            ] {
                assert_eq!(r5.get(key), r4.get(key), "{key}");
            }
        }
        let effect = json!(to_fhir(&all[1], "p1", &all).unwrap());
        assert_eq!(effect["extension"][0]["url"], DUE_TO);
        let mistake = stored(
            "c3",
            json!({ "title": "x", "certainty": "confirmed", "status": "entered-in-error" }),
        );
        let r5 = to_r5(
            &json!(retracted_to_fhir(&mistake, "p1").unwrap()),
            "/fhir/R5/x",
        )
        .unwrap();
        assert_eq!(r5["clinicalStatus"]["coding"][0]["code"], "unknown");
        assert_eq!(
            r5["verificationStatus"]["coding"][0]["code"],
            "entered-in-error"
        );
    }

    #[test]
    fn a_late_entry_reaches_an_r5_reader_whole() {
        let late = json!([{ "url": crate::late_entry::LATE_ENTRY_URL, "extension": [
            { "url": "occurredAt", "valueDateTime": "2026-12-13T21:15:00.000000Z" },
            { "url": "source", "valueCode": "downtime" },
        ] }]);
        for mut r4 in [
            json!({ "resourceType": "AllergyIntolerance", "id": "a1", "patient": { "reference": "Patient/p1" } }),
            json!({ "resourceType": "Flag", "id": "f1", "status": "active", "code": { "text": "x" },
                "subject": { "reference": "Patient/p1" } }),
        ] {
            r4["extension"] = late.clone();
            assert_eq!(to_r5(&r4, "/fhir/R5/x").unwrap()["extension"], late);
        }
    }

    #[test]
    fn links_point_at_r5_and_a_refusal_is_still_an_outcome() {
        let r4 = json!({
            "resourceType": "Bundle", "type": "searchset",
            "entry": [{ "fullUrl": "/fhir/R4/Patient/p1", "resource": { "resourceType": "Patient", "id": "p1" } }],
        });
        let r5 = to_r5(&r4, "/fhir/R5/x").unwrap();
        assert_eq!(r5["entry"][0]["fullUrl"], "/fhir/R5/Patient/p1");
        let mut absolute = serde_json::json!({ "fullUrl": "https://epr.example.org/fhir/R4/Patient/p1",
            "note": "https://epr.example.org/fhir/R4/Patient/p1" });
        rebase_on(&mut absolute, Some("https://epr.example.org"));
        assert_eq!(
            absolute["fullUrl"],
            "https://epr.example.org/fhir/R5/Patient/p1"
        );
        assert_eq!(
            absolute["note"], "https://epr.example.org/fhir/R4/Patient/p1",
            "free text is left alone"
        );
        let oo = json!({ "resourceType": "OperationOutcome", "issue": [{ "severity": "error", "code": "forbidden", "diagnostics": "forbidden" }] });
        assert_eq!(
            to_r5(&oo, "/fhir/R5/x").unwrap()["issue"][0]["code"],
            "forbidden"
        );
    }

    /// A record R5 cannot hold is not served in a quieter form: the route answers 500 with an outcome
    /// that says nothing of the record, and the lost field's value never reaches the body.
    #[tokio::test]
    async fn a_planted_lossy_field_makes_the_route_fail_instead_of_answer() {
        let r4 = fhir(
            StatusCode::OK,
            &json!({ "resourceType": "Patient", "id": "p1", "plantedLossyField": "SECRET-VALUE" }),
            Some(2),
        );
        let out = derive(r4, "/fhir/R5/Patient/p1").await;
        assert_eq!(out.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = axum::body::to_bytes(out.into_body(), 1 << 20)
            .await
            .unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(text.contains("OperationOutcome"), "{text}");
        assert!(
            !text.contains("SECRET-VALUE") && !text.contains("plantedLossyField"),
            "{text}"
        );
    }

    #[tokio::test]
    async fn a_good_answer_keeps_its_status_and_etag() {
        let r4 = fhir(
            StatusCode::OK,
            &json!({ "resourceType": "Patient", "id": "p1" }),
            Some(2),
        );
        let out = derive(r4, "/fhir/R5/Patient/p1").await;
        assert_eq!(out.status(), StatusCode::OK);
        assert_eq!(out.headers()[header::ETAG], "W/\"2\"");
    }

    #[test]
    fn a_search_set_gets_the_self_link_r5_requires_and_nothing_else_does() {
        let set = json!({ "resourceType": "Bundle", "type": "searchset", "entry": [] });
        let r5 = to_r5(&set, "/fhir/R5/Patient?family=Smith").unwrap();
        assert_eq!(r5["link"][0]["relation"], "self");
        assert_eq!(r5["link"][0]["url"], "/fhir/R5/Patient?family=Smith");
        // A page with a next link still gets its self link, first, and keeps the next one.
        let paged = json!({ "resourceType": "Bundle", "type": "searchset", "entry": [],
            "link": [{ "relation": "next", "url": "/fhir/R5/Patient?family=Smith&cursor=c1" }] });
        let r5 = to_r5(&paged, "/fhir/R5/Patient?family=Smith").unwrap();
        assert_eq!(r5["link"][0]["relation"], "self");
        assert_eq!(r5["link"][1]["relation"], "next");
        assert_eq!(
            r5["link"][1]["url"],
            "/fhir/R5/Patient?family=Smith&cursor=c1"
        );
        assert_eq!(r5["link"].as_array().unwrap().len(), 2);
        let one = json!({ "resourceType": "Patient", "id": "p1" });
        assert!(
            to_r5(&one, "/fhir/R5/Patient/p1")
                .unwrap()
                .get("link")
                .is_none()
        );
    }

    #[test]
    fn another_release_in_accept_is_refused_and_this_one_is_not() {
        let with = |accept: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::ACCEPT, accept.parse().unwrap());
            h
        };
        assert!(wrong_release(&with("application/fhir+json; fhirVersion=4.0")).is_some());
        assert!(wrong_release(&with("application/fhir+json; fhirVersion=5.0")).is_none());
        assert!(wrong_release(&with("application/fhir+json")).is_none());
        assert!(wrong_release(&HeaderMap::new()).is_none());
        // Named in any of the ways a client may write it.
        for refused in [
            "application/fhir+json;FHIRVERSION=\"4.0\"",
            "application/json, application/fhir+json; charset=utf-8; fhirVersion=4.3",
            "application/fhir+json; fhirVersion=5.01",
        ] {
            assert!(wrong_release(&with(refused)).is_some(), "{refused}");
        }
        // A client that takes either release can have this one.
        for answered in [
            "application/fhir+json; fhirVersion=4.0, application/fhir+json; fhirVersion=5.0",
            "application/fhir+json; fhirVersion=5.0.0",
        ] {
            assert!(wrong_release(&with(answered)).is_none(), "{answered}");
        }
    }

    #[test]
    fn a_body_of_another_release_is_refused_as_a_media_type_before_accept_is_read() {
        let mut h = HeaderMap::new();
        h.insert(
            header::CONTENT_TYPE,
            "application/fhir+json; fhirVersion=5.0".parse().unwrap(),
        );
        assert_eq!(
            r4::other_release(&h, "4.0").unwrap().status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert!(r4::other_release(&h, "5.0").is_none());
        h.insert(
            header::ACCEPT,
            "application/fhir+json; fhirVersion=4.0".parse().unwrap(),
        );
        assert!(
            r4::other_release(&h, "4.0").is_some(),
            "the two headers disagree"
        );
        assert!(
            r4::other_release(&h, "5.0").is_some(),
            "the two headers disagree"
        );
    }

    /// IO-1: what is stated is what is mounted, read here from the routes and not through the generator.
    #[test]
    fn the_capability_statement_lists_exactly_the_mounted_routes_at_its_date() {
        use std::collections::BTreeSet;
        let mounted: BTreeSet<String> = routes()
            .handlers
            .iter()
            .flat_map(|h| h.methods().into_iter().map(|m| format!("{m} {}", h.uri)))
            .collect();
        let c = capability();
        let mut stated = BTreeSet::from(["GET /metadata".to_string()]);
        for r in c["rest"][0]["resource"].as_array().unwrap() {
            let kind = r["type"].as_str().unwrap();
            for i in r["interaction"].as_array().unwrap() {
                stated.insert(match i["code"].as_str().unwrap() {
                    "read" => format!("GET /{kind}/{{id}}"),
                    "search-type" => format!("GET /{kind}"),
                    other => format!("not a read: {other} {kind}"),
                });
            }
        }
        assert_eq!(mounted, stated);
        assert_eq!(
            (
                c["date"].as_str().unwrap(),
                r4::statement_digest(&c).as_str()
            ),
            ("2026-12-18", "4ef9caa8a9ee6ef5"),
            "the statement changed: set STATEMENT_DATE to today, and both values here"
        );
    }

    #[test]
    fn the_capability_statement_says_r5_reads_and_no_national_profile() {
        let c = capability();
        assert_eq!(c["fhirVersion"], "5.0.0");
        let text = c.to_string();
        assert!(text.contains("no UK Core or US Core conformance is claimed"));
        assert!(!text.contains("\"create\"") && !text.contains("\"update\""));
    }
}

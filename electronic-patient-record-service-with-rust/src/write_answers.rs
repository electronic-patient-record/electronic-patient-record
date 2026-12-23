//! What a write answers while the patient refuses disclosure (AD-13, H-006).
//!
//! A refusal closes reads and does not stop a write (decided by the maintainer 2026-12-23, OQ-DR14): this is the record of
//! the organisation that gives the care, and it has to be able to write down what it does. Many writes answer with the whole
//! stored record, which holds what others wrote before. So after a write that succeeded, the decision to **read** that kind of
//! record is made for its patient, and where the refusal closes it the answer keeps only what says which version was made
//! ([`KEPT`]). A FHIR answer is a whole resource or nothing, so there it has no body, and its `ETag` says the version. It is
//! one layer over every route, so a new route is covered.

use crate::api_error::ApiError;
use crate::auth::{self, Agent};
use crate::controllers::refusal_withholds;
use crate::policy::Subject;
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value};
use sqlx::PgPool;

/// The fields of an answer that are kept. Each says which record and version was made, by whom and when.
pub const KEPT: &[&str] = &[
    "id",
    "patient_id",
    "version",
    "state",
    "status",
    "author",
    "recorded_at",
];

/// The word in `withheld` that says why the rest is not there.
pub const WITHHELD: &str = "refusal-of-disclosure";

/// The most of an answer that is read. One that is longer is not given.
const MAX_ANSWER: usize = 4 << 20;

/// The answer with only [`KEPT`] and `withheld`: single values, never an object or a list.
#[must_use]
pub fn reduced(answer: &Value) -> Value {
    let mut out = Map::new();
    for key in KEPT {
        if let Some(value) = answer.get(key).filter(|v| !v.is_object() && !v.is_array()) {
            out.insert((*key).to_string(), value.clone());
        }
    }
    out.insert("withheld".into(), WITHHELD.into());
    Value::Object(out)
}

/// The patient whose record a path is in.
pub(crate) fn patient_in(path: &str) -> Option<String> {
    ["/api/patients/", "/fhir/R4/Patient/", "/fhir/R5/Patient/"]
        .iter()
        .find_map(|before| path.strip_prefix(before))
        .and_then(|rest| rest.split('/').next())
        .and_then(crate::ids::uuid)
}

/// The patient a write is about: the one in the path, or the one its answer names.
fn patient_of(path: &str, answer: &Value) -> Option<String> {
    patient_in(path).or_else(|| {
        answer
            .get("patient_id")
            .and_then(Value::as_str)
            .and_then(crate::ids::uuid)
    })
}

/// The layer. It runs inside authorization and inside the idempotency keys, so the answer kept for a replay is the one
/// that was given.
pub async fn mw(State(db): State<PgPool>, req: Request, next: Next) -> Response {
    if req.method().is_safe() || !auth::authentication_enforced() {
        return next.run(req).await;
    }
    let path = req.uri().path().to_owned();
    let need = crate::routes::lookup(req.method(), &path).map(|(_, need)| need);
    // A read sent as a POST has its own decision, record by record.
    let (Some(need), Some(agent)) = (
        need.filter(|n| !n.action.reads()),
        req.extensions().get::<Agent>().cloned(),
    ) else {
        return next.run(req).await;
    };
    let subject = req.extensions().get::<Subject>().cloned();
    let headers = req.headers().clone();
    let res = next.run(req).await;
    if !res.status().is_success() {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ANSWER).await else {
        tracing::error!("a write was made and its answer could not be read");
        return ApiError::internal().into_response();
    };
    let whole = |parts, bytes| Response::from_parts(parts, Body::from(bytes));
    let Ok(answer) = serde_json::from_slice::<Value>(&bytes) else {
        return whole(parts, bytes);
    };
    let Some(patient) = patient_of(&path, &answer) else {
        return whole(parts, bytes);
    };
    let withhold = refusal_withholds(
        &db,
        &headers,
        &agent,
        // No roles known: decided as somebody who holds none.
        &subject.unwrap_or_else(Subject::default),
        need.resource,
        &patient,
    )
    .await;
    match withhold {
        Ok(false) => whole(parts, bytes),
        // The write stands. When nobody can say whether its answer may be given, it is not.
        Ok(true) | Err(_) => {
            parts.headers.remove(header::CONTENT_LENGTH);
            if path.starts_with("/fhir/") {
                parts.headers.remove(header::CONTENT_TYPE);
                return Response::from_parts(parts, Body::empty());
            }
            parts.headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            Response::from_parts(parts, Body::from(reduced(&answer).to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_reduced_answer_says_which_version_was_made_and_nothing_it_holds() {
        let answer = json!({ "id": "a", "patient_id": "p", "version": 3, "state": "recorded", "author": "x",
            "adjustment": { "code": "braille", "note": "a secret" }, "note": "a secret", "status": { "of": "a secret" } });
        assert_eq!(
            reduced(&answer),
            json!({ "id": "a", "patient_id": "p", "version": 3, "state": "recorded", "author": "x",
                "withheld": WITHHELD })
        );
        for other in [json!(["a secret"]), json!("a secret"), json!(null)] {
            assert_eq!(reduced(&other), json!({ "withheld": WITHHELD }));
        }
    }

    #[test]
    fn the_patient_is_the_one_in_the_path_or_the_one_the_answer_names() {
        let (a, b) = (
            "0c4f1e2a-0000-4000-8000-0000000006c1",
            "0c4f1e2a-0000-4000-8000-0000000006c2",
        );
        let names = json!({ "patient_id": b });
        let path = format!("/api/patients/{a}/adjustments/{b}");
        assert_eq!(patient_of(&path, &names).as_deref(), Some(a));
        assert_eq!(patient_of("/api/tasks/7/close", &names).as_deref(), Some(b));
        assert_eq!(patient_of("/api/tasks/7/close", &json!({})), None);
        for release in ["R4", "R5"] {
            let path = format!("/fhir/{release}/Patient/{a}");
            assert_eq!(patient_of(&path, &json!({})).as_deref(), Some(a));
        }
    }
}

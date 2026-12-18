//! A print of a patient's page is recorded (OM-5, `spec/openemr/index.md`): `POST /api/patients/{id}/printed`.
//!
//! What leaves on paper escapes every later control: a label hidden after it was printed, a refusal recorded after,
//! a merge undone. So the screen tells the service before it prints, and the service keeps who printed which page of
//! whose record, when, and for which purpose, in the audit log, where the patient's own access log reads it. Nothing
//! else is stored: the audit row is the record. The answer carries the time, which the printout shows. The screen may say
//! which version of the identity record it was showing; the row keeps it beside the version current then, so that a
//! sheet that was out of date as it was printed can be told.
//!
//! The browser prints whatever happens here: a print is never refused because it could not be recorded, because an
//! emergency sheet that will not print is the greater harm. The screen says on the paper when it was not recorded.

use super::common::{Access, audit_resource, authorize_scoped, purpose_of, store_failure};
use crate::api_error::ApiError;
use crate::audit::Action;
use crate::auth::Agent;
use crate::policy::{self, Resource, Subject};
use crate::pool::Pool;
use axa::extract::{Json, Path};
use axa::prelude::*;
use axum::{
    Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

/// The audit resource of a print.
pub const RESOURCE: &str = "Patient/print";

/// The pages that can be printed, in the screen's words.
pub const PAGES: [&str; 3] = ["record", "summary", "emergency"];

/// What was printed.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Printed {
    /// One of [`PAGES`].
    pub page: String,
    /// The version of the identity record the page was showing; absent when the screen did not say.
    #[serde(default)]
    pub version: Option<i32>,
}

/// `POST /api/patients/{id}/printed`: record that `page` of this patient's record is being printed. Read access to
/// the identity record is enough, since the page was read to be printed. 201 with `{page, printed_at}`; 422 for a page
/// that is not one of [`PAGES`] or a version the record has not reached; 404 for no such patient; 500 when the audit row cannot be written.
pub(super) async fn printed(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Printed>,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if !PAGES.contains(&body.page.as_str()) {
        return ApiError::invalid(vec![format!(
            "page `{}` is not one of {}",
            body.page,
            PAGES.join(", ")
        )])
        .into_response();
    }
    if let Err(r) = authorize_scoped(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::PatientIdentity,
        policy::Action::Read,
        purpose,
        Some(&id),
        None,
    )
    .await
    {
        return r.into_response();
    }
    let current = match crate::patients_store::current(&ctx.pool(), &id).await {
        Ok(p) => p.version,
        Err(e) => return store_failure(&e),
    };
    if body
        .version
        .is_some_and(|v| !(1_i32..=current).contains(&v))
    {
        return ApiError::invalid(vec![format!(
            "version must be from 1 to {current}, the version the record is at"
        )])
        .into_response();
    }
    let printed_at = crate::clock::rfc3339_z(jiff::Timestamp::now());
    if let Err(r) = audit_resource(
        &ctx.pool(),
        &agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: RESOURCE,
            patient_id: crate::ids::uuid(&id).as_deref().or(Some(&id)),
        },
        serde_json::json!({
            "printed": body.page,
            "printed_at": printed_at,
            "version": body.version,
            "current_version": current,
        }),
    )
    .await
    {
        return r.into_response();
    }
    (
        StatusCode::CREATED,
        Json(serde_json::json!({ "page": body.page, "printed_at": printed_at })),
    )
        .into_response()
}

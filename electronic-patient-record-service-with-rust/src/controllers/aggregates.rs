//! `GET /api/aggregates` (AR-1): anonymous counts across the whole application, for the `aggregate-reporter` role
//! alone, under the `reporting` purpose. Each count is suppressed when small and rounded otherwise
//! (`electronic-patient-record-domain/src/aggregates.rs`); no patient, record, identifier or audit row is ever in the
//! answer. Each look is itself audited, with the measures' names and no patient.

use super::common::{Access, audit_resource, authorize, purpose_of, store_failure};
use crate::aggregates_store as store;
use crate::audit::Action;
use crate::auth::Agent;
use crate::policy::{self, Resource, Subject};
use crate::pool::Pool;
use axa::extract::Json;
use axa::prelude::*;
use axum::{
    Extension,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use electronic_patient_record_domain::aggregates::{self, ROUND_TO, SUPPRESS_BELOW};

/// `GET /api/aggregates`: every measure, suppressed or rounded, with the rule that was applied.
pub(super) async fn report(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
) -> Response {
    let purpose = match purpose_of(&headers) {
        Ok(p) => p,
        Err(r) => return r.into_response(),
    };
    if let Err(r) = authorize(
        &ctx.pool(),
        &agent,
        &subject,
        Resource::Aggregates,
        policy::Action::Read,
        purpose,
        None,
    )
    .await
    {
        return r.into_response();
    }
    let counts = match store::counts(&ctx.pool()).await {
        Ok(c) => c,
        Err(e) => return store_failure(&e),
    };
    let measures: Vec<aggregates::Shown> = counts
        .into_iter()
        .map(|(name, n)| aggregates::show(name, n))
        .collect();
    let names: Vec<&str> = measures.iter().map(|m| m.name).collect();
    if let Err(r) = audit_resource(
        &ctx.pool(),
        &agent,
        Access {
            action: Action::Read,
            outcome: 0,
            purpose,
            resource: "Aggregates",
            patient_id: None,
        },
        serde_json::json!({ "measures": names }),
    )
    .await
    {
        return r.into_response();
    }
    Json(serde_json::json!({
        "measures": measures,
        "suppressed_below": SUPPRESS_BELOW,
        "rounded_to": ROUND_TO,
    }))
    .into_response()
}

/// The aggregate route.
#[must_use]
pub fn routes() -> Routes {
    Routes::new().add("/api/aggregates", get(report))
}

//! HTTP controllers.

pub mod adjustments;
pub mod aggregates;
pub mod allergies;
pub mod amendments;
pub mod api_tokens;
pub mod asking_now;
pub mod assessments;
pub mod audit;
pub mod break_glass;
pub mod calculators;
mod common;
mod confirm;
pub mod consents;
pub mod deaths;
pub mod decision_ability;
pub mod declined_refusals;
pub mod disclosures;
pub mod entries;
pub mod feed;
pub mod fhir;
pub mod fhir_r5;
pub mod hazards;
pub mod implants;
pub mod links;
pub mod me;
pub mod metrics;
pub mod observations;
pub mod patients;
pub mod photos;
pub mod prints;
pub mod referral_queue;
pub mod referral_worklist;
pub mod referrals;
pub mod relationships;
pub mod results;
pub mod speakers;
pub mod suspicions;
pub mod tasks;
pub mod treatment_refusals;
pub mod watch_list;

pub(crate) use common::{
    LEFT_OUT, RECONSTRUCTION, authorize_replay, authorize_task_replay, refusal_withholds,
};
pub(crate) use observations::AVERAGE_NOT_CHECKED;

use axa::routes::AppRoutes;

/// Every group of routes the service serves, the health routes first. `App::routes` and the route census
/// both read this, so the census sees exactly what is served.
#[must_use]
pub fn route_groups() -> Vec<axa::routes::Routes> {
    vec![
        axa::health::routes(),
        crate::dependencies::routes(),
        patients::routes(),
        audit::routes(),
        me::routes(),
        metrics::routes(),
        crate::openapi::routes(),
        fhir::routes(),
        fhir_r5::routes(),
        feed::routes(),
        break_glass::routes(),
        hazards::routes(),
        referral_queue::routes(),
        referral_worklist::routes(),
        tasks::routes(),
        api_tokens::routes(),
        watch_list::routes(),
        deaths::routes(),
        links::routes(),
        adjustments::routes(),
        disclosures::routes(),
        aggregates::routes(),
    ]
}

/// Every route the service serves, as one table for the router.
#[must_use]
pub fn all_routes() -> AppRoutes {
    route_groups()
        .into_iter()
        .fold(AppRoutes::empty(), AppRoutes::add_route)
}

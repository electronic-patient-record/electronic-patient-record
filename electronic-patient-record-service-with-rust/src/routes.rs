//! The route policy table: every route the service serves, with the resource and action it
//! needs. The authorization middleware looks each request up here; a route with no entry is
//! refused (403), so a new endpoint cannot skip the policy engine by being forgotten. The route
//! census test (`tests/route_census.rs`) fails the build when a route and this table disagree.

use crate::policy::{Action, Resource};
use axum::http::Method;

/// Every mounted route as `(method, full path)`, read from the routers themselves and not from [`TABLE`], so
/// that the censuses compare what is served with what is written down.
#[must_use]
pub fn mounted() -> Vec<(String, String)> {
    crate::controllers::all_routes().mounted()
}

/// What a route needs from the policy engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirement {
    /// The kind of resource the route touches.
    pub resource: Resource,
    /// What it does to it.
    pub action: Action,
}

/// `(method, path template, requirement)`. A `{name}` segment matches one non-empty segment.
/// Health probes are not here: they are public (`auth::is_public_path`).
pub const TABLE: &[(&str, &str, Resource, Action)] = &[
    (
        "POST",
        "/api/patients/compare",
        Resource::PatientIdentity,
        Action::Search,
    ),
    // For whoever may record a clinical entry, which is what the answer is for (DR-20).
    (
        "POST",
        "/api/patients/confirm",
        Resource::Observation,
        Action::Create,
    ),
    (
        "POST",
        "/api/patients",
        Resource::PatientIdentity,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients",
        Resource::PatientIdentity,
        Action::Search,
    ),
    (
        "GET",
        "/api/patients/{id}",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}",
        Resource::PatientIdentity,
        Action::Update,
    ),
    ("GET", "/api/audit", Resource::AuditLog, Action::Search),
    (
        "GET",
        "/api/audit/export",
        Resource::AuditLog,
        Action::Export,
    ),
    (
        "POST",
        "/api/audit/exports",
        Resource::AuditLog,
        Action::Export,
    ),
    (
        "GET",
        "/api/audit/exports/{id}",
        Resource::AuditLog,
        Action::Export,
    ),
    (
        "GET",
        "/api/audit/exports/{id}/file",
        Resource::AuditLog,
        Action::Export,
    ),
    (
        "GET",
        "/fhir/R4/AuditEvent",
        Resource::AuditLog,
        Action::Search,
    ),
    ("GET", "/api/audit/verify", Resource::AuditLog, Action::Read),
    (
        "POST",
        "/api/patients/{id}/consents",
        Resource::Consent,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/consents",
        Resource::Consent,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/consents/{consent_id}",
        Resource::Consent,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/speakers",
        Resource::Speakers,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/speakers",
        Resource::Speakers,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/speakers/{speaker_id}",
        Resource::Speakers,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/declined-refusals",
        Resource::DeclinedRefusal,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/declined-refusals",
        Resource::DeclinedRefusal,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
        Resource::DeclinedRefusal,
        Action::MarkEnteredInError,
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures",
        Resource::Disclosure,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/disclosures",
        Resource::Disclosure,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures/{disclosure_id}/told",
        Resource::Disclosure,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
        Resource::Disclosure,
        Action::MarkEnteredInError,
    ),
    (
        "POST",
        "/api/patients/{id}/implants",
        Resource::Implant,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/implants",
        Resource::Implant,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/implants/as-at",
        Resource::Implant,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/implants/{implant_id}",
        Resource::Implant,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/asking-now",
        Resource::AskingNow,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/asking-now",
        Resource::AskingNow,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/asking-now/{record_id}/entered-in-error",
        Resource::AskingNow,
        Action::MarkEnteredInError,
    ),
    (
        "POST",
        "/api/patients/{id}/decision-ability",
        Resource::DecisionAbility,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/decision-ability",
        Resource::DecisionAbility,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/decision-ability/{judgement_id}/entered-in-error",
        Resource::DecisionAbility,
        Action::MarkEnteredInError,
    ),
    (
        "POST",
        "/api/patients/{id}/treatment-refusals",
        Resource::TreatmentRefusal,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/treatment-refusals",
        Resource::TreatmentRefusal,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/treatment-refusals/as-at",
        Resource::TreatmentRefusal,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/treatment-refusals/{refusal_id}",
        Resource::TreatmentRefusal,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/relationships",
        Resource::CareRelationship,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/relationships",
        Resource::CareRelationship,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/relationships/{relationship_id}",
        Resource::CareRelationship,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/referrals",
        Resource::Referral,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/referrals",
        Resource::Referral,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/referrals/as-at",
        Resource::Referral,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/referrals/{referral_id}",
        Resource::Referral,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/events",
        Resource::Referral,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        Resource::Condition,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        Resource::Condition,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/referrals/{referral_id}/suspicion",
        Resource::Condition,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
        Resource::Condition,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
        Resource::Condition,
        Action::Update,
    ),
    (
        "GET",
        "/api/death-reports",
        Resource::DeathReports,
        Action::Search,
    ),
    (
        "GET",
        "/api/death-reports/count",
        Resource::DeathReports,
        Action::Search,
    ),
    (
        "GET",
        "/api/disclosure-reviews",
        Resource::DisclosureReviews,
        Action::Search,
    ),
    ("GET", "/api/aggregates", Resource::Aggregates, Action::Read),
    (
        "GET",
        "/api/disclosure-reviews/count",
        Resource::DisclosureReviews,
        Action::Search,
    ),
    (
        "GET",
        "/api/overdue-reviews",
        Resource::OverdueReviews,
        Action::Search,
    ),
    (
        "GET",
        "/api/overdue-reviews/count",
        Resource::OverdueReviews,
        Action::Search,
    ),
    (
        "GET",
        "/api/referrals/worklist",
        Resource::ReferralWorklist,
        Action::Search,
    ),
    ("GET", "/api/tasks", Resource::Tasks, Action::Search),
    ("GET", "/api/tokens", Resource::ApiToken, Action::Search),
    ("POST", "/api/tokens", Resource::ApiToken, Action::Create),
    (
        "POST",
        "/api/tokens/{token_id}/description",
        Resource::ApiToken,
        Action::Update,
    ),
    (
        "POST",
        "/api/tokens/{token_id}/revoke",
        Resource::ApiToken,
        Action::Update,
    ),
    ("POST", "/api/tasks/dry-run", Resource::Tasks, Action::Read),
    (
        "POST",
        "/api/tasks/{task_id}/close",
        Resource::Tasks,
        Action::Update,
    ),
    (
        "GET",
        "/api/referrals/worklist/count",
        Resource::ReferralWorklist,
        Action::Search,
    ),
    (
        "POST",
        "/api/referrals/{referral_id}/acknowledge",
        Resource::ReferralWorklist,
        Action::Update,
    ),
    (
        "GET",
        "/api/watch-list",
        Resource::OwnWatchList,
        Action::Search,
    ),
    (
        "GET",
        "/api/patients/{id}/watch-list",
        Resource::WatchList,
        Action::Search,
    ),
    (
        "POST",
        "/api/patients/{id}/watch-list",
        Resource::WatchList,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/watch-list/{entry_id}",
        Resource::WatchList,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/allergies/as-at",
        Resource::AllergyIntolerance,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/problems",
        Resource::Condition,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/problems",
        Resource::Condition,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/problems/as-at",
        Resource::Condition,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/problems/{problem_id}",
        Resource::Condition,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/problems/{problem_id}/versions",
        Resource::Condition,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/problems/{problem_id}/labels",
        Resource::Condition,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/problems/{problem_id}/labels",
        Resource::Condition,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history",
        Resource::RelativeHistory,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/relative-history",
        Resource::RelativeHistory,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/as-at",
        Resource::RelativeHistory,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/relative-history/{entry_id}",
        Resource::RelativeHistory,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/{entry_id}/versions",
        Resource::RelativeHistory,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/relative-history/{entry_id}/labels",
        Resource::RelativeHistory,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/relative-history/{entry_id}/labels",
        Resource::RelativeHistory,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing",
        Resource::CompatibilityTyping,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/compatibility-typing",
        Resource::CompatibilityTyping,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/as-at",
        Resource::CompatibilityTyping,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/compatibility-typing/{typing_id}",
        Resource::CompatibilityTyping,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/{typing_id}/versions",
        Resource::CompatibilityTyping,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/compatibility-typing/{typing_id}/labels",
        Resource::CompatibilityTyping,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/compatibility-typing/{typing_id}/labels",
        Resource::CompatibilityTyping,
        Action::Update,
    ),
    (
        "POST",
        "/api/referral-messages",
        Resource::ReferralQueue,
        Action::Create,
    ),
    (
        "GET",
        "/api/referral-queue",
        Resource::ReferralQueue,
        Action::Search,
    ),
    (
        "GET",
        "/api/referral-queue/count",
        Resource::ReferralQueue,
        Action::Search,
    ),
    (
        "GET",
        "/api/referral-queue/{id}",
        Resource::ReferralQueue,
        Action::Read,
    ),
    (
        "POST",
        "/api/referral-queue/{id}/clear",
        Resource::ReferralQueue,
        Action::Update,
    ),
    (
        "GET",
        "/api/openapi.json",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/metadata",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/Patient",
        Resource::PatientIdentity,
        Action::Search,
    ),
    (
        "POST",
        "/fhir/R4/Patient",
        Resource::PatientIdentity,
        Action::Create,
    ),
    (
        "GET",
        "/fhir/R4/Patient/{id}",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "POST",
        "/fhir/R4/Patient/$match",
        Resource::PatientIdentity,
        Action::Search,
    ),
    (
        "PUT",
        "/fhir/R4/Patient/{id}",
        Resource::PatientIdentity,
        Action::Update,
    ),
    (
        "GET",
        "/fhir/R5/metadata",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/Patient",
        Resource::PatientIdentity,
        Action::Search,
    ),
    (
        "GET",
        "/fhir/R5/Patient/{id}",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/AllergyIntolerance",
        Resource::AllergyIntolerance,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/Condition",
        Resource::Condition,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/Condition/{id}",
        Resource::Condition,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/Condition/{id}",
        Resource::Condition,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/Condition",
        Resource::Condition,
        Action::Read,
    ),
    ("GET", "/fhir/R5/Flag", Resource::Adjustment, Action::Search),
    ("GET", "/fhir/R4/Flag", Resource::Adjustment, Action::Search),
    ("GET", "/fhir/R4/Device", Resource::Implant, Action::Read),
    (
        "GET",
        "/fhir/R4/Device/{id}",
        Resource::Implant,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/Device/{id}",
        Resource::Implant,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/DeviceAssociation",
        Resource::Implant,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R5/Observation",
        Resource::Observation,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/AllergyIntolerance",
        Resource::AllergyIntolerance,
        Action::Read,
    ),
    (
        "GET",
        "/fhir/R4/Observation",
        Resource::Observation,
        Action::Read,
    ),
    (
        "GET",
        "/api/feed/refusals",
        Resource::FeedQueue,
        Action::Search,
    ),
    (
        "GET",
        "/api/feed/refusals/count",
        Resource::FeedQueue,
        Action::Search,
    ),
    ("GET", "/api/feed/health", Resource::FeedQueue, Action::Read),
    (
        "GET",
        "/api/feed/refusals/{id}",
        Resource::FeedQueue,
        Action::Read,
    ),
    (
        "POST",
        "/api/feed/refusals/{id}/resolve",
        Resource::FeedQueue,
        Action::Update,
    ),
    (
        "POST",
        "/api/feed/dry-run",
        Resource::FeedQueue,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/break-glass",
        Resource::BreakGlass,
        Action::Create,
    ),
    (
        "GET",
        "/api/break-glass/reviews",
        Resource::BreakGlass,
        Action::Search,
    ),
    (
        "GET",
        "/api/break-glass/reviews/count",
        Resource::BreakGlass,
        Action::Search,
    ),
    (
        "POST",
        "/api/break-glass/reviews/{id}",
        Resource::BreakGlass,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/merge",
        Resource::PatientLink,
        Action::Create,
    ),
    (
        "POST",
        "/api/patients/{id}/unmerge",
        Resource::PatientLink,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/links",
        Resource::PatientLink,
        Action::Read,
    ),
    (
        "GET",
        "/api/patient-links/clashes",
        Resource::PatientLink,
        Action::Search,
    ),
    (
        "GET",
        "/api/patients/{id}/allergies",
        Resource::AllergyIntolerance,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/allergies",
        Resource::AllergyIntolerance,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/allergies/{allergy_id}",
        Resource::AllergyIntolerance,
        Action::Update,
    ),
    (
        "PUT",
        "/api/patients/{id}/allergy-statement",
        Resource::AllergyIntolerance,
        Action::Create,
    ),
    (
        "GET",
        "/api/patients/{id}/adjustments",
        Resource::Adjustment,
        Action::Search,
    ),
    (
        "GET",
        "/api/patients/{id}/adjustments/as-at",
        Resource::Adjustment,
        Action::Search,
    ),
    (
        "POST",
        "/api/patients/{id}/adjustments",
        Resource::Adjustment,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/adjustments/{adjustment_id}",
        Resource::Adjustment,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/death",
        Resource::DeathAssertion,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/death/assertions",
        Resource::DeathAssertion,
        Action::Search,
    ),
    (
        "POST",
        "/api/patients/{id}/death/assertions",
        Resource::DeathAssertion,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/death/assertions/{assertion_id}",
        Resource::DeathAssertion,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/amendments",
        Resource::Amendment,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/amendments",
        Resource::Amendment,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/amendments/{amendment_id}",
        Resource::Amendment,
        Action::Update,
    ),
    ("GET", "/api/hazards", Resource::Hazard, Action::Read),
    ("POST", "/api/hazards", Resource::Hazard, Action::Create),
    (
        "PUT",
        "/api/hazards/{hazard_id}",
        Resource::Hazard,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/observations",
        Resource::Observation,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/observations/as-at",
        Resource::Observation,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/observations/average",
        Resource::Observation,
        Action::Read,
    ),
    (
        "POST",
        "/api/patients/{id}/observations",
        Resource::Observation,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/observations/{observation_id}",
        Resource::Observation,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/assessments",
        Resource::QuestionnaireResponse,
        Action::Search,
    ),
    (
        "POST",
        "/api/patients/{id}/assessments",
        Resource::QuestionnaireResponse,
        Action::Create,
    ),
    (
        "POST",
        "/api/patients/{id}/assessments/{assessment_id}/entered-in-error",
        Resource::QuestionnaireResponse,
        Action::MarkEnteredInError,
    ),
    (
        "GET",
        "/api/patients/{id}/results",
        Resource::DiagnosticReport,
        Action::Search,
    ),
    (
        "GET",
        "/api/patients/{id}/results/as-at",
        Resource::DiagnosticReport,
        Action::Search,
    ),
    (
        "POST",
        "/api/patients/{id}/results",
        Resource::DiagnosticReport,
        Action::Create,
    ),
    (
        "PUT",
        "/api/patients/{id}/results/{result_id}",
        Resource::DiagnosticReport,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/results/{result_id}/sign-off",
        Resource::DiagnosticReport,
        Action::Update,
    ),
    (
        "GET",
        "/api/patients/{id}/observations/{observation_id}/versions",
        Resource::Observation,
        Action::Read,
    ),
    (
        "GET",
        "/api/patients/{id}/photo",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "PUT",
        "/api/patients/{id}/photo",
        Resource::PatientIdentity,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/photo/withdraw",
        Resource::PatientIdentity,
        Action::Update,
    ),
    (
        "POST",
        "/api/patients/{id}/printed",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/api/me/patients",
        Resource::PatientIdentity,
        Action::Read,
    ),
    (
        "GET",
        "/api/me/patients/{id}/access-log",
        Resource::PatientIdentity,
        Action::Read,
    ),
];

/// Whether `path` matches `template`.
#[must_use]
pub fn template_matches(template: &str, path: &str) -> bool {
    let mut t = template.split('/');
    let mut p = path.split('/');
    loop {
        match (t.next(), p.next()) {
            (None, None) => return true,
            (Some(t), Some(p)) => {
                let wildcard = t.starts_with('{') && t.ends_with('}');
                if wildcard {
                    if p.is_empty() {
                        return false;
                    }
                } else if t != p {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// The entry for a request, with the template that matched.
#[must_use]
pub fn lookup(method: &Method, path: &str) -> Option<(&'static str, Requirement)> {
    TABLE
        .iter()
        .find(|(m, template, _, _)| *m == method.as_str() && template_matches(template, path))
        .map(|(_, template, resource, action)| {
            (
                *template,
                Requirement {
                    resource: *resource,
                    action: *action,
                },
            )
        })
}

/// The FHIR RESTful interaction a route performs, or `None` when it is not one (a `POST` that computes,
/// an export). Both the method and the table must agree, so an operation posted to a route is not
/// taken for a create.
#[must_use]
pub fn interaction(method: &Method, action: Action) -> Option<&'static str> {
    match (method.as_str(), action) {
        ("GET", Action::Read) => Some("read"),
        ("GET", Action::Search) => Some("search-type"),
        ("POST", Action::Create) => Some("create"),
        ("PUT", Action::Update) => Some("update"),
        ("PATCH", Action::Update) => Some("patch"),
        _ => None,
    }
}

/// Normalise a framework route (`/api/patients/:id` or `{id}`) to the table's `{id}` style.
#[must_use]
pub fn normalise(uri: &str) -> String {
    uri.split('/')
        .map(|s| match s.strip_prefix(':') {
            Some(name) => format!("{{{name}}}"),
            None => s.to_string(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mounted_route_has_a_method() {
        let all = mounted();
        assert!(all.len() > 50, "only {} routes", all.len());
        assert!(all.contains(&("GET".to_string(), "/_health/live".to_string())));
        assert!(all.iter().all(|(m, p)| !m.is_empty() && p.starts_with('/')));
    }

    #[test]
    fn templates_match_whole_segments() {
        assert!(template_matches(
            "/api/patients/compare",
            "/api/patients/compare"
        ));
        assert!(!template_matches(
            "/api/patients/compare",
            "/api/patients/compare/x"
        ));
        assert!(!template_matches("/api/patients/compare", "/api/patients"));
        assert!(template_matches("/api/patients/{id}", "/api/patients/42"));
        assert!(!template_matches("/api/patients/{id}", "/api/patients/"));
        assert!(!template_matches(
            "/api/patients/{id}",
            "/api/patients/42/x"
        ));
    }

    #[test]
    fn lookup_is_by_method_and_path() {
        assert!(lookup(&Method::POST, "/api/patients/compare").is_some());
        assert!(lookup(&Method::DELETE, "/api/patients/compare").is_none());
        assert!(
            lookup(&Method::DELETE, "/api/patients/42").is_none(),
            "there is no delete"
        );
        assert!(lookup(&Method::POST, "/api/unknown").is_none());
        // Traversal-ish paths do not match a table entry by accident.
        assert!(lookup(&Method::POST, "/api/patients/compare/../x").is_none());
    }

    #[test]
    fn an_interaction_needs_the_method_and_the_table_to_agree() {
        assert_eq!(interaction(&Method::GET, Action::Read), Some("read"));
        assert_eq!(
            interaction(&Method::GET, Action::Search),
            Some("search-type")
        );
        assert_eq!(interaction(&Method::POST, Action::Create), Some("create"));
        assert_eq!(interaction(&Method::PUT, Action::Update), Some("update"));
        assert_eq!(interaction(&Method::PATCH, Action::Update), Some("patch"));
        assert_eq!(interaction(&Method::POST, Action::Search), None);
        assert_eq!(interaction(&Method::POST, Action::Update), None);
        assert_eq!(interaction(&Method::GET, Action::Export), None);
    }

    #[test]
    fn framework_params_normalise() {
        assert_eq!(normalise("/api/patients/:id/x"), "/api/patients/{id}/x");
        assert_eq!(normalise("/api/patients/{id}"), "/api/patients/{id}");
    }
}

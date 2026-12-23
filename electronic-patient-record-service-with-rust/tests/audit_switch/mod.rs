//! Shared by the audit-refusal tests (CQ-39): a trigger on `audit_events` that fails the insert while a switch
//! is on, the row counts of every store a write route changes, and `refused_then_accepted`, which sends one
//! request with the audit insert failing and again with it working.
#![allow(dead_code)]

use axum::http::StatusCode;
use sqlx::Row;
use sqlx::{AssertSqlSafe, PgPool};
use std::future::Future;

/// The write routes driven with login off (`http_audit_refusal.rs`), spelled as in `routes::TABLE`.
pub const LOGIN_OFF: [&str; 69] = [
    "POST /api/patients",
    "PUT /api/patients/{id}",
    "POST /fhir/R4/Patient",
    "POST /fhir/R4/Patient/$match",
    "PUT /fhir/R4/Patient/{id}",
    "POST /api/patients/{id}/allergies",
    "PUT /api/patients/{id}/allergies/{allergy_id}",
    "PUT /api/patients/{id}/allergy-statement",
    "POST /api/patients/{id}/problems",
    "PUT /api/patients/{id}/problems/{problem_id}",
    "POST /api/patients/{id}/problems/{problem_id}/labels",
    "POST /api/patients/{id}/relative-history",
    "PUT /api/patients/{id}/relative-history/{entry_id}",
    "POST /api/patients/{id}/relative-history/{entry_id}/labels",
    "POST /api/patients/{id}/compatibility-typing",
    "PUT /api/patients/{id}/compatibility-typing/{typing_id}",
    "POST /api/patients/{id}/compatibility-typing/{typing_id}/labels",
    "POST /api/patients/{id}/referrals",
    "POST /api/patients/{id}/referrals/{referral_id}/events",
    "POST /api/patients/{id}/referrals/{referral_id}/suspicion",
    "PUT /api/patients/{id}/referrals/{referral_id}/suspicion",
    "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome",
    "POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error",
    "POST /api/patients/{id}/watch-list",
    "PUT /api/patients/{id}/watch-list/{entry_id}",
    "POST /api/referrals/{referral_id}/acknowledge",
    "POST /api/referral-messages",
    "POST /api/referral-queue/{id}/clear",
    "POST /api/patients/{id}/observations",
    "PUT /api/patients/{id}/observations/{observation_id}",
    "POST /api/patients/{id}/assessments",
    "POST /api/patients/{id}/assessments/{assessment_id}/entered-in-error",
    "POST /api/patients/{id}/results",
    "PUT /api/patients/{id}/results/{result_id}",
    "POST /api/patients/{id}/results/{result_id}/sign-off",
    "POST /api/patients/{id}/amendments",
    "PUT /api/patients/{id}/amendments/{amendment_id}",
    "POST /api/patients/{id}/adjustments",
    "PUT /api/patients/{id}/adjustments/{adjustment_id}",
    "POST /api/patients/{id}/death/assertions",
    "PUT /api/patients/{id}/death/assertions/{assertion_id}",
    "POST /api/hazards",
    "PUT /api/hazards/{hazard_id}",
    "PUT /api/patients/{id}/photo",
    "POST /api/patients/{id}/photo/withdraw",
    "POST /api/patients/{id}/consents",
    "PUT /api/patients/{id}/consents/{consent_id}",
    "POST /api/patients/{id}/treatment-refusals",
    "PUT /api/patients/{id}/treatment-refusals/{refusal_id}",
    "POST /api/patients/{id}/decision-ability",
    "POST /api/patients/{id}/decision-ability/{judgement_id}/entered-in-error",
    "POST /api/patients/{id}/asking-now",
    "POST /api/patients/{id}/asking-now/{record_id}/entered-in-error",
    "POST /api/patients/{id}/declined-refusals",
    "POST /api/patients/{id}/declined-refusals/{decline_id}/entered-in-error",
    "POST /api/patients/{id}/disclosures",
    "POST /api/patients/{id}/disclosures/{disclosure_id}/told",
    "POST /api/patients/{id}/disclosures/{disclosure_id}/entered-in-error",
    "POST /api/patients/{id}/speakers",
    "PUT /api/patients/{id}/speakers/{speaker_id}",
    "POST /api/patients/{id}/implants",
    "PUT /api/patients/{id}/implants/{implant_id}",
    "POST /api/patients/{id}/relationships",
    "PUT /api/patients/{id}/relationships/{relationship_id}",
    "POST /api/patients/{id}/merge",
    "POST /api/patients/{id}/unmerge",
    "POST /api/tokens",
    "POST /api/tokens/{token_id}/description",
    "POST /api/tokens/{token_id}/revoke",
];

/// The write routes driven with login on (`http_audit_refusal_roles.rs`).
pub const LOGIN_ON: [&str; 5] = [
    "POST /api/patients/{id}/break-glass",
    "POST /api/break-glass/reviews/{id}",
    "POST /api/feed/refusals/{id}/resolve",
    "POST /api/tasks/{task_id}/close",
    "POST /api/audit/exports",
];

/// The routes `refused_then_accepted` has been called with.
pub static DRIVEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Every table a write route changes.
pub const STORES: [&str; 41] = [
    "patient_versions",
    "consent_versions",
    "relationship_versions",
    "allergy_versions",
    "allergy_assertion_versions",
    "problem_versions",
    "relative_history_versions",
    "typing_versions",
    "entry_labels",
    "observation_versions",
    "result_versions",
    "result_signoffs",
    "assessment_versions",
    "referral_suspicion_versions",
    "referral_suspicion_outcomes",
    "referral_suspicion_outcome_errors",
    "watch_entry_versions",
    "amendment_versions",
    "adjustment_versions",
    "death_assertion_versions",
    "hazard_versions",
    "patient_photos",
    "patient_link_versions",
    "break_glass_grants",
    "break_glass_reviews",
    "feed_refusal_resolutions",
    "referral_acknowledgements",
    "referral_unmatched",
    "referral_unmatched_clearances",
    "task_versions",
    "api_tokens",
    "api_token_versions",
    "treatment_refusal_versions",
    "decision_ability_versions",
    "asking_now_versions",
    "declined_refusal_versions",
    "disclosure_versions",
    "unseen_writes",
    "speaker_versions",
    "implant_versions",
    "export_jobs",
];

pub async fn sql(db: &PgPool, text: &str) {
    sqlx::raw_sql(AssertSqlSafe(text.to_string()))
        .execute(db)
        .await
        .unwrap();
}

pub async fn counts(db: &PgPool) -> Vec<i64> {
    let mut out = Vec::new();
    for table in STORES.iter().chain(["audit_events"].iter()) {
        let row = sqlx::query(AssertSqlSafe(format!("SELECT count(*) AS n FROM {table}")))
            .fetch_optional(db)
            .await
            .unwrap()
            .unwrap();
        out.push(row.try_get::<i64, _>("n").unwrap());
    }
    out
}

/// Install the switch and its trigger. The switch starts off.
pub async fn install(db: &PgPool) {
    sql(
        db,
        "DROP TRIGGER IF EXISTS epr_test_audit_refuse ON audit_events",
    )
    .await;
    sql(db, "DROP TABLE IF EXISTS epr_test_audit_switch").await;
    sql(
        db,
        "CREATE TABLE epr_test_audit_switch (fail BOOLEAN NOT NULL)",
    )
    .await;
    sql(db, "INSERT INTO epr_test_audit_switch VALUES (false)").await;
    sql(
        db,
        "CREATE OR REPLACE FUNCTION epr_test_audit_refuse() RETURNS trigger AS $$
         BEGIN
           IF (SELECT fail FROM epr_test_audit_switch LIMIT 1) THEN
             RAISE EXCEPTION 'audit row refused by test';
           END IF;
           RETURN NEW;
         END $$ LANGUAGE plpgsql",
    )
    .await;
    sql(
        db,
        "CREATE TRIGGER epr_test_audit_refuse BEFORE INSERT ON audit_events
         FOR EACH ROW EXECUTE FUNCTION epr_test_audit_refuse()",
    )
    .await;
}

pub async fn uninstall(db: &PgPool) {
    sql(
        db,
        "DROP TRIGGER IF EXISTS epr_test_audit_refuse ON audit_events",
    )
    .await;
    sql(db, "DROP FUNCTION IF EXISTS epr_test_audit_refuse()").await;
    sql(db, "DROP TABLE IF EXISTS epr_test_audit_switch").await;
}

/// Send the request with the audit insert failing, check it was refused and changed nothing, then
/// send it again with audit working and check it is accepted.
pub async fn refused_then_accepted<F, Fut>(db: &PgPool, route: &str, send: F)
where
    F: Fn() -> Fut,
    Fut: Future<Output = (StatusCode, String)>,
{
    DRIVEN.lock().unwrap().push(route.to_string());
    let before = counts(db).await;
    sql(db, "UPDATE epr_test_audit_switch SET fail = true").await;
    let (status, body) = send().await;
    // Off again before anything can fail an assertion and leave it on.
    sql(db, "UPDATE epr_test_audit_switch SET fail = false").await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "{route}: a write whose audit row cannot be written must be refused: {body}"
    );
    assert_eq!(
        counts(db).await,
        before,
        "{route}: the refused write left a row behind"
    );
    let (status, body) = send().await;
    assert!(
        status.is_success(),
        "{route}: the same request must succeed once audit works ({status}): {body}"
    );
    assert_ne!(
        counts(db).await,
        before,
        "{route}: the accepted write stored nothing"
    );
}

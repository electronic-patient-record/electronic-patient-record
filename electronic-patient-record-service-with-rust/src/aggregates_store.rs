//! The counts behind the anonymous aggregates (AR-1): whole-application totals, each one number, never a row about a
//! person. Suppression and rounding are the domain's (`aggregates.rs`); this module only counts.

use crate::patients_store::StoreError;
use crate::pool::Db;
use crate::store::db_err;
use sqlx::Row;

/// The measures, in the order they are reported: each a stable name and the SQL that counts it. Every query returns
/// one row with one `bigint` named `n`, and none returns or groups by anything about a person.
pub const MEASURES: [(&str, &str); 6] = [
    (
        "patients-on-record",
        "SELECT count(*)::bigint AS n FROM patient_current",
    ),
    (
        "patients-registered-last-12-months",
        "SELECT count(*)::bigint AS n FROM patient_versions \
         WHERE version = 1 AND recorded_at >= now() - interval '12 months'",
    ),
    (
        "audited-requests-last-30-days",
        "SELECT count(*)::bigint AS n FROM audit_events WHERE recorded_at >= now() - interval '30 days'",
    ),
    (
        "refused-requests-last-30-days",
        "SELECT count(*)::bigint AS n FROM audit_events \
         WHERE outcome <> 0 AND recorded_at >= now() - interval '30 days'",
    ),
    (
        "break-glass-grants-last-12-months",
        "SELECT count(*)::bigint AS n FROM break_glass_grants WHERE granted_at >= now() - interval '12 months'",
    ),
    (
        "disclosures-outside-last-12-months",
        "SELECT count(*)::bigint AS n FROM disclosure_versions \
         WHERE version = 1 AND recorded_at >= now() - interval '12 months'",
    ),
];

/// Count every measure, in [`MEASURES`] order.
///
/// # Errors
///
/// A [`StoreError`] when the database cannot be read.
pub async fn counts(db: impl Into<Db<'_>>) -> Result<Vec<(&'static str, u64)>, StoreError> {
    let mut conn = db
        .into()
        .acquire()
        .await
        .map_err(|e| db_err("aggregates", e))?;
    let mut out = Vec::with_capacity(MEASURES.len());
    for (name, sql) in MEASURES {
        let row = sqlx::query(sql)
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| db_err("aggregates", e))?;
        let n: i64 = row.try_get("n").map_err(|e| db_err("aggregates", e))?;
        out.push((name, u64::try_from(n).unwrap_or(0)));
    }
    Ok(out)
}

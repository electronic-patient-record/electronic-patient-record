//! The counts behind the anonymous aggregates (AR-1): whole-application totals, each one number, never a row about a
//! person. Suppression and rounding are the domain's (`aggregates.rs`); this module only counts. A drill or test record
//! (EC-10) is not a patient, so neither it nor what was done on it is counted; the two counts of audited requests are of
//! the service's use, and a drill's requests are in them.

use crate::patients_store::StoreError;
use crate::pool::Db;
use crate::store::db_err;
use sqlx::Row;

/// The measures, in the order they are reported: each a stable name and the SQL that counts it. Every query returns
/// one row with one `bigint` named `n`, and none returns or groups by anything about a person.
pub const MEASURES: [(&str, &str); 6] = [
    (
        "patients-on-record",
        "SELECT count(*)::bigint AS n FROM patient_current WHERE NOT drill",
    ),
    (
        "patients-registered-last-12-months",
        "SELECT count(*)::bigint AS n FROM patient_versions \
         WHERE version = 1 AND NOT drill AND recorded_at >= now() - interval '12 months'",
    ),
    (
        "audited-requests-last-30-days",
        "SELECT count(*)::bigint AS n FROM audit_events_all WHERE recorded_at >= now() - interval '30 days'",
    ),
    (
        "refused-requests-last-30-days",
        "SELECT count(*)::bigint AS n FROM audit_events_all \
         WHERE outcome <> 0 AND recorded_at >= now() - interval '30 days'",
    ),
    (
        "break-glass-grants-last-12-months",
        "SELECT count(*)::bigint AS n FROM break_glass_grants g WHERE granted_at >= now() - interval '12 months' \
         AND NOT EXISTS (SELECT 1 FROM patient_versions p \
                         WHERE p.patient_id = g.patient_id AND p.version = 1 AND p.drill)",
    ),
    (
        "disclosures-outside-last-12-months",
        "SELECT count(*)::bigint AS n FROM disclosure_versions d \
         WHERE version = 1 AND recorded_at >= now() - interval '12 months' \
         AND NOT EXISTS (SELECT 1 FROM disclosure_versions e \
                         WHERE e.disclosure_id = d.disclosure_id AND e.state = 'entered-in-error') \
         AND NOT EXISTS (SELECT 1 FROM patient_versions p \
                         WHERE p.patient_id = d.patient_id AND p.version = 1 AND p.drill)",
    ),
];

/// Count every measure, in [`MEASURES`] order.
///
/// # Errors
///
/// A [`StoreError`] when a measure cannot be read or returns a negative count.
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
        out.push((name, nonnegative_count(name, n)?));
    }
    Ok(out)
}

/// Only a measured zero may appear as zero in the report.
fn nonnegative_count(name: &str, n: i64) -> Result<u64, StoreError> {
    u64::try_from(n).map_err(|_| db_err("aggregates", format!("negative count for {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negative_count_cannot_be_reported_as_zero() {
        for n in [i64::MIN, -1] {
            assert!(matches!(
                nonnegative_count("patients-on-record", n),
                Err(StoreError::Db(message)) if message == "aggregates: negative count for patients-on-record"
            ));
        }
        assert_eq!(nonnegative_count("x", 0).unwrap(), 0);
        assert_eq!(
            nonnegative_count("x", i64::MAX).unwrap(),
            i64::MAX.unsigned_abs()
        );
    }
}

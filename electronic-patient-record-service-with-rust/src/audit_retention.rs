//! Audit retention (task OS-13): monthly partitions of `audit_events` and an archive step that moves, never
//! deletes (migration 18 holds the SQL). The maintenance loop makes the partitions ahead of time, because
//! an insert with no partition fails and an access that cannot be audited does not happen. Rows older than
//! `EPR_AUDIT_ARCHIVE_AFTER_MONTHS` (12 when unset: OQ-OS7, decided 2026-12-09; `never` turns it off) are archived:
//! they leave `audit_events`, and a patient's access log and the audit search still list them through the
//! `audit_events_all` view (hazard H-042).

use crate::pool::Db;
use sqlx::{PgPool, Row};

/// Months of partitions made ahead.
pub const MONTHS_AHEAD: i32 = 24;

/// How often the maintenance loop runs.
const EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// The months of audit rows kept online when `EPR_AUDIT_ARCHIVE_AFTER_MONTHS` is unset (OQ-OS7: one year).
pub const DEFAULT_MONTHS: u32 = 12;

/// The most months of audit rows `EPR_AUDIT_ARCHIVE_AFTER_MONTHS` may keep online.
const MAX_MONTHS: u32 = 1200;

/// A displayable error as the text the callers return.
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Make the partitions for this month and the next `months_ahead`; how many were made.
///
/// # Errors
///
/// The database's message.
pub async fn ensure_partitions(db: impl Into<Db<'_>>, months_ahead: i32) -> Result<i32, String> {
    let mut conn = db.into().acquire().await.map_err(err)?;
    let db = &mut *conn;
    sqlx::query("SELECT audit_ensure_partitions($1) AS made")
        .bind(months_ahead)
        .fetch_optional(&mut *db)
        .await
        .map_err(err)?
        .ok_or_else(|| "no answer".to_string())?
        .try_get("made")
        .map_err(err)
}

/// `EPR_AUDIT_ARCHIVE_AFTER_MONTHS`: unset or blank is [`DEFAULT_MONTHS`]; `never` is never archive (`None`);
/// otherwise 1 to 1200.
///
/// # Errors
///
/// A value that is not `never` or a whole number from 1 to 1200.
pub fn parse_archive_months(value: Option<&str>) -> Result<Option<u32>, String> {
    match value.map(str::trim) {
        None | Some("") => Ok(Some(DEFAULT_MONTHS)),
        Some("never") => Ok(None),
        Some(v) => match v.parse::<u32>() {
            Ok(n) if (1..=MAX_MONTHS).contains(&n) => Ok(Some(n)),
            _ => Err(format!(
                "EPR_AUDIT_ARCHIVE_AFTER_MONTHS must be never or a whole number from 1 to {MAX_MONTHS}, not {v:?}"
            )),
        },
    }
}

/// The setting from the environment.
///
/// # Errors
///
/// See [`parse_archive_months`].
pub fn archive_months_from_env() -> Result<Option<u32>, String> {
    parse_archive_months(crate::runtime::setting("EPR_AUDIT_ARCHIVE_AFTER_MONTHS").as_deref())
}

/// The advisory-lock key of the maintenance job: one replica at a time runs it (PR-4).
pub const LOCK_KEY: i64 = 0x4550_5241_5544_4954;

/// What one run of the job did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// Another replica held the lock; this one did nothing.
    Skipped,
    /// This replica ran the job.
    Done {
        /// Partitions made.
        made: i32,
        /// Partitions archived.
        moved: Vec<String>,
    },
}

/// How long a maintenance step waits for a lock before it gives up. While it waits for the trail, every audit row
/// queues behind it, so the wait is short and the step is tried again in the next round (AD-51).
const LOCK_TIMEOUT: &str = "SET LOCAL lock_timeout = '5s'";

/// A transaction holding the job's advisory lock, with the lock timeout set, or `None` if another replica holds it.
async fn locked(db: &PgPool) -> Result<Option<sqlx::Transaction<'static, sqlx::Postgres>>, String> {
    let mut tx = db.begin().await.map_err(err)?;
    let got: bool = sqlx::query("SELECT pg_try_advisory_xact_lock($1) AS got")
        .bind(LOCK_KEY)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?
        .ok_or_else(|| "no answer".to_string())?
        .try_get("got")
        .map_err(err)?;
    if !got {
        return Ok(None);
    }
    sqlx::query(LOCK_TIMEOUT)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    Ok(Some(tx))
}

/// Where the oldest partition old enough to archive ends, if there is one.
async fn oldest_to_archive(
    db: &mut sqlx::PgConnection,
    months: u32,
) -> Result<Option<String>, String> {
    let months = i32::try_from(months).map_err(err)?;
    let row = sqlx::query(
        r"SELECT upper_bound::text AS upper_bound FROM (
              SELECT substring(pg_get_expr(c.relpartbound, c.oid) from 'TO \(''([^'']+)''\)')::timestamptz AS upper_bound
              FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
              WHERE i.inhparent = 'audit_events'::regclass) p
           WHERE upper_bound <= ((date_trunc('month', now() AT TIME ZONE 'UTC') - make_interval(months => $1))
                                 AT TIME ZONE 'UTC')
           ORDER BY p.upper_bound LIMIT 1",
    )
    .bind(months)
    .fetch_optional(db)
    .await
    .map_err(err)?;
    row.map(|r| r.try_get("upper_bound").map_err(err))
        .transpose()
}

/// Run the job once: make the partitions, then archive when asked, each step in its own transaction under the job's
/// advisory lock, taken without waiting. A replica that finds the lock taken does nothing (two replicas used to race:
/// the second archive failed with "relation does not exist" and was logged as an error).
///
/// The partitions are committed first, so that a failing archive does not undo them, and the archive moves one
/// partition in each transaction, so that its rows are counted before anything locks the whole trail (AD-51).
///
/// # Errors
///
/// The database's message; the step that failed is rolled back, and the ones before it stand.
pub async fn run_once(
    db: &PgPool,
    months_ahead: i32,
    archive_after_months: Option<u32>,
) -> Result<Ran, String> {
    let Some(mut tx) = locked(db).await? else {
        return Ok(Ran::Skipped);
    };
    let made = ensure_partitions(&mut *tx, months_ahead).await?;
    tx.commit().await.map_err(err)?;
    let mut moved = Vec::new();
    if let Some(months) = archive_after_months {
        // Another replica that has taken the lock since does the rest.
        while let Some(mut tx) = locked(db).await? {
            let Some(upper_bound) = oldest_to_archive(&mut tx, months).await? else {
                break;
            };
            let step: Vec<String> =
                sqlx::query("SELECT audit_archive_before($1::timestamptz) AS moved")
                    .bind(upper_bound)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(err)?
                    .ok_or_else(|| "no answer".to_string())?
                    .try_get("moved")
                    .map_err(err)?;
            if step.is_empty() {
                return Err("a partition old enough to archive was not moved".into());
            }
            tx.commit().await.map_err(err)?;
            moved.extend(step);
        }
    }
    Ok(Ran::Done { made, moved })
}

/// Make the partitions, and archive when asked, now and every few hours. A failure is logged and the loop
/// carries on. Only one replica runs each round ([`run_once`]).
pub async fn run_loop(db: PgPool, archive_after_months: Option<u32>) {
    let mut tick = tokio::time::interval(EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        match run_once(&db, MONTHS_AHEAD, archive_after_months).await {
            Ok(Ran::Skipped) => {
                tracing::debug!("audit maintenance skipped: another replica is running it")
            }
            Ok(Ran::Done { made, moved }) => {
                if made > 0_i32 {
                    tracing::info!(made, "audit partitions made");
                }
                if !moved.is_empty() {
                    tracing::warn!(partitions = ?moved, "audit partitions archived");
                }
            }
            Err(e) => tracing::error!(error = %e, "audit maintenance failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archiving_is_after_a_year_unless_set_never_turns_it_off_and_nonsense_is_refused() {
        assert_eq!(parse_archive_months(None), Ok(Some(12)));
        assert_eq!(parse_archive_months(Some("  ")), Ok(Some(12)));
        assert_eq!(parse_archive_months(Some(" 24 ")), Ok(Some(24)));
        assert_eq!(parse_archive_months(Some(" never ")), Ok(None));
        for bad in ["0", "1201", "-1", "a year", "Never", "off"] {
            assert!(parse_archive_months(Some(bad)).is_err(), "{bad:?}");
        }
    }
}

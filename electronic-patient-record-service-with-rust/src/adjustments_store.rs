//! Reasonable adjustments (PA-6): the append-only store behind the rules in [`crate::adjustments`]. Every
//! change is a new version; nothing is edited, so what a person needed stays in the history.
//!
//! Reads follow a merge by provenance: an adjustment on a record merged away counts for the surviving
//! record. The routes are in `controllers/adjustments.rs`.

use crate::adjustments::{self, Adjustment, Change, Refusal};
use crate::death::Answer;
use crate::death_store;
use crate::ids;
use crate::links;
use crate::page::Page;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Connection, Row};

crate::store_errors!("adjustments");

/// One adjustment as stored, with what a reader needs beside it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredAdjustment {
    /// Server id, the same for every version.
    pub id: String,
    /// The patient it was recorded on.
    pub patient_id: String,
    /// 1 when first recorded.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// When this version was written (UTC). For an ended adjustment, when it ended.
    pub recorded_at: String,
    /// The adjustment after this version.
    pub adjustment: Adjustment,
    /// The category of its code.
    pub category: String,
    /// The English words for its code.
    pub display: String,
    /// Whether the date to check it with the person has passed.
    pub overdue: bool,
}

const COLUMNS: &str = "adjustment_id::text AS id, patient_id::text AS patient_id, version, author,
    to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at, body";

/// Read one row into a [`StoredAdjustment`]. A code no longer in the catalogue is still shown, under its
/// code: a need does not vanish because a list changed.
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing or the stored body is unreadable.
fn row_to_stored(row: &PgRow, today: jiff::civil::Date) -> Result<StoredAdjustment, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let adjustment: Adjustment = serde_json::from_value(body).map_err(db_err)?;
    let (category, display) = adjustments::lookup(&adjustment.code)
        .map_or(("other", adjustment.code.as_str()), |(c, d)| (c, d));
    Ok(StoredAdjustment {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        category: category.to_string(),
        display: display.to_string(),
        overdue: adjustments::overdue(&adjustment, today),
        adjustment,
    })
}

/// A refused record or change as the writer's to fix.
pub(crate) fn refused(r: Refusal) -> StoreError {
    StoreError::BadQuery(match r {
        Refusal::UnknownCode => "that adjustment is not in the catalogue".to_string(),
        Refusal::ReasonRequired => "a reason is required".to_string(),
        Refusal::LanguageRequired => "say which language the interpreter is for".to_string(),
        Refusal::NoteTooLong => format!(
            "a note may be at most {} characters",
            adjustments::NOTE_LIMIT
        ),
        Refusal::DateInvalid => "the review date must be a real day, YYYY-MM-DD".to_string(),
        Refusal::DateInPast => "the review date has passed".to_string(),
        Refusal::Ended => "this adjustment has ended".to_string(),
        Refusal::AlreadyActive => "this need is already recorded".to_string(),
        Refusal::LateEntryInvalid => "late_entry.occurred_at must be an RFC 3339 time with an offset, from 1900, and not after the time of writing".to_string(),
    })
}

/// Every adjustment for a patient at its current version, newest first, ended ones included, and those
/// made on a record merged into this one.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn list(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    today: jiff::civil::Date,
) -> Result<Vec<StoredAdjustment>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, &patient.id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM adjustment_current
                 WHERE patient_id = ANY($1::uuid[])
                 ORDER BY recorded_at DESC, adjustment_id"
    )))
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(|r| row_to_stored(r, today)).collect()
}

/// An adjustment as it stood at a past time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdjustmentAt {
    /// The version that was current then. `overdue` is whether its date had passed **then**, on the site's day.
    #[serde(flatten)]
    pub stored: StoredAdjustment,
    /// Whether a later version has been written since, so that this is no longer what the record says.
    pub changed_since: bool,
}

/// The adjustments of a patient record as they stood at `at` (EH-2): for each, the latest version written by then, with
/// those of the records that were merged into this one **then**, newest first. One first written later is not there, and
/// one ended later is there as it was. `day` is the site's day at that time.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
    day: jiff::civil::Date,
) -> Result<Vec<AdjustmentAt>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let records = ids::uuids(&links::linked_ids_at(&mut *conn, patient_id, at).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS},
                 EXISTS (SELECT 1 FROM adjustment_versions n
                         WHERE n.adjustment_id = v.adjustment_id AND n.version > v.version) AS changed_since
                 FROM (SELECT DISTINCT ON (adjustment_id) * FROM adjustment_versions
                       WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
                       ORDER BY adjustment_id, version DESC) v
                 ORDER BY recorded_at DESC, adjustment_id"
    )))
    .bind(records)
    .bind(crate::pg_time::PgTimestamp(at))
    .fetch_all(&mut *conn)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|row| {
            Ok(AdjustmentAt {
                stored: row_to_stored(row, day)?,
                changed_since: row.try_get("changed_since").map_err(db_err)?,
            })
        })
        .collect()
}

/// The most overdue checks a listing returns.
pub const OVERDUE_LIMIT: u64 = 50;

/// A need whose date to check it has passed, across patients (PX-2). A pointer: no code, note or reason,
/// because a code can say something about a person's health and opening the record is subject to consent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverdueReview {
    /// The adjustment.
    pub adjustment_id: String,
    /// The record to open: the surviving record, if the need was recorded on one merged away.
    pub patient_id: String,
    /// The version a review would be made on.
    pub version: i32,
    /// The day that has passed, `YYYY-MM-DD`.
    pub review_by: String,
    /// A report of this person's death stands, confirmed or not, so nobody should ring to check.
    pub contact_held: bool,
}

/// What makes a current adjustment overdue, as SQL with the day as `$1`: the same rule as
/// [`adjustments::overdue`]. The dates are written `YYYY-MM-DD`, so comparing them as text is by day, and
/// one unreadable stored date cannot stop the whole list.
const OVERDUE: &str = "status = 'active' AND body->>'review_by' < $1";

/// Every overdue check, oldest date first, up to [`OVERDUE_LIMIT`].
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn overdue(
    db: impl Into<Db<'_>>,
    today: jiff::civil::Date,
) -> Result<Page<OverdueReview>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT adjustment_id::text AS id, patient_id::text AS patient_id, version,
                body->>'review_by' AS review_by
         FROM adjustment_current WHERE {OVERDUE}
         ORDER BY body->>'review_by', adjustment_id LIMIT $2"
    )))
    .bind(today.to_string())
    .bind(i64::try_from(OVERDUE_LIMIT + 1).map_err(db_err)?)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    // One question for the whole page, not several for each row (AD-57).
    let recorded_on = rows
        .iter()
        .map(|row| row.try_get("patient_id").map_err(db_err))
        .collect::<Result<Vec<String>, _>>()?;
    let merged = links::merged_into_many(&mut *db, &recorded_on).await?;
    let live = recorded_on
        .into_iter()
        .map(|id| merged.get(&id).cloned().unwrap_or(id))
        .collect::<Vec<_>>();
    let answers = death_store::answers_for_many(&mut *db, &live).await?;
    let mut items = Vec::with_capacity(rows.len());
    for (row, patient_id) in rows.iter().zip(live) {
        items.push(OverdueReview {
            adjustment_id: row.try_get("id").map_err(db_err)?,
            contact_held: matches!(answers.get(&patient_id), Some(Answer::Asserted { .. })),
            patient_id,
            version: row.try_get("version").map_err(db_err)?,
            review_by: row.try_get("review_by").map_err(db_err)?,
        });
    }
    Ok(Page::cut(items, OVERDUE_LIMIT))
}

/// How many checks are overdue.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn overdue_count(
    db: impl Into<Db<'_>>,
    today: jiff::civil::Date,
) -> Result<i64, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT count(*)::bigint AS n FROM adjustment_current WHERE {OVERDUE}"
    )))
    .bind(today.to_string())
    .fetch_one(&mut *db)
    .await
    .map_err(db_err)?;
    row.try_get("n").map_err(db_err)
}

/// Store a new adjustment at version 1. The same need twice while the first stands is refused, also for two writers at
/// one moment: they take turns on the patient.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::BadQuery`] (already recorded).
pub async fn record(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    adjustment: &Adjustment,
    today: jiff::civil::Date,
) -> Result<StoredAdjustment, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let patient = patients_store::current(&mut *conn, patient_id).await?;
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &patient.id).await?;
    let db = &mut *tx;
    let standing = list(&mut *db, patient_id, today).await?;
    let repeated = standing.iter().any(|s| {
        s.adjustment.status == adjustments::Status::Active
            && s.adjustment.code == adjustment.code
            && s.adjustment.note == adjustment.note
    });
    if repeated {
        return Err(refused(Refusal::AlreadyActive));
    }
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO adjustment_versions
                   (adjustment_id, version, patient_id, author, status, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4)
                 RETURNING {COLUMNS}"
    )))
    .bind(patient.id)
    .bind(author.to_string())
    .bind(adjustment.status.word())
    .bind(serde_json::to_value(adjustment).map_err(db_err)?)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_stored(&row, today)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

/// One adjustment's current version.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such adjustment for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    adjustment_id: &str,
    today: jiff::civil::Date,
) -> Result<StoredAdjustment, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let adjustment_id = ids::uuid(adjustment_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM adjustment_current
                 WHERE adjustment_id = $1::uuid AND patient_id = ANY($2::uuid[])"
    )))
    .bind(adjustment_id)
    .bind(linked)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_stored(&row, today)
}

/// Append the next version of an adjustment.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`] (stale or racing version),
/// [`StoreError::BadQuery`] (the rules refused the change).
#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
pub async fn change(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    adjustment_id: &str,
    expected_version: i32,
    author: &str,
    what: &Change,
    reason: &str,
    today: jiff::civil::Date,
) -> Result<StoredAdjustment, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let was = current(&mut *db, patient_id, adjustment_id, today).await?;
    if was.version != expected_version {
        return Err(StoreError::Conflict {
            current: was.version,
        });
    }
    let next = adjustments::change(&was.adjustment, what, reason, today).map_err(refused)?;
    let new_version = crate::store::next_version(expected_version)?;
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO adjustment_versions
                   (adjustment_id, version, patient_id, author, status, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6)
                 RETURNING {COLUMNS}"
        )))
        .bind(was.id.clone())
        .bind(new_version)
        .bind(was.patient_id.clone())
        .bind(author.to_string())
        .bind(next.status.word())
        .bind(serde_json::to_value(&next).map_err(db_err)?),
    )
    .await?;
    match appended {
        crate::store::Appended::Row(row) => row_to_stored(&row, today),
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, adjustment_id, today)
                .await?
                .version;
            Err(StoreError::Conflict { current })
        }
    }
}

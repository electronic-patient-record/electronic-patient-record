//! Disclosures of a patient's information to bodies outside the organisation, stored (OM-4, DR-9): append-only versions.
//!
//! A disclosure is never changed. A later version records that the patient was told, when they had not been ([`step`] with [`Step::Told`]),
//! or marks it entered in error, with who and why; it stays, and counts for nothing. Nothing here decides whether to
//! disclose, and nothing here hides a disclosure from staff: what the patient may read is the controller's.

use crate::decision_ability::State;
use crate::disclosure::{self, Disclosure};
use crate::ids;
use crate::links;
use crate::page::Page;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Connection, PgPool, Row};

crate::store_errors!("disclosures");

/// A disclosure, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoredDisclosure {
    /// The server-assigned id (a UUID), the same for every version.
    pub id: String,
    /// The patient record it is recorded on.
    pub patient_id: String,
    /// 1 when recorded; one more for each later step.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// Where it stands.
    pub state: State,
    /// Why it was marked entered in error; `None` while it stands as recorded.
    pub reason: Option<String>,
    /// The disclosure, as it now stands.
    pub disclosure: Disclosure,
}

const COLUMNS: &str = "disclosure_id::text AS id, patient_id::text AS patient_id, version, author, state, reason, body";

fn row_to_stored(row: &PgRow) -> Result<StoredDisclosure, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let state: String = row.try_get("state").map_err(db_err)?;
    Ok(StoredDisclosure {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        state: State::parse(&state)
            .ok_or_else(|| StoreError::Db("an unknown word in disclosure_versions.state".into()))?,
        reason: row.try_get("reason").map_err(db_err)?,
        disclosure: serde_json::from_value(body).map_err(db_err)?,
    })
}

/// Record a disclosure, at version 1. The caller has validated it ([`disclosure::validate`]).
///
/// # Errors
///
/// [`StoreError::NotFound`] for an unknown patient; [`StoreError::Db`] when the insert fails.
pub async fn create(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    d: &Disclosure,
) -> Result<StoredDisclosure, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let patient = patients_store::current(&mut *conn, patient_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO disclosure_versions (disclosure_id, version, patient_id, author, state, basis, told, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, 'recorded', $3, $4, $5) RETURNING {COLUMNS}"
    )))
    .bind(patient.id)
    .bind(author)
    .bind(d.basis.as_str())
    .bind(d.told.as_str())
    .bind(serde_json::to_value(d).map_err(db_err)?)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    row_to_stored(&row)
}

/// The disclosures on a patient record and on every record merged into it, current versions, newest disclosed first.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list_with_merged(
    db: &PgPool,
    patient_id: &str,
) -> Result<Vec<StoredDisclosure>, StoreError> {
    let Some(own) = ids::uuid(patient_id) else {
        return Ok(Vec::new());
    };
    let mut records = crate::links::sources_of(db, &own).await?;
    records.push(own);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM disclosure_current
                 WHERE patient_id = ANY($1::uuid[])
                 ORDER BY disclosure_id"
    )))
    .bind(records)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    let mut all: Vec<StoredDisclosure> =
        rows.iter().map(row_to_stored).collect::<Result<_, _>>()?;
    // By when it was disclosed, read as a time (an offset in the text would sort wrongly as text).
    all.sort_by_key(|s| std::cmp::Reverse(crate::clock::parse_rfc3339(&s.disclosure.disclosed_at)));
    Ok(all)
}

/// The current version of a disclosure on this chart, including its merged records.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such disclosure on that record.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    disclosure_id: &str,
) -> Result<StoredDisclosure, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let (Some(patient_id), Some(disclosure_id)) = (ids::uuid(patient_id), ids::uuid(disclosure_id))
    else {
        return Err(StoreError::NotFound);
    };
    let linked = links::linked_ids(&mut *conn, &patient_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM disclosure_current
                 WHERE disclosure_id = $1::uuid AND patient_id = ANY($2::uuid[])"
    )))
    .bind(disclosure_id)
    .bind(linked)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_stored(&row)
}

/// The next step of a disclosure.
#[derive(Debug, Clone)]
pub enum Step<'a> {
    /// The patient was told, at this RFC 3339 time.
    Told(&'a str),
    /// It was recorded by mistake, for this reason.
    EnteredInError(&'a str),
}

/// Write `step` as version `expected_version + 1`. The disclosure itself is kept as made; telling only sets `told`.
///
/// # Errors
///
/// [`StoreError::NotFound`]; [`StoreError::Conflict`] when `expected_version` is not current, including a concurrent
/// writer; [`StoreError::BadQuery`] for a blank or over-long reason, a told time that is not real or is ahead, telling
/// one already told, or any step on one marked entered in error.
pub async fn step(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    disclosure_id: &str,
    expected_version: i32,
    author: &str,
    step: &Step<'_>,
) -> Result<StoredDisclosure, StoreError> {
    if let Step::EnteredInError(reason) = step {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > disclosure::WORDS_LIMIT {
            return Err(StoreError::BadQuery(format!(
                "a reason of 1 to {} characters is required",
                disclosure::WORDS_LIMIT
            )));
        }
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let mut tx = conn.begin().await.map_err(db_err)?;
    let db = &mut *tx;
    // Keep a reversal from changing which records belong to the chart during this step.
    links::lock(&mut *db).await?;
    let now = current(&mut *db, patient_id, disclosure_id).await?;
    if now.version != expected_version {
        return Err(StoreError::Conflict {
            current: now.version,
        });
    }
    if now.state == State::EnteredInError {
        return Err(StoreError::BadQuery(
            "this disclosure is marked entered in error".into(),
        ));
    }
    let (state, reason, body) = match step {
        Step::EnteredInError(reason) => (
            State::EnteredInError,
            Some(reason.trim()),
            now.disclosure.clone(),
        ),
        Step::Told(at) => {
            let Some(told) = disclosure::told_now(&now.disclosure, at) else {
                return Err(StoreError::BadQuery("the patient was already told".into()));
            };
            let problems = disclosure::validate(&told, jiff::Timestamp::now());
            if let Some(p) = problems.first() {
                return Err(StoreError::BadQuery(p.clone()));
            }
            (State::Recorded, None, told)
        }
    };
    let new_version = crate::store::next_version(expected_version)?;
    let row = match crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO disclosure_versions
                   (disclosure_id, version, patient_id, author, reason, state, basis, told, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7, $8, $9) RETURNING {COLUMNS}"
        )))
        .bind(now.id.clone())
        .bind(new_version)
        .bind(now.patient_id.clone())
        .bind(author)
        .bind(reason)
        .bind(state.as_str())
        .bind(body.basis.as_str())
        .bind(body.told.as_str())
        .bind(serde_json::to_value(&body).map_err(db_err)?),
    )
    .await?
    {
        crate::store::Appended::Row(row) => row,
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, disclosure_id).await?.version;
            return Err(StoreError::Conflict { current });
        }
    };
    let stored = row_to_stored(&row)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

/// The most disclosures to look at again in one answer.
pub const DUE_LIMIT: u64 = 50;

/// A disclosure the patient was not told of whose day to look again has come, across patients (OM-4). A pointer: no
/// words of what went, to whom or why, which open with the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DueDisclosure {
    /// The disclosure.
    pub disclosure_id: String,
    /// The record to open: the surviving record, if it was recorded on one merged away.
    pub patient_id: String,
    /// The version a step would be taken on.
    pub version: i32,
    /// The day to look again, `YYYY-MM-DD`; today or before.
    pub review_on: String,
    /// `no` or `not-yet`.
    pub told: String,
}

/// Recorded, not told, and the day to look again is today or before.
const DUE: &str = "state = 'recorded' AND told <> 'yes' AND body->>'review_on' <= $1";

/// Every disclosure due a look, the oldest day first, up to [`DUE_LIMIT`].
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn due(
    db: impl Into<Db<'_>>,
    today: jiff::civil::Date,
) -> Result<Page<DueDisclosure>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT disclosure_id::text AS id, patient_id::text AS patient_id, version, told,
                body->>'review_on' AS review_on
         FROM disclosure_current WHERE {DUE}
         ORDER BY body->>'review_on', disclosure_id LIMIT $2"
    )))
    .bind(today.to_string())
    .bind(i64::try_from(DUE_LIMIT + 1).map_err(db_err)?)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let page = Page::cut(rows, DUE_LIMIT);
    let mut items = Vec::with_capacity(page.len());
    for row in page.rows {
        items.push(DueDisclosure {
            disclosure_id: row.try_get("id").map_err(db_err)?,
            patient_id: row.try_get("patient_id").map_err(db_err)?,
            version: row.try_get("version").map_err(db_err)?,
            review_on: row.try_get("review_on").map_err(db_err)?,
            told: row.try_get("told").map_err(db_err)?,
        });
    }
    // ANY matches each source once, even for several reviews on the same chart.
    let ids: Vec<_> = items.iter().map(|i| i.patient_id.clone()).collect();
    let destinations = links::merged_into_many(db, &ids).await?;
    for item in &mut items {
        if let Some(live) = destinations.get(&item.patient_id) {
            item.patient_id.clone_from(live);
        }
    }
    Ok(Page {
        rows: items,
        more: page.more,
    })
}

/// How many disclosures are due a look.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn due_count(db: impl Into<Db<'_>>, today: jiff::civil::Date) -> Result<i64, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT count(*)::bigint AS n FROM disclosure_current WHERE {DUE}"
    )))
    .bind(today.to_string())
    .fetch_one(&mut *conn)
    .await
    .map_err(db_err)?;
    row.try_get("n").map_err(db_err)
}

//! Consent storage (task SE-2): append-only versions, optimistic updates.
//!
//! The same pattern as `patients_store`: a change is a new version row, never an update; a stale
//! `expected_version`, or a concurrent writer that got there first, is a
//! [`StoreError::Conflict`]. Only the *current* version of each consent counts for a decision.

use crate::consent::{self, ConsentRecord, Status};
use crate::ids;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool, Row};
use std::collections::HashMap;

crate::store_errors!("consents");

/// A consent as stored: the record and its place in the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoredConsent {
    /// The server-assigned id (a UUID), the same for every version.
    pub id: String,
    /// The patient it belongs to.
    pub patient_id: String,
    /// 1 for the first version.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// The record.
    pub consent: ConsentRecord,
}

const COLUMNS: &str =
    "consent_id::text AS id, patient_id::text AS patient_id, version, author, body";

/// Read one row into a [`StoredConsent`].
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing or the stored body is unreadable.
fn row_to_stored(row: &PgRow) -> Result<StoredConsent, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    Ok(StoredConsent {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        consent: serde_json::from_value(body).map_err(db_err)?,
    })
}

/// Refuse a consent that says what another active one of the patient says: withdrawing one would leave the other. `own` is
/// the one being changed.
async fn refuse_second(
    db: &mut PgConnection,
    patient_id: &str,
    own: Option<&str>,
    record: &ConsentRecord,
) -> Result<(), StoreError> {
    if record.status != Status::Active {
        return Ok(());
    }
    let standing = active_for(&mut *db, &[patient_id.to_string()]).await?;
    let again = standing
        .values()
        .flatten()
        .any(|c| own != Some(c.id.as_str()) && consent::same(&c.consent, record));
    if again {
        return Err(StoreError::BadQuery(
            "this consent is already recorded and in force: change or withdraw that one".into(),
        ));
    }
    Ok(())
}

/// Record a new consent for a patient, at version 1.
///
/// # Errors
///
/// [`StoreError::NotFound`] when the patient does not exist; [`StoreError::BadQuery`] when an active one says the same
/// ([`consent::same`]), also for two writers at one moment; [`StoreError::Db`] when the insert fails.
pub async fn create(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    reason: Option<&str>,
    record: &ConsentRecord,
) -> Result<StoredConsent, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let patient = patients_store::current(&mut *conn, patient_id).await?;
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &patient.id).await?;
    let db = &mut *tx;
    refuse_second(&mut *db, &patient.id, None, record).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO consent_versions
                   (consent_id, version, patient_id, author, reason, status, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4, $5) RETURNING {COLUMNS}"
    )))
    .bind(patient.id)
    .bind(author)
    .bind(reason.map(str::to_string))
    .bind(record.status.as_str())
    .bind(serde_json::to_value(record).map_err(db_err)?)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_stored(&row)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

/// The current version of every consent of a patient, withdrawn ones included, oldest first.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list(db: &PgPool, patient_id: &str) -> Result<Vec<StoredConsent>, StoreError> {
    list_of(db, &[patient_id.to_string()]).await
}

/// [`list`] for several records together: those of one person, joined by merges (AD-17).
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list_of(
    db: &PgPool,
    patient_ids: &[String],
) -> Result<Vec<StoredConsent>, StoreError> {
    let records = ids::uuids(patient_ids);
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM consent_current
                 WHERE patient_id = ANY($1::uuid[]) ORDER BY recorded_at, consent_id"
    )))
    .bind(records)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_stored).collect()
}

/// The current, **active** consents of each of `patient_ids`, keyed by patient id. A patient with
/// none has no entry. One query, however many patients.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn active_for(
    db: impl Into<Db<'_>>,
    patient_ids: &[String],
) -> Result<HashMap<String, Vec<StoredConsent>>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut by_patient: HashMap<String, Vec<StoredConsent>> = HashMap::new();
    let patient_ids = ids::uuids(patient_ids);
    if patient_ids.is_empty() {
        return Ok(by_patient);
    }
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM consent_current
                 WHERE status = 'active' AND patient_id = ANY($1::uuid[])
                 ORDER BY consent_id"
    )))
    .bind(patient_ids)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    for row in &rows {
        let stored = row_to_stored(row)?;
        by_patient
            .entry(stored.patient_id.clone())
            .or_default()
            .push(stored);
    }
    Ok(by_patient)
}

/// The active consents that apply to each of `patient_ids`: its own, and the **refusals** of every
/// other record connected to it by active merges in either direction ([`consent::refusals`]: a
/// refusal on either a merged-in source or a surviving target applies to every record in the merge
/// component, and a permission does not follow). Two queries however many patients (CQ-10). A
/// patient with neither has no entry; one with connected merged records but no consent has an empty
/// entry. Keys are lower case.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn active_with_merged(
    db: impl Into<Db<'_>>,
    patient_ids: &[String],
) -> Result<HashMap<String, Vec<StoredConsent>>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let ids = ids::uuids(patient_ids);
    let peers = crate::links::component_of_many(&mut *db, &ids).await?;
    let mut all = ids.clone();
    all.extend(peers.values().flatten().cloned());
    all.sort();
    all.dedup();
    let consents = active_for(&mut *db, &all).await?;
    let mut out = HashMap::new();
    for id in &ids {
        let own = consents.get(id).cloned();
        let merged = peers.get(id);
        if own.is_none() && merged.is_none() {
            continue;
        }
        let mut list: Vec<_> = own.into_iter().flatten().collect();
        for source in merged.into_iter().flatten() {
            list.extend(consents.get(source).into_iter().flatten().filter_map(|c| {
                consent::refusals(&c.consent).map(|consent| StoredConsent {
                    consent,
                    ..c.clone()
                })
            }));
        }
        out.insert(id.clone(), list);
    }
    Ok(out)
}

/// The current version of one consent of one patient.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such consent for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    consent_id: &str,
) -> Result<StoredConsent, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let (Some(patient_id), Some(consent_id)) = (ids::uuid(patient_id), ids::uuid(consent_id))
    else {
        return Err(StoreError::NotFound);
    };
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM consent_current
                 WHERE consent_id = $1::uuid AND patient_id = $2::uuid"
    )))
    .bind(consent_id)
    .bind(patient_id)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_stored(&row)
}

/// Append version `expected_version + 1`. Earlier versions stay. Withdrawing a consent is this
/// call with `status: inactive`.
///
/// # Errors
///
/// [`StoreError::NotFound`] for an unknown consent or one belonging to another patient;
/// [`StoreError::Conflict`] when `expected_version` is not the current version, including when a
/// concurrent writer got there first.
pub async fn update(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    consent_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &ConsentRecord,
) -> Result<StoredConsent, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &patient_id.to_ascii_lowercase()).await?;
    let db = &mut *tx;
    let now = current(&mut *db, patient_id, consent_id).await?;
    if now.version != expected_version {
        return Err(StoreError::Conflict {
            current: now.version,
        });
    }
    refuse_second(&mut *db, &now.patient_id, Some(&now.id), record).await?;
    // A concurrent writer took this version: the primary key refuses the second (CQ-12).
    let new_version = crate::store::next_version(expected_version)?;
    let row = match crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO consent_versions
                   (consent_id, version, patient_id, author, reason, status, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7) RETURNING {COLUMNS}"
        )))
        .bind(now.id.clone())
        .bind(new_version)
        .bind(now.patient_id.clone())
        .bind(author)
        .bind(reason.map(str::to_string))
        .bind(record.status.as_str())
        .bind(serde_json::to_value(record).map_err(db_err)?),
    )
    .await?
    {
        crate::store::Appended::Row(row) => row,
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, consent_id).await?.version;
            return Err(StoreError::Conflict { current });
        }
    };
    let stored = row_to_stored(&row)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

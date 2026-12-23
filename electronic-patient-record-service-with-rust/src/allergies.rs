//! Allergies and intolerances: the first clinical content (task RC-5, in part).
//!
//! A FHIR `AllergyIntolerance`-shaped record per allergy (append-only versions) and, per patient, a
//! separate recorded statement "no known allergies" by a named author. The patient banner needs to
//! say one of four true things, and never leave a gap that reads as "none":
//!
//! - **Active allergies**: the list, high criticality first.
//! - **No known allergies**: a clinician said so, at a time, and nothing has been recorded since.
//! - **None active**: allergy records exist but none is active, and nobody has said "none known".
//! - **Not recorded**: nothing at all. This is *unknown*, and the banner says it does not mean none.
//!
//! A statement of "no known allergies" cannot be made while an active allergy is recorded, and an
//! allergy recorded after the statement voids it (the summary falls back to what the records show).
//! Nothing is ever deleted: ending an allergy or marking it entered-in-error is a new version, and
//! entered-in-error is final.

// RCA-ENF-3: this module is converted, so the arithmetic lints are denied here; the rest of the crate follows.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::default_numeric_fallback,
    clippy::integer_division,
    clippy::modulo_arithmetic,
    clippy::as_conversions,
    clippy::string_slice
)]

use crate::ids;
use crate::links;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Connection, Postgres, Row, Transaction};

crate::store_errors!("allergies");

/// The kind of substance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    /// A food.
    Food,
    /// A medicine.
    Medication,
    /// Something in the environment (latex, pollen).
    Environment,
    /// A biological product.
    Biologic,
}

/// How serious a reaction could be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Criticality {
    /// Unlikely to be life-threatening.
    Low,
    /// Potentially life-threatening.
    High,
    /// Not assessed. Shown as such, never as low.
    UnableToAssess,
}

/// Whether the allergy is current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Current: it counts.
    Active,
    /// No longer applies (resolved). Kept in the history.
    Inactive,
    /// Recorded by mistake. Final: it cannot be reopened.
    EnteredInError,
}

impl Status {
    /// Every status (the stored words are checked against the database `CHECK`, PR-3).
    pub const ALL: [Status; 3] = [Status::Active, Status::Inactive, Status::EnteredInError];

    /// The stored word.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Inactive => "inactive",
            Status::EnteredInError => "entered-in-error",
        }
    }

    /// The status a stored word names, or `None` for one the service does not write.
    fn parse(s: &str) -> Option<Status> {
        match s {
            "active" => Some(Status::Active),
            "inactive" => Some(Status::Inactive),
            "entered-in-error" => Some(Status::EnteredInError),
            _ => None,
        }
    }
}

/// A coded substance, optional.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coding {
    /// The code system URI. A SNOMED CT code is checked (check digit, names a concept).
    pub system: String,
    /// The code.
    pub code: String,
}

/// One allergy as recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllergyRecord {
    /// What the patient reacts to, in words. Required: a code alone is not readable at the bedside.
    pub substance: String,
    /// The same, coded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coding: Option<Coding>,
    /// The kind of substance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    /// How serious. Absent means not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criticality: Option<Criticality>,
    /// The reaction, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction: Option<String>,
    /// When it started: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onset: Option<String>,
    /// Current or not.
    pub status: Status,
    /// When this was found or told, for an entry written later (after a downtime, say): CA-9. Absent means it is
    /// recorded as it happened, at `recorded_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_entry: Option<crate::late_entry::LateEntry>,
}

/// The record as it is stored: checked at `now` (the time of writing), with a late entry's time in UTC.
///
/// # Errors
///
/// [`StoreError::BadQuery`] with every problem found.
pub fn prepare(r: &AllergyRecord, now: jiff::Timestamp) -> Result<AllergyRecord, StoreError> {
    let mut problems = validate(r);
    let mut out = r.clone();
    if let Some(late) = &r.late_entry {
        match crate::late_entry::normalize(late, now) {
            Ok(normal) => out.late_entry = Some(normal),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(StoreError::BadQuery(problems.join("; ")))
    }
}

/// What is wrong with a record, in words; empty if nothing. A late entry's time is checked by [`prepare`], which
/// knows the time of writing.
#[must_use]
pub fn validate(r: &AllergyRecord) -> Vec<String> {
    let mut problems = Vec::new();
    let text = r.substance.trim();
    if text.is_empty() {
        problems.push("the substance is required".to_string());
    } else if text.chars().count() > 200 || text.chars().any(char::is_control) {
        problems
            .push("the substance must be up to 200 characters, without control characters".into());
    }
    if let Some(c) = &r.coding {
        let system_ok = c.system.starts_with("http://")
            || c.system.starts_with("https://")
            || c.system.starts_with("urn:");
        if !system_ok || c.system.len() > 200 {
            problems.push("the code system must be a URI (http, https or urn)".into());
        } else if c.code.trim().is_empty()
            || c.code.len() > 64
            || c.code.chars().any(char::is_control)
        {
            problems.push("the code must be 1 to 64 characters".into());
        } else if let Err(m) = crate::interop::terminology::validate_coding(&c.system, &c.code) {
            problems.push(m);
        }
    }
    if let Some(reaction) = &r.reaction
        && (reaction.chars().count() > 500 || reaction.chars().any(|c| c.is_control() && c != '\n'))
    {
        problems.push("the reaction must be up to 500 characters".into());
    }
    if let Some(onset) = &r.onset
        && !patients_store::valid_birth_date(onset)
    {
        problems.push("onset must be YYYY, YYYY-MM or YYYY-MM-DD".into());
    }
    problems
}

/// An allergy as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAllergy {
    /// Server id, the same for every version.
    pub id: String,
    /// The patient.
    pub patient_id: String,
    /// 1 for the first version.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// When this version was written (UTC).
    pub recorded_at: String,
    /// The record.
    pub allergy: AllergyRecord,
}

/// The patient-level statement "no known allergies".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assertion {
    /// 1 for the first statement.
    pub version: i32,
    /// Who made it.
    pub author: String,
    /// When (UTC).
    pub recorded_at: String,
    /// `true` for "no known allergies"; `false` when that statement was withdrawn.
    pub no_known_allergies: bool,
}

/// What the banner should say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Summary {
    /// At least one active allergy.
    Active {
        /// Substance and criticality, high criticality first.
        items: Vec<SummaryItem>,
    },
    /// A clinician stated there are none, and nothing has been recorded since.
    NoKnown {
        /// When it was stated.
        asserted_at: String,
        /// Who stated it.
        asserted_by: String,
    },
    /// Records exist but none is active, and "none known" has not been stated since.
    NoneActive {
        /// How many inactive records there are.
        inactive: usize,
    },
    /// Nothing is recorded. Unknown, not none.
    NotRecorded,
}

/// One line of the active list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryItem {
    /// The substance in words.
    pub substance: String,
    /// How serious, if stated.
    pub criticality: Option<Criticality>,
}

/// The banner summary from the current allergy versions and the current statement.
///
/// `allergies` are the current version of each allergy. Entered-in-error ones are ignored: they
/// never happened. A statement is valid only if no allergy version was written after it.
#[must_use]
pub fn summarise(allergies: &[StoredAllergy], statement: Option<&Assertion>) -> Summary {
    let real: Vec<&StoredAllergy> = allergies
        .iter()
        .filter(|a| a.allergy.status != Status::EnteredInError)
        .collect();
    let mut active: Vec<&StoredAllergy> = real
        .iter()
        .copied()
        .filter(|a| a.allergy.status == Status::Active)
        .collect();
    if !active.is_empty() {
        // High criticality first, then not-assessed, then low or unstated; then by name.
        let rank = |c: Option<Criticality>| match c {
            Some(Criticality::High) => 0_u8,
            Some(Criticality::UnableToAssess) => 1_u8,
            _ => 2_u8,
        };
        active.sort_by(|a, b| {
            rank(a.allergy.criticality)
                .cmp(&rank(b.allergy.criticality))
                .then_with(|| {
                    a.allergy
                        .substance
                        .to_lowercase()
                        .cmp(&b.allergy.substance.to_lowercase())
                })
        });
        return Summary::Active {
            items: active
                .into_iter()
                .map(|a| SummaryItem {
                    substance: a.allergy.substance.clone(),
                    criticality: a.allergy.criticality,
                })
                .collect(),
        };
    }
    if let Some(s) = statement.filter(|s| s.no_known_allergies) {
        // Timestamps are `YYYY-MM-DDTHH:MM:SS.ffffffZ`: the text sorts as time.
        let touched_since = allergies.iter().any(|a| a.recorded_at > s.recorded_at);
        if !touched_since {
            return Summary::NoKnown {
                asserted_at: s.recorded_at.clone(),
                asserted_by: s.author.clone(),
            };
        }
    }
    if real.is_empty() {
        Summary::NotRecorded
    } else {
        Summary::NoneActive {
            inactive: real.len(),
        }
    }
}

const TS: &str = "to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')";

/// The columns every allergy read selects, aliased to the names [`row_to_allergy`] reads.
fn columns() -> String {
    format!(
        "allergy_id::text AS id, patient_id::text AS patient_id, version, author, {TS} AS at, status, body"
    )
}

/// Read one row into a [`StoredAllergy`]. The `status` column is the source of truth and replaces the status in the stored body.
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing or the stored body or status is unreadable.
fn row_to_allergy(row: &PgRow) -> Result<StoredAllergy, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let status: String = row.try_get("status").map_err(db_err)?;
    let mut allergy: AllergyRecord = serde_json::from_value(body).map_err(db_err)?;
    // The column is the source of truth for the status.
    allergy.status = Status::parse(&status).ok_or_else(|| db_err("unknown stored status"))?;
    Ok(StoredAllergy {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        allergy,
    })
}

/// One writer at a time on the allergies and the "no known allergies" statement of `patient_id` and of every record
/// merged into it, until the caller's transaction ends (AC-6, H-018). A statement looks for an active allergy and then
/// writes, so without this an allergy written in between would leave both accepted.
///
/// The record asked about is locked first and those merged into it after, so that no two callers wait for each other. A
/// merge into it takes the same lock ([`lock_survivor`]); one that ended while this waited has brought in more records,
/// so they are read again until every one is held.
async fn lock(tx: &mut Transaction<'_, Postgres>, patient_id: &str) -> Result<(), StoreError> {
    let top = patient_id.to_ascii_lowercase();
    crate::store::one_at_a_time(tx, STORE, &top).await?;
    let mut held = vec![top];
    loop {
        let mut more = links::linked_ids(&mut **tx, patient_id).await?;
        more.retain(|id| !held.contains(id));
        if more.is_empty() {
            return Ok(());
        }
        more.sort();
        for id in more {
            crate::store::one_at_a_time(tx, STORE, &id).await?;
            held.push(id);
        }
    }
}

/// For a merge into `survivor`: wait for whoever is writing its allergies or stating that it has none, and hold them off
/// until the caller's transaction ends, because the merge brings in the other record's allergies (AC-6). With no
/// transaction it holds nothing.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub(crate) async fn lock_survivor(
    db: &mut sqlx::PgConnection,
    survivor: &str,
) -> Result<(), StoreError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &survivor.to_ascii_lowercase()).await?;
    tx.commit().await.map_err(db_err)
}

/// Record a new allergy at version 1.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::BadQuery`] (the record is refused).
pub async fn create(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    reason: Option<&str>,
    record: &AllergyRecord,
) -> Result<StoredAllergy, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let prepared = prepare(record, jiff::Timestamp::now())?;
    let record = &prepared;
    if record.status == Status::EnteredInError {
        return Err(StoreError::BadQuery(
            "a new allergy cannot start as entered in error".into(),
        ));
    }
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let mut tx = db.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &patient.id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO allergy_versions (allergy_id, version, patient_id, author, reason, status, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4, $5) RETURNING {}",
                columns()
            )))
.bind(patient.id)
.bind(author)
.bind(reason.map(str::to_string))
.bind(record.status.as_str())
.bind(serde_json::to_value(record).map_err(db_err)?)
.fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_allergy(&row)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

/// The current version of every allergy of a patient, every status, oldest first. It includes the
/// allergies recorded against any record **merged into** this one (their `patient_id` still names
/// the record they were made on): a person's allergies must not disappear because two records were
/// joined. After an unmerge they are the other record's again, untouched.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn list(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<StoredAllergy>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, &patient.id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM allergy_current WHERE patient_id = ANY($1::uuid[])
                 ORDER BY recorded_at, allergy_id",
        columns()
    )))
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_allergy).collect()
}

/// One allergy's current version, found under the patient or under a record merged into it.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such allergy for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    allergy_id: &str,
) -> Result<StoredAllergy, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let allergy_id = ids::uuid(allergy_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM allergy_current
                 WHERE allergy_id = $1::uuid AND patient_id = ANY($2::uuid[])",
        columns()
    )))
    .bind(allergy_id)
    .bind(linked)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_allergy(&row)
}

/// Append version `expected_version + 1`. Ending an allergy is `status: inactive`; a mistake is
/// `status: entered-in-error`, which is final.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`] (stale or racing version),
/// [`StoreError::BadQuery`] (refused record, or reopening an entered-in-error allergy).
pub async fn update(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    allergy_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &AllergyRecord,
) -> Result<StoredAllergy, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let prepared = prepare(record, jiff::Timestamp::now())?;
    let record = &prepared;
    let mut tx = db.begin().await.map_err(db_err)?;
    lock(&mut tx, patient_id).await?;
    let db = &mut *tx;
    let now = current(&mut *db, patient_id, allergy_id).await?;
    if now.version != expected_version {
        return Err(StoreError::Conflict {
            current: now.version,
        });
    }
    if now.allergy.status == Status::EnteredInError && record.status != Status::EnteredInError {
        return Err(StoreError::BadQuery(
            "an allergy entered in error cannot be reopened: record a new one".into(),
        ));
    }
    let next = crate::store::next_version(expected_version)?;
    // A concurrent writer took this version: the primary key refuses the second (CQ-12).
    let row = match crate::store::append_version(&mut *db, STORE, sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO allergy_versions (allergy_id, version, patient_id, author, reason, status, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7) RETURNING {}",
                columns()
            )))
.bind(now.id.clone())
.bind(next)
.bind(now.patient_id.clone())
.bind(author)
.bind(reason.map(str::to_string))
.bind(record.status.as_str())
.bind(serde_json::to_value(record).map_err(db_err)?)).await? {
        crate::store::Appended::Row(row) => row,
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, allergy_id).await?.version;
            return Err(StoreError::Conflict { current });
        }
    };
    let stored = row_to_allergy(&row)?;
    tx.commit().await.map_err(db_err)?;
    Ok(stored)
}

/// Read one statement row.
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing.
fn row_to_assertion(r: &PgRow) -> Result<Assertion, StoreError> {
    Ok(Assertion {
        version: r.try_get("version").map_err(db_err)?,
        author: r.try_get("author").map_err(db_err)?,
        recorded_at: r.try_get("at").map_err(db_err)?,
        no_known_allergies: r.try_get::<String, _>("kind").map_err(db_err)? == "no-known-allergies",
    })
}

/// The patient's current "no known allergies" statement, if one was ever made.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn statement(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Option<Assertion>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT version, author, {TS} AS at, kind FROM allergy_assertion_current
                 WHERE patient_id = $1::uuid"
    )))
    .bind(patient.id)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    row.map(|r| row_to_assertion(&r)).transpose()
}

/// State "no known allergies" (`true`) or withdraw that statement (`false`). `expected_version` is
/// the statement version the caller last saw (0 for none). Refused while an active allergy is
/// recorded: it would contradict the record.
///
/// `sees` is whether the caller may read the allergies. One who may not is not told how many there are: the statement is
/// kept, marked as written unseen (H-108), and [`summarise`] puts an active allergy above it.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`], [`StoreError::BadQuery`].
pub async fn assert_none_known(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    none_known: bool,
    sees: bool,
) -> Result<Assertion, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut tx = db.begin().await.map_err(db_err)?;
    lock(&mut tx, patient_id).await?;
    let db = &mut *tx;
    let have = statement(&mut *db, patient_id).await?;
    // No statement yet is version 0: the first one is version 1 (declared in the allergy spec).
    let current_version = have.as_ref().map_or(0_i32, |a| a.version);
    if current_version != expected_version {
        return Err(StoreError::Conflict {
            current: current_version,
        });
    }
    if none_known {
        let active = list(&mut *db, patient_id)
            .await?
            .iter()
            .filter(|a| a.allergy.status == Status::Active)
            .count();
        if active > 0 && sees {
            return Err(StoreError::BadQuery(format!(
                "{active} active allergy record(s) exist: end them first, or do not state that there are none"
            )));
        }
    } else if !have.as_ref().is_some_and(|a| a.no_known_allergies) {
        return Err(StoreError::BadQuery(
            "there is no statement to withdraw".into(),
        ));
    }
    let id = patients_store::current(&mut *db, patient_id).await?.id;
    let next = crate::store::next_version(expected_version)?;
    // A concurrent writer took this version: the primary key refuses the second (CQ-12).
    let r = match crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO allergy_assertion_versions (patient_id, version, author, reason, kind)
                 VALUES ($1::uuid, $2, $3, $4, $5) RETURNING version, author, {TS} AS at, kind"
        )))
        .bind(id)
        .bind(next)
        .bind(author)
        .bind(reason.map(str::to_string))
        .bind(if none_known {
            "no-known-allergies"
        } else {
            "withdrawn"
        }),
    )
    .await?
    {
        crate::store::Appended::Row(row) => row,
        crate::store::Appended::Taken => {
            let current = statement(&mut *db, patient_id)
                .await?
                .map_or(0_i32, |a| a.version); // no statement: version 0, as above
            return Err(StoreError::Conflict { current });
        }
    };
    let stated = Assertion {
        version: r.try_get("version").map_err(db_err)?,
        author: r.try_get("author").map_err(db_err)?,
        recorded_at: r.try_get("at").map_err(db_err)?,
        no_known_allergies: none_known,
    };
    tx.commit().await.map_err(db_err)?;
    Ok(stated)
}

/// An allergy as it stood at a past time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllergyAt {
    /// The version that was current then.
    #[serde(flatten)]
    pub stored: StoredAllergy,
    /// Whether a later version has been written since, so that this is no longer what the record says.
    pub changed_since: bool,
}

/// Every allergy as it stood at `at` (EH-2): for each, the latest version written by then, with those of the records
/// that were merged into this one **then**. An allergy first recorded later is not there at all. The time of a version
/// is when its transaction began, so a write in progress at `at` may be included.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient now).
pub async fn list_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Vec<AllergyAt>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids_at(&mut *db, &patient.id, at).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {}, EXISTS (
                 SELECT 1 FROM allergy_versions n
                 WHERE n.allergy_id = v.allergy_id AND n.version > v.version
             ) AS changed_since
             FROM (SELECT DISTINCT ON (allergy_id) * FROM allergy_versions
                   WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
                   ORDER BY allergy_id, version DESC) v
             ORDER BY recorded_at, allergy_id",
        columns()
    )))
    .bind(linked)
    .bind(crate::pg_time::PgTimestamp(at))
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|row| {
            Ok(AllergyAt {
                changed_since: row.try_get("changed_since").map_err(db_err)?,
                stored: row_to_allergy(row)?,
            })
        })
        .collect()
}

/// The "no known allergies" statement as it stood at `at`, if one had been made by then.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient now).
pub async fn statement_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Option<Assertion>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT version, author, {TS} AS at, kind FROM allergy_assertion_versions
                 WHERE patient_id = $1::uuid AND recorded_at <= $2
                 ORDER BY version DESC LIMIT 1"
    )))
    .bind(patient.id)
    .bind(crate::pg_time::PgTimestamp(at))
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    row.map(|r| row_to_assertion(&r)).transpose()
}

/// The banner summary for a patient.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn summary(db: impl Into<Db<'_>>, patient_id: &str) -> Result<Summary, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let all = list(&mut *db, patient_id).await?;
    let statement = statement(&mut *db, patient_id).await?;
    Ok(summarise(&all, statement.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(substance: &str, status: Status, criticality: Option<Criticality>) -> AllergyRecord {
        AllergyRecord {
            substance: substance.into(),
            coding: None,
            category: None,
            criticality,
            reaction: None,
            onset: None,
            status,
            late_entry: None,
        }
    }

    fn stored(
        substance: &str,
        status: Status,
        crit: Option<Criticality>,
        at: &str,
    ) -> StoredAllergy {
        StoredAllergy {
            id: substance.into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            recorded_at: at.into(),
            allergy: rec(substance, status, crit),
        }
    }

    fn none_known(at: &str) -> Assertion {
        Assertion {
            version: 1,
            author: "dr".into(),
            recorded_at: at.into(),
            no_known_allergies: true,
        }
    }

    const T1: &str = "2026-10-21T09:00:00.000000Z";
    const T2: &str = "2026-10-21T10:00:00.000000Z";

    #[test]
    fn nothing_recorded_is_unknown_never_none() {
        assert_eq!(summarise(&[], None), Summary::NotRecorded);
        // A withdrawn statement says nothing either.
        let mut withdrawn = none_known(T1);
        withdrawn.no_known_allergies = false;
        assert_eq!(summarise(&[], Some(&withdrawn)), Summary::NotRecorded);
    }

    #[test]
    fn active_allergies_come_first_high_criticality_leading() {
        let all = [
            stored("Latex", Status::Active, Some(Criticality::Low), T1),
            stored("Penicillin", Status::Active, Some(Criticality::High), T1),
            stored("Pollen", Status::Active, None, T1),
            stored(
                "Iodine",
                Status::Active,
                Some(Criticality::UnableToAssess),
                T1,
            ),
        ];
        let Summary::Active { items } = summarise(&all, None) else {
            panic!()
        };
        let names: Vec<&str> = items.iter().map(|i| i.substance.as_str()).collect();
        assert_eq!(names, ["Penicillin", "Iodine", "Latex", "Pollen"]);
        // An active allergy beats a "none known" statement, whatever its date.
        assert!(matches!(
            summarise(&all, Some(&none_known(T2))),
            Summary::Active { .. }
        ));
    }

    #[test]
    fn none_known_stands_until_something_is_recorded_after_it() {
        assert!(matches!(
            summarise(&[], Some(&none_known(T1))),
            Summary::NoKnown { .. }
        ));
        // An allergy recorded, then ended, after the statement voids it.
        let later = [stored("Nuts", Status::Inactive, None, T2)];
        assert_eq!(
            summarise(&later, Some(&none_known(T1))),
            Summary::NoneActive { inactive: 1 }
        );
        // The same record made before the statement does not.
        let earlier = [stored("Nuts", Status::Inactive, None, T1)];
        assert!(matches!(
            summarise(&earlier, Some(&none_known(T2))),
            Summary::NoKnown { .. }
        ));
    }

    #[test]
    fn entered_in_error_never_counts() {
        let mistaken = [stored(
            "Penicillin",
            Status::EnteredInError,
            Some(Criticality::High),
            T1,
        )];
        assert_eq!(summarise(&mistaken, None), Summary::NotRecorded);
        assert!(matches!(
            summarise(&mistaken, Some(&none_known(T2))),
            Summary::NoKnown { .. }
        ));
    }

    #[test]
    fn only_inactive_records_say_so_and_do_not_claim_none() {
        let all = [
            stored("Nuts", Status::Inactive, None, T1),
            stored("Dust", Status::Inactive, None, T1),
        ];
        assert_eq!(summarise(&all, None), Summary::NoneActive { inactive: 2 });
    }

    #[test]
    fn validation_catches_missing_substance_bad_codes_and_dates() {
        assert!(validate(&rec("Penicillin", Status::Active, None)).is_empty());
        assert!(!validate(&rec("  ", Status::Active, None)).is_empty());
        assert!(!validate(&rec(&"x".repeat(201), Status::Active, None)).is_empty());
        let mut r = rec("Penicillin", Status::Active, None);
        r.coding = Some(Coding {
            system: "http://snomed.info/sct".into(),
            code: "764146007".into(),
        });
        assert!(validate(&r).is_empty(), "{:?}", validate(&r));
        r.coding = Some(Coding {
            system: "http://snomed.info/sct".into(),
            code: "764146008".into(),
        });
        assert!(validate(&r).iter().any(|p| p.contains("SNOMED")));
        r.coding = Some(Coding {
            system: "javascript:alert(1)".into(),
            code: "1".into(),
        });
        assert!(validate(&r).iter().any(|p| p.contains("URI")));
        r.coding = None;
        for onset in ["2020", "2020-05", "2020-05-17"] {
            r.onset = Some(onset.into());
            assert!(validate(&r).is_empty(), "{onset}");
        }
        for onset in ["last year", "2020-13", "2020-02-30"] {
            r.onset = Some(onset.into());
            assert!(!validate(&r).is_empty(), "{onset}");
        }
    }
}

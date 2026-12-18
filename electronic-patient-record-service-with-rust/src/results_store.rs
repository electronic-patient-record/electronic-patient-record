//! Results and sign-offs (OR-4 first slice, WL-1): the append-only store behind [`crate::results`].
//!
//! Reads follow a merge by provenance, as for adjustments: a result filed on a record merged away
//! counts for the surviving record. The routes are in `controllers/results.rs`.

use crate::ids;
use crate::links;
use crate::patients_store::{self, StoreError};
use crate::pg_time::PgTimestamp;
use crate::pool::Db;
use crate::results::{self, Refusal, ResultRecord, SignOff, Status};
use crate::task_rules::{Event, Rule};
use crate::tasks_store::{self, Source};
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};

crate::store_errors!("results");

/// One version of a result as stored.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredResult {
    /// Server id, the same for every version.
    pub id: String,
    /// The patient it was filed on.
    pub patient_id: String,
    /// 1 when first filed.
    pub version: i32,
    /// Who filed this version (a feed or a person).
    pub author: String,
    /// When this version was filed (UTC).
    pub recorded_at: String,
    /// Why it changed; absent on a first version.
    pub reason: Option<String>,
    /// The result at this version.
    pub result: ResultRecord,
}

/// A sign-off: who signed which version, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoredSignOff {
    /// Server id.
    pub id: String,
    /// The result.
    pub result_id: String,
    /// The version that was signed off.
    pub version: i32,
    /// Who signed it off.
    pub signed_by: String,
    /// When (UTC).
    pub signed_at: String,
}

/// A result as a reader sees it: the current version, where it stands against sign-off, and, when it
/// has changed since a sign-off, the version that was signed, so both are shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultView {
    /// The current version.
    pub current: StoredResult,
    /// Unsigned, signed, changed since sign-off, or not applicable.
    pub sign_off: SignOff,
    /// The latest sign-off, of any version.
    pub last_sign_off: Option<StoredSignOff>,
    /// The version that was signed, when the result has changed or was withdrawn (entered in error) since: what the
    /// signer saw, and may have acted on.
    pub signed_version: Option<StoredResult>,
}

const COLUMNS: &str =
    "result_id::text AS id, patient_id::text AS patient_id, version, author, reason,
    to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at, body";

const SIGN_COLUMNS: &str = "signoff_id::text AS id, result_id::text AS result_id, result_version,
    signed_by, to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at";

fn row_to_stored(row: &PgRow) -> Result<StoredResult, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    Ok(StoredResult {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        reason: row.try_get("reason").map_err(db_err)?,
        result: serde_json::from_value(body).map_err(db_err)?,
    })
}

fn row_to_sign_off(row: &PgRow) -> Result<StoredSignOff, StoreError> {
    Ok(StoredSignOff {
        id: row.try_get("id").map_err(db_err)?,
        result_id: row.try_get("result_id").map_err(db_err)?,
        version: row.try_get("result_version").map_err(db_err)?,
        signed_by: row.try_get("signed_by").map_err(db_err)?,
        signed_at: row.try_get("at").map_err(db_err)?,
    })
}

/// A refusal as the writer's to fix.
pub(crate) fn refused(r: Refusal) -> StoreError {
    StoreError::BadQuery(r.words())
}

fn check(record: &ResultRecord) -> Result<(), StoreError> {
    match results::problems(record).first() {
        Some(r) => Err(refused(*r)),
        None => Ok(()),
    }
}

/// File a new result at version 1, raising `result-filed` (TL-3) under the service's task rules
/// ([`tasks_store::rules`]) unless it is entered in error. The tasks are made on the same connection, so a caller
/// that passes its transaction keeps the result, its tasks and its audit row together.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::BadQuery`] (the record was refused).
pub async fn create(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    record: &ResultRecord,
) -> Result<StoredResult, StoreError> {
    create_with_rules(db, patient_id, author, record, &tasks_store::rules()?).await
}

/// [`create`] under the given task rules instead of the service's: the same write, for a test of a rule.
///
/// # Errors
///
/// As [`create`].
pub async fn create_with_rules(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    record: &ResultRecord,
    rules: &[Rule],
) -> Result<StoredResult, StoreError> {
    check(record)?;
    if let Some(r) = results::first_refusal(record.status) {
        return Err(refused(r));
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO result_versions (result_id, version, patient_id, author, status, body)
         VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4)
         RETURNING {COLUMNS}"
    )))
    .bind(patient.id)
    .bind(author.to_string())
    .bind(record.status.word())
    .bind(serde_json::to_value(record).map_err(db_err)?)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_stored(&row)?;
    if stored.result.status != Status::EnteredInError {
        tasks_store::raise(
            &mut *db,
            rules,
            Event::ResultFiled,
            &results::with_sign_off(&stored.result, false),
            &stored.patient_id,
            &source(&stored.id, stored.version),
        )
        .await?;
    }
    Ok(stored)
}

/// The task event a later version raises (TL-3), on the writer's connection. Entered in error raises
/// `result-entered-in-error` with the facts as they were, so the tasks the result made can be cancelled, and whether it
/// had been signed off, so that a rule can ask someone to look at what was done because of it (EC-3). A version that
/// stands raises `result-filed` again when it is abnormal or critical, or when an earlier version had been signed off
/// ([`results::raises_again`]): the signature met the obligation of the version it named and no later one (H-050). A
/// rule whose task for this result is still open makes no second.
async fn raise_for_change(
    conn: &mut sqlx::PgConnection,
    rules: &[Rule],
    was: &StoredResult,
    now: &StoredResult,
) -> Result<(), StoreError> {
    let source = source(&now.id, now.version);
    let signed = signed_before(&mut *conn, &now.id, now.version).await?;
    if now.result.status == Status::EnteredInError {
        if was.result.status != Status::EnteredInError {
            let facts = results::with_sign_off(&was.result, signed);
            let event = Event::ResultEnteredInError;
            tasks_store::raise(conn, rules, event, &facts, &now.patient_id, &source).await?;
        }
        return Ok(());
    }
    if results::raises_again(&now.result, signed) {
        let open = tasks_store::open_rules(&mut *conn, &now.patient_id, &source).await?;
        let due: Vec<Rule> = rules
            .iter()
            .filter(|r| !open.contains(&r.id))
            .cloned()
            .collect();
        let facts = results::with_sign_off(&now.result, signed);
        let event = Event::ResultFiled;
        tasks_store::raise(conn, &due, event, &facts, &now.patient_id, &source).await?;
    }
    Ok(())
}

/// Whether a version of the result before `version` was signed off.
async fn signed_before(
    conn: &mut sqlx::PgConnection,
    result_id: &str,
    version: i32,
) -> Result<bool, StoreError> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM result_signoffs WHERE result_id = $1::uuid AND result_version < $2)",
    )
    .bind(result_id)
    .bind(version)
    .fetch_one(conn)
    .await
    .map_err(db_err)
}

/// The task source for a version of a result.
fn source(result_id: &str, version: i32) -> Source {
    Source {
        kind: "result".into(),
        id: result_id.to_string(),
        version: Some(version),
    }
}

/// One writer at a time on one result, until the caller's transaction ends, so that a signature and a correction that
/// race are one after the other: a signature then never reads a version that is no longer current. With no transaction
/// it holds nothing.
async fn lock(conn: &mut sqlx::PgConnection, result_id: &str) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("result:{}", result_id.to_lowercase()))
        .execute(conn)
        .await
        .map(|_| ())
        .map_err(db_err)
}

/// One result's current version, on this patient or a record merged into it.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such result for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
) -> Result<StoredResult, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let result_id = ids::uuid(result_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM result_current
         WHERE result_id = $1::uuid AND patient_id = ANY($2::uuid[])"
    )))
    .bind(result_id)
    .bind(linked)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_stored(&row)
}

/// Append the next version of a result: amended, corrected, final after preliminary, or entered in
/// error. Any sign-off stays on the version it named, so the result reads as changed since sign-off. Entered in error
/// raises `result-entered-in-error` (TL-3); a version that is abnormal, or that follows a signature, raises `result-filed`.
/// Call it in a transaction: it then holds the result against a signature that races it.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`] (stale or racing version),
/// [`StoreError::BadQuery`] (the change was refused).
pub async fn update(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &ResultRecord,
) -> Result<StoredResult, StoreError> {
    update_with_rules(
        db,
        patient_id,
        result_id,
        expected_version,
        author,
        reason,
        record,
        &tasks_store::rules()?,
    )
    .await
}

/// [`update`] under the given task rules instead of the service's: the same write, for a test of a rule.
///
/// # Errors
///
/// As [`update`].
#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
pub async fn update_with_rules(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &ResultRecord,
    rules: &[Rule],
) -> Result<StoredResult, StoreError> {
    check(record)?;
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    lock(&mut *db, result_id).await?;
    let was = current(&mut *db, patient_id, result_id).await?;
    if was.version != expected_version {
        return Err(StoreError::Conflict {
            current: was.version,
        });
    }
    if let Some(r) = results::change_refusal(was.result.status, record.status, reason) {
        return Err(refused(r));
    }
    let new_version = crate::store::next_version(expected_version)?;
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO result_versions (result_id, version, patient_id, author, status, reason, body)
             VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7)
             RETURNING {COLUMNS}"
        )))
        .bind(was.id.clone())
        .bind(new_version)
        .bind(was.patient_id.clone())
        .bind(author.to_string())
        .bind(record.status.word())
        .bind(reason.map(str::trim).map(str::to_string))
        .bind(serde_json::to_value(record).map_err(db_err)?),
    )
    .await?;
    match appended {
        crate::store::Appended::Row(row) => {
            let stored = row_to_stored(&row)?;
            raise_for_change(&mut *db, rules, &was, &stored).await?;
            Ok(stored)
        }
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, result_id).await?.version;
            Err(StoreError::Conflict { current })
        }
    }
}

/// Several versions of results in one query, keyed by `(result_id, version)`.
async fn versions_of(
    db: &mut sqlx::PgConnection,
    wanted: &[(String, i32)],
) -> Result<std::collections::HashMap<(String, i32), StoredResult>, StoreError> {
    if wanted.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let result_ids: Vec<String> = wanted
        .iter()
        .map(|(id, _)| ids::uuid(id).ok_or(StoreError::NotFound))
        .collect::<Result<_, _>>()?;
    let versions: Vec<i32> = wanted.iter().map(|(_, v)| *v).collect();
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM result_versions
         JOIN UNNEST($1::uuid[], $2::int[]) AS want(want_result_id, want_version)
           ON result_versions.result_id = want.want_result_id
          AND result_versions.version = want.want_version"
    )))
    .bind(result_ids)
    .bind(versions)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    let mut out = std::collections::HashMap::with_capacity(rows.len());
    for row in &rows {
        let stored = row_to_stored(row)?;
        out.insert((stored.id.clone(), stored.version), stored);
    }
    Ok(out)
}

/// Every result for a patient (and records merged into it) at its current version, newest filed
/// first, each with where it stands against sign-off. The versions and the signatures are read as they
/// stood at one moment (CQ-56), so a signature is never of a version later than the one shown; it
/// therefore takes the pool and makes its own read-only transaction.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn list(pool: &PgPool, patient_id: &str) -> Result<Vec<ResultView>, StoreError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await
        .map_err(db_err)?;
    let db = &mut *tx;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, &patient.id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM result_current
         WHERE patient_id = ANY($1::uuid[])
         ORDER BY recorded_at DESC, result_id"
    )))
    .bind(linked.clone())
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let currents = rows
        .iter()
        .map(row_to_stored)
        .collect::<Result<Vec<_>, _>>()?;
    let sign_rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {SIGN_COLUMNS} FROM result_signoffs
         WHERE patient_id = ANY($1::uuid[])
         ORDER BY result_version"
    )))
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let sign_offs = sign_rows
        .iter()
        .map(row_to_sign_off)
        .collect::<Result<Vec<_>, _>>()?;
    let mut staged = Vec::with_capacity(currents.len());
    let mut wanted = Vec::new();
    for current in currents {
        let mine: Vec<&StoredSignOff> = sign_offs
            .iter()
            .filter(|s| s.result_id == current.id)
            .collect();
        let versions: Vec<i32> = mine.iter().map(|s| s.version).collect();
        let state = results::sign_off_state(current.version, current.result.status, &versions);
        let last = mine.last().map(|s| (*s).clone());
        if let (SignOff::ChangedSinceSignOff | SignOff::NotApplicable, Some(s)) = (&state, &last) {
            wanted.push((current.id.clone(), s.version));
        }
        staged.push((current, state, last));
    }
    let mut signed_versions = versions_of(&mut *db, &wanted).await?;
    let mut out = Vec::with_capacity(staged.len());
    for (current, state, last) in staged {
        let signed_version = match (&state, &last) {
            (SignOff::ChangedSinceSignOff | SignOff::NotApplicable, Some(s)) => Some(
                signed_versions
                    .remove(&(current.id.clone(), s.version))
                    .ok_or(StoreError::NotFound)?,
            ),
            _ => None,
        };
        out.push(ResultView {
            current,
            sign_off: state,
            last_sign_off: last,
            signed_version,
        });
    }
    tx.commit().await.map_err(db_err)?;
    Ok(out)
}

/// A result as it stood at a past time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultAt {
    /// The version that was current then.
    #[serde(flatten)]
    pub stored: StoredResult,
    /// Whether that version had been signed off **by then**. One signed later reads as unsigned here.
    pub sign_off: SignOff,
    /// The latest sign-off made by then, of any version.
    pub last_sign_off: Option<StoredSignOff>,
    /// Whether a later version has been filed since, so that this is no longer what the record says.
    pub changed_since: bool,
}

/// The results of a patient record as they stood at `at` (EH-2): for each, the latest version filed by then, with the
/// sign-offs made by then, and those of the records that were merged into this one then, newest filed first. The versions
/// and the sign-offs are read from one snapshot, as in [`list`].
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list_at(
    pool: &PgPool,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Vec<ResultAt>, StoreError> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await
        .map_err(db_err)?;
    let db = &mut *tx;
    let records = ids::uuids(&links::linked_ids_at(&mut *db, patient_id, at).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS},
                 EXISTS (SELECT 1 FROM result_versions n
                         WHERE n.result_id = v.result_id AND n.version > v.version) AS changed_since
                 FROM (SELECT DISTINCT ON (result_id) * FROM result_versions
                       WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
                       ORDER BY result_id, version DESC) v
                 ORDER BY recorded_at DESC, result_id"
    )))
    .bind(records.clone())
    .bind(PgTimestamp(at))
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let signed = sqlx::query(AssertSqlSafe(format!(
        "SELECT {SIGN_COLUMNS} FROM result_signoffs
         WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
         ORDER BY result_version"
    )))
    .bind(records)
    .bind(PgTimestamp(at))
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?
    .iter()
    .map(row_to_sign_off)
    .collect::<Result<Vec<_>, _>>()?;
    tx.commit().await.map_err(db_err)?;
    rows.iter()
        .map(|row| {
            let stored = row_to_stored(row)?;
            let mine: Vec<&StoredSignOff> =
                signed.iter().filter(|s| s.result_id == stored.id).collect();
            let versions: Vec<i32> = mine.iter().map(|s| s.version).collect();
            Ok(ResultAt {
                sign_off: results::sign_off_state(stored.version, stored.result.status, &versions),
                last_sign_off: mine.last().map(|s| (*s).clone()),
                changed_since: row.try_get("changed_since").map_err(db_err)?,
                stored,
            })
        })
        .collect()
}

/// Sign off `version` of a result. Only the current version can be signed: an older one is a
/// [`StoreError::Conflict`] naming the current, because the signer has not seen the change. Signing a
/// version that is already signed returns that sign-off and `false`. A new sign-off raises `result-signed-off` (TL-3),
/// which cancels the result's open tasks whose rule says so, on the same connection, and never one raised by a later
/// version. Call it in a transaction, as [`update`].
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`], [`StoreError::BadQuery`] (entered in error).
pub async fn sign_off(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
    version: i32,
    signer: &str,
) -> Result<(StoredSignOff, bool), StoreError> {
    let (signed, created, _) =
        sign_off_with_owner(db, patient_id, result_id, version, signer).await?;
    Ok((signed, created))
}

/// As [`sign_off`], also returning the patient record id that owns the result (which may differ from
/// `patient_id` when the result was filed on a merged-in record, for AG-6 audit provenance).
///
/// # Errors
///
/// As [`sign_off`].
pub async fn sign_off_with_owner(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
    version: i32,
    signer: &str,
) -> Result<(StoredSignOff, bool, String), StoreError> {
    let rules = tasks_store::rules()?;
    sign_off_with_rules(db, patient_id, result_id, version, signer, &rules).await
}

/// [`sign_off_with_owner`] under the given task rules instead of the service's: the same write, for a test of a rule.
///
/// # Errors
///
/// As [`sign_off`].
pub async fn sign_off_with_rules(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    result_id: &str,
    version: i32,
    signer: &str,
    rules: &[Rule],
) -> Result<(StoredSignOff, bool, String), StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    lock(&mut *db, result_id).await?;
    let current = current(&mut *db, patient_id, result_id).await?;
    let owner = current.patient_id.clone();
    if current.version != version {
        return Err(StoreError::Conflict {
            current: current.version,
        });
    }
    if current.result.status == Status::EnteredInError {
        return Err(refused(Refusal::NothingToSign));
    }
    let inserted = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO result_signoffs (result_id, result_version, patient_id, signed_by)
         VALUES ($1::uuid, $2, $3::uuid, $4)
         ON CONFLICT (result_id, result_version) DO NOTHING
         RETURNING {SIGN_COLUMNS}"
    )))
    .bind(current.id.clone())
    .bind(version)
    .bind(current.patient_id.clone())
    .bind(signer.to_string())
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    if let Some(row) = inserted {
        let again = signed_before(&mut *db, &current.id, version).await?;
        tasks_store::raise(
            &mut *db,
            rules,
            Event::ResultSignedOff,
            &results::with_sign_off(&current.result, again),
            &current.patient_id,
            &source(&current.id, version),
        )
        .await?;
        return Ok((row_to_sign_off(&row)?, true, owner));
    }
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {SIGN_COLUMNS} FROM result_signoffs WHERE result_id = $1::uuid AND result_version = $2"
    )))
    .bind(current.id)
    .bind(version)
    .fetch_one(&mut *db)
    .await
    .map_err(db_err)?;
    Ok((row_to_sign_off(&row)?, false, owner))
}

//! Export jobs (OF-4; decided by the maintainer 2026-12-09: a large export is queued, encrypted, expires and is
//! logged). A caller asks for an export and is answered at once with a job; a worker in the service writes the file
//! later, encrypted, in the database; the caller fetches it, decrypted, until it expires; then the file is deleted and
//! the job says so. Each step is an audit row: the request, the file written or the job failed, every fetch, and the
//! expiry.
//!
//! **The key** is held outside the database (OQ-OF2): `EPR_EXPORT_KEY`, or a file named by `EPR_EXPORT_KEY_FILE`, of
//! 32 bytes or more as hex. Each job's file is sealed with AES-256-GCM under a key derived from it and the job's id
//! (HKDF-SHA256), with a random nonce and the job's id as associated data, so a file cannot be moved to another job.
//! With no key no export job is taken (404: not offered) and none is run; a key that does not parse stops the service starting.
//!
//! **Expiry**: `EPR_EXPORT_HOURS` after the request (1 to 168; 24 when unset). A job not finished by then expires as
//! well, so a worker that stopped mid-job leaves nothing behind for longer than that.
//!
//! **Size**: a job holds at most [`MAX_ROWS`] rows, rendered in memory before it is sealed; past that it says it was cut
//! short and where to start the next one.

use crate::audit::{self, Action, Event};
use crate::patients_store::StoreError;
use aws_lc_rs::{aead, hkdf, rand::SecureRandom};
use sqlx::{PgPool, Row};
use std::time::Duration;

/// The setting holding the export key as hex.
pub const KEY_SETTING: &str = "EPR_EXPORT_KEY";
/// The setting naming a file that holds the export key as hex; it wins over [`KEY_SETTING`].
pub const KEY_FILE_SETTING: &str = "EPR_EXPORT_KEY_FILE";
/// The setting for how many hours a job lives.
pub const HOURS_SETTING: &str = "EPR_EXPORT_HOURS";
/// The hours a job lives when [`HOURS_SETTING`] is unset.
pub const DEFAULT_HOURS: u32 = 24;
/// The most rows one job holds.
pub const MAX_ROWS: usize = 200_000;
/// How many times a job is claimed before it is failed: writing it stopped the process, or never ended (AD-59).
pub const MAX_ATTEMPTS: i32 = 3;
/// How often the worker looks for work and for expired jobs.
pub const EVERY: Duration = Duration::from_secs(5);

/// The formats a job is written in (the words `export_jobs.format` holds).
pub const FORMATS: [&str; 2] = ["csv", "ndjson"];

/// The agent the worker writes its own audit rows as (an expiry has no person behind it).
pub const WORKER_AGENT: &str = "system:export-worker";

const SALT: &[u8] = b"electronic-patient-record export v1";

fn db_err<E: std::fmt::Display + 'static>(e: E) -> StoreError {
    crate::store::db_err("exports", e)
}

/// The export key's bytes from hex: 32 bytes or more, whitespace around it ignored.
///
/// # Errors
///
/// When the text is not hex or is shorter than 32 bytes.
pub fn key_from_hex(text: &str) -> Result<Vec<u8>, String> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{KEY_SETTING} must be hex"));
    }
    let bytes: Vec<u8> = text
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| std::str::from_utf8(pair).ok())
        .filter_map(|pair| u8::from_str_radix(pair, 16).ok())
        .collect();
    if bytes.len() < 32 {
        return Err(format!(
            "{KEY_SETTING} must be 32 bytes or more (64 hex digits)"
        ));
    }
    Ok(bytes)
}

/// The export key from the settings: `None` when neither setting is given.
///
/// # Errors
///
/// When a key is given but cannot be read or does not parse.
pub fn key() -> Result<Option<Vec<u8>>, String> {
    let source = integrity_mac::resolve_root_key(
        crate::runtime::setting(KEY_SETTING).as_deref(),
        crate::runtime::setting(KEY_FILE_SETTING).as_deref(),
    );
    if let Some(e) = source.error {
        return Err(e);
    }
    source.key.as_deref().map(key_from_hex).transpose()
}

/// The hours a job lives: [`DEFAULT_HOURS`] when unset or blank, else a whole number from 1 to 168.
///
/// # Errors
///
/// When the value is not such a number.
pub fn hours_from(value: Option<&str>) -> Result<u32, String> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(DEFAULT_HOURS);
    };
    v.parse::<u32>()
        .ok()
        .filter(|h| (1..=168).contains(h))
        .ok_or_else(|| format!("{HOURS_SETTING} must be a whole number of hours from 1 to 168"))
}

/// Check the settings at start: a bad key or lifetime stops the service; no key is said in the log.
///
/// # Errors
///
/// The reason, for the start to stop with.
pub fn init() -> Result<(), String> {
    hours_from(crate::runtime::setting(HOURS_SETTING).as_deref())?;
    if key()?.is_none() {
        tracing::warn!("export jobs are OFF: set {KEY_SETTING} or {KEY_FILE_SETTING} to take them");
    }
    Ok(())
}

fn job_key(master: &[u8], job: &str) -> Result<aead::LessSafeKey, String> {
    let info = [job.as_bytes()];
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, SALT).extract(master);
    let okm = prk
        .expand(&info, &aead::AES_256_GCM)
        .map_err(|_| "export key derivation failed".to_string())?;
    Ok(aead::LessSafeKey::new(aead::UnboundKey::from(okm)))
}

/// Seal `plain` for `job`: the nonce, and the ciphertext with its tag.
///
/// # Errors
///
/// When no random nonce can be had or sealing fails.
pub fn seal(master: &[u8], job: &str, plain: Vec<u8>) -> Result<([u8; 12], Vec<u8>), String> {
    let key = job_key(master, job)?;
    let mut nonce = [0u8; 12];
    aws_lc_rs::rand::SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| "no random nonce".to_string())?;
    let mut buffer = plain;
    key.seal_in_place_append_tag(
        aead::Nonce::assume_unique_for_key(nonce),
        aead::Aad::from(job.as_bytes()),
        &mut buffer,
    )
    .map_err(|_| "export sealing failed".to_string())?;
    Ok((nonce, buffer))
}

/// Open a file sealed for `job`.
///
/// # Errors
///
/// When the key, the job, the nonce or a byte of the file is not the one it was sealed with.
pub fn open(master: &[u8], job: &str, nonce: &[u8], sealed: Vec<u8>) -> Result<Vec<u8>, String> {
    let key = job_key(master, job)?;
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce)
        .map_err(|_| "the export's nonce is not 12 bytes".to_string())?;
    let mut buffer = sealed;
    let plain = key
        .open_in_place(nonce, aead::Aad::from(job.as_bytes()), &mut buffer)
        .map_err(|_| "the export does not open under this key".to_string())?;
    let n = plain.len();
    buffer.truncate(n);
    Ok(buffer)
}

/// Where a job stands. Stored as its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Asked for, not yet started.
    Queued,
    /// The worker is writing it.
    Running,
    /// The file is there to fetch.
    Ready,
    /// It could not be written; nothing is there.
    Failed,
    /// Past its time: the file, if there was one, is deleted.
    Expired,
}

impl State {
    /// Every state, for the database census.
    pub const ALL: [State; 5] = [
        State::Queued,
        State::Running,
        State::Ready,
        State::Failed,
        State::Expired,
    ];

    /// The stored word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Running => "running",
            State::Ready => "ready",
            State::Failed => "failed",
            State::Expired => "expired",
        }
    }

    fn parse(word: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.word() == word)
    }
}

/// One export job, as the caller is told of it. The criteria are not here: they stay in the database.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Job {
    /// The job's id.
    pub id: String,
    /// What is exported: `audit`.
    pub kind: String,
    /// `csv` or `ndjson`.
    pub format: String,
    /// Where it stands.
    pub state: State,
    /// Who asked for it.
    pub requested_by: String,
    /// When it was asked for.
    pub requested_at: String,
    /// When the file, if any, is deleted.
    pub expires_at: String,
    /// The rows written, once ready.
    pub rows: Option<i64>,
    /// Whether it stopped at [`MAX_ROWS`] with more to come.
    pub truncated: Option<bool>,
    /// When cut short, the `before` that starts the next export.
    pub next_before: Option<i64>,
    /// The size of the file as fetched, once ready.
    pub bytes: Option<i64>,
    /// The SHA-256 of the file as fetched, as hex, so a copy can be checked.
    pub sha256: Option<String>,
}

const COLUMNS: &str = "id::text AS id, kind, format, state, requested_by, \
    to_char(requested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS requested_at, \
    to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at, \
    row_count, truncated, next_before, byte_count, sha256";

fn job_of(row: &sqlx::postgres::PgRow) -> Result<Job, StoreError> {
    let state: String = row.try_get("state").map_err(db_err)?;
    Ok(Job {
        id: row.try_get("id").map_err(db_err)?,
        kind: row.try_get("kind").map_err(db_err)?,
        format: row.try_get("format").map_err(db_err)?,
        state: State::parse(&state)
            .ok_or_else(|| StoreError::Db("an unknown word in export_jobs.state".into()))?,
        requested_by: row.try_get("requested_by").map_err(db_err)?,
        requested_at: row.try_get("requested_at").map_err(db_err)?,
        expires_at: row.try_get("expires_at").map_err(db_err)?,
        rows: row.try_get("row_count").map_err(db_err)?,
        truncated: row.try_get("truncated").map_err(db_err)?,
        next_before: row.try_get("next_before").map_err(db_err)?,
        bytes: row.try_get("byte_count").map_err(db_err)?,
        sha256: row.try_get("sha256").map_err(db_err)?,
    })
}

/// Queue a job and write its audit row in one transaction: no job without its row, no row without its job. The row
/// names the criteria used, never their values.
///
/// # Errors
///
/// [`StoreError`] when the database refuses; nothing is queued.
pub async fn request(
    db: &PgPool,
    kind: &str,
    format: &str,
    criteria: &serde_json::Value,
    criteria_used: &[&str],
    agent: &str,
    purpose: &str,
) -> Result<Job, StoreError> {
    let hours =
        hours_from(crate::runtime::setting(HOURS_SETTING).as_deref()).map_err(StoreError::Db)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO export_jobs (id, kind, format, criteria, requested_by, purpose, expires_at)
         VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, clock_timestamp() + make_interval(hours => $6))
         RETURNING {COLUMNS}"
    )))
    .bind(kind)
    .bind(format)
    .bind(criteria)
    .bind(agent)
    .bind(purpose)
    .bind(i32::try_from(hours).map_err(db_err)?)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    let job = job_of(&row)?;
    let mut event = Event::new(Action::Create, agent);
    event.resource_ref = Some(format!("ExportJob/{}", job.id));
    event.purpose_of_use = Some(purpose.to_string());
    event.detail = Some(serde_json::json!({
        "export": kind, "format": format, "criteria": criteria_used, "expires_at": job.expires_at,
    }));
    audit::append(&mut *tx, &audit::chain(), &event)
        .await
        .map_err(|e| StoreError::Db(e.to_string()))?;
    tx.commit().await.map_err(db_err)?;
    Ok(job)
}

/// One job, if it exists.
///
/// # Errors
///
/// [`StoreError`] on a database failure.
pub async fn get(db: &PgPool, id: &str) -> Result<Option<Job>, StoreError> {
    let Some(id) = crate::ids::uuid(id) else {
        return Ok(None);
    };
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM export_jobs WHERE id = $1::uuid"
    )))
    .bind(&id)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    row.as_ref().map(job_of).transpose()
}

/// A ready job's sealed file: its nonce and ciphertext. None past the job's time, whether or not the worker has yet
/// deleted it (AD-58).
///
/// # Errors
///
/// [`StoreError`] on a database failure.
pub async fn sealed_file(db: &PgPool, id: &str) -> Result<Option<(Vec<u8>, Vec<u8>)>, StoreError> {
    let Some(id) = crate::ids::uuid(id) else {
        return Ok(None);
    };
    let row = sqlx::query(
        "SELECT f.nonce, f.ciphertext FROM export_files f JOIN export_jobs j ON j.id = f.job_id
         WHERE f.job_id = $1::uuid AND j.expires_at > clock_timestamp()",
    )
    .bind(&id)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    row.map(|r| {
        Ok((
            r.try_get("nonce").map_err(db_err)?,
            r.try_get("ciphertext").map_err(db_err)?,
        ))
    })
    .transpose()
}

/// A job the worker has taken: its id, kind, format, criteria and who asked.
#[derive(Debug, Clone)]
pub struct Taken {
    /// Database time of this claim, replaced atomically when a stalled job is reclaimed.
    pub started_at: crate::pg_time::PgTimestamp,
    /// The job's id.
    pub id: String,
    /// What to export.
    pub kind: String,
    /// `csv` or `ndjson`.
    pub format: String,
    /// The criteria as asked.
    pub criteria: serde_json::Value,
    /// Who asked.
    pub requested_by: String,
    /// Why.
    pub purpose: String,
    /// Which claim of this job this is, counting from 1.
    pub attempt: i32,
}

/// Take the oldest queued or stalled job, reclaiming after 15 minutes (AD-43).
/// Each worker must present the exact start time of its claim to publish a result.
///
/// # Errors
///
/// [`StoreError`] on a database failure.
pub async fn take(db: &PgPool) -> Result<Option<Taken>, StoreError> {
    let row = sqlx::query(
        "UPDATE export_jobs SET state = 'running', started_at = clock_timestamp(), attempts = attempts + 1
         WHERE id = (SELECT id FROM export_jobs
                     WHERE (state = 'queued' OR (state = 'running' AND started_at <= statement_timestamp() - interval '15 minutes'))
                       AND expires_at > clock_timestamp()
                     ORDER BY requested_at FOR UPDATE SKIP LOCKED LIMIT 1)
         RETURNING id::text AS id, kind, format, criteria, requested_by, purpose, started_at, attempts",
    )
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    row.map(|r| {
        Ok(Taken {
            started_at: r.try_get("started_at").map_err(db_err)?,
            id: r.try_get("id").map_err(db_err)?,
            kind: r.try_get("kind").map_err(db_err)?,
            format: r.try_get("format").map_err(db_err)?,
            criteria: r.try_get("criteria").map_err(db_err)?,
            requested_by: r.try_get("requested_by").map_err(db_err)?,
            purpose: r.try_get("purpose").map_err(db_err)?,
            attempt: r.try_get("attempts").map_err(db_err)?,
        })
    })
    .transpose()
}

/// Renew a claim while its file is being written, so that a long build is not taken as stalled (AD-59). False when the
/// job expired or another claim owns it: the work is then to be dropped.
///
/// # Errors
///
/// [`StoreError`] on a database failure.
pub async fn renew(db: &PgPool, job: &mut Taken) -> Result<bool, StoreError> {
    let id = crate::ids::uuid(&job.id).ok_or(StoreError::NotFound)?;
    let row = sqlx::query(
        "UPDATE export_jobs SET started_at = clock_timestamp()
         WHERE id = $1::uuid AND state = 'running' AND started_at = $2 AND expires_at > clock_timestamp()
         RETURNING started_at",
    )
    .bind(&id)
    .bind(job.started_at)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    let Some(row) = row else { return Ok(false) };
    job.started_at = row.try_get("started_at").map_err(db_err)?;
    Ok(true)
}

/// What a finished job wrote.
#[derive(Debug, Clone)]
pub struct Written {
    /// The file as it will be fetched.
    pub body: Vec<u8>,
    /// The rows in it.
    pub rows: usize,
    /// Whether it stopped at [`MAX_ROWS`].
    pub truncated: bool,
    /// The `before` that starts the next export, when cut short.
    pub next_before: Option<i64>,
}

/// Seal and store a running job's file, mark it ready, and write its audit row, in one transaction.
///
/// # Errors
///
/// A reason, when sealing or the database fails; the job is then still running and the caller fails it.
pub async fn finish(
    db: &PgPool,
    master: &[u8],
    job: &Taken,
    written: Written,
) -> Result<(), String> {
    use sha2::Digest as _;
    let sha256: String = sha2::Sha256::digest(&written.body)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let bytes = i64::try_from(written.body.len()).map_err(|e| e.to_string())?;
    let rows = i64::try_from(written.rows).map_err(|e| e.to_string())?;
    let (nonce, sealed) = seal(master, &job.id, written.body)?;
    let id = crate::ids::uuid(&job.id).ok_or("a job id that is not one")?;
    let mut tx = db.begin().await.map_err(|e| e.to_string())?;
    let done = sqlx::query(
        "UPDATE export_jobs SET state = 'ready', finished_at = clock_timestamp(), row_count = $2, truncated = $3,
                next_before = $4, byte_count = $5, sha256 = $6
         WHERE id = $1::uuid AND state = 'running' AND started_at = $7 AND expires_at > clock_timestamp()",
    )
    .bind(&id)
    .bind(rows)
    .bind(written.truncated)
    .bind(written.next_before)
    .bind(bytes)
    .bind(&sha256)
    .bind(job.started_at)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if done.rows_affected() != 1 {
        return Err("the job expired or was taken back while it was written".into());
    }
    sqlx::query("INSERT INTO export_files (job_id, nonce, ciphertext) VALUES ($1::uuid, $2, $3)")
        .bind(&id)
        .bind(nonce.as_slice())
        .bind(sealed)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    let mut event = Event::new(Action::Create, job.requested_by.clone());
    event.resource_ref = Some(format!("ExportJob/{}", job.id));
    event.purpose_of_use = Some(job.purpose.clone());
    event.detail = Some(serde_json::json!({
        "export": job.kind, "state": "ready", "rows": rows, "truncated": written.truncated, "bytes": bytes,
        "by": WORKER_AGENT,
    }));
    audit::append(&mut *tx, &audit::chain(), &event)
        .await
        .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())
}

/// Mark a running job failed and write its audit row. The reason is logged, not stored or audited: it may carry
/// what was being exported. Returns false if the job expired or another claim owns it.
///
/// # Errors
///
/// [`StoreError`] when the database refuses.
pub async fn fail(db: &PgPool, job: &Taken, reason: &str) -> Result<bool, StoreError> {
    let id = crate::ids::uuid(&job.id).ok_or(StoreError::NotFound)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    let failed = sqlx::query(
        "UPDATE export_jobs SET state = 'failed', finished_at = clock_timestamp()
         WHERE id = $1::uuid AND state = 'running' AND started_at = $2 AND expires_at > clock_timestamp()",
    )
    .bind(&id)
    .bind(job.started_at)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if failed.rows_affected() == 0 {
        return Ok(false);
    }
    let mut event = Event::new(Action::Create, job.requested_by.clone());
    event.outcome = 8;
    event.resource_ref = Some(format!("ExportJob/{}", job.id));
    event.purpose_of_use = Some(job.purpose.clone());
    event.detail =
        Some(serde_json::json!({ "export": job.kind, "state": "failed", "by": WORKER_AGENT }));
    audit::append(&mut *tx, &audit::chain(), &event)
        .await
        .map_err(|e| StoreError::Db(e.to_string()))?;
    tx.commit().await.map_err(db_err)?;
    tracing::error!(job = %job.id, error = %reason, "export job failed");
    Ok(true)
}

/// Expire every job past its time that has not expired: its file is deleted and each gets an audit row, in one
/// transaction. Returns how many.
///
/// # Errors
///
/// [`StoreError`] when the database refuses; nothing is expired.
pub async fn expire(db: &PgPool) -> Result<usize, StoreError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let rows = sqlx::query(
        "UPDATE export_jobs SET state = 'expired', expired_at = clock_timestamp()
         WHERE state <> 'expired' AND expires_at <= clock_timestamp()
         RETURNING id::text AS text, kind",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    if rows.is_empty() {
        return Ok(0);
    }
    let ids: Vec<String> = rows
        .iter()
        .map(|r| r.try_get("text").map_err(db_err))
        .collect::<Result<_, _>>()?;
    sqlx::query("DELETE FROM export_files WHERE job_id = ANY($1::uuid[])")
        .bind(&ids)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    for r in &rows {
        let id: String = r.try_get("text").map_err(db_err)?;
        let kind: String = r.try_get("kind").map_err(db_err)?;
        let mut event = Event::new(Action::Delete, WORKER_AGENT);
        event.resource_ref = Some(format!("ExportJob/{id}"));
        event.detail = Some(serde_json::json!({ "export": kind, "state": "expired" }));
        audit::append(&mut *tx, &audit::chain(), &event)
            .await
            .map_err(|e| StoreError::Db(e.to_string()))?;
    }
    tx.commit().await.map_err(db_err)?;
    Ok(rows.len())
}

/// The audit trail as a job asked for it: pages of the search, newest first, up to [`MAX_ROWS`].
async fn audit_rows(db: &PgPool, job: &mut Taken) -> Result<Written, String> {
    let pairs: Vec<(String, String)> =
        serde_json::from_value(job.criteria.clone()).map_err(|e| e.to_string())?;
    let mut criteria = audit::AuditQuery::from_pairs(&pairs)?.normalized();
    let page = usize::try_from(audit::EXPORT_LIMIT).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut more = false;
    loop {
        if !renew(db, job).await.map_err(|e| e.to_string())? {
            return Err("the claim was lost".into());
        }
        let mut got = audit::export(db, &criteria)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let this_more = got.len() > page;
        got.truncate(page);
        let last = got.last().map(|r| r.id);
        rows.extend(got);
        if rows.len() >= MAX_ROWS {
            more = this_more || rows.len() > MAX_ROWS;
            rows.truncate(MAX_ROWS);
            break;
        }
        match last {
            Some(id) if this_more => criteria.before = Some(id),
            _ => break,
        }
    }
    let next_before = if more {
        rows.last().map(|r| r.id)
    } else {
        None
    };
    let body = if job.format == "csv" {
        crate::controllers::audit::to_csv(&rows)
    } else {
        crate::controllers::audit::to_ndjson(&rows).map_err(|e| e.to_string())?
    };
    Ok(Written {
        body: body.into_bytes(),
        rows: rows.len(),
        truncated: more,
        next_before,
    })
}

/// What one pass of the worker did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    /// Jobs expired.
    pub expired: usize,
    /// Jobs written.
    pub ready: usize,
    /// Jobs failed.
    pub failed: usize,
}

/// Count one more job. A count that no longer fits is an error, never a held value (RCA-INT-4).
fn bump(counter: &mut usize) -> Result<(), StoreError> {
    *counter = counter
        .checked_add(1)
        .ok_or_else(|| StoreError::Db("export jobs: the count overflows".into()))?;
    Ok(())
}

/// One pass: expire what is past its time, then, when there is a key, write every queued job.
///
/// # Errors
///
/// [`StoreError`] when the database cannot be read; a job that cannot be written is failed, not an error.
pub async fn run_once(db: &PgPool) -> Result<Pass, StoreError> {
    let mut pass = Pass {
        expired: expire(db).await?,
        ..Pass::default()
    };
    let master = match key() {
        Ok(Some(k)) => k,
        Ok(None) => return Ok(pass),
        Err(e) => {
            tracing::error!(error = %e, "export key cannot be read: no job is run");
            return Ok(pass);
        }
    };
    while let Some(mut job) = take(db).await? {
        let written = match job.kind.as_str() {
            _ if job.attempt > MAX_ATTEMPTS => {
                Err("it was tried three times without an end".into())
            }
            "audit" => audit_rows(db, &mut job).await,
            other => Err(format!("no export of kind {other}")),
        };
        let result = match written {
            Ok(w) => finish(db, &master, &job, w).await,
            Err(e) => Err(e),
        };
        match result {
            Ok(()) => bump(&mut pass.ready)?,
            Err(e) => {
                if fail(db, &job, &e).await? {
                    bump(&mut pass.failed)?;
                } else {
                    tracing::warn!(job = %job.id, reason = %e, "an export's work was dropped: it expired or was taken over");
                }
            }
        }
    }
    Ok(pass)
}

/// The worker: a pass every [`EVERY`], for as long as the service runs.
pub async fn run_loop(db: PgPool) {
    let mut ticks = tokio::time::interval(EVERY);
    loop {
        ticks.tick().await;
        match run_once(&db).await {
            Ok(p) if p != Pass::default() => tracing::info!(
                expired = p.expired,
                ready = p.ready,
                failed = p.failed,
                "export jobs"
            ),
            Ok(_) => {}
            Err(e) => tracing::error!(error = %e, "export jobs could not be run"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn a_key_is_hex_of_32_bytes_or_more() {
        assert_eq!(key_from_hex(KEY).unwrap().len(), 32);
        assert_eq!(key_from_hex(&format!(" {KEY}ff \n")).unwrap().len(), 33);
        for bad in ["", "abc", &KEY[..62], &format!("{}zz", &KEY[..62])] {
            assert!(key_from_hex(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_job_lives_a_day_unless_set_from_one_hour_to_a_week() {
        assert_eq!(hours_from(None), Ok(24));
        assert_eq!(hours_from(Some(" ")), Ok(24));
        assert_eq!(hours_from(Some("1")), Ok(1));
        assert_eq!(hours_from(Some(" 168 ")), Ok(168));
        for bad in ["0", "169", "-1", "1.5", "24h", "day"] {
            assert!(hours_from(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_file_opens_only_under_its_key_for_its_job_unchanged() {
        let master = key_from_hex(KEY).unwrap();
        let job = "6f1d2c3b-0000-4000-8000-000000000001";
        let (nonce, sealed) = seal(&master, job, b"id,at\n1,now\n".to_vec()).unwrap();
        assert!(!sealed.windows(5).any(|w| w == b"id,at"), "not plain text");
        assert_eq!(
            open(&master, job, &nonce, sealed.clone()).unwrap(),
            b"id,at\n1,now\n"
        );
        let other = key_from_hex(&KEY.replace("00", "ff")).unwrap();
        assert!(
            open(&other, job, &nonce, sealed.clone()).is_err(),
            "another key"
        );
        assert!(
            open(
                &master,
                "6f1d2c3b-0000-4000-8000-000000000002",
                &nonce,
                sealed.clone()
            )
            .is_err(),
            "another job"
        );
        let mut changed = sealed.clone();
        changed[0] ^= 1;
        assert!(
            open(&master, job, &nonce, changed).is_err(),
            "a changed byte"
        );
        assert!(
            open(&master, job, &nonce[..11], sealed).is_err(),
            "a short nonce"
        );
        let (again, _) = seal(&master, job, b"x".to_vec()).unwrap();
        assert_ne!(nonce, again, "a fresh nonce each time");
    }

    #[test]
    fn every_state_has_its_own_word() {
        for s in State::ALL {
            assert_eq!(State::parse(s.word()), Some(s));
        }
        assert_eq!(State::parse("done"), None);
    }
}

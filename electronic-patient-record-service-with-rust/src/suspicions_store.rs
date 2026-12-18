//! Suspicions on referrals (RS-1): the append-only store behind [`crate::suspicion`]. One suspicion per
//! referral; version 1 as raised, each later version an amendment with a reason. Every read works out the
//! pathway's plan (`crate::pathways::plan`): the priority and each target's due day, from the point of
//! suspicion or from when the referral was sent, as the pathway says. The routes are in
//! `controllers/suspicions.rs`.

use crate::ids;
use crate::links;
use crate::pathways::{self, ClockFrom, Plan};
use crate::patients_store::StoreError;
use crate::pool::Db;
use crate::referrals_store;
use crate::suspicion::{self, Outcome, Suspicion};
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Connection, Row};

crate::store_errors!("suspicions");

/// One version of a referral's suspicion, as a reader sees it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredSuspicion {
    /// The referral it belongs to.
    pub referral_id: String,
    /// 1 as raised; each amendment adds one.
    pub version: i32,
    /// The patient.
    pub patient_id: String,
    /// Who wrote this version.
    pub author: String,
    /// When (UTC).
    pub recorded_at: String,
    /// Why it was amended; `null` on version 1.
    pub reason: Option<String>,
    /// The fields this version changed from the one before; empty on version 1.
    pub changed: Vec<&'static str>,
    /// The suspicion.
    pub suspicion: Suspicion,
    /// The pathway's priority and target days for it, worked out at the time of reading.
    pub plan: Plan,
    /// The redirected referral this suspicion was carried from (RS-2), on version 1 of a replacement.
    pub carried_from: Option<String>,
}

/// A referral's suspicion: every version, oldest first, and the current one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SuspicionHistory {
    /// The newest version; `null` when the referral carries none.
    pub current: Option<StoredSuspicion>,
    /// Every version, oldest first.
    pub versions: Vec<StoredSuspicion>,
    /// Whether there is a suspicion with no outcome.
    pub open: bool,
    /// How it ended, once it has (RS-3). While it is open each plan's `overdue` is judged at the time
    /// of reading; once it has ended, at the time of the outcome.
    pub outcome: Option<StoredOutcome>,
    /// Earlier outcomes marked entered in error (RS-7), oldest first; each is kept, never removed.
    pub outcomes_in_error: Vec<OutcomeInError>,
}

/// An outcome marked entered in error (RS-7).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutcomeInError {
    /// The outcome, as it was recorded.
    pub outcome: StoredOutcome,
    /// Who marked it.
    pub marked_by: String,
    /// When (UTC).
    pub marked_at: String,
    /// Why.
    pub reason: String,
}

/// How a suspicion ended, as stored (RS-3).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredOutcome {
    /// Its number among this suspicion's outcomes, from 1; named to mark it entered in error.
    pub seq: i32,
    /// The suspicion version it ended.
    pub suspicion_version: i32,
    /// Who recorded it.
    pub author: String,
    /// When (UTC).
    pub recorded_at: String,
    /// The outcome.
    pub outcome: Outcome,
}

const COLUMNS: &str =
    "referral_id::text AS referral_id, version, patient_id::text AS patient_id, author, reason,
    carried_from::text AS carried_from,
    to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at, body";

fn refuse(message: impl Into<String>) -> StoreError {
    StoreError::BadQuery(message.into())
}

fn time(s: &str) -> Result<jiff::Timestamp, StoreError> {
    crate::clock::parse_rfc3339(s).ok_or_else(|| db_err(format!("not an RFC 3339 time: {s}")))
}

/// When a referral was made, from its first version: when that was written, or, for one typed later, the earlier time it
/// gives (CA-9).
fn made_at(first: &referrals_store::StoredReferral) -> Result<jiff::Timestamp, StoreError> {
    let written = time(&first.recorded_at)?;
    match &first.referral.late_entry {
        Some(late) => Ok(time(&late.occurred_at)?.min(written)),
        None => Ok(written),
    }
}

/// When the referral was made ([`made_at`]) and the record it was made on, when it is on this patient's chart
/// ([`referrals_store::on_chart`]); a referral from any other record is a miss. What is written about it goes on **its own**
/// record, so that undoing a merge leaves the suspicion with its referral.
async fn referral_sent(
    db: &mut sqlx::PgConnection,
    patient_id: &str,
    referral_id: &str,
) -> Result<(jiff::Timestamp, String), StoreError> {
    let versions = referrals_store::history(&mut *db, referral_id).await?;
    let first = versions.first().ok_or(StoreError::NotFound)?;
    if !referrals_store::on_chart(&mut *db, patient_id, &first.patient_id).await? {
        return Err(StoreError::NotFound);
    }
    Ok((made_at(first)?, first.patient_id.clone()))
}

/// The most redirects followed back to the first referral.
const MAX_CARRIES: usize = 50;

/// When the first referral in a chain of redirects was sent: a pathway that counts from the referral
/// counts from the one the suspicion was first raised on, not its replacement.
async fn first_sent(
    db: &mut sqlx::PgConnection,
    referral_id: &str,
    own: jiff::Timestamp,
) -> Result<jiff::Timestamp, StoreError> {
    let (mut id, mut sent) = (referral_id.to_string(), own);
    for _ in 0..MAX_CARRIES {
        let row = sqlx::query(
            "SELECT carried_from::text AS f FROM referral_suspicion_versions
             WHERE referral_id = $1::uuid AND version = 1",
        )
        .bind(id.clone())
        .fetch_optional(&mut *db)
        .await
        .map_err(db_err)?;
        let from: Option<String> = match row {
            Some(r) => r.try_get("f").map_err(db_err)?,
            None => None,
        };
        let Some(from) = from else {
            return Ok(sent);
        };
        let versions = referrals_store::history(&mut *db, &from).await?;
        sent = made_at(versions.first().ok_or(StoreError::NotFound)?)?;
        id = from;
    }
    Err(StoreError::Db(
        "too many redirects in one suspicion's chain".into(),
    ))
}

fn plan_for(
    s: &Suspicion,
    sent: jiff::Timestamp,
    now: jiff::Timestamp,
) -> Result<Plan, StoreError> {
    // A stored suspicion names a pathway version the build no longer has only if a version was removed,
    // which the catalogue's rules forbid; it is an error, not a silent blank.
    let p = pathways::pathway(&s.pathway, s.pathway_version).ok_or_else(|| {
        StoreError::Db(format!(
            "suspicion pathway {} v{} is missing",
            s.pathway, s.pathway_version
        ))
    })?;
    let start = match p.clock_from {
        ClockFrom::PointOfSuspicion => time(&s.point_of_suspicion)?,
        ClockFrom::ReferralSent => sent,
    };
    // The site's zone was checked at start-up (`site::init`); a test that never ran it counts UTC days.
    let zone = crate::site::zone();
    pathways::plan(p, &s.choice(), start, now, zone)
        .ok_or_else(|| StoreError::Db("a stored suspicion no longer fits its pathway".into()))
}

fn row_to_stored(
    row: &PgRow,
    previous: Option<&Suspicion>,
    sent: jiff::Timestamp,
    now: jiff::Timestamp,
) -> Result<StoredSuspicion, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let s: Suspicion = serde_json::from_value(body).map_err(db_err)?;
    Ok(StoredSuspicion {
        referral_id: row.try_get("referral_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        reason: row.try_get("reason").map_err(db_err)?,
        changed: previous.map_or_else(Vec::new, |p| suspicion::changed(p, &s)),
        carried_from: row.try_get("carried_from").map_err(db_err)?,
        plan: plan_for(&s, sent, now)?,
        suspicion: s,
    })
}

/// Refuse what the pure rules refuse, and grounds naming a result that is not on this patient's record.
async fn check(
    db: &mut sqlx::PgConnection,
    patient_id: &str,
    s: &Suspicion,
    now: jiff::Timestamp,
) -> Result<(), StoreError> {
    let problems = suspicion::problems(s, now);
    if !problems.is_empty() {
        return Err(refuse(problems.join("; ")));
    }
    if let Some(result) = s.grounds.result_id.as_deref().and_then(ids::uuid) {
        let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
        let found = sqlx::query(
            "SELECT 1 FROM result_versions WHERE result_id = $1::uuid AND patient_id = ANY($2::uuid[]) LIMIT 1",
        )
        .bind(result)
        .bind(linked)
        .fetch_optional(&mut *db)
        .await
        .map_err(db_err)?;
        if found.is_none() {
            return Err(refuse("the grounds result is not on this patient's record"));
        }
    }
    Ok(())
}

async fn rows(db: &mut sqlx::PgConnection, referral_id: &str) -> Result<Vec<PgRow>, StoreError> {
    let id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM referral_suspicion_versions WHERE referral_id = $1::uuid ORDER BY version"
    )))
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)
}

/// The outcome of a referral's suspicion, if it has one.
async fn outcome_of(
    db: &mut sqlx::PgConnection,
    referral_id: &str,
) -> Result<Option<StoredOutcome>, StoreError> {
    let id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    let row = sqlx::query(
        "SELECT seq, suspicion_version, author, body,
                to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at
         FROM referral_suspicion_outcome_current WHERE referral_id = $1::uuid",
    )
    .bind(id)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    row.as_ref().map(stored_outcome).transpose()
}

fn stored_outcome(row: &PgRow) -> Result<StoredOutcome, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    Ok(StoredOutcome {
        seq: row.try_get("seq").map_err(db_err)?,
        suspicion_version: row.try_get("suspicion_version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        outcome: serde_json::from_value(body).map_err(db_err)?,
    })
}

/// The outcomes of a referral's suspicion marked entered in error, oldest first (RS-7).
async fn outcomes_in_error(
    db: &mut sqlx::PgConnection,
    referral_id: &str,
) -> Result<Vec<OutcomeInError>, StoreError> {
    let id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    let rows = sqlx::query(
        "SELECT o.seq, o.suspicion_version, o.author, o.body,
                to_char(o.recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at,
                e.author AS marked_by, e.reason,
                to_char(e.recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS marked_at
         FROM referral_suspicion_outcomes o
         JOIN referral_suspicion_outcome_errors e ON e.referral_id = o.referral_id AND e.seq = o.seq
         WHERE o.referral_id = $1::uuid ORDER BY o.seq",
    )
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| {
            Ok(OutcomeInError {
                outcome: stored_outcome(r)?,
                marked_by: r.try_get("marked_by").map_err(db_err)?,
                marked_at: r.try_get("marked_at").map_err(db_err)?,
                reason: r.try_get("reason").map_err(db_err)?,
            })
        })
        .collect()
}

fn build(
    rows: &[PgRow],
    sent: jiff::Timestamp,
    now: jiff::Timestamp,
    outcome: Option<StoredOutcome>,
    outcomes_in_error: Vec<OutcomeInError>,
) -> Result<SuspicionHistory, StoreError> {
    // Once it has ended, a target is judged at the outcome: met or missed, never overdue for ever.
    let now = match &outcome {
        Some(o) => time(&o.recorded_at)?,
        None => now,
    };
    let mut versions: Vec<StoredSuspicion> = Vec::with_capacity(rows.len());
    for row in rows {
        let previous = versions.last().map(|v| &v.suspicion);
        let stored = row_to_stored(row, previous, sent, now)?;
        versions.push(stored);
    }
    Ok(SuspicionHistory {
        current: versions.last().cloned(),
        open: !versions.is_empty() && outcome.is_none(),
        versions,
        outcome,
        outcomes_in_error,
    })
}

/// A referral's suspicion, every version oldest first; none is an empty history, not a miss.
///
/// # Errors
///
/// [`StoreError::NotFound`] when the referral does not exist or belongs to another patient.
pub async fn history(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
    now: jiff::Timestamp,
) -> Result<SuspicionHistory, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let (own, _) = referral_sent(&mut *db, patient_id, referral_id).await?;
    let sent = first_sent(&mut *db, referral_id, own).await?;
    let rows = rows(&mut *db, referral_id).await?;
    let outcome = outcome_of(&mut *db, referral_id).await?;
    let in_error = outcomes_in_error(&mut *db, referral_id).await?;
    build(&rows, sent, now, outcome, in_error)
}

#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
async fn insert(
    db: &mut sqlx::PgConnection,
    referral_id: &str,
    version: i32,
    patient_id: &str,
    author: &str,
    reason: Option<&str>,
    carried_from: Option<&str>,
    s: &Suspicion,
) -> Result<crate::store::Appended, StoreError> {
    crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO referral_suspicion_versions
                 (referral_id, version, patient_id, author, reason, pathway_id, pathway_version, body,
                  carried_from)
             VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7, $8, $9::uuid)
             RETURNING {COLUMNS}"
        )))
        .bind(referral_id.to_string())
        .bind(version)
        .bind(patient_id.to_string())
        .bind(author.to_string())
        .bind(reason.map(str::trim).map(str::to_string))
        .bind(s.pathway.clone())
        .bind(s.pathway_version)
        .bind(serde_json::to_value(s).map_err(db_err)?)
        .bind(carried_from.map(str::to_string)),
    )
    .await
}

/// Raise the suspicion on a referral: version 1.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such referral on this patient), [`StoreError::BadQuery`] (refused, every
/// problem joined), [`StoreError::Conflict`] (the referral already carries one: amend it instead).
pub async fn raise(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
    author: &str,
    s: &Suspicion,
    now: jiff::Timestamp,
) -> Result<StoredSuspicion, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let (sent, owner) = referral_sent(&mut *db, patient_id, referral_id).await?;
    let referral_id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    if let Some(last) = rows(&mut *db, &referral_id).await?.last() {
        return Err(StoreError::Conflict {
            current: last.try_get("version").map_err(db_err)?,
        });
    }
    check(&mut *db, patient_id, s, now).await?;
    match insert(&mut *db, &referral_id, 1, &owner, author, None, None, s).await? {
        crate::store::Appended::Row(row) => row_to_stored(&row, None, sent, now),
        crate::store::Appended::Taken => Err(StoreError::Conflict { current: 1_i32 }),
    }
}

/// Amend the suspicion: the next version, with a reason, from the version the writer saw.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such referral, or it carries no suspicion), [`StoreError::Conflict`]
/// (stale or racing version), [`StoreError::BadQuery`] (refused: no reason, nothing changed, or the
/// suspicion's own problems).
#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
pub async fn amend(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
    author: &str,
    expected_version: i32,
    reason: Option<&str>,
    s: &Suspicion,
    now: jiff::Timestamp,
) -> Result<StoredSuspicion, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let (own, owner) = referral_sent(&mut conn, patient_id, referral_id).await?;
    let referral_id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    // An amendment, an outcome and its withdrawal take turns on the referral, so that none passes on what another is
    // about to change.
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &referral_id).await?;
    let db = &mut *tx;
    let sent = first_sent(&mut *db, &referral_id, own).await?;
    if outcome_of(&mut *db, &referral_id).await?.is_some() {
        return Err(refuse("the suspicion has an outcome and cannot be amended"));
    }
    let history = build(
        &rows(&mut *db, &referral_id).await?,
        sent,
        now,
        None,
        Vec::new(),
    )?;
    let was = history.current.ok_or(StoreError::NotFound)?;
    if was.version != expected_version {
        return Err(StoreError::Conflict {
            current: was.version,
        });
    }
    if let Some(r) = suspicion::amendment_refusal(&was.suspicion, s, reason) {
        return Err(refuse(r));
    }
    check(&mut *db, patient_id, s, now).await?;
    let new_version = crate::store::next_version(expected_version)?;
    match insert(
        &mut *db,
        &referral_id,
        new_version,
        &owner,
        author,
        reason,
        None,
        s,
    )
    .await?
    {
        crate::store::Appended::Row(row) => {
            let stored = row_to_stored(&row, Some(&was.suspicion), sent, now)?;
            tx.commit().await.map_err(db_err)?;
            Ok(stored)
        }
        crate::store::Appended::Taken => {
            let current = rows(&mut *db, &referral_id)
                .await?
                .last()
                .map_or(Ok(new_version), |r| r.try_get("version"))
                .map_err(db_err)?;
            Err(StoreError::Conflict { current })
        }
    }
}

/// Carry a redirected referral's current suspicion to the referral that replaces it (RS-2): version 1 of
/// the replacement is the same suspicion, point of suspicion included, naming where it came from. The
/// caller has checked that `to` replaces `from` (`referrals_store::request`). `None` when the old
/// referral carried no suspicion.
///
/// # Errors
///
/// [`StoreError::NotFound`] (either referral is not this patient's), [`StoreError::Conflict`] (the
/// replacement already carries one).
pub async fn carry(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    from: &str,
    to: &str,
    author: &str,
    now: jiff::Timestamp,
) -> Result<Option<StoredSuspicion>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    referral_sent(&mut *db, patient_id, from).await?;
    let (own, owner) = referral_sent(&mut *db, patient_id, to).await?;
    let (from, to) = (
        ids::uuid(from).ok_or(StoreError::NotFound)?,
        ids::uuid(to).ok_or(StoreError::NotFound)?,
    );
    // A suspicion that has ended is not carried: the replacement starts with none.
    if outcome_of(&mut *db, &from).await?.is_some() {
        return Ok(None);
    }
    let Some(last) = rows(&mut *db, &from).await?.pop() else {
        return Ok(None);
    };
    let body: serde_json::Value = last.try_get("body").map_err(db_err)?;
    let s: Suspicion = serde_json::from_value(body).map_err(db_err)?;
    match insert(&mut *db, &to, 1, &owner, author, None, Some(&from), &s).await? {
        crate::store::Appended::Row(row) => {
            let sent = first_sent(&mut *db, &to, own).await?;
            row_to_stored(&row, None, sent, now).map(Some)
        }
        crate::store::Appended::Taken => Err(StoreError::Conflict { current: 1_i32 }),
    }
}

/// End a suspicion with its outcome (RS-3), from the version the writer saw.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such referral on this patient, or it carries no suspicion),
/// [`StoreError::Conflict`] (a stale version), [`StoreError::BadQuery`] (the outcome was refused, or the
/// suspicion has already ended).
pub async fn end(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
    author: &str,
    expected_version: i32,
    outcome: &Outcome,
    now: jiff::Timestamp,
) -> Result<SuspicionHistory, StoreError> {
    let problems = suspicion::outcome_problems(outcome);
    if !problems.is_empty() {
        return Err(refuse(problems.join("; ")));
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let (own, owner) = referral_sent(&mut conn, patient_id, referral_id).await?;
    let referral_id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    // An amendment, an outcome and its withdrawal take turns on the referral, so that none passes on what another is
    // about to change.
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &referral_id).await?;
    let db = &mut *tx;
    let rows_now = rows(&mut *db, &referral_id).await?;
    let current: i32 = rows_now
        .last()
        .ok_or(StoreError::NotFound)?
        .try_get("version")
        .map_err(db_err)?;
    if outcome_of(&mut *db, &referral_id).await?.is_some() {
        return Err(refuse("the suspicion already has an outcome"));
    }
    if current != expected_version {
        return Err(StoreError::Conflict { current });
    }
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(
            "INSERT INTO referral_suspicion_outcomes
                 (referral_id, seq, suspicion_version, patient_id, author, kind, body)
             VALUES ($1::uuid,
                     (SELECT coalesce(max(seq), 0) + 1 FROM referral_suspicion_outcomes
                      WHERE referral_id = $1::uuid),
                     $2, $3::uuid, $4, $5, $6)
             RETURNING referral_id",
        )
        .bind(referral_id.clone())
        .bind(expected_version)
        .bind(owner)
        .bind(author.to_string())
        .bind(outcome.kind.word())
        .bind(serde_json::to_value(outcome).map_err(db_err)?),
    )
    .await?;
    if matches!(appended, crate::store::Appended::Taken) {
        return Err(refuse("the suspicion already has an outcome"));
    }
    let sent = first_sent(&mut *db, &referral_id, own).await?;
    let ended = outcome_of(&mut *db, &referral_id).await?;
    let in_error = outcomes_in_error(&mut *db, &referral_id).await?;
    let history = build(&rows_now, sent, now, ended, in_error)?;
    tx.commit().await.map_err(db_err)?;
    Ok(history)
}

/// Mark a suspicion's current outcome entered in error (RS-7): the suspicion is open again, may be
/// amended and given a new outcome; the outcome is kept and shown in the history with the reason.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such referral on this patient, or no suspicion),
/// [`StoreError::Conflict`] (`seq` is not the current outcome; `current` is the current one's, 0 for
/// none), [`StoreError::BadQuery`] (no reason, or one too long).
pub async fn mark_outcome_in_error(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
    author: &str,
    seq: i32,
    reason: &str,
    now: jiff::Timestamp,
) -> Result<SuspicionHistory, StoreError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(refuse("marking an outcome entered in error needs a reason"));
    }
    if reason.chars().count() > suspicion::LONG {
        return Err(refuse("the reason is too long"));
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let (own, owner) = referral_sent(&mut conn, patient_id, referral_id).await?;
    let referral_id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    // An amendment, an outcome and its withdrawal take turns on the referral, so that none passes on what another is
    // about to change.
    let mut tx = conn.begin().await.map_err(db_err)?;
    crate::store::one_at_a_time(&mut tx, STORE, &referral_id).await?;
    let db = &mut *tx;
    let rows_now = rows(&mut *db, &referral_id).await?;
    if rows_now.is_empty() {
        return Err(StoreError::NotFound);
    }
    let current = outcome_of(&mut *db, &referral_id).await?;
    if current.as_ref().map(|o| o.seq) != Some(seq) {
        return Err(StoreError::Conflict {
            current: current.map_or(0, |o| o.seq),
        });
    }
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(
            "INSERT INTO referral_suspicion_outcome_errors (referral_id, seq, patient_id, author, reason)
             VALUES ($1::uuid, $2, $3::uuid, $4, $5)
             RETURNING referral_id",
        )
        .bind(referral_id.clone())
        .bind(seq)
        .bind(owner)
        .bind(author.to_string())
        .bind(reason.to_string()),
    )
    .await?;
    if matches!(appended, crate::store::Appended::Taken) {
        return Err(StoreError::Conflict { current: 0 });
    }
    let sent = first_sent(&mut *db, &referral_id, own).await?;
    let in_error = outcomes_in_error(&mut *db, &referral_id).await?;
    let history = build(&rows_now, sent, now, None, in_error)?;
    tx.commit().await.map_err(db_err)?;
    Ok(history)
}

/// Whether the record says the patient was told of a referral's suspected condition (RS-4): `None` when
/// the referral is not on this patient's chart ([`referrals_store::on_chart`]: their own record, or one merged into it
/// now) or carries no suspicion. Read by the outbound gate
/// (`outbox::decide`), so a message naming the condition reaches the patient only once they were told.
///
/// # Errors
///
/// [`StoreError::Db`].
pub async fn told(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    referral_id: &str,
) -> Result<Option<bool>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let Some(referral) = ids::uuid(referral_id) else {
        return Ok(None);
    };
    let records = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(
        "SELECT body->>'patient_told' AS told FROM referral_suspicion_current
         WHERE referral_id = $1::uuid AND patient_id = ANY($2::uuid[])",
    )
    .bind(referral)
    .bind(records)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let word: Option<String> = row.try_get("told").map_err(db_err)?;
    Ok(Some(word.as_deref() == Some("told")))
}

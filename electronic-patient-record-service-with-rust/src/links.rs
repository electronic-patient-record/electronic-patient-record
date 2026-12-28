//! Merge and unmerge (task ID-5): two records that are the same person.
//!
//! A merge is a **link**, never a rewrite. The record merged away (the *source*) and everything
//! recorded against it stay exactly where they are, in the append-only tables; the link says that
//! the source now stands for the *target*. Reads follow the link: the source reads as "merged into
//! X", search and the duplicate check skip it, the target's allergies include the source's, and the
//! patient's consent refusals on either record apply to both. Unmerging is a new version of the same
//! link with status `reversed`; since nothing moved, the source and the target are as they were.
//!
//! Rules, each refusing rather than guessing:
//!
//! - the two records must exist and differ; the source must not already be merged away; the target
//!   must not itself be merged away (merge into the surviving record);
//! - the matcher must not call the pair a non-match, which includes two different verified national
//!   health numbers; its score and decision are kept with the link;
//! - a reason is required (provenance), and merging is serialised so two merges cannot race.
//!
//! A care relationship on the source does **not** carry over: access to the surviving record needs a
//! relationship to it. Consent does carry over, and a refusal on either record stands.

use crate::ids;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use electronic_patient_record_matcher::{ConflictCode, Decision, Patient};
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};

crate::store_errors!("links");

/// Serialises merges and unmerges (a different key from the audit chain's lock).
const MERGE_LOCK: i64 = 0x4550_524d_4552_4745; // "EPRMERGE"

/// The longest chain of merges that is followed. A longer one is an error, not a silent stop at
/// the sixteenth record.
const MAX_DEPTH: i32 = 16;

/// The recursion stops below this depth, so a chain of [`MAX_DEPTH`] is still followed one step more to see it is too long.
const DEPTH_BOUND: i32 = MAX_DEPTH + 1;

/// A link as stored.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredLink {
    /// The link, the same for every version.
    pub id: String,
    /// 1 when merged; 2 when unmerged.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// Why (always present).
    pub reason: String,
    /// The record merged away.
    pub source: String,
    /// The record that survives.
    pub target: String,
    /// `active` or `reversed`.
    pub status: String,
    /// The matcher's score at merge time, if it was computed.
    pub match_score: Option<f64>,
    /// The matcher's decision at merge time (`auto_link` or `review`).
    pub match_decision: Option<String>,
    /// When this version was written (UTC).
    pub recorded_at: String,
}

const TS: &str = "to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')";

/// The columns every link read selects, aliased to the names [`row_to_link`] reads.
fn columns() -> String {
    format!(
        "link_id::text AS id, version, author, reason, source_patient_id::text AS source,
         target_patient_id::text AS target, status, match_score, match_decision, {TS} AS at"
    )
}

/// Read one row into a [`StoredLink`].
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing.
fn row_to_link(r: &PgRow) -> Result<StoredLink, StoreError> {
    Ok(StoredLink {
        id: r.try_get("id").map_err(db_err)?,
        version: r.try_get("version").map_err(db_err)?,
        author: r.try_get("author").map_err(db_err)?,
        reason: r.try_get("reason").map_err(db_err)?,
        source: r.try_get("source").map_err(db_err)?,
        target: r.try_get("target").map_err(db_err)?,
        status: r.try_get("status").map_err(db_err)?,
        match_score: r.try_get("match_score").map_err(db_err)?,
        match_decision: r.try_get("match_decision").map_err(db_err)?,
        recorded_at: r.try_get("at").map_err(db_err)?,
    })
}

/// Why a merge is refused: the words, and the matcher's reasons as stable codes (empty when a verified
/// national identifier alone decided it).
#[derive(Debug, Clone, PartialEq)]
pub struct NotSamePerson {
    /// The English text.
    pub message: String,
    /// `MatchResult.conflict_codes`.
    pub codes: Vec<ConflictCode>,
}

impl From<NotSamePerson> for StoreError {
    fn from(n: NotSamePerson) -> Self {
        StoreError::NotSamePerson {
            message: n.message,
            conflict_codes: serde_json::to_value(&n.codes).unwrap_or_default(),
        }
    }
}

/// The matcher's verdict on a pair that is to be merged, or why the merge is refused. Two different
/// verified national health numbers, or anything else the matcher calls a non-match, refuse. Pure: the same pair
/// gives the same answer in either order.
///
/// # Errors
///
/// The reason, in words.
pub fn judge(source: &Patient, target: &Patient) -> Result<(f64, &'static str), NotSamePerson> {
    judge_with_codes(source, target).map(|(score, decision, _)| (score, decision))
}

/// Keep the codes from the exact comparison that decides the merge, including a person's review.
fn judge_with_codes(
    source: &Patient,
    target: &Patient,
) -> Result<(f64, &'static str, Vec<ConflictCode>), NotSamePerson> {
    let result = crate::packs::engine().compare(source, target);
    match result.decision {
        Decision::NonMatch => Err(NotSamePerson {
            codes: result.conflict_codes,
            message: match result.deterministic {
                Some(d) => format!("these do not look like the same person ({d})"),
                None => format!(
                    "these do not look like the same person (match score {:.2}{})",
                    result.score,
                    if result.conflicts.is_empty() {
                        String::new()
                    } else {
                        format!("; {}", result.conflicts.join("; "))
                    }
                ),
            },
        }),
        Decision::AutoLink => Ok((result.score, "auto_link", result.conflict_codes)),
        Decision::Review => Ok((result.score, "review", result.conflict_codes)),
    }
}

/// The matcher's codes that say two records carry different verified national identifiers.
fn identifier_clash(a: &Patient, b: &Patient) -> Option<Vec<ConflictCode>> {
    let codes: Vec<ConflictCode> = crate::packs::engine()
        .compare(a, b)
        .conflict_codes
        .into_iter()
        .filter(|c| {
            matches!(
                c,
                ConflictCode::DifferentNationalNumbers | ConflictCode::DifferentIhis
            )
        })
        .collect();
    (!codes.is_empty()).then_some(codes)
}

const NUMBERS_DIFFER_IN_MERGE: &str = "these do not look like the same person (a record already merged with one of them has a different verified national identifier)";
const NUMBERS_DIFFER_ON_EDIT: &str = "a record merged with this one has a different verified national identifier: unmerge them first, or correct the identifier";

/// Refuse a merge that would put two different verified national identifiers into one person through records already
/// merged (CQ-46, H-020): every record on one side against every record on the other. Only identifiers refuse here, so
/// that an old name or address on a merged record does not.
async fn refuse_clash_across(
    db: &mut sqlx::PgConnection,
    source_id: &str,
    target_id: &str,
) -> Result<(), StoreError> {
    let mut targets = Vec::new();
    for id in linked_ids(&mut *db, target_id).await? {
        targets.push(patients_store::current(&mut *db, &id).await?.patient);
    }
    for id in linked_ids(&mut *db, source_id).await? {
        let source = patients_store::current(&mut *db, &id).await?.patient;
        if let Some(codes) = targets.iter().find_map(|t| identifier_clash(&source, t)) {
            return Err(NotSamePerson {
                message: NUMBERS_DIFFER_IN_MERGE.into(),
                codes,
            }
            .into());
        }
    }
    Ok(())
}

/// Refuse an edit of `patient_id` from `before` to `after` that brings in an identifier clashing with a record merged
/// with it, in either direction (CQ-46). A clash that was already there does not stop the edit, so that a group joined
/// before this check can still be corrected. Takes the merge lock, so call inside the transaction that writes.
///
/// # Errors
///
/// [`StoreError::NotSamePerson`], or [`StoreError::Db`].
pub(crate) async fn refuse_clashing_edit(
    db: &mut sqlx::PgConnection,
    patient_id: &str,
    before: &Patient,
    after: &Patient,
) -> Result<(), StoreError> {
    lock(&mut *db).await?;
    let mut components = component_of_many(&mut *db, &[patient_id.to_string()]).await?;
    // No entry means nothing is merged with this record.
    let Some(others) = components.remove(&patient_id.to_lowercase()) else {
        return Ok(());
    };
    for id in others {
        let other = patients_store::current(&mut *db, &id).await?.patient;
        if let Some(codes) = identifier_clash(after, &other)
            && identifier_clash(before, &other).is_none()
        {
            return Err(NotSamePerson {
                message: NUMBERS_DIFFER_ON_EDIT.into(),
                codes,
            }
            .into());
        }
    }
    Ok(())
}

/// Two records of one merged group whose verified national identifiers differ (CQ-46): ids and the matcher's codes,
/// never an identifier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Clash {
    /// The record the group is read through: the top of its chain of merges.
    pub survivor: String,
    /// The two records that differ.
    pub records: [String; 2],
    /// Why: `different_national_numbers`, `different_ihis`.
    pub conflict_codes: Vec<ConflictCode>,
}

/// What [`clashes`] found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClashReport {
    /// Every clashing pair in the groups looked at, by survivor.
    pub clashes: Vec<Clash>,
    /// How many merged groups this call looked at.
    pub groups: usize,
    /// The most groups one call looks at.
    pub limit: i64,
    /// The survivor to pass as `after` for the groups not yet looked at; `None` when every group has been.
    pub next: Option<String>,
}

/// The most merged groups [`clashes`] reads in one call.
pub const CLASH_GROUP_LIMIT: i64 = 500;

/// Merged groups that hold two different verified national identifiers (CQ-46, H-020). A merge or an edit that would
/// make one has been refused since 2026-12-04; this finds the groups joined before then, or by a later change of the
/// matcher's rules, so that a person can separate or correct them. It changes nothing. Groups are read in the order of
/// their survivor's id, up to [`CLASH_GROUP_LIMIT`] from `after`. Takes the merge lock, so call inside a transaction: a
/// merge cannot land between the list of groups and the reading of each.
///
/// # Errors
///
/// [`StoreError::BadQuery`] when `after` is not a record id; [`StoreError::Db`] on a database failure.
pub async fn clashes(
    db: &mut sqlx::PgConnection,
    after: Option<&str>,
) -> Result<ClashReport, StoreError> {
    let after = match after {
        None => None,
        Some(a) => Some(ids::uuid(a).ok_or_else(|| StoreError::BadQuery(AFTER_NOT_AN_ID.into()))?),
    };
    lock(&mut *db).await?;
    let rows = sqlx::query(
        "SELECT t::text AS id FROM (
                 SELECT DISTINCT l.target_patient_id AS t FROM patient_link_current l
                 WHERE l.status = 'active' AND NOT EXISTS (
                     SELECT 1 FROM patient_link_current up
                     WHERE up.source_patient_id = l.target_patient_id AND up.status = 'active')
             ) survivors
             WHERE $2::uuid IS NULL OR t > $2::uuid
             ORDER BY t LIMIT $1",
    )
    .bind(CLASH_GROUP_LIMIT + 1)
    .bind(after)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let limit = usize::try_from(CLASH_GROUP_LIMIT).unwrap_or(usize::MAX);
    let mut report = ClashReport {
        clashes: Vec::new(),
        groups: 0,
        limit: CLASH_GROUP_LIMIT,
        next: None,
    };
    report.groups = rows.len().min(limit);
    for row in rows.iter().take(limit) {
        let survivor: String = row.try_get("id").map_err(db_err)?;
        let mut group = Vec::new();
        for id in linked_ids(&mut *db, &survivor).await? {
            let patient = patients_store::current(&mut *db, &id).await?.patient;
            group.push((id, patient));
        }
        // Every pair once: each record against those after it.
        let mut rest = group.as_slice();
        while let Some(((a_id, a), tail)) = rest.split_first() {
            for (b_id, b) in tail {
                if let Some(conflict_codes) = identifier_clash(a, b) {
                    report.clashes.push(Clash {
                        survivor: survivor.clone(),
                        records: [a_id.clone(), b_id.clone()],
                        conflict_codes,
                    });
                }
            }
            rest = tail;
        }
        if rows.len() > limit {
            report.next = Some(survivor);
        }
    }
    Ok(report)
}

const AFTER_NOT_AN_ID: &str = "after: not a record id";

/// How many links the longest chain of merges into `patient_id` has; 0 when nothing is merged into it.
/// Counted no further than [`DEPTH_BOUND`].
async fn depth_under(db: &mut sqlx::PgConnection, patient_id: &str) -> Result<i32, StoreError> {
    sqlx::query(
        "WITH RECURSIVE down(id, depth) AS (
                 SELECT source_patient_id, 1 FROM patient_link_current
                 WHERE target_patient_id = $1::uuid AND status = 'active'
               UNION
                 SELECT l.source_patient_id, down.depth + 1
                 FROM patient_link_current l JOIN down ON l.target_patient_id = down.id
                 WHERE l.status = 'active' AND down.depth < $2
             )
             SELECT COALESCE(max(depth), 0) AS depth FROM down",
    )
    .bind(patient_id)
    .bind(DEPTH_BOUND)
    .fetch_one(db)
    .await
    .map_err(db_err)?
    .try_get("depth")
    .map_err(db_err)
}

/// Where a record has been merged to: the surviving record at the top of the chain of active
/// merges, or `None` if the record is live.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure, or when the chain is longer than 16 merges.
pub async fn merged_into(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Option<String>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let Some(start) = ids::uuid(patient_id) else {
        return Ok(None);
    };
    Ok(merged_into_many(db, std::slice::from_ref(&start))
        .await?
        .remove(&start))
}

/// Active merge destinations for a page of canonical patient IDs, in one snapshot.
/// A live record has no entry. The same depth guard applies to a single record and a page.
pub(crate) async fn merged_into_many(
    db: &mut sqlx::PgConnection,
    starts: &[String],
) -> Result<std::collections::HashMap<String, String>, StoreError> {
    let mut destinations = std::collections::HashMap::new();
    if starts.is_empty() {
        return Ok(destinations);
    }
    let rows = sqlx::query(
        "WITH RECURSIVE up(root, id, depth) AS (
             SELECT source_patient_id, target_patient_id, 1 FROM patient_link_current
             WHERE source_patient_id = ANY($1::uuid[]) AND status = 'active'
           UNION ALL
             SELECT up.root, l.target_patient_id, up.depth + 1
             FROM patient_link_current l JOIN up ON l.source_patient_id = up.id
             WHERE l.status = 'active' AND up.depth < $2
         )
         SELECT DISTINCT ON (root) root::text AS source, id::text AS id, depth
         FROM up ORDER BY root, depth DESC",
    )
    .bind(starts)
    .bind(DEPTH_BOUND)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    for row in rows {
        let source: String = row.try_get("source").map_err(db_err)?;
        let depth: i32 = row.try_get("depth").map_err(db_err)?;
        if depth > MAX_DEPTH {
            return Err(db_err(format!(
                "record {source} is merged through more than {MAX_DEPTH} records"
            )));
        }
        destinations.insert(source, row.try_get("id").map_err(db_err)?);
    }
    Ok(destinations)
}

/// [`sources_of`] for many targets in one query: each target's merged-in records, keyed by the
/// target (lower case). A target with none has no entry; an id that is not a UUID is ignored.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn sources_of_many(
    db: impl Into<Db<'_>>,
    targets: &[String],
) -> Result<std::collections::HashMap<String, Vec<String>>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut by_target: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let targets = ids::uuids(targets);
    if targets.is_empty() {
        return Ok(by_target);
    }
    let rows = sqlx::query(
        "WITH RECURSIVE src(root, id) AS (
                 SELECT target_patient_id, source_patient_id FROM patient_link_current
                 WHERE target_patient_id = ANY($1::uuid[]) AND status = 'active'
               UNION
                 SELECT src.root, l.source_patient_id FROM patient_link_current l
                 JOIN src ON l.target_patient_id = src.id WHERE l.status = 'active'
             )
             SELECT root::text AS root, id::text AS id FROM src ORDER BY root, id",
    )
    .bind(targets)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    for r in &rows {
        let root: String = r.try_get("root").map_err(db_err)?;
        let id: String = r.try_get("id").map_err(db_err)?;
        by_target.entry(root).or_default().push(id);
    }
    Ok(by_target)
}

/// Every OTHER record connected to each of `patient_ids` by any chain of active merges, in
/// either direction (merged-in sources, surviving targets/ancestors, and merged-in siblings).
/// Used for consent refusals, which stand on every record of a merged person regardless of
/// which record is read. Keys are lower case.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn component_of_many(
    db: impl Into<Db<'_>>,
    patient_ids: &[String],
) -> Result<std::collections::HashMap<String, Vec<String>>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut by_root: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let roots = ids::uuids(patient_ids);
    if roots.is_empty() {
        return Ok(by_root);
    }
    let rows = sqlx::query(
        "WITH RECURSIVE comp(root, id) AS (
                 SELECT u, u FROM unnest($1::uuid[]) AS u
               UNION
                 SELECT comp.root,
                        CASE WHEN l.source_patient_id = comp.id
                             THEN l.target_patient_id
                             ELSE l.source_patient_id
                        END
                 FROM patient_link_current l
                 JOIN comp ON l.source_patient_id = comp.id OR l.target_patient_id = comp.id
                 WHERE l.status = 'active'
             )
             SELECT root::text AS root, id::text AS id FROM comp
             WHERE root <> id
             ORDER BY root, id",
    )
    .bind(roots)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    for r in &rows {
        let root: String = r.try_get("root").map_err(db_err)?;
        let id: String = r.try_get("id").map_err(db_err)?;
        by_root.entry(root).or_default().push(id);
    }
    Ok(by_root)
}

/// Every record merged, directly or through a chain, into `target` and still merged.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn sources_of(db: impl Into<Db<'_>>, target: &str) -> Result<Vec<String>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let Some(target) = ids::uuid(target) else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query(
        "WITH RECURSIVE src(id) AS (
                 SELECT source_patient_id FROM patient_link_current
                 WHERE target_patient_id = $1::uuid AND status = 'active'
               UNION
                 SELECT l.source_patient_id FROM patient_link_current l
                 JOIN src ON l.target_patient_id = src.id WHERE l.status = 'active'
             )
             SELECT id::text AS id FROM src ORDER BY id",
    )
    .bind(target)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| r.try_get("id").map_err(db_err))
        .collect()
}

/// The record itself and every record it is merged into, up to the top of its chain: where the records of what was
/// merged into it may have been written.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub(crate) async fn and_above(
    db: &mut sqlx::PgConnection,
    patient_id: &str,
) -> Result<Vec<String>, StoreError> {
    let rows = sqlx::query(
        "WITH RECURSIVE up(id) AS (
                 SELECT $1::uuid
               UNION
                 SELECT l.target_patient_id FROM patient_link_current l
                 JOIN up ON l.source_patient_id = up.id WHERE l.status = 'active'
             )
             SELECT id::text AS id FROM up ORDER BY id",
    )
    .bind(patient_id)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| r.try_get("id").map_err(db_err))
        .collect()
}

/// One active merge: what can be undone, and by naming which two records.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DirectLink {
    /// The record merged away.
    pub source: String,
    /// The record it was merged into.
    pub target: String,
}

/// Every active merge among `patient_id` and the records merged into it, however deep: each is a link that exists, so
/// each can be undone (CQ-51). Nearest the top first.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn merges_under(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<DirectLink>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let group = ids::uuids(&linked_ids(&mut *db, patient_id).await?);
    let rows = sqlx::query(
        "SELECT source_patient_id::text AS source, target_patient_id::text AS target
             FROM patient_link_current
             WHERE target_patient_id = ANY($1::uuid[]) AND status = 'active'
             ORDER BY (target_patient_id <> $2::uuid), recorded_at, source_patient_id",
    )
    .bind(group)
    .bind(patient_id)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| {
            Ok(DirectLink {
                source: r.try_get("source").map_err(db_err)?,
                target: r.try_get("target").map_err(db_err)?,
            })
        })
        .collect()
}

/// The record itself followed by everything merged into it: the set of patient ids whose
/// allergies, and whose consents, count for this patient.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn linked_ids(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<String>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut ids = vec![patient_id.to_lowercase()];
    ids.extend(sources_of(&mut *db, patient_id).await?);
    Ok(ids)
}

/// [`linked_ids`] as it stood at `at`: the record itself and everything that was merged into it, directly or through a
/// chain, by the link versions written by then (EH-2). A merge made later is not followed and one reversed later is.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn linked_ids_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Vec<String>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let mut ids_then = vec![patient_id.to_lowercase()];
    let Some(target) = ids::uuid(patient_id) else {
        return Ok(ids_then);
    };
    let rows = sqlx::query(
        "WITH RECURSIVE then_links AS (
                 SELECT DISTINCT ON (link_id) source_patient_id, target_patient_id, status
                 FROM patient_link_versions WHERE recorded_at <= $2
                 ORDER BY link_id, version DESC
             ), src(id) AS (
                 SELECT source_patient_id FROM then_links
                 WHERE target_patient_id = $1::uuid AND status = 'active'
               UNION
                 SELECT l.source_patient_id FROM then_links l
                 JOIN src ON l.target_patient_id = src.id WHERE l.status = 'active'
             )
             SELECT id::text AS id FROM src ORDER BY id",
    )
    .bind(target)
    .bind(crate::pg_time::PgTimestamp(at))
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    for r in &rows {
        ids_then.push(r.try_get("id").map_err(db_err)?);
    }
    Ok(ids_then)
}

/// Every link in which the patient is the source or the target, newest first, every status.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::Db`].
pub async fn list(db: impl Into<Db<'_>>, patient_id: &str) -> Result<Vec<StoredLink>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM patient_link_current
                 WHERE source_patient_id = $1::uuid OR target_patient_id = $1::uuid
                 ORDER BY recorded_at DESC, link_id",
        columns()
    )))
    .bind(patient.id)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_link).collect()
}

/// Take the merge advisory lock for this transaction, so two merges or unmerges are applied one at a time.
///
/// # Errors
///
/// [`StoreError::Db`] when the lock cannot be taken.
pub(crate) async fn lock(db: impl Into<Db<'_>>) -> Result<(), StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(MERGE_LOCK)
        .execute(&mut *db)
        .await
        .map(|_| ())
        .map_err(db_err)
}

const REASON_TO_MERGE: &str = "a reason is required to merge records";
const REASON_TO_UNMERGE: &str = "a reason is required to unmerge records";
const MERGE_INTO_ITSELF: &str = "a record cannot be merged into itself";
const DRILL_AND_REAL: &str = "a drill record and a real record can never be merged";
const SOURCE_ALREADY_MERGED: &str = "the record to merge away was already merged into ";
const TARGET_ALREADY_MERGED: &str = "the surviving record was itself merged into ";
const TARGET_ALREADY_MERGED_END: &str = ": merge into that one";
const NOT_MERGED: &str = "that record is not currently merged into this one";
/// A merge that would make a chain the reader could not follow.
const CHAIN_TOO_LONG: &str =
    "this would make a chain of more than 16 merges, which could not be read: undo a merge first";

/// A refused merge or unmerge as a stable code, with the other record's id where the refusal names one,
/// so a client can say it in the reader's language (CQ-38). `None` for a message this does not know.
pub fn refusal(message: &str) -> Option<(&'static str, Option<String>)> {
    let plain = |code| Some((code, None));
    match message {
        REASON_TO_MERGE | REASON_TO_UNMERGE => plain("reason_required"),
        MERGE_INTO_ITSELF => plain("same_record"),
        DRILL_AND_REAL => plain("drill_and_real"),
        NOT_MERGED => plain("not_merged"),
        CHAIN_TOO_LONG => plain("chain_too_long"),
        m => {
            if let Some(into) = m.strip_prefix(SOURCE_ALREADY_MERGED) {
                Some(("source_already_merged", Some(into.to_string())))
            } else {
                let into = m
                    .strip_prefix(TARGET_ALREADY_MERGED)?
                    .strip_suffix(TARGET_ALREADY_MERGED_END)?;
                Some(("target_already_merged", Some(into.to_string())))
            }
        }
    }
}

/// Merge `source` into `target`. Call inside a transaction (the lock lasts until it ends).
///
/// # Errors
///
/// [`StoreError::NotFound`] (either record), [`StoreError::BadQuery`] (the reason is blank, the
/// records are the same, one is already merged away, or the matcher refuses the pair).
pub async fn merge(
    db: impl Into<Db<'_>>,
    target_id: &str,
    source_id: &str,
    author: &str,
    reason: &str,
) -> Result<StoredLink, StoreError> {
    merge_with_codes(db, target_id, source_id, author, reason)
        .await
        .map(|(link, _)| link)
}

/// As [`merge`], returning the matcher's conflict codes for the immediate HTTP response (CQ-52).
pub(crate) async fn merge_with_codes(
    db: impl Into<Db<'_>>,
    target_id: &str,
    source_id: &str,
    author: &str,
    reason: &str,
) -> Result<(StoredLink, Vec<ConflictCode>), StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    if reason.trim().is_empty() {
        return Err(StoreError::BadQuery(REASON_TO_MERGE.into()));
    }
    lock(&mut *db).await?;
    let target = patients_store::current(&mut *db, target_id).await?;
    let source = patients_store::current(&mut *db, source_id).await?;
    if target.id == source.id {
        return Err(StoreError::BadQuery(MERGE_INTO_ITSELF.into()));
    }
    if target.drill != source.drill {
        return Err(StoreError::BadQuery(DRILL_AND_REAL.into()));
    }
    if let Some(into) = merged_into(&mut *db, &source.id).await? {
        return Err(StoreError::BadQuery(format!(
            "{SOURCE_ALREADY_MERGED}{into}"
        )));
    }
    if let Some(into) = merged_into(&mut *db, &target.id).await? {
        return Err(StoreError::BadQuery(format!(
            "{TARGET_ALREADY_MERGED}{into}{TARGET_ALREADY_MERGED_END}"
        )));
    }
    // The target is the top of its chain, so the longest chain this makes is the deepest one under the
    // source plus the new link. The reader stops at [`MAX_DEPTH`], so the writer does too (CQ-50).
    if depth_under(&mut *db, &source.id).await? >= MAX_DEPTH {
        return Err(StoreError::BadQuery(CHAIN_TOO_LONG.into()));
    }
    let (score, decision, codes) = judge_with_codes(
        &crate::death_store::for_matching(&mut *db, &source.id, &source.patient).await?,
        &crate::death_store::for_matching(&mut *db, &target.id, &target.patient).await?,
    )
    .map_err(StoreError::from)?;
    refuse_clash_across(&mut *db, &source.id, &target.id).await?;
    // The source's allergies are the target's from here: nobody may be stating that the target has none (AC-6).
    crate::allergies::lock_survivor(&mut *db, &target.id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO patient_link_versions
                   (link_id, version, author, reason, source_patient_id, target_patient_id, status,
                    match_score, match_decision)
                 VALUES (gen_random_uuid(), 1, $1, $2, $3::uuid, $4::uuid, 'active', $5, $6)
                 RETURNING {}",
        columns()
    )))
    .bind(author)
    .bind(reason.trim())
    .bind(source.id)
    .bind(target.id)
    .bind(score)
    .bind(decision)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    Ok((row_to_link(&row)?, codes))
}

/// Undo the merge of `source` into `target`: a new version of the link, status `reversed`. Nothing
/// else changes, because nothing was moved.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::BadQuery`] (blank reason, or no active merge of that
/// record into this one).
pub async fn unmerge(
    db: impl Into<Db<'_>>,
    target_id: &str,
    source_id: &str,
    author: &str,
    reason: &str,
) -> Result<StoredLink, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    if reason.trim().is_empty() {
        return Err(StoreError::BadQuery(REASON_TO_UNMERGE.into()));
    }
    lock(&mut *db).await?;
    let target = patients_store::current(&mut *db, target_id).await?;
    let source = patients_store::current(&mut *db, source_id).await?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM patient_link_current
                 WHERE source_patient_id = $1::uuid AND target_patient_id = $2::uuid
                   AND status = 'active'",
        columns()
    )))
    .bind(source.id.clone())
    .bind(target.id.clone())
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::BadQuery(NOT_MERGED.into()))?;
    let now = row_to_link(&row)?;
    let new_version = crate::store::next_version(now.version)?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO patient_link_versions
                   (link_id, version, author, reason, source_patient_id, target_patient_id, status,
                    match_score, match_decision)
                 VALUES ($1::uuid, $2, $3, $4, $5::uuid, $6::uuid, 'reversed', $7, $8)
                 RETURNING {}",
        columns()
    )))
    .bind(now.id.clone())
    .bind(new_version)
    .bind(author)
    .bind(reason.trim())
    .bind(source.id)
    .bind(target.id)
    .bind(now.match_score)
    .bind(now.match_decision.clone())
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    row_to_link(&row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use electronic_patient_record_matcher::{HumanName, Identifier, NATIONAL_NUMBER_SYSTEM};

    #[test]
    fn every_refusal_message_has_a_code() {
        let cases = [
            (REASON_TO_MERGE.to_string(), "reason_required", None),
            (REASON_TO_UNMERGE.to_string(), "reason_required", None),
            (MERGE_INTO_ITSELF.to_string(), "same_record", None),
            (DRILL_AND_REAL.to_string(), "drill_and_real", None),
            (NOT_MERGED.to_string(), "not_merged", None),
            (CHAIN_TOO_LONG.to_string(), "chain_too_long", None),
            (
                format!("{SOURCE_ALREADY_MERGED}abc"),
                "source_already_merged",
                Some("abc"),
            ),
            (
                format!("{TARGET_ALREADY_MERGED}def{TARGET_ALREADY_MERGED_END}"),
                "target_already_merged",
                Some("def"),
            ),
        ];
        for (message, code, into) in cases {
            let got = refusal(&message).expect(&message);
            assert_eq!((got.0, got.1.as_deref()), (code, into), "{message}");
        }
        assert!(refusal("something else").is_none());
    }

    fn person(family: &str, given: &str, dob: &str, number: Option<&str>) -> Patient {
        Patient {
            names: vec![HumanName {
                family: Some(family.into()),
                given: vec![given.into()],
            }],
            birth_date: Some(dob.into()),
            identifiers: number.map_or_else(Vec::new, |n| {
                vec![Identifier {
                    system: NATIONAL_NUMBER_SYSTEM.into(),
                    value: n.into(),
                }]
            }),
            ..Default::default()
        }
    }

    #[test]
    fn the_same_person_may_be_merged_and_the_verdict_is_kept() {
        let a = person("Smith", "John", "1980-03-14", Some("9434765919"));
        let b = person("Smith", "John", "1980-03-14", Some("9434765919"));
        let (score, decision) = judge(&a, &b).unwrap();
        assert!(score > 0.9, "{score}");
        assert_eq!(decision, "auto_link");
        // A typo in the name, same birth date, one has no national health number: for a person to decide.
        let c = person("Smyth", "Jon", "1980-03-14", None);
        assert!(judge(&c, &a).is_ok());
    }

    /// CQ-52 (H-001, H-020), on the matcher the service is built with: a record with two national numbers against a
    /// record with one of them, and a birth year against a full date in another year under a shared number. Neither
    /// links by itself, in either order, through compare or through a merge, and each says why in codes.
    #[test]
    fn differing_number_sets_and_a_contradicting_birth_year_never_link_by_themselves_in_either_order()
     {
        use crate::controllers::patients::{CompareRequest, compare_patients};
        let compared = |a: &Patient, b: &Patient| {
            compare_patients(&CompareRequest {
                a: a.clone(),
                b: b.clone(),
            })
        };
        let one = person("Smith", "John", "1980-03-14", Some("9434765919"));
        let mut two = one.clone();
        two.identifiers.push(Identifier {
            system: NATIONAL_NUMBER_SYSTEM.into(),
            value: "4010232137".into(),
        });
        for (a, b) in [(&two, &one), (&one, &two)] {
            let result = compared(a, b);
            assert_eq!(result.decision, Decision::NonMatch, "{result:?}");
            assert!(!result.conflict_codes.is_empty(), "{result:?}");
            let refused = judge(a, b).unwrap_err();
            assert_eq!(
                refused.codes, result.conflict_codes,
                "the merge gives the same codes"
            );
        }
        let year = person("Smith", "John", "1980", Some("9434765919"));
        let full = person("Smith", "John", "1990-05-01", Some("9434765919"));
        for (a, b) in [(&year, &full), (&full, &year)] {
            let result = compared(a, b);
            assert_ne!(result.decision, Decision::AutoLink, "{result:?}");
            assert!(!result.conflict_codes.is_empty(), "{result:?}");
            // A merge is a person's act: it is refused, or kept as a person's review, never as an automatic link.
            match judge(a, b) {
                Ok((_, decision)) => assert_eq!(decision, "review"),
                Err(refused) => assert_eq!(refused.codes, result.conflict_codes),
            }
        }
    }

    /// CQ-60 (H-001), on the matcher the service is built with: a given name that is only a combining mark (Devanagari
    /// vowel sign AA) is no name, so a shared national number does not link the pair by itself, in either order.
    #[test]
    fn a_given_name_that_is_only_a_combining_mark_never_links_by_itself() {
        use crate::controllers::patients::{CompareRequest, compare_patients};
        let named = person("Smith", "John", "1980-03-14", Some("9434765919"));
        let mark = person("Smith", "\u{093E}", "1980-03-14", Some("9434765919"));
        for (a, b) in [(&mark, &mark), (&mark, &named), (&named, &mark)] {
            let result = compare_patients(&CompareRequest {
                a: a.clone(),
                b: b.clone(),
            });
            assert_eq!(result.decision, Decision::Review, "{result:?}");
        }
    }

    /// AD-29 (H-001, H-002), on the matcher the service is built with: a family name written two ways is one name. So the pair
    /// is judged as any two records with one family name are: with no shared number a person has to look, and under a shared
    /// number another given name is one name that differs and not two.
    #[test]
    fn one_family_name_written_two_ways_is_judged_as_one_name() {
        use crate::controllers::patients::{CompareRequest, compare_patients};
        let judged = |(a, given_a): (&str, &str), (b, given_b): (&str, &str), number| {
            compare_patients(&CompareRequest {
                a: person(a, given_a, "1980-03-14", number),
                b: person(b, given_b, "1980-03-14", number),
            })
        };
        let number = Some("9434765919");
        for (a, b) in [
            ("O'Brien", "OBrien"),
            ("Smith-Jones", "SmithJones"),
            ("Yıldız", "Yildiz"),
            ("Đặng", "Dang"),
        ] {
            for (a, b) in [(a, b), (b, a)] {
                let (two, one) = (
                    judged((a, "Sam"), (b, "Sam"), None),
                    judged((a, "Sam"), (a, "Sam"), None),
                );
                assert!((two.score - one.score).abs() < 1e-9, "{a} {b}: {two:?}");
                assert_eq!(two.decision, Decision::Review, "{a} {b}");
                let (two, one) = (
                    judged((a, "Sam"), (b, "Olive"), number),
                    judged((a, "Sam"), (a, "Olive"), number),
                );
                assert_eq!(two.decision, one.decision, "{a} {b}: {two:?}");
                assert_eq!(two.conflict_codes, one.conflict_codes, "{a} {b}");
            }
        }
        // Another family name and another given name: a shared number is not enough.
        let other = judged(("Yıldız", "Sam"), ("Demir", "Olive"), number);
        assert_eq!(other.decision, Decision::Review, "{other:?}");
    }

    /// CQ-81, AC-4, H-001: from matcher 0.12.0. The numbers and the birth date agree, and the given names say two people.
    #[test]
    fn twins_who_carry_one_number_never_link_by_themselves() {
        let named = |given| person("Smith", given, "1980-03-14", Some("9434765919"));
        for (a, b) in [("Sam", "Olive"), ("Mary", "Zoe")] {
            for (one, other) in [(named(a), named(b)), (named(b), named(a))] {
                let said = crate::packs::engine().compare(&one, &other);
                assert_eq!(said.decision, Decision::Review, "{a} and {b}");
                assert!(!said.conflict_codes.is_empty(), "the screen can say why");
                assert_eq!(judge(&one, &other).unwrap().1, "review");
            }
        }
        // One person whose name is written alike is still one.
        assert_eq!(judge(&named("Sam"), &named("Sam")).unwrap().1, "auto_link");
    }

    #[test]
    fn two_different_verified_national_numbers_refuse_the_merge_whatever_else_matches() {
        let a = person("Smith", "John", "1980-03-14", Some("9434765919"));
        // 9999999999 is a valid-looking number that differs; the matcher treats two different valid
        // numbers as a non-match.
        let b = person("Smith", "John", "1980-03-14", Some("4010232137"));
        let e = judge(&a, &b).unwrap_err();
        assert!(
            e.message.contains("do not look like the same person"),
            "{e:?}"
        );
    }

    #[test]
    fn different_people_are_refused_and_the_order_does_not_matter() {
        let a = person("Smith", "John", "1980-03-14", None);
        let b = person("Okafor", "Chiamaka", "1992-11-30", None);
        assert!(judge(&a, &b).is_err());
        assert!(judge(&b, &a).is_err());
        let c = person("Smith", "John", "1980-03-14", None);
        assert_eq!(judge(&a, &c).is_ok(), judge(&c, &a).is_ok());
    }

    /// The acceptance test for TT-1: a temporary name in the safer format, and an estimated birth
    /// date. With an identifier in common and without the flag the pair would be linked, so the flag is what prevents it.
    #[test]
    fn a_safe_format_temporary_name_with_an_estimated_date_never_links_itself() {
        let unknown = |temporary_identity| Patient {
            names: vec![HumanName {
                family: Some("Whisky".into()),
                given: vec!["Foxtrot".into()],
            }],
            birth_date: Some("1980-01-01".into()),
            temporary_identity,
            identifiers: vec![Identifier {
                system: NATIONAL_NUMBER_SYSTEM.into(),
                value: "9434765919".into(),
            }],
            ..Default::default()
        };
        let engine = crate::packs::engine();
        assert_eq!(
            engine.compare(&unknown(false), &unknown(false)).decision,
            Decision::AutoLink
        );
        let held = engine.compare(&unknown(true), &unknown(false));
        assert_ne!(held.decision, Decision::AutoLink);
        assert_eq!(
            held.conflict_codes.first(),
            Some(&ConflictCode::TemporaryIdentity)
        );
    }

    /// Once a person has cleared the flag and entered the real details, the ordinary rules apply, so
    /// the temporary record can be merged into the person's own.
    #[test]
    fn a_temporary_record_merges_only_after_a_person_gives_it_a_real_identity() {
        let real = Patient {
            names: vec![HumanName {
                family: Some("Smith".into()),
                given: vec!["Ann".into()],
            }],
            birth_date: Some("1980-03-14".into()),
            ..Default::default()
        };
        let held = Patient {
            temporary_identity: true,
            ..real.clone()
        };
        assert!(judge(&held, &real).is_err());
        assert_eq!(judge(&real, &real).unwrap().1, "review");
    }
}

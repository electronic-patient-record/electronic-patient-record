//! Referrals (CA-3, first slice): the append-only store behind the state table in [`crate::referral`].
//! Every step is a new version of the referral with the event that caused it; nothing is edited or
//! deleted, and the database refuses both. There is no delete function here, on purpose. There is no
//! route or screen yet: only this store and its tests.
//!
//! The store enforces what the pure table cannot: the **actor** of each event (the referrer asks for a
//! cancellation, only the recipient confirms it), a **note** where the event needs one (a decline, an
//! outcome, an interim note, a cancel request, ...), a stale `expected_version` as a conflict, and a
//! patient that exists. Whether the caller may act at all is the policy engine's decision, made before
//! this is called.

use crate::ids;
use crate::links;
use crate::missed;
use crate::patients_store::StoreError;
use crate::pg_time::PgTimestamp;
use crate::pool::Db;
use crate::referral::{self, Actor, Event, State};
use crate::task_rules::Rule;
use crate::tasks_store::{self, Source};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};

crate::store_errors!("referrals");

/// The most characters in a recipient name, a reason, a question or a note.
const MAX_SHORT: usize = 200;
const MAX_TEXT: usize = 2000;
/// The most external identifiers on one referral.
const MAX_EXTERNAL: usize = 10;

pub use crate::referral::Priority;

/// An identifier the referral also carries, such as a national booking reference. The system is a pack's
/// to define; the core does not name any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalId {
    /// Whose identifier it is.
    pub system: String,
    /// The value.
    pub value: String,
}

/// The request itself. It does not change after it is made; the steps are in the versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Referral {
    /// The service or clinician the request goes to, as the referrer names it.
    pub recipient: String,
    /// Why the patient is referred.
    pub reason: String,
    /// What the referrer wants to know or have done.
    pub question: String,
    /// How soon.
    pub priority: Priority,
    /// Other identifiers for this referral.
    #[serde(default)]
    pub external_ids: Vec<ExternalId>,
    /// The redirected referral this one replaces (RS-2): a referral of the same patient in state
    /// `redirected`, replaced at most once. Its suspicion, if any, is carried to this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    /// When the referral was made, for one typed later, as after a downtime on paper (CA-9): checked, and kept in UTC. The
    /// wait for an answer, and a pathway that counts from the referral, count from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_entry: Option<crate::late_entry::LateEntry>,
}

/// An event the state table allows from a referral's current state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NextEvent {
    /// The event word to send.
    pub event: &'static str,
    /// Who sends it: `referrer` or `recipient`.
    pub by: &'static str,
    /// Whether it must come with a note.
    pub needs_note: bool,
    /// For a missed appointment: the reasons, one of which must be given (XP-15). Left out for every other event.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<missed::Given>,
}

/// The events [`referral::next`] allows from `state`, in the order of [`Event::ALL`]. Read from the table
/// itself, so a screen never carries its own copy.
#[must_use]
pub fn allowed_events(state: State, reasons: &[missed::Reason]) -> Vec<NextEvent> {
    Event::ALL
        .into_iter()
        .filter(|e| referral::next(state, *e).is_ok())
        .map(|e| NextEvent {
            event: e.as_str(),
            by: match e.actor() {
                Actor::Referrer => "referrer",
                Actor::Recipient => "recipient",
            },
            needs_note: needs_note(e),
            reasons: if e == Event::RecordNoShow {
                missed::offered(reasons)
            } else {
                Vec::new()
            },
        })
        .collect()
}

/// One referral as stored.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredReferral {
    /// The referral id: server-assigned, set once, carried by every later message.
    pub id: String,
    /// 1 for the request as made.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// When this version was written (UTC).
    pub recorded_at: String,
    /// The patient.
    pub patient_id: String,
    /// Where the referral is.
    pub state: State,
    /// The request.
    pub referral: Referral,
    /// What happened in this version: the event, who, the role, when, and the note.
    pub last_event: serde_json::Value,
    /// What the state table allows next. Empty in an end state.
    pub next: Vec<NextEvent>,
}

const TS: &str = "to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')";

/// The columns every referral read selects, aliased to the names [`row_to_referral`] reads. `at` is the
/// version's time in UTC to the microsecond.
fn columns() -> String {
    format!(
        "referral_id::text AS id, version, author, patient_id::text AS patient_id, state, {TS} AS at, event, body"
    )
}

/// Read one row into a [`StoredReferral`], working out the events the state table allows next ([`allowed_events`]).
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing or a stored word is not a known state.
fn row_to_referral(row: &PgRow) -> Result<StoredReferral, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let state: String = row.try_get("state").map_err(db_err)?;
    let state_value: State =
        serde_json::from_value(serde_json::Value::String(state)).map_err(db_err)?;
    Ok(StoredReferral {
        id: row.try_get("id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        state: state_value,
        next: allowed_events(
            state_value,
            &crate::missed_reasons::list().map_err(StoreError::Db)?,
        ),
        referral: serde_json::from_value(body).map_err(db_err)?,
        last_event: row.try_get("event").map_err(db_err)?,
    })
}

/// A refusal the writer can fix (a blank field, a missing note, a step the table does not allow): the 422 kind.
fn refuse(message: impl Into<String>) -> StoreError {
    StoreError::BadQuery(message.into())
}

/// Refuse a blank value, or one longer than `max` characters. `what` names the field in the message, which
/// never contains the value itself.
fn text(what: &str, value: &str, max: usize) -> Result<(), StoreError> {
    if value.trim().is_empty() {
        return Err(refuse(format!("the {what} must not be blank")));
    }
    if value.chars().count() > max {
        return Err(refuse(format!("the {what} is too long")));
    }
    Ok(())
}

/// Whether `event` must come with a note saying why or what.
#[must_use]
pub fn needs_note(event: Event) -> bool {
    !matches!(
        event,
        Event::Accept | Event::Book | Event::RecordNoShow | Event::ConfirmCancel | Event::Resume
    )
}

/// Check a request before it is stored: the recipient, reason and question must be present and no longer than
/// their limits, there may be at most `MAX_EXTERNAL` external identifiers, and each needs a system and a value.
///
/// # Errors
///
/// [`StoreError::BadQuery`] naming the first field that fails.
fn check(referral: &Referral) -> Result<(), StoreError> {
    text("recipient", &referral.recipient, MAX_SHORT)?;
    text("reason", &referral.reason, MAX_TEXT)?;
    text("question", &referral.question, MAX_TEXT)?;
    if referral.external_ids.len() > MAX_EXTERNAL {
        return Err(refuse("there are too many external identifiers"));
    }
    for id in &referral.external_ids {
        text("external identifier system", &id.system, MAX_SHORT)?;
        text("external identifier value", &id.value, MAX_SHORT)?;
    }
    Ok(())
}

/// Make a referral: version 1, state `requested`. Raises `referral-stepped` (TL-3) under the service's task rules
/// ([`tasks_store::rules`]), on the same connection.
///
/// # Errors
///
/// [`StoreError::NotFound`] when the patient does not exist; [`StoreError::BadQuery`] when the request is
/// blank, too long or has too many identifiers.
pub async fn request(
    db: impl Into<Db<'_>>,
    author: &str,
    patient_id: &str,
    referral: &Referral,
    now: jiff::Timestamp,
) -> Result<StoredReferral, StoreError> {
    request_with_rules(
        db,
        author,
        patient_id,
        referral,
        now,
        &tasks_store::rules()?,
    )
    .await
}

/// [`request`] under the given task rules instead of the service's: the same write, for a test of a rule.
///
/// # Errors
///
/// As [`request`].
pub async fn request_with_rules(
    db: impl Into<Db<'_>>,
    author: &str,
    patient_id: &str,
    referral: &Referral,
    now: jiff::Timestamp,
    rules: &[Rule],
) -> Result<StoredReferral, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    check(referral)?;
    let patient = ids::uuid(patient_id).ok_or(StoreError::NotFound)?;
    crate::patients_store::current(&mut *db, &patient).await?;
    let mut referral = referral.clone();
    if let Some(late) = &referral.late_entry {
        referral.late_entry = Some(crate::late_entry::normalize(late, now).map_err(refuse)?);
    }
    if let Some(old) = referral.replaces.as_deref() {
        let old =
            ids::uuid(old).ok_or_else(|| refuse("the referral replaced is not a referral id"))?;
        replaceable(&mut *db, &patient, &old).await?;
        referral.replaces = Some(old);
    }
    let referral = &referral;
    let row = sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO referral_versions (referral_id, version, patient_id, author, state, event, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4, $5)
                 RETURNING {}",
                columns()
            )))
.bind(patient)
.bind(author)
.bind(State::Requested.as_str())
.bind(serde_json::json!({
                    "event": "request",
                    "by": author,
                    "role": "referrer",
                    "at": crate::clock::rfc3339_micros(now),
                })
                )
.bind(serde_json::to_value(referral).map_err(db_err)?)
.fetch_optional(&mut *db)
        .await
        .map_err(db_err)?
        .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_referral(&row)?;
    raise(&mut *db, rules, &stored).await?;
    Ok(stored)
}

/// Raise the task event for the state `stored` has reached (TL-3): `referral-closed` at an end, otherwise
/// `referral-stepped` ([`referral::task_event`]), on the writer's connection.
async fn raise(
    conn: &mut sqlx::PgConnection,
    rules: &[Rule],
    stored: &StoredReferral,
) -> Result<(), StoreError> {
    let (event, facts) = referral::task_event(stored.state, stored.referral.priority);
    tasks_store::raise(
        conn,
        rules,
        event,
        &facts,
        &stored.patient_id,
        &Source {
            kind: "referral".into(),
            id: stored.id.clone(),
            version: None,
        },
    )
    .await
    .map(|_| ())
}

/// Whether a referral made on the record `owner` is on the chart of `patient_id`: made on that record, or on one that is
/// merged into it. Every route that takes a referral's id asks this, so that the list and the steps agree.
///
/// # Errors
///
/// [`StoreError::Db`] when the read fails.
pub async fn on_chart(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    owner: &str,
) -> Result<bool, StoreError> {
    let linked = links::linked_ids(db, patient_id).await?;
    Ok(linked.iter().any(|id| id == owner))
}

/// Refuse to replace a referral that is not on this patient's chart, not redirected, or already replaced. A
/// lock on the old referral's rows makes two replacements at once wait for each other.
async fn replaceable(
    db: &mut sqlx::PgConnection,
    patient: &str,
    old: &str,
) -> Result<(), StoreError> {
    let row = sqlx::query(
        "SELECT patient_id::text AS patient_id, state FROM referral_current WHERE referral_id = $1::uuid",
    )
    .bind(old)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    let Some(row) = row else {
        return Err(refuse(
            "the referral replaced does not exist on this record",
        ));
    };
    let (owner, state): (String, String) = (
        row.try_get("patient_id").map_err(db_err)?,
        row.try_get("state").map_err(db_err)?,
    );
    if !on_chart(&mut *db, patient, &owner).await? {
        return Err(refuse(
            "the referral replaced does not exist on this record",
        ));
    }
    if state != State::Redirected.as_str() {
        return Err(refuse("only a redirected referral can be replaced"));
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("referral-replaces:{old}"))
        .execute(&mut *db)
        .await
        .map_err(db_err)?;
    let taken = sqlx::query(
        "SELECT 1 FROM referral_versions WHERE version = 1 AND body->>'replaces' = $1 LIMIT 1",
    )
    .bind(old)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?;
    if taken.is_some() {
        return Err(refuse("that referral has already been replaced"));
    }
    Ok(())
}

/// One referral's current version.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such referral.
pub async fn current(
    db: impl Into<Db<'_>>,
    referral_id: &str,
) -> Result<StoredReferral, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM referral_current WHERE referral_id = $1::uuid",
        columns()
    )))
    .bind(id)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_referral(&row)
}

/// A patient's referrals, current version of each, newest first: those made on this record and on the records merged
/// into it, each still naming its own.
///
/// # Errors
///
/// [`StoreError::Db`] when the read fails.
pub async fn for_patient(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<StoredReferral>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let records = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM referral_current WHERE patient_id = ANY($1::uuid[])
                 ORDER BY recorded_at DESC, referral_id",
        columns()
    )))
    .bind(records)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_referral).collect()
}

/// A referral as it stood at a past time. It has no `next`: what may follow is decided by the referral as it stands now.
#[derive(Debug, Clone, Serialize)]
pub struct ReferralAt {
    /// The referral id.
    pub id: String,
    /// The version that was current then.
    pub version: i32,
    /// Who wrote that version.
    pub author: String,
    /// When it was written (UTC).
    pub recorded_at: String,
    /// The record it was made on.
    pub patient_id: String,
    /// Where the referral was.
    pub state: State,
    /// The request.
    pub referral: Referral,
    /// What had happened last by then.
    pub last_event: serde_json::Value,
    /// Whether a step has been taken since, so that this is no longer where the referral is.
    pub changed_since: bool,
}

/// The referrals of a patient record as they stood at `at` (EH-2): for each, the latest version written by then, with those
/// of the records that were merged into this one then, newest written first.
///
/// # Errors
///
/// [`StoreError::Db`] when the read fails.
pub async fn list_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Vec<ReferralAt>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let records = ids::uuids(&links::linked_ids_at(&mut *db, patient_id, at).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {},
                 EXISTS (SELECT 1 FROM referral_versions n
                         WHERE n.referral_id = v.referral_id AND n.version > v.version) AS changed_since
                 FROM (SELECT DISTINCT ON (referral_id) * FROM referral_versions
                       WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
                       ORDER BY referral_id, version DESC) v
                 ORDER BY recorded_at DESC, referral_id",
        columns()
    )))
    .bind(records)
    .bind(PgTimestamp(at))
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|row| {
            let then = row_to_referral(row)?;
            Ok(ReferralAt {
                id: then.id,
                version: then.version,
                author: then.author,
                recorded_at: then.recorded_at,
                patient_id: then.patient_id,
                state: then.state,
                referral: then.referral,
                last_event: then.last_event,
                changed_since: row.try_get("changed_since").map_err(db_err)?,
            })
        })
        .collect()
}

/// Every version of one referral, oldest first: the whole history of the loop.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such referral.
pub async fn history(
    db: impl Into<Db<'_>>,
    referral_id: &str,
) -> Result<Vec<StoredReferral>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let id = ids::uuid(referral_id).ok_or(StoreError::NotFound)?;
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM referral_versions WHERE referral_id = $1::uuid ORDER BY version",
        columns()
    )))
    .bind(id)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    if rows.is_empty() {
        return Err(StoreError::NotFound);
    }
    rows.iter().map(row_to_referral).collect()
}

/// One step of the loop: who sends what, with the note it needs.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    /// The role the sender acts in.
    pub actor: Actor,
    /// The sender: the token `sub`.
    pub by: &'a str,
    /// What happens.
    pub event: Event,
    /// Why or what, for the events that [`needs_note`].
    pub note: Option<&'a str>,
    /// Why an appointment was missed: a code of the deployment's list, for that event and no other (XP-15).
    pub missed: Option<&'a str>,
}

/// Apply a [`Step`] to a referral and append the result as the next version.
///
/// # Errors
///
/// [`StoreError::NotFound`]; [`StoreError::Conflict`] (a stale or racing version);
/// [`StoreError::BadQuery`] (the actor is not the one this event expects, the state table does not allow
/// it, or a needed note is missing or too long).
///
/// Each step raises its task event (TL-3) on the same connection: `referral-closed` at an end, otherwise
/// `referral-stepped`.
pub async fn advance(
    db: impl Into<Db<'_>>,
    referral_id: &str,
    expected_version: i32,
    step: Step<'_>,
    now: jiff::Timestamp,
) -> Result<StoredReferral, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let Step {
        actor,
        by,
        event,
        note,
        missed: why,
    } = step;
    let was = current(&mut *db, referral_id).await?;
    if was.version != expected_version {
        return Err(StoreError::Conflict {
            current: was.version,
        });
    }
    if event.actor() != actor {
        return Err(refuse(format!(
            "only the {} can send {}",
            match event.actor() {
                Actor::Referrer => "referrer",
                Actor::Recipient => "recipient",
            },
            event.as_str()
        )));
    }
    match (
        needs_note(event),
        note.map(str::trim).filter(|n| !n.is_empty()),
    ) {
        (true, None) => return Err(refuse(format!("{} needs a note", event.as_str()))),
        (true, Some(n)) => text("note", n, MAX_TEXT)?,
        (false, _) => {}
    }
    let state = referral::next(was.state, event).map_err(|r| refuse(r.to_string()))?;
    // After the table, so that a step it does not allow is refused as that, and not for a reason it did not give.
    let why = match (event, why.map(str::trim).filter(|w| !w.is_empty())) {
        (Event::RecordNoShow, None) => {
            return Err(refuse(
                "a missed appointment needs a reason; it may be unknown",
            ));
        }
        (Event::RecordNoShow, Some(code)) => {
            let list = crate::missed_reasons::list().map_err(StoreError::Db)?;
            Some(missed::given(&list, code).ok_or_else(|| {
                refuse(
                    "the reason is not one of this deployment's reasons for a missed appointment",
                )
            })?)
        }
        (_, Some(_)) => return Err(refuse("only a missed appointment has such a reason")),
        (_, None) => None,
    };
    let logged = serde_json::json!({
        "event": event.as_str(),
        "by": by,
        "role": match actor { Actor::Referrer => "referrer", Actor::Recipient => "recipient" },
        "at": crate::clock::rfc3339_micros(now),
        "note": note.map(str::trim).filter(|n| !n.is_empty()),
        "missed": why,
    });
    let new_version = crate::store::next_version(expected_version)?;
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO referral_versions (referral_id, version, patient_id, author, state, event, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7)
                 RETURNING {}",
                columns()
            )))
.bind(was.id.clone())
.bind(new_version)
.bind(was.patient_id.clone())
.bind(by)
.bind(state.as_str())
.bind(logged)
.bind(serde_json::to_value(&was.referral).map_err(db_err)?),
    )
    .await?;
    match appended {
        crate::store::Appended::Row(row) => {
            let stored = row_to_referral(&row)?;
            raise(&mut *db, &tasks_store::rules()?, &stored).await?;
            Ok(stored)
        }
        crate::store::Appended::Taken => {
            let current = current(&mut *db, referral_id).await?.version;
            Err(StoreError::Conflict { current })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allowed_events_are_the_state_tables() {
        for state in State::ALL {
            let listed: Vec<&str> = allowed_events(state, &[]).iter().map(|n| n.event).collect();
            let table: Vec<&str> = Event::ALL
                .into_iter()
                .filter(|e| referral::next(state, *e).is_ok())
                .map(Event::as_str)
                .collect();
            assert_eq!(listed, table, "{state:?}");
            assert_eq!(listed.is_empty(), state.is_end(), "{state:?}");
        }
        let requested = allowed_events(State::Requested, &[]);
        assert!(
            requested
                .iter()
                .any(|n| n.event == "accept" && n.by == "recipient" && !n.needs_note)
        );
        assert!(
            requested
                .iter()
                .any(|n| n.event == "request-cancel" && n.by == "referrer" && n.needs_note)
        );
    }

    #[test]
    fn only_a_missed_appointment_carries_reasons_and_they_are_the_lists() {
        let list = missed::built_in().unwrap();
        for state in State::ALL {
            for n in allowed_events(state, list) {
                let expected = if n.event == "record-no-show" {
                    missed::offered(list)
                } else {
                    Vec::new()
                };
                assert_eq!(n.reasons, expected, "{state:?} {}", n.event);
            }
        }
    }

    fn referral() -> Referral {
        Referral {
            recipient: "Cardiology outpatients".into(),
            reason: "Exertional chest pain".into(),
            question: "Is this angina?".into(),
            priority: Priority::Routine,
            external_ids: vec![],
            replaces: None,
            late_entry: None,
        }
    }

    #[test]
    fn a_blank_or_oversize_request_is_refused() {
        assert!(check(&referral()).is_ok());
        for bad in [
            Referral {
                recipient: " ".into(),
                ..referral()
            },
            Referral {
                reason: String::new(),
                ..referral()
            },
            Referral {
                question: "q".repeat(MAX_TEXT + 1),
                ..referral()
            },
            Referral {
                external_ids: vec![ExternalId {
                    system: "s".into(),
                    value: " ".into(),
                }],
                ..referral()
            },
            Referral {
                external_ids: (0..=MAX_EXTERNAL)
                    .map(|n| ExternalId {
                        system: "s".into(),
                        value: n.to_string(),
                    })
                    .collect(),
                ..referral()
            },
        ] {
            assert!(
                matches!(check(&bad), Err(StoreError::BadQuery(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_events_that_need_a_note_are_the_ones_that_say_something() {
        let without: Vec<_> = Event::ALL.into_iter().filter(|e| !needs_note(*e)).collect();
        assert_eq!(
            without,
            [
                Event::Accept,
                Event::Book,
                Event::RecordNoShow,
                Event::ConfirmCancel,
                Event::Resume
            ]
        );
    }

    #[test]
    fn priority_words_are_fhirs() {
        for (p, word) in [
            (Priority::Routine, "routine"),
            (Priority::Urgent, "urgent"),
            (Priority::Asap, "asap"),
            (Priority::Stat, "stat"),
        ] {
            assert_eq!(serde_json::to_value(p).unwrap(), serde_json::json!(word));
        }
    }
}

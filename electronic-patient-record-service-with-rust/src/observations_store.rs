//! Observations (RC-6): the append-only store behind `/api/patients/{id}/observations`. The rules for
//! one observation are in [`crate::observations`]; this adds the time it was measured, a status, the
//! versions, and the patient. Like allergies, a correction is a new version and a mistake is
//! `entered-in-error`, which is final; reads include observations made on a record merged into this one.
//!
//! The flag is **computed when read**, from the stored value and the sender's range, and is never
//! stored: a stored flag could disagree with its own inputs, and an old flag would outlive a corrected
//! rule. It is `null` when it cannot be said (see [`crate::observations::flag`]).

use crate::ids;
use crate::links;
use crate::observations::{self, Flag, Observation};
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use crate::task_rules::{Event, Rule};
use crate::tasks_store::{self, Source};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};

crate::store_errors!("observations");

/// How far ahead of the server's clock a measured time may be: a clock that is a little fast is
/// normal, a time an hour ahead is a mistake.
pub const FUTURE_SKEW_MINUTES: i64 = 5;

/// Whether a version stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// A recorded result.
    Final,
    /// Recorded by mistake. Final: it cannot be reopened.
    EnteredInError,
}

impl Status {
    /// The stored word.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Final => "final",
            Status::EnteredInError => "entered-in-error",
        }
    }

    /// The stored word for a status, or `None` for one the service does not write.
    fn parse(s: &str) -> Option<Status> {
        match s {
            "final" => Some(Status::Final),
            "entered-in-error" => Some(Status::EnteredInError),
            _ => None,
        }
    }
}

/// What a score is a reassessment of (PN-8, H-100): the score before an intervention, and when the intervention was. The
/// record holds no medicine given, so what was done is not here; the earlier score is not changed by this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reassessment {
    /// The earlier score: the same scale, on this patient's record.
    pub observation_id: String,
    /// When the intervention was, an RFC 3339 instant, between the two scores. Stored in UTC.
    pub intervention_at: String,
}

/// One observation as written. The measurement's fields sit beside `effective_at` and `status` rather
/// than under `serde(flatten)`: with serde_json's `arbitrary_precision` (which loco turns on) a
/// flattened struct cannot read a number back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservationRecord {
    /// LOINC code.
    pub code: String,
    /// The measured value, or `None` with an `absent_reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// UCUM unit; required with a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Why there is no value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absent_reason: Option<observations::AbsentReason>,
    /// The reference range the sender gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<observations::Range>,
    /// The critical range the sender gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub critical: Option<observations::Range>,
    /// The score this one follows, for a score taken after an intervention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reassesses: Option<Reassessment>,
    /// When it was measured, an RFC 3339 instant. Stored in UTC.
    pub effective_at: String,
    /// Whether it stands.
    pub status: Status,
}

impl ObservationRecord {
    /// The record as it is kept: a range with no bounds is absent (AG-2), never an empty object that could be read as
    /// a range every value is within. Not refused, so that an old record that has one can still be corrected or marked
    /// entered in error by a client that sends back what it read.
    #[must_use]
    pub fn kept(&self) -> ObservationRecord {
        ObservationRecord {
            range: observations::bounded(self.range),
            critical: observations::bounded(self.critical),
            reassesses: self.reassesses.as_ref().map(|r| Reassessment {
                observation_id: r.observation_id.to_lowercase(),
                intervention_at: crate::clock::parse_rfc3339(&r.intervention_at)
                    .map_or_else(|| r.intervention_at.clone(), crate::clock::rfc3339_micros),
            }),
            ..self.clone()
        }
    }

    /// The measurement, for the rules in [`crate::observations`].
    #[must_use]
    pub fn observation(&self) -> Observation {
        Observation {
            code: self.code.clone(),
            value: self.value,
            unit: self.unit.clone(),
            absent_reason: self.absent_reason,
            range: self.range,
            critical: self.critical,
        }
    }
}

/// An observation as stored.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredObservation {
    /// Server id, the same for every version.
    pub id: String,
    /// The patient the record was made on.
    pub patient_id: String,
    /// 1 for the first version.
    pub version: i32,
    /// Who wrote this version.
    pub author: String,
    /// When this version was written (UTC).
    pub recorded_at: String,
    /// The site's IANA zone when it was written.
    pub site_zone: String,
    /// The record, with `effective_at` in UTC.
    #[serde(flatten)]
    pub record: ObservationRecord,
    /// Where the value sits against its range, computed now; `null` when it cannot be said.
    pub flag: Option<Flag>,
}

/// Parse `effective_at` (RFC 3339) and refuse a time before 1900 or more than `FUTURE_SKEW_MINUTES` ahead of `now`, with
/// a stable error code and a sentence. A reading cannot be dated in the future, but a little clock skew is allowed.
fn parse_effective(
    text: &str,
    now: jiff::Timestamp,
) -> Result<jiff::Timestamp, (&'static str, String)> {
    let at = crate::clock::parse_rfc3339(text).ok_or_else(|| {
        (
            "effective_at_invalid",
            "effective_at must be an RFC 3339 time, such as 2026-10-26T09:30:00Z".to_string(),
        )
    })?;
    if crate::clock::utc_date(at).year() < 1900 {
        return Err((
            "effective_at_invalid",
            "effective_at is before 1900".to_string(),
        ));
    }
    if now
        .checked_add(jiff::SignedDuration::from_mins(FUTURE_SKEW_MINUTES))
        .is_ok_and(|limit| at > limit)
    {
        return Err((
            "effective_at_future",
            format!("effective_at is more than {FUTURE_SKEW_MINUTES} minutes in the future"),
        ));
    }
    Ok(at)
}

/// How many days old a measured time may be before a first entry needs a reason, unless
/// `EPR_OBSERVATION_LATE_DAYS` says otherwise. A placeholder, for a clinician to set.
pub const LATE_REASON_DAYS: i64 = 7;

/// `EPR_OBSERVATION_LATE_DAYS` as a number of days from 1 to 3650: [`LATE_REASON_DAYS`] when it is not set.
///
/// # Errors
///
/// The text naming the setting when it is set to anything else, empty included (RCA-IN-3, RCA-IN-4).
pub fn late_days_from(value: Option<&str>) -> Result<i64, String> {
    let Some(text) = value else {
        return Ok(LATE_REASON_DAYS); // RC-6: absent means the default
    };
    text.trim()
        .parse::<i64>()
        .ok()
        .filter(|d| (1..=3650).contains(d))
        .ok_or_else(|| {
            format!("EPR_OBSERVATION_LATE_DAYS must be a whole number from 1 to 3650, not {text:?}")
        })
}

/// Check `EPR_OBSERVATION_LATE_DAYS` at start: a setting that is wrong stops the service (RCA-IN-4).
///
/// # Errors
///
/// As [`late_days_from`].
pub fn check_settings() -> Result<(), String> {
    late_days_from(crate::runtime::setting("EPR_OBSERVATION_LATE_DAYS").as_deref()).map(|_| ())
}

/// The start of a birth date (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`) in UTC, or `None` if it cannot be read.
fn birth_start(birth_date: &str) -> Option<jiff::Timestamp> {
    let mut parts = birth_date.splitn(3, '-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next().map_or(Some(1), |m| m.parse().ok())?;
    let day: u32 = parts.next().map_or(Some(1), |d| d.parse().ok())?;
    crate::clock::day_start_utc(crate::clock::ymd(year, month, day)?)
}

/// What is wrong with a measured time for this patient, as a stable code and a sentence. A time before
/// the patient was born is impossible, so it is refused; a day is allowed for the patient's time zone,
/// because the birth date has none. A time older than `late_days` needs a reason, and is never refused
/// with one: a real reading typed up after downtime must not be lost. Marking an entry in error is
/// exempt, so that a mistaken date can always be retracted.
#[must_use]
pub fn timing_problems(
    record: &ObservationRecord,
    reason: Option<&str>,
    birth_date: Option<&str>,
    late_days: i64,
    now: jiff::Timestamp,
) -> Vec<(&'static str, String)> {
    let mut problems = Vec::new();
    if record.status == Status::EnteredInError {
        return problems;
    }
    let Ok(at) = parse_effective(&record.effective_at, now) else {
        return problems;
    };
    // A limit that cannot be computed is a date outside the calendar: invalid data, so a refusal that says so
    // (RCA-DECL-5), never a guessed verdict either way.
    let out_of_range = (
        "effective_at_out_of_range",
        "a date in this reading is outside the range the record can hold".to_string(),
    );
    if let Some(born) = birth_date.and_then(birth_start) {
        match crate::clock::sub_days(born, 1) {
            Some(limit) if at < limit => problems.push((
                "effective_at_before_birth",
                "the measured time is before the patient's birth date".to_string(),
            )),
            Some(_) => {}
            None => problems.push(out_of_range.clone()),
        }
    }
    match crate::clock::sub_days(now, late_days) {
        Some(limit) => {
            if at < limit && reason.is_none_or(|r| r.trim().is_empty()) {
                problems.push((
                    "effective_at_reason_required",
                    format!(
                        "this reading is more than {late_days} days old: say why it is being entered now"
                    ),
                ));
            }
        }
        None => problems.push(out_of_range),
    }
    problems
}

/// What is wrong with the link to an earlier score, as far as the record alone says (PN-8, H-100).
fn link_problems(record: &ObservationRecord) -> Vec<(&'static str, String)> {
    let Some(link) = &record.reassesses else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    if !observations::is_score(&record.code) {
        problems.push((
            "reassessment_not_a_score",
            "only a score can be a reassessment of an earlier score".to_string(),
        ));
    }
    match crate::clock::parse_rfc3339(&link.intervention_at) {
        None => problems.push((
            "intervention_at_invalid",
            "intervention_at must be an RFC 3339 time, such as 2026-10-26T09:30:00Z".to_string(),
        )),
        Some(at) => {
            if crate::clock::parse_rfc3339(&record.effective_at).is_some_and(|taken| at > taken) {
                problems.push((
                    "intervention_at_after_score",
                    "the intervention was after this score, so this score does not reassess it"
                        .to_string(),
                ));
            }
        }
    }
    problems
}

/// What is wrong with the link to an earlier score on this patient's record (PN-8, H-100). An id that is not on it is
/// "not found", wherever else it may be. `observation_id` is the observation being corrected, if any. A correction that
/// keeps its link is taken although the earlier score was marked entered in error since: the link was true when it was
/// made, and a page says what became of the earlier score. An entry being retracted is not checked.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
async fn earlier_problems(
    conn: &mut sqlx::PgConnection,
    patient_id: &str,
    observation_id: Option<&str>,
    record: &ObservationRecord,
) -> Result<Vec<(&'static str, String)>, StoreError> {
    let Some(link) = &record.reassesses else {
        return Ok(Vec::new());
    };
    if record.status == Status::EnteredInError {
        return Ok(Vec::new());
    }
    let itself = observation_id.is_some_and(|id| id.eq_ignore_ascii_case(&link.observation_id));
    let earlier = match current(&mut *conn, patient_id, &link.observation_id).await {
        Ok(o) if !itself => o,
        Ok(_) | Err(StoreError::NotFound) => {
            return Ok(vec![(
                "reassessment_not_found",
                "the earlier score is not on this patient's record".to_string(),
            )]);
        }
        Err(e) => return Err(e),
    };
    let mut problems = Vec::new();
    if earlier.record.code != record.code {
        problems.push((
            "reassessment_other_scale",
            "the earlier score is on another scale, and two scales cannot be compared".to_string(),
        ));
    }
    if earlier.record.status == Status::EnteredInError {
        let kept = match observation_id {
            None => false,
            Some(id) => current(&mut *conn, patient_id, id)
                .await?
                .record
                .reassesses
                .is_some_and(|was| {
                    was.observation_id
                        .eq_ignore_ascii_case(&link.observation_id)
                }),
        };
        if !kept {
            problems.push((
                "reassessment_entered_in_error",
                "the earlier score was entered in error".to_string(),
            ));
        }
    }
    let first = crate::clock::parse_rfc3339(&earlier.record.effective_at)
        .ok_or_else(|| db_err("unreadable stored time"))?;
    if crate::clock::parse_rfc3339(&link.intervention_at).is_some_and(|at| at < first) {
        problems.push((
            "intervention_at_before_earlier_score",
            "the intervention was before the earlier score, so that score is not from before it"
                .to_string(),
        ));
    }
    if crate::clock::parse_rfc3339(&record.effective_at).is_some_and(|taken| taken <= first) {
        problems.push((
            "reassessment_not_later",
            "this score was not taken after the earlier one".to_string(),
        ));
    }
    Ok(problems)
}

/// The 422 for a time or a link this patient's record cannot take, or `None`. A patient who does not exist is left
/// to the write, which answers 404.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn patient_refusal(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    observation_id: Option<&str>,
    record: &ObservationRecord,
    reason: Option<&str>,
    now: jiff::Timestamp,
) -> Result<Option<crate::api_error::ApiError>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let birth_date = match patients_store::current(&mut *db, patient_id).await {
        Ok(p) => p.patient.birth_date,
        Err(StoreError::NotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    let late_days = late_days_from(crate::runtime::setting("EPR_OBSERVATION_LATE_DAYS").as_deref())
        .map_err(StoreError::Db)?;
    let mut coded = timing_problems(record, reason, birth_date.as_deref(), late_days, now);
    match earlier_problems(&mut *db, patient_id, observation_id, record).await {
        Ok(more) => coded.extend(more),
        // No such observation to correct: left to the write, as a missing patient is.
        Err(StoreError::NotFound) => {}
        Err(e) => return Err(e),
    }
    if coded.is_empty() {
        return Ok(None);
    }
    let codes: Vec<&str> = coded.iter().map(|(c, _)| *c).collect();
    let messages: Vec<String> = coded.iter().map(|(_, m)| m.clone()).collect();
    Ok(Some(
        crate::api_error::ApiError::invalid(messages).with("error_codes", codes),
    ))
}

/// What is wrong with a record, as a stable code and a sentence, in a fixed order (the observation's
/// own problems first); empty if nothing.
#[must_use]
pub fn validate(record: &ObservationRecord, now: jiff::Timestamp) -> Vec<(&'static str, String)> {
    let mut problems = observations::validate(&record.observation());
    if let Err(p) = parse_effective(&record.effective_at, now) {
        problems.push(p);
    }
    problems.extend(link_problems(record));
    problems
}

/// The 422 for a refused record: `errors` and `error_codes` in the same order. `None` when acceptable.
#[must_use]
pub fn refusal(
    record: &ObservationRecord,
    now: jiff::Timestamp,
) -> Option<crate::api_error::ApiError> {
    let coded = validate(record, now);
    if coded.is_empty() {
        return None;
    }
    let codes: Vec<&str> = coded.iter().map(|(c, _)| *c).collect();
    let messages: Vec<String> = coded.iter().map(|(_, m)| m.clone()).collect();
    Some(crate::api_error::ApiError::invalid(messages).with("error_codes", codes))
}

const TS: &str = "to_char(recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')";
const EFF: &str = "to_char(effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')";

/// An observation as it stood at a past time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObservationAt {
    /// The version that was current then. Its `flag` is worked out now, from the value and the range of then.
    #[serde(flatten)]
    pub stored: StoredObservation,
    /// Whether a later version has been written since, so that this is no longer what the record says.
    pub changed_since: bool,
}

/// The observations of a patient record as they stood at `at` (EH-2): for each, the latest version **written** by then,
/// with those of the records that were merged into this one then, newest measurement first. A reading taken before `at`
/// and written down after it is not there: the record did not say it yet.
///
/// # Errors
///
/// [`StoreError::Db`] on a database failure.
pub async fn list_at(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<Vec<ObservationAt>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let records = ids::uuids(&links::linked_ids_at(&mut *conn, patient_id, at).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {},
                 EXISTS (SELECT 1 FROM observation_versions n
                         WHERE n.observation_id = v.observation_id AND n.version > v.version) AS changed_since
                 FROM (SELECT DISTINCT ON (observation_id) * FROM observation_versions
                       WHERE patient_id = ANY($1::uuid[]) AND recorded_at <= $2
                       ORDER BY observation_id, version DESC) v
                 ORDER BY effective_at DESC, observation_id",
        columns()
    )))
    .bind(records)
    .bind(crate::pg_time::PgTimestamp(at))
    .fetch_all(&mut *conn)
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|row| {
            Ok(ObservationAt {
                stored: row_to_observation(row)?,
                changed_since: row.try_get("changed_since").map_err(db_err)?,
            })
        })
        .collect()
}

/// The columns every observation read selects, aliased to the names [`row_to_observation`] reads. `at` is when the
/// version was written and `effective` when the reading was taken, both UTC.
fn columns() -> String {
    format!(
        "observation_id::text AS id, patient_id::text AS patient_id, version, author, {TS} AS at, \
         {EFF} AS effective, site_zone, status, body"
    )
}

/// Read one row into a [`StoredObservation`]. The `status` and `effective` columns are the source of truth and replace the
/// values in the stored body.
///
/// # Errors
///
/// [`StoreError::Db`] when a column is missing or the stored body or status is unreadable.
fn row_to_observation(row: &PgRow) -> Result<StoredObservation, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let status: String = row.try_get("status").map_err(db_err)?;
    let mut record: ObservationRecord = serde_json::from_value(body).map_err(db_err)?;
    // The columns are the source of truth for the status and the time.
    record.status = Status::parse(&status).ok_or_else(|| db_err("unknown stored status"))?;
    record.effective_at = row.try_get("effective").map_err(db_err)?;
    let flag = observations::flag(&record.observation());
    Ok(StoredObservation {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        site_zone: row.try_get("site_zone").map_err(db_err)?,
        record,
        flag,
    })
}

/// The record's problems as one [`StoreError::BadQuery`] (the sentences joined with `; `), or `None` when it is acceptable.
fn bad(record: &ObservationRecord, now: jiff::Timestamp) -> Option<StoreError> {
    joined(validate(record, now))
}

/// The problems as one [`StoreError::BadQuery`], or `None` when there are none.
fn joined(problems: Vec<(&'static str, String)>) -> Option<StoreError> {
    (!problems.is_empty()).then(|| {
        StoreError::BadQuery(
            problems
                .into_iter()
                .map(|(_, m)| m)
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
}

/// `effective_at` as UTC text to the microsecond, for the column.
///
/// # Errors
///
/// [`StoreError::BadQuery`] when the time does not parse or is out of range.
fn utc_text(record: &ObservationRecord, now: jiff::Timestamp) -> Result<String, StoreError> {
    parse_effective(&record.effective_at, now)
        .map(crate::clock::rfc3339_micros)
        .map_err(|(_, m)| StoreError::BadQuery(m))
}

/// Record a new observation at version 1. `site_zone` is the site's zone now. One outside its range raises
/// `observation-out-of-range` (TL-3) under the service's task rules ([`tasks_store::rules`]), on the same connection.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::BadQuery`] (the record is refused, or
/// starts as entered in error).
pub async fn create(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    reason: Option<&str>,
    record: &ObservationRecord,
    site_zone: &str,
    now: jiff::Timestamp,
) -> Result<StoredObservation, StoreError> {
    create_with_rules(
        db,
        patient_id,
        author,
        reason,
        record,
        site_zone,
        now,
        &tasks_store::rules()?,
    )
    .await
}

/// [`create`] under the given task rules instead of the service's: the same write, for a test of a rule.
///
/// # Errors
///
/// As [`create`].
#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
pub async fn create_with_rules(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    reason: Option<&str>,
    record: &ObservationRecord,
    site_zone: &str,
    now: jiff::Timestamp,
    rules: &[Rule],
) -> Result<StoredObservation, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    if let Some(e) = bad(record, now) {
        return Err(e);
    }
    if record.status == Status::EnteredInError {
        return Err(StoreError::BadQuery(
            "a new observation cannot start as entered in error".into(),
        ));
    }
    let effective = utc_text(record, now)?;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    if let Some(e) = joined(earlier_problems(&mut *db, &patient.id, None, record).await?) {
        return Err(e);
    }
    let row = sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO observation_versions
                   (observation_id, version, patient_id, author, reason, status, effective_at, site_zone, body)
                 VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4, $5::timestamptz, $6, $7)
                 RETURNING {}",
                columns()
            )))
.bind(patient.id)
.bind(author)
.bind(reason.map(str::to_string))
.bind(record.status.as_str())
.bind(effective)
.bind(site_zone)
.bind(serde_json::to_value(record.kept()).map_err(db_err)?)
.fetch_optional(&mut *db)
        .await
        .map_err(db_err)?
        .ok_or_else(|| StoreError::Db("insert returned no row".into()))?;
    let stored = row_to_observation(&row)?;
    let o = stored.record.observation();
    if observations::out_of_range(&o) {
        tasks_store::raise(
            &mut *db,
            rules,
            Event::ObservationOutOfRange,
            &observations::task_facts(&o),
            &stored.patient_id,
            &source(&stored.id),
        )
        .await?;
    }
    Ok(stored)
}

/// The task source for an observation.
fn source(observation_id: &str) -> Source {
    Source {
        kind: "observation".into(),
        id: observation_id.to_string(),
        version: None,
    }
}

/// The current version of every observation of a patient, every status, newest measurement first. It
/// includes observations made on any record **merged into** this one (their `patient_id` still names
/// the record they were made on); after an unmerge they are the other record's again.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn list(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<StoredObservation>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, &patient.id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM observation_current WHERE patient_id = ANY($1::uuid[])
                 ORDER BY effective_at DESC, observation_id",
        columns()
    )))
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_observation).collect()
}

/// One observation's current version, found under the patient or under a record merged into it.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such observation for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    observation_id: &str,
) -> Result<StoredObservation, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let observation_id = ids::uuid(observation_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT {} FROM observation_current
                 WHERE observation_id = $1::uuid AND patient_id = ANY($2::uuid[])",
        columns()
    )))
    .bind(observation_id)
    .bind(linked)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_observation(&row)
}

/// One stored version of an observation, with the reason it was written.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObservationVersion {
    /// Why this version was written, if the writer said.
    pub reason: Option<String>,
    /// The version as stored (the flag is computed now, from that version's own range).
    #[serde(flatten)]
    pub stored: StoredObservation,
}

/// Every version of one observation, oldest first, found under the patient or under a record merged
/// into it. Nothing is hidden: a version later marked entered in error is still here.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such observation for that patient.
pub async fn history(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    observation_id: &str,
) -> Result<Vec<ObservationVersion>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let observation_id = ids::uuid(observation_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT {}, reason FROM observation_versions
                 WHERE observation_id = $1::uuid AND patient_id = ANY($2::uuid[])
                 ORDER BY version",
        columns()
    )))
    .bind(observation_id)
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    if rows.is_empty() {
        return Err(StoreError::NotFound);
    }
    rows.iter()
        .map(|row| {
            Ok(ObservationVersion {
                reason: row.try_get("reason").map_err(db_err)?,
                stored: row_to_observation(row)?,
            })
        })
        .collect()
}

/// Append version `expected_version + 1`. A correction is a new `final` record; a mistake is
/// `status: entered-in-error`, which is final.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`] (stale or racing version),
/// [`StoreError::BadQuery`] (refused record, or reopening an entered-in-error observation).
#[expect(
    clippy::too_many_arguments,
    reason = "RCA-EXC-6: a store call names each field of the record; one parameter struct for all is a wider change"
)]
pub async fn update(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    observation_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &ObservationRecord,
    site_zone: &str,
    now: jiff::Timestamp,
) -> Result<StoredObservation, StoreError> {
    update_with_rules(
        db,
        patient_id,
        observation_id,
        expected_version,
        author,
        reason,
        record,
        site_zone,
        now,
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
    observation_id: &str,
    expected_version: i32,
    author: &str,
    reason: Option<&str>,
    record: &ObservationRecord,
    site_zone: &str,
    now: jiff::Timestamp,
    rules: &[Rule],
) -> Result<StoredObservation, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    if let Some(e) = bad(record, now) {
        return Err(e);
    }
    let effective = utc_text(record, now)?;
    let was = current(&mut *db, patient_id, observation_id).await?;
    if was.version != expected_version {
        return Err(StoreError::Conflict {
            current: was.version,
        });
    }
    if was.record.status == Status::EnteredInError && record.status != Status::EnteredInError {
        return Err(StoreError::BadQuery(
            "an observation entered in error cannot be reopened: record a new one".into(),
        ));
    }
    if let Some(e) =
        joined(earlier_problems(&mut *db, patient_id, Some(observation_id), record).await?)
    {
        return Err(e);
    }
    // A concurrent writer took this version: the primary key refuses the second (CQ-12).
    let new_version = crate::store::next_version(expected_version)?;
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO observation_versions
                   (observation_id, version, patient_id, author, reason, status, effective_at, site_zone, body)
                 VALUES ($1::uuid, $2, $3::uuid, $4, $5, $6, $7::timestamptz, $8, $9)
                 RETURNING {}",
                columns()
            )))
.bind(was.id.clone())
.bind(new_version)
.bind(was.patient_id.clone())
.bind(author)
.bind(reason.map(str::to_string))
.bind(record.status.as_str())
.bind(effective)
.bind(site_zone)
.bind(serde_json::to_value(record.kept()).map_err(db_err)?),
    )
    .await?;
    match appended {
        crate::store::Appended::Row(row) => {
            let stored = row_to_observation(&row)?;
            raise_for_change(&mut *db, rules, &was, &stored).await?;
            Ok(stored)
        }
        crate::store::Appended::Taken => {
            let current = current(&mut *db, patient_id, observation_id).await?.version;
            Err(StoreError::Conflict { current })
        }
    }
}

/// The task event a new version raises (TL-3), on the writer's connection: entered in error raises
/// `observation-entered-in-error` with the facts as they were, so the tasks the value made can be cancelled; a version
/// out of range whose flag is not the one the last version had raises `observation-out-of-range`, so that high to
/// critically high is news (AG-2) and a second save of the same flag is not. A rule whose task for this observation is
/// still open makes no second.
async fn raise_for_change(
    conn: &mut sqlx::PgConnection,
    rules: &[Rule],
    was: &StoredObservation,
    now: &StoredObservation,
) -> Result<(), StoreError> {
    let (before, after) = (was.record.observation(), now.record.observation());
    let source = source(&now.id);
    if now.record.status == Status::EnteredInError {
        if was.record.status != Status::EnteredInError {
            let facts = observations::task_facts(&before);
            let event = Event::ObservationEnteredInError;
            tasks_store::raise(conn, rules, event, &facts, &now.patient_id, &source).await?;
        }
    } else if observations::out_of_range(&after)
        && observations::flag(&after) != observations::flag(&before)
    {
        let open = tasks_store::open_rules(&mut *conn, &now.patient_id, &source).await?;
        let due: Vec<Rule> = rules
            .iter()
            .filter(|r| !open.contains(&r.id))
            .cloned()
            .collect();
        let facts = observations::task_facts(&after);
        let event = Event::ObservationOutOfRange;
        tasks_store::raise(conn, &due, event, &facts, &now.patient_id, &source).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observations::AbsentReason;

    fn now() -> jiff::Timestamp {
        "2026-10-26T12:00:00Z".parse::<jiff::Timestamp>().unwrap()
    }
    fn record(at: &str) -> ObservationRecord {
        ObservationRecord {
            code: "8867-4".into(),
            value: Some(72.0),
            unit: Some("/min".into()),
            absent_reason: None,
            range: None,
            critical: None,
            reassesses: None,
            effective_at: at.into(),
            status: Status::Final,
        }
    }
    fn codes(r: &ObservationRecord) -> Vec<&'static str> {
        validate(r, now()).into_iter().map(|(c, _)| c).collect()
    }

    #[test]
    fn a_time_is_accepted_in_any_offset_and_up_to_the_skew_ahead() {
        assert!(codes(&record("2026-10-26T09:30:00Z")).is_empty());
        assert!(codes(&record("2026-10-26T05:30:00-04:00")).is_empty());
        assert!(
            codes(&record("2026-10-26T12:05:00Z")).is_empty(),
            "exactly the skew ahead"
        );
        assert!(codes(&record("1900-01-01T00:00:00Z")).is_empty());
    }

    #[test]
    fn a_link_to_an_earlier_score_is_for_a_score_and_its_intervention_is_not_after_it() {
        let link = |at: &str| {
            Some(Reassessment {
                observation_id: "33333333-3333-4333-8333-33333333333A".into(),
                intervention_at: at.into(),
            })
        };
        let mut r = record("2026-10-26T09:30:00Z");
        r.reassesses = link("2026-10-26T09:00:00Z");
        assert_eq!(codes(&r), ["reassessment_not_a_score"]);
        r.code = "72514-3".into();
        r.value = Some(3.0);
        r.unit = Some("{score}".into());
        assert!(codes(&r).is_empty());
        r.reassesses = link("2026-10-26T09:30:00Z");
        assert!(codes(&r).is_empty(), "the same minute");
        // 05:31 in New York is 09:31 UTC, a minute after the score.
        r.reassesses = link("2026-10-26T05:31:00-04:00");
        assert_eq!(codes(&r), ["intervention_at_after_score"]);
        r.reassesses = link("half past nine");
        assert_eq!(codes(&r), ["intervention_at_invalid"]);
        // Kept in UTC, and the id as the database writes it.
        r.reassesses = link("2026-10-26T05:15:00-04:00");
        assert_eq!(
            r.kept().reassesses,
            Some(Reassessment {
                observation_id: "33333333-3333-4333-8333-33333333333a".into(),
                intervention_at: "2026-10-26T09:15:00.000000Z".into(),
            })
        );
    }

    #[test]
    fn a_time_past_the_skew_ahead_is_refused_even_when_the_offset_hides_it() {
        assert_eq!(
            codes(&record("2026-10-26T12:05:01Z")),
            ["effective_at_future"]
        );
        // 09:00 in New York is 13:00 UTC, an hour ahead of the server.
        assert_eq!(
            codes(&record("2026-10-26T09:00:00-04:00")),
            ["effective_at_future"]
        );
    }

    #[test]
    fn a_time_that_is_not_a_real_instant_is_refused() {
        for bad in [
            "",
            "yesterday",
            "2026-10-26",
            "2026-10-26 09:30",
            "2026-02-30T09:30:00Z",
            "1899-12-31T23:59:59Z",
        ] {
            assert_eq!(codes(&record(bad)), ["effective_at_invalid"], "{bad:?}");
        }
    }

    #[test]
    fn the_observation_problems_come_before_the_time_problem() {
        let mut r = record("nope");
        r.unit = Some("[degF]".into());
        assert_eq!(codes(&r), ["unit_mismatch", "effective_at_invalid"]);
    }

    #[test]
    fn a_refusal_carries_the_codes_in_the_same_order_as_the_sentences() {
        assert!(refusal(&record("2026-10-26T09:30:00Z"), now()).is_none());
        let mut r = record("nope");
        r.value = None;
        r.unit = None;
        let body = serde_json::to_value(refusal(&r, now()).unwrap().problem()).unwrap();
        assert_eq!(
            body["error_codes"],
            serde_json::json!(["value_missing", "effective_at_invalid"])
        );
        assert_eq!(body["errors"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_status_words_round_trip_and_an_unknown_one_is_refused() {
        for s in [Status::Final, Status::EnteredInError] {
            assert_eq!(Status::parse(s.as_str()), Some(s));
        }
        assert_eq!(Status::parse("amended"), None);
    }

    #[test]
    fn a_reading_older_than_the_limit_needs_a_reason_and_is_never_refused_with_one() {
        let now = "2026-11-05T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let eight = record("2026-10-28T12:00:00Z");
        let codes = |r: Option<&str>, rec: &ObservationRecord| -> Vec<&str> {
            timing_problems(rec, r, None, 7, now)
                .into_iter()
                .map(|(c, _)| c)
                .collect()
        };
        assert_eq!(codes(None, &eight), ["effective_at_reason_required"]);
        assert_eq!(codes(Some("  "), &eight), ["effective_at_reason_required"]);
        assert!(codes(Some("typed up after downtime"), &eight).is_empty());
        assert!(
            codes(None, &record("2026-10-29T12:00:00Z")).is_empty(),
            "seven days is in time"
        );
        let years = record("1950-01-01T00:00:00Z");
        assert!(codes(Some("an imported record"), &years).is_empty());
    }

    #[test]
    fn a_reading_before_the_birth_date_is_impossible_with_a_day_for_the_time_zone() {
        let now = "2026-11-05T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let codes = |at: &str, born: &str| -> Vec<&str> {
            timing_problems(&record(at), Some("r"), Some(born), 7, now)
                .into_iter()
                .map(|(c, _)| c)
                .collect()
        };
        assert_eq!(
            codes("2000-01-01T00:00:00Z", "2000-06-15"),
            ["effective_at_before_birth"]
        );
        assert!(
            codes("2000-06-14T20:00:00Z", "2000-06-15").is_empty(),
            "the zone's day"
        );
        assert_eq!(
            codes("2000-06-13T20:00:00Z", "2000-06-15"),
            ["effective_at_before_birth"]
        );
        assert!(codes("2000-06-15T09:00:00Z", "2000-06-15").is_empty());
        assert!(
            codes("2000-03-01T09:00:00Z", "2000").is_empty(),
            "a partial date, at its start"
        );
        assert_eq!(
            codes("1999-12-01T09:00:00Z", "2000-01"),
            ["effective_at_before_birth"]
        );
        assert!(codes("1950-01-01T00:00:00Z", "not a date").is_empty());
    }

    #[test]
    fn a_limit_outside_the_calendar_is_refused_as_invalid_not_guessed() {
        let now = "2026-11-05T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let codes: Vec<_> =
            timing_problems(&record("2026-11-05T11:00:00Z"), None, None, i64::MAX, now)
                .into_iter()
                .map(|(c, _)| c)
                .collect();
        assert_eq!(codes, ["effective_at_out_of_range"]);
    }

    #[test]
    fn a_mistaken_date_can_always_be_marked_in_error() {
        let now = "2026-11-05T12:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let mut r = record("1950-01-01T00:00:00Z");
        r.status = Status::EnteredInError;
        assert!(timing_problems(&r, None, Some("2000-01-01"), 7, now).is_empty());
    }

    #[test]
    fn the_late_days_setting_is_a_number_when_set_and_the_default_only_when_absent() {
        assert_eq!(late_days_from(None), Ok(LATE_REASON_DAYS));
        assert_eq!(late_days_from(Some("30")), Ok(30));
        assert_eq!(late_days_from(Some("1")), Ok(1));
        assert_eq!(late_days_from(Some("3650")), Ok(3650));
        for bad in ["", "0", "-1", "3651", "a week"] {
            let e = late_days_from(Some(bad)).unwrap_err();
            assert!(
                e.starts_with("EPR_OBSERVATION_LATE_DAYS must be"),
                "{bad}: {e}"
            );
        }
    }

    #[test]
    fn a_record_reads_flat_and_an_absent_value_keeps_its_reason() {
        let r: ObservationRecord = serde_json::from_str(
            r#"{"code":"8867-4","absent_reason":"failed","effective_at":"2026-10-26T09:30:00Z","status":"final"}"#,
        )
        .unwrap();
        assert_eq!(r.value, None);
        assert_eq!(r.absent_reason, Some(AbsentReason::Failed));
        assert!(validate(&r, now()).is_empty());
        let back = serde_json::to_value(&r).unwrap();
        assert_eq!(back["code"], "8867-4");
        assert_eq!(back["status"], "final");
    }
}

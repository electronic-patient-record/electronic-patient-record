//! Completed assessments (WL-3): the append-only store behind [`crate::assessments`]. Reads follow a merge
//! by provenance, as for results. An assessment is never changed: the only later version marks it entered in error, and
//! repeats its answers. The routes are in `controllers/assessments.rs`.

use crate::assessments::{self, AssessmentRecord, Form, State};
use crate::ids;
use crate::links;
use crate::patients_store::{self, StoreError};
use crate::pool::Db;
use serde::Serialize;
use sqlx::postgres::PgRow;
use sqlx::{Connection, Row};

crate::store_errors!("assessments");

/// The form version an assessment was made under, as a reader needs it beside the answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FormShown {
    /// The form.
    pub id: String,
    /// The version the answers were given under.
    pub version: i32,
    /// Its title.
    pub title: String,
    /// Whether a named clinician approved that version; `false` means a draft.
    pub approved: bool,
    /// The approver, when there is one.
    pub approved_by: Option<String>,
    /// The day, when there is one.
    pub approved_on: Option<String>,
    /// The newest version of the form, so a reader sees that a newer one exists.
    pub latest_version: i32,
}

/// One answer, with the words of the question as that form version asked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnswerShown {
    /// The question.
    pub question: String,
    /// What was asked, in that version.
    pub text: String,
    /// The answer, or null.
    pub value: Option<serde_json::Value>,
    /// Why there is no answer.
    pub absent_reason: Option<String>,
}

/// That an assessment was recorded by mistake, and who said so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnteredInError {
    /// Who marked it.
    pub author: String,
    /// When (UTC).
    pub recorded_at: String,
    /// Why.
    pub reason: String,
}

/// A completed assessment as a reader sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoredAssessment {
    /// Server id.
    pub id: String,
    /// The patient.
    pub patient_id: String,
    /// 1 as recorded, 2 once marked entered in error.
    pub version: i32,
    /// Who recorded it.
    pub author: String,
    /// When (UTC).
    pub recorded_at: String,
    /// The form version it was made under.
    pub form: FormShown,
    /// The answers, in that version's question order.
    pub answers: Vec<AnswerShown>,
    /// When it was really done, for one written down later (CA-9); null when written at the time.
    pub late_entry: Option<crate::late_entry::LateEntry>,
    /// That it was recorded by mistake; null for one that stands. `author` and `recorded_at` stay those of the recording.
    pub entered_in_error: Option<EnteredInError>,
}

/// The current version of assessments, each beside its first, which says who recorded it and when. The text after it is
/// part of the program, never of a request.
macro_rules! select {
    ($rest:literal) => {
        concat!(
            "SELECT c.assessment_id::text AS id, c.patient_id::text AS patient_id, c.version, c.form_id, c.form_version,
                    c.body, c.state, c.reason, f.author, c.author AS marked_by,
                    to_char(f.recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS at,
                    to_char(c.recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS marked_at
             FROM assessment_current c
             JOIN assessment_versions f ON f.assessment_id = c.assessment_id AND f.version = 1 ",
            $rest
        )
    };
}

fn shown(form: &Form, record: &AssessmentRecord) -> (FormShown, Vec<AnswerShown>) {
    let non_empty = |s: &str| Some(s.trim()).filter(|s| !s.is_empty()).map(str::to_string);
    let head = FormShown {
        id: form.id.clone(),
        version: form.version,
        title: form.title.clone(),
        approved: form.approved(),
        approved_by: non_empty(&form.approved_by),
        approved_on: non_empty(&form.approved_on),
        latest_version: assessments::latest(&form.id).unwrap_or(form.version),
    };
    let answers = form
        .questions
        .iter()
        .map(|q| {
            let a = record.answers.iter().find(|a| a.question == q.id);
            AnswerShown {
                question: q.id.clone(),
                text: q.text.clone(),
                value: a.and_then(|a| a.value.clone()).filter(|v| !v.is_null()),
                absent_reason: a.and_then(|a| a.absent_reason.clone()),
            }
        })
        .collect();
    (head, answers)
}

fn row_to_stored(row: &PgRow) -> Result<StoredAssessment, StoreError> {
    let body: serde_json::Value = row.try_get("body").map_err(db_err)?;
    let record: AssessmentRecord = serde_json::from_value(body).map_err(db_err)?;
    let form_id: String = row.try_get("form_id").map_err(db_err)?;
    let form_version: i32 = row.try_get("form_version").map_err(db_err)?;
    // A stored assessment names a form version the build no longer has only if a version was removed,
    // which the catalogue's rules forbid; it is an error, not a silent blank.
    let form = assessments::form(&form_id, form_version).ok_or_else(|| {
        StoreError::Db(format!(
            "assessment form {form_id} v{form_version} is missing"
        ))
    })?;
    let (form, answers) = shown(form, &record);
    let state: String = row.try_get("state").map_err(db_err)?;
    let entered_in_error = if state == State::Recorded.as_str() {
        None
    } else {
        Some(EnteredInError {
            author: row.try_get("marked_by").map_err(db_err)?,
            recorded_at: row.try_get("marked_at").map_err(db_err)?,
            reason: row.try_get("reason").map_err(db_err)?,
        })
    };
    Ok(StoredAssessment {
        id: row.try_get("id").map_err(db_err)?,
        patient_id: row.try_get("patient_id").map_err(db_err)?,
        version: row.try_get("version").map_err(db_err)?,
        author: row.try_get("author").map_err(db_err)?,
        recorded_at: row.try_get("at").map_err(db_err)?,
        form,
        answers,
        late_entry: record.late_entry,
        entered_in_error,
    })
}

/// Record a completed assessment at version 1.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient), [`StoreError::BadQuery`] (the answers were refused, all
/// problems joined).
pub async fn record(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    author: &str,
    record: &AssessmentRecord,
) -> Result<StoredAssessment, StoreError> {
    let problems = assessments::problems(record);
    if !problems.is_empty() {
        return Err(StoreError::BadQuery(problems.join("; ")));
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO assessment_versions (assessment_id, version, patient_id, author, form_id, form_version, body)
         VALUES (gen_random_uuid(), 1, $1::uuid, $2, $3, $4, $5)
         RETURNING assessment_id::text",
    )
    .bind(patient.id.clone())
    .bind(author.to_string())
    .bind(record.form.clone())
    .bind(record.form_version)
    .bind(serde_json::to_value(record).map_err(db_err)?)
    .fetch_one(&mut *db)
    .await
    .map_err(db_err)?;
    current(&mut *db, &patient.id, &id).await
}

/// One assessment as it stands, when it is on this patient's chart: made on their record, or on one merged into it.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no such assessment for that patient.
pub async fn current(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    assessment_id: &str,
) -> Result<StoredAssessment, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let id = ids::uuid(assessment_id).ok_or(StoreError::NotFound)?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, patient_id).await?);
    let row = sqlx::query(select!(
        "WHERE c.assessment_id = $1::uuid AND c.patient_id = ANY($2::uuid[])"
    ))
    .bind(id)
    .bind(linked)
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(StoreError::NotFound)?;
    row_to_stored(&row)
}

/// Mark an assessment entered in error, as a second version that repeats its answers on the record it was made on. It is
/// final: a correct assessment is recorded anew.
///
/// # Errors
///
/// [`StoreError::NotFound`], [`StoreError::Conflict`] (not the version it was read at), [`StoreError::BadQuery`] (no
/// reason, one too long, or already marked).
pub async fn mark_entered_in_error(
    db: impl Into<Db<'_>>,
    patient_id: &str,
    assessment_id: &str,
    expected_version: i32,
    author: &str,
    reason: &str,
) -> Result<StoredAssessment, StoreError> {
    let reason = reason.trim();
    let limit = assessments::MARK_REASON_LIMIT;
    if reason.is_empty() || reason.chars().count() > limit {
        return Err(StoreError::BadQuery(format!(
            "a reason of 1 to {limit} characters is required"
        )));
    }
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let mut tx = conn.begin().await.map_err(db_err)?;
    let db = &mut *tx;
    let now = current(&mut *db, patient_id, assessment_id).await?;
    if now.version != expected_version {
        return Err(StoreError::Conflict {
            current: now.version,
        });
    }
    if now.entered_in_error.is_some() {
        return Err(StoreError::BadQuery(
            "this assessment is already marked entered in error".into(),
        ));
    }
    let new_version = crate::store::next_version(expected_version)?;
    let appended = crate::store::append_version(
        &mut *db,
        STORE,
        sqlx::query(
            "INSERT INTO assessment_versions
                   (assessment_id, version, patient_id, author, form_id, form_version, body, state, reason)
             SELECT assessment_id, $2, patient_id, $3, form_id, form_version, body, $4, $5
             FROM assessment_versions WHERE assessment_id = $1::uuid AND version = 1
             RETURNING version",
        )
        .bind(now.id.clone())
        .bind(new_version)
        .bind(author.to_string())
        .bind(State::EnteredInError.as_str())
        .bind(reason.to_string()),
    )
    .await?;
    let after = current(&mut *db, patient_id, assessment_id).await?;
    if matches!(appended, crate::store::Appended::Taken) {
        return Err(StoreError::Conflict {
            current: after.version,
        });
    }
    tx.commit().await.map_err(db_err)?;
    Ok(after)
}

/// Every assessment for a patient (and records merged into it), newest first, those entered in error among them.
///
/// # Errors
///
/// [`StoreError::NotFound`] (no such patient).
pub async fn list(
    db: impl Into<Db<'_>>,
    patient_id: &str,
) -> Result<Vec<StoredAssessment>, StoreError> {
    let mut conn = db.into().acquire().await.map_err(db_err)?;
    let db = &mut *conn;
    let patient = patients_store::current(&mut *db, patient_id).await?;
    let linked = ids::uuids(&links::linked_ids(&mut *db, &patient.id).await?);
    let rows = sqlx::query(select!(
        "WHERE c.patient_id = ANY($1::uuid[]) ORDER BY f.recorded_at DESC, c.assessment_id"
    ))
    .bind(linked)
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    rows.iter().map(row_to_stored).collect()
}

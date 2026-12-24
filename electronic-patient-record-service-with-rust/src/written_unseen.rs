//! The mark on what was written by somebody who could not see the record (H-108, OQ-DR14).
//!
//! A patient's refusal of disclosure closes reading and does not stop a write, so an entry may repeat or contradict what its
//! writer could not see. The service decides it, never the client: when a write is authorized and the patient's refusal alone
//! would close that kind of record to its writer, the request is noted (`note`), and the audit row of each version it
//! writes adds a row to `unseen_writes` in the same transaction (`record`). A message feed is no request and an
//! integration is no person, so neither is marked.
//!
//! Whoever may read the entry is told: [`mw`] is one layer over every read of one patient, and adds [`FIELD`] to each entry
//! of the answer whose **current** version was so written (in FHIR, a `meta.tag`). It adds nothing that the answer did not
//! already hold, so it tells nobody of an entry that they may not read. A later version by somebody who can see the record
//! has no mark.

use crate::api_error::ApiError;
use crate::audit::Event;
use crate::ids;
use crate::interop::fhir_allergy::NO_KNOWN_ALLERGIES_ID;
use crate::interop::fhir_patient::DRILL_TAG_SYSTEM;
use crate::links;
use crate::patients_store::StoreError;
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::BTreeSet;

crate::store_errors!("written_unseen");

/// The member of an entry that says it. It is `true` or absent.
pub const FIELD: &str = "written_unseen";

/// The code of the FHIR tag that says it.
pub const TAG: &str = "written-unseen";

/// The statement of "no known allergies": it has a version and no id of its own.
const STATEMENT: &str = "AllergyIntolerance/statement";

/// The most of an answer that is read to be marked. A longer one is not given: it could not say what it must.
const MAX_ANSWER: usize = 64 << 20;

/// What is marked: the resource an audit row names, and the member of its detail that holds the entry's id. `None` is the
/// patient's own id, for a thing there is one of. `tests/refusal_writes.rs` fails for a write that leaves no mark.
const KINDS: &[(&str, Option<&str>)] = &[
    ("Patient", None),
    ("AllergyIntolerance", Some("allergy")),
    (STATEMENT, None),
    ("Observation", Some("observation")),
    ("Adjustment", Some("adjustment")),
    ("DeathAssertion", Some("assertion")),
    ("QuestionnaireResponse", Some("assessment")),
    ("Referral", Some("referral")),
    ("DiagnosticReport", Some("result")),
    ("TreatmentRefusal", Some("refusal")),
    ("Implant", Some("implant")),
    ("AskingNow", Some("record")),
    ("DecisionAbility", Some("judgement")),
    ("Speakers", Some("speaker")),
    ("Condition", Some("entry")),
    ("RelativeHistory", Some("entry")),
    ("CompatibilityTyping", Some("entry")),
    ("WatchList", Some("entry")),
];

tokio::task_local! {
    /// Whether the caller of this request may not see what they are writing in. Set around each request by the
    /// authorization middleware; outside one (tests, jobs, the message feed) there is none, and nothing is marked.
    pub static UNSEEN: std::sync::atomic::AtomicBool;
}

/// Note that the patient's refusal closes to this caller the kind of record that they are writing.
pub(crate) fn note() {
    let _ = UNSEEN.try_with(|u| u.store(true, std::sync::atomic::Ordering::Relaxed));
}

/// Whether [`note`] was called in this request.
pub(crate) fn noted() -> bool {
    UNSEEN
        .try_with(|u| u.load(std::sync::atomic::Ordering::Relaxed))
        .unwrap_or(false)
}

/// The kind, patient, entry and version that an audit row says was written, when it is a kind that is marked.
fn written(event: &Event) -> Option<(&'static str, String, String, i32)> {
    let resource = event.resource_ref.as_deref()?;
    let (kind, key) = KINDS.iter().find(|(kind, _)| *kind == resource)?;
    let patient = ids::uuid(event.patient_ref.as_deref()?.strip_prefix("Patient/")?)?;
    let detail = event.detail.as_ref()?;
    let version = i32::try_from(detail.get("version")?.as_i64()?).ok()?;
    let Some(key) = key else {
        return Some((kind, patient.clone(), patient, version));
    };
    let entry = ids::uuid(detail.get(*key)?.as_str()?)?;
    // The row is about the chart that was opened. An entry that belongs to a record merged into it goes back with that
    // record if the merge is undone, so the mark goes with the entry (RV-12).
    let owner = detail
        .get("records")
        .and_then(Value::as_array)
        .and_then(|records| match records.as_slice() {
            [one] => ids::uuid(one.as_str()?),
            _ => None,
        });
    Some((kind, owner.unwrap_or(patient), entry, version))
}

/// Mark the version that this audit row says was written, in its transaction.
///
/// # Errors
///
/// A database failure. The write it belongs to then does not happen.
pub(crate) async fn record(db: &mut PgConnection, event: &Event) -> Result<(), sqlx::Error> {
    let Some((kind, patient, entry, version)) = written(event) else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO unseen_writes (patient_id, kind, entry_id, version, author)
             VALUES ($1::uuid, $2, $3::uuid, $4, $5)",
    )
    .bind(patient)
    .bind(kind)
    .bind(entry)
    .bind(version)
    .bind(event.agent.clone())
    .execute(db)
    .await?;
    crate::metrics::unseen_write(kind);
    Ok(())
}

/// The versions of one patient's record that were written unseen.
#[derive(Debug, Default)]
struct Marks {
    /// The entry and its version.
    entries: BTreeSet<(String, i64)>,
    /// The versions of the statement of "no known allergies".
    statements: BTreeSet<i64>,
}

impl Marks {
    /// Those of `patient` and of the records merged into it.
    async fn load(db: &PgPool, patient: &str) -> Result<Marks, StoreError> {
        let linked = ids::uuids(&links::linked_ids(db, patient).await?);
        let rows = sqlx::query(
            "SELECT kind, entry_id::text AS entry, version FROM unseen_writes
                 WHERE patient_id = ANY($1::uuid[])",
        )
        .bind(linked)
        .fetch_all(db)
        .await
        .map_err(db_err)?;
        let mut marks = Marks::default();
        for row in &rows {
            let kind: String = row.try_get("kind").map_err(db_err)?;
            let entry: String = row.try_get("entry").map_err(db_err)?;
            let version = i64::from(row.try_get::<i32, _>("version").map_err(db_err)?);
            if kind != STATEMENT {
                marks.entries.insert((entry, version));
            } else if entry.eq_ignore_ascii_case(patient) {
                marks.statements.insert(version);
            }
        }
        Ok(marks)
    }

    /// Those of one entry, whoever it belongs to.
    async fn of_entry(db: &PgPool, entry: &str) -> Result<Marks, StoreError> {
        let versions: Vec<i32> =
            sqlx::query_scalar("SELECT version FROM unseen_writes WHERE entry_id = $1::uuid")
                .bind(entry)
                .fetch_all(db)
                .await
                .map_err(db_err)?;
        let entries = versions
            .into_iter()
            .map(|v| (entry.to_string(), i64::from(v)))
            .collect();
        Ok(Marks {
            entries,
            statements: BTreeSet::new(),
        })
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.statements.is_empty()
    }

    /// Mark each entry in `answer`, however deep. Whether any was.
    fn put(&self, answer: &mut Value) -> bool {
        match answer {
            Value::Array(items) => {
                // Every one of them, also after the first that is marked.
                let mut any = false;
                for v in items {
                    any |= self.put(v);
                }
                any
            }
            Value::Object(entry) => {
                let id = entry
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_ascii_lowercase);
                // In FHIR the statement of "no known allergies" is a resource of its own.
                let stated = id
                    .as_ref()
                    .is_some_and(|id| id.starts_with(NO_KNOWN_ALLERGIES_ID));
                let is = |version: Option<i64>| {
                    id.clone().zip(version).is_some_and(|k| {
                        self.entries.contains(&k) || (stated && self.statements.contains(&k.1))
                    })
                };
                let mut any = false;
                if is(entry.get("version").and_then(Value::as_i64)) {
                    entry.insert(FIELD.into(), true.into());
                    any = true;
                } else if entry.contains_key("resourceType")
                    && let Some(meta) = entry.get_mut("meta").and_then(Value::as_object_mut)
                    && is(meta
                        .get("versionId")
                        .and_then(Value::as_str)
                        .and_then(|v| v.parse().ok()))
                    && let Some(tags) = meta
                        .entry("tag")
                        .or_insert_with(|| json!([]))
                        .as_array_mut()
                {
                    tags.push(json!({
                        "system": DRILL_TAG_SYSTEM,
                        "code": TAG,
                        "display": "WRITTEN BY SOMEBODY WHO COULD NOT SEE THE RECORD",
                    }));
                    any = true;
                }
                if let Some(statement) = entry.get_mut("statement").and_then(Value::as_object_mut)
                    && statement
                        .get("version")
                        .and_then(Value::as_i64)
                        .is_some_and(|v| self.statements.contains(&v))
                {
                    statement.insert(FIELD.into(), true.into());
                    any = true;
                }
                entry.values_mut().fold(any, |any, v| self.put(v) || any)
            }
            _ => false,
        }
    }
}

/// The entry that a FHIR read by its own id is of (`Condition/{id}`, `Device/{id}`): the address names no patient, and an R5
/// `Device` does not either (RV-13).
fn entry_of(path: &str) -> Option<String> {
    let mut parts = path.strip_prefix("/fhir/")?.split('/').skip(1);
    let (kind, id, rest) = (parts.next()?, parts.next()?, parts.next());
    (kind != "Patient" && rest.is_none())
        .then(|| ids::uuid(id))
        .flatten()
}

/// The patient whose record a read is about: the one in the path, or a FHIR search's `patient`.
fn patient_of(path: &str, query: Option<&str>) -> Option<String> {
    crate::write_answers::patient_in(path).or_else(|| {
        let named = url::form_urlencoded::parse(query?.as_bytes())
            .find(|(name, _)| path.starts_with("/fhir/") && name == "patient")?
            .1;
        ids::uuid(named.strip_prefix("Patient/").unwrap_or(&named))
    })
}

/// What a read is of.
enum About {
    /// One patient's record, or a part of it.
    Patient(String),
    /// One entry, by its own id.
    Entry(String),
}

/// The layer. It runs inside the `ETag` layer, so a reader who holds the answer without the mark is not told that nothing
/// changed. An answer that cannot say what it must is not given.
pub async fn mw(State(db): State<PgPool>, req: Request, next: Next) -> Response {
    let about = if req.method().is_safe() {
        let path = req.uri().path();
        patient_of(path, req.uri().query())
            .map(About::Patient)
            .or_else(|| entry_of(path).map(About::Entry))
    } else {
        None
    };
    let res = next.run(req).await;
    let json = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|t| t.to_str().ok())
        .is_some_and(|t| t.contains("json"));
    let Some(about) = about.filter(|_| res.status().is_success() && json) else {
        return res;
    };
    let marks = match &about {
        About::Patient(id) => Marks::load(&db, id).await,
        About::Entry(id) => Marks::of_entry(&db, id).await,
    };
    let marks = match marks {
        Ok(marks) => marks,
        Err(e) => return ApiError::from(&e).into_response(),
    };
    if marks.is_empty() {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ANSWER).await else {
        tracing::error!("an answer could not be read to say what was written unseen");
        return ApiError::internal().into_response();
    };
    let Ok(mut answer) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    if !marks.put(&mut answer) {
        return Response::from_parts(parts, Body::from(bytes));
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(answer.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::Action;

    const P: &str = "0c4f1e2a-0000-4000-8000-0000000006c1";
    const A: &str = "0c4f1e2a-0000-4000-8000-0000000006c2";
    const B: &str = "0c4f1e2a-0000-4000-8000-0000000006c3";

    fn row(resource: &str, detail: Value) -> Event {
        let mut e = Event::new(Action::Create, "nurse");
        e.patient_ref = Some(format!("Patient/{P}"));
        e.resource_ref = Some(resource.into());
        e.detail = Some(detail);
        e
    }

    #[test]
    fn an_audit_row_says_which_version_of_which_entry_was_written() {
        let one = |r, d| written(&row(r, d));
        assert_eq!(
            one("AllergyIntolerance", json!({ "allergy": A, "version": 2 })),
            Some(("AllergyIntolerance", P.into(), A.into(), 2))
        );
        assert_eq!(
            one("Patient", json!({ "version": 3 })),
            Some(("Patient", P.into(), P.into(), 3))
        );
        // A label, and a suspicion on a referral, write no version of the entry they are about.
        assert_eq!(
            one("Condition", json!({ "entry": A, "labels": "changed" })),
            None
        );
        assert_eq!(
            one(
                "Condition",
                json!({ "suspicion": true, "referral": A, "version": 1 })
            ),
            None
        );
        assert_eq!(one("Tasks", json!({ "task": A, "version": 2 })), None);
        // An entry on a record merged into the opened one is marked with the record it is on.
        let of_merged = json!({ "entry": A, "version": 2, "records": [B] });
        assert_eq!(
            one("Condition", of_merged),
            Some(("Condition", B.into(), A.into(), 2))
        );
    }

    #[test]
    fn a_fhir_read_by_id_is_about_that_entry() {
        for release in ["R4", "R5"] {
            let path = |rest: &str| entry_of(&format!("/fhir/{release}/{rest}"));
            assert_eq!(path(&format!("Condition/{A}")).as_deref(), Some(A));
            assert_eq!(path(&format!("Device/{A}")).as_deref(), Some(A));
            assert_eq!(path(&format!("Patient/{A}")), None);
            assert_eq!(path("Condition"), None);
            assert_eq!(path("Condition/x"), None);
        }
        assert_eq!(entry_of(&format!("/api/tasks/{A}")), None);
    }

    #[test]
    fn only_the_version_written_unseen_is_marked() {
        let marks = Marks {
            entries: BTreeSet::from([(A.to_string(), 2)]),
            statements: BTreeSet::from([1]),
        };
        let mut answer = json!({ "allergies": [{ "id": A, "version": 2 }, { "id": A, "version": 3 }, { "id": P, "version": 2 }],
            "statement": { "version": 1 } });
        assert!(marks.put(&mut answer));
        assert_eq!(
            answer,
            json!({ "allergies": [{ "id": A, "version": 2, FIELD: true }, { "id": A, "version": 3 }, { "id": P, "version": 2 }],
                "statement": { "version": 1, FIELD: true } })
        );
        let mut later = json!({ "id": A, "version": 3, "statement": { "version": 2 } });
        assert!(!marks.put(&mut later));

        // The FHIR resource that states "no known allergies": its writer could not see whether there were any (RV-13).
        let none = |version: &str| {
            json!({ "resourceType": "AllergyIntolerance", "id": format!("{NO_KNOWN_ALLERGIES_ID}{P}"),
                "meta": { "versionId": version } })
        };
        let (mut unseen, mut seen) = (none("1"), none("2"));
        assert!(marks.put(&mut unseen) && !marks.put(&mut seen));
        assert_eq!(unseen["meta"]["tag"][0]["code"], TAG);

        let mut bundle = json!({ "resourceType": "Bundle", "entry": [
            { "resource": { "resourceType": "Observation", "id": A, "meta": { "versionId": "2" } } },
            { "resource": { "resourceType": "Observation", "id": A, "meta": { "versionId": "3" } } }] });
        assert!(marks.put(&mut bundle));
        assert_eq!(
            bundle["entry"][0]["resource"]["meta"]["tag"][0]["code"],
            TAG
        );
        assert_eq!(bundle["entry"][1]["resource"]["meta"].get("tag"), None);
    }

    #[test]
    fn a_read_is_about_the_patient_in_the_path_or_the_one_a_search_names() {
        let of = |path: &str, query| patient_of(path, query);
        assert_eq!(
            of(&format!("/api/patients/{P}/allergies"), None).as_deref(),
            Some(P)
        );
        let named = format!("patient=Patient%2F{P}");
        assert_eq!(of("/fhir/R4/Observation", Some(&named)).as_deref(), Some(P));
        assert_eq!(of("/api/patients", Some(&named)), None);
        assert_eq!(of("/fhir/R4/Observation", None), None);
    }
}

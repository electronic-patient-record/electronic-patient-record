//! The service's problems as FHIR R4 `Condition` (crate `fhir`, R4 model), one direction only (EH-15).
//!
//! **How sure the author was always goes out**, as `verificationStatus`: FHIR has the same five words, and calls the
//! element a modifier, so a reader that ignores it must not use the resource. Whether the problem is current is
//! `clinicalStatus`, and the two are never folded together. A problem that was ruled out goes out as `refuted`, with a
//! note that says so in words.
//!
//! What was not stated is left out and never guessed: no severity, body site or day. A problem entered in error is not
//! exported with the rest: it never happened. A receiver that took it before can ask for those alone, and is told only
//! that they are withdrawn ([`retracted_to_fhir`]). **A recorded code is withheld**, as for an allergy (AG-3): its shape is
//! checked and its meaning is not, so it goes out as a note that says so and never as a `coding`.
//!
//! The recorded cause is the HL7 extension `condition-dueTo`, and only for a cause that is on the list this reader is
//! given. Otherwise a note says that a cause is recorded and not shown.

use crate::entries_store::Stored;
use crate::problem::{Certainty, ProblemRecord, Severity, Status};
use fhir::r4::resources::Resource;
use fhir::r4::validate::Validate;
use serde_json::{Value, json};

const CLINICAL_STATUS: &str = "http://terminology.hl7.org/CodeSystem/condition-clinical";
/// The code system of `verificationStatus`, which a search for those entered in error may name.
pub const VERIFICATION_STATUS: &str = "http://terminology.hl7.org/CodeSystem/condition-ver-status";
const CATEGORY: &str = "http://terminology.hl7.org/CodeSystem/condition-category";
/// The HL7 extension that points at what caused a condition.
pub const DUE_TO: &str = "http://hl7.org/fhir/StructureDefinition/condition-dueTo";

/// What a reader of the export is told when a code was recorded and is withheld (AG-3).
pub const UNVERIFIED_CODE: &str = "A code was recorded with this problem. It has not been checked against the words and is not exported.";
/// The note on a problem that was ruled out.
pub const RULED_OUT: &str =
    "Ruled out: this was considered and is thought not to be so. It is not a diagnosis.";
/// The note where the recorded cause is not on the list the reader is given.
pub const CAUSE_NOT_SHOWN: &str = "A cause is recorded for this problem and is not shown here.";
/// The note where the recorded cause was itself ruled out.
pub const CAUSE_RULED_OUT: &str = "The cause recorded for this problem was ruled out.";

fn certainty(c: Certainty) -> &'static str {
    match c {
        Certainty::Unconfirmed => "unconfirmed",
        Certainty::Provisional => "provisional",
        Certainty::Differential => "differential",
        Certainty::Confirmed => "confirmed",
        Certainty::Refuted => "refuted",
    }
}

fn severity(s: Severity) -> &'static str {
    match s {
        Severity::Mild => "mild",
        Severity::Moderate => "moderate",
        Severity::Severe => "severe",
    }
}

fn concept(system: &str, code: &str) -> Value {
    json!({ "coding": [{ "system": system, "code": code }] })
}

/// Read a built JSON value back as a FHIR resource and run the model's own validation, so a resource the model rejects is
/// never returned.
fn parse(value: Value) -> Result<Resource, String> {
    let resource: Resource = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let issues = resource.validate();
    if issues.is_empty() {
        Ok(resource)
    } else {
        Err(format!("the FHIR model rejects the result: {issues:?}"))
    }
}

/// One stored problem as a `Condition` for `patient` (the record the caller asked about: a problem merged in from
/// another record is reported under the surviving one). `all` is the list the reader is given, to find its cause on.
///
/// Returns `Ok(None)` for a problem entered in error.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn to_fhir(
    stored: &Stored<ProblemRecord>,
    patient: &str,
    all: &[Stored<ProblemRecord>],
) -> Result<Option<Resource>, String> {
    let p = &stored.record;
    let clinical = match p.status {
        Status::Active => "active",
        Status::Remission => "remission",
        Status::Inactive => "inactive",
        Status::Resolved => "resolved",
        Status::EnteredInError => return Ok(None),
    };
    let mut out = json!({
        "resourceType": "Condition",
        "id": stored.id,
        // When this version was written, not when the problem was first recorded, which is what `recordedDate` means.
        "meta": { "versionId": stored.version.to_string(), "lastUpdated": stored.recorded_at },
        "clinicalStatus": concept(CLINICAL_STATUS, clinical),
        "verificationStatus": concept(VERIFICATION_STATUS, certainty(p.certainty)),
        "category": [concept(CATEGORY, "problem-list-item")],
        "code": { "text": p.title },
        "subject": { "reference": format!("Patient/{patient}") },
    });
    if let Some(s) = p.severity {
        crate::json::set(&mut out, "severity", json!({ "text": severity(s) }));
    }
    if let Some(site) = &p.body_site {
        crate::json::set(&mut out, "bodySite", json!([{ "text": site }]));
    }
    if let Some(day) = &p.onset {
        crate::json::set(&mut out, "onsetDateTime", json!(day));
    }
    if let Some(day) = &p.abated {
        crate::json::set(&mut out, "abatementDateTime", json!(day));
    }
    let mut notes = Vec::new();
    if p.certainty == Certainty::Refuted {
        notes.push(RULED_OUT);
    }
    if let Some(named) = &p.due_to {
        let cause = all.iter().find(|s| {
            s.id.eq_ignore_ascii_case(named) && s.record.status != Status::EnteredInError
        });
        if let Some(cause) = cause {
            crate::json::set(
                &mut out,
                "extension",
                json!([{ "url": DUE_TO, "valueReference": { "reference": format!("Condition/{}", cause.id) } }]),
            );
            if cause.record.certainty == Certainty::Refuted {
                notes.push(CAUSE_RULED_OUT);
            }
        } else {
            notes.push(CAUSE_NOT_SHOWN);
        }
    }
    if p.coding.is_some() {
        notes.push(UNVERIFIED_CODE);
    }
    if !notes.is_empty() {
        let notes: Vec<Value> = notes.into_iter().map(|t| json!({ "text": t })).collect();
        crate::json::set(&mut out, "note", Value::Array(notes));
    }
    parse(out).map(Some)
}

/// One problem that was entered in error, for a receiver that asks for those (AG-3): that this id is withdrawn, at which
/// version and when, and nothing else. The title is left out, because a reader that ignores `verificationStatus` would
/// show it as a diagnosis. There is no `clinicalStatus`: R4 forbids one here (`con-5`).
///
/// Returns `Ok(None)` for a problem that stands.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn retracted_to_fhir(
    stored: &Stored<ProblemRecord>,
    patient: &str,
) -> Result<Option<Resource>, String> {
    if stored.record.status != Status::EnteredInError {
        return Ok(None);
    }
    parse(json!({
        "resourceType": "Condition",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string(), "lastUpdated": stored.recorded_at },
        "verificationStatus": concept(VERIFICATION_STATUS, "entered-in-error"),
        "subject": { "reference": format!("Patient/{patient}") },
    }))
    .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coding::Coding;

    const PATIENT: &str = "11111111-1111-4111-8111-111111111111";
    const CAUSE: &str = "AAAAAAAA-0000-4000-8000-000000000001";

    fn problem(id: &str, certainty: Certainty, status: Status) -> Stored<ProblemRecord> {
        Stored {
            id: id.into(),
            patient_id: "22222222-2222-4222-8222-222222222222".into(),
            version: 3,
            author: "SECRETauthor".into(),
            recorded_at: "2026-12-18T09:00:00.000000Z".into(),
            reason: Some("SECRETreason".into()),
            labels: vec!["V".into()],
            record: ProblemRecord {
                title: "angina".into(),
                coding: None,
                certainty,
                status,
                severity: None,
                body_site: None,
                onset: None,
                abated: None,
                due_to: None,
            },
        }
    }

    fn sent(stored: &Stored<ProblemRecord>, all: &[Stored<ProblemRecord>]) -> Value {
        json!(to_fhir(stored, PATIENT, all).unwrap().expect("it stands"))
    }

    fn notes(v: &Value) -> Vec<&str> {
        v["note"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["text"].as_str())
            .collect()
    }

    #[test]
    fn how_sure_and_whether_current_both_go_out_for_every_pair_and_stay_apart() {
        for c in Certainty::ALL {
            for s in Status::ALL {
                let stored = problem("p1", c, s);
                let Some(r) = to_fhir(&stored, PATIENT, &[]).unwrap() else {
                    assert_eq!(s, Status::EnteredInError);
                    continue;
                };
                let v = json!(r);
                // FHIR's words are the stored ones.
                let sure = &v["verificationStatus"]["coding"][0];
                assert_eq!(sure["code"], json!(c), "{c:?} {s:?}");
                assert_eq!(sure["system"], VERIFICATION_STATUS);
                assert_eq!(v["clinicalStatus"]["coding"][0]["code"], s.as_str());
                assert_eq!(v["subject"]["reference"], format!("Patient/{PATIENT}"));
                assert_eq!(v["code"], json!({ "text": "angina" }));
                assert_eq!(notes(&v).contains(&RULED_OUT), c == Certainty::Refuted);
            }
        }
    }

    #[test]
    fn what_was_not_stated_is_left_out_and_what_was_goes_out_as_written() {
        let bare = sent(&problem("p1", Certainty::Confirmed, Status::Active), &[]);
        for key in [
            "severity",
            "bodySite",
            "onsetDateTime",
            "abatementDateTime",
            "extension",
            "note",
            "recordedDate",
        ] {
            assert!(bare.get(key).is_none(), "{key}: {bare}");
        }
        let mut full = problem("p1", Certainty::Confirmed, Status::Resolved);
        full.record.severity = Some(Severity::Severe);
        full.record.body_site = Some("left knee".into());
        full.record.onset = Some("2019".into());
        full.record.abated = Some("2020-05".into());
        let v = sent(&full, &[]);
        assert_eq!(v["severity"], json!({ "text": "severe" }));
        assert_eq!(v["bodySite"], json!([{ "text": "left knee" }]));
        assert_eq!(v["onsetDateTime"], "2019");
        assert_eq!(v["abatementDateTime"], "2020-05");
        for secret in ["SECRET", "\"V\""] {
            assert!(!v.to_string().contains(secret), "{secret}: {v}");
        }
    }

    #[test]
    fn a_recorded_code_is_withheld_and_the_reader_is_told() {
        let mut stored = problem("p1", Certainty::Confirmed, Status::Active);
        stored.record.coding = Some(Coding {
            system: "http://snomed.info/sct".into(),
            code: "194828000".into(),
        });
        let v = sent(&stored, &[]);
        assert!(!v.to_string().contains("194828000"), "{v}");
        assert_eq!(notes(&v), [UNVERIFIED_CODE]);
    }

    #[test]
    fn a_cause_is_pointed_at_only_when_it_is_on_the_list_the_reader_is_given() {
        let mut effect = problem("p2", Certainty::Confirmed, Status::Active);
        effect.record.due_to = Some(CAUSE.to_ascii_lowercase());
        let with = |c, s| sent(&effect, &[problem(CAUSE, c, s), effect.clone()]);

        let v = with(Certainty::Confirmed, Status::Active);
        assert_eq!(v["extension"][0]["url"], DUE_TO);
        assert_eq!(
            v["extension"][0]["valueReference"]["reference"],
            format!("Condition/{CAUSE}")
        );
        assert!(notes(&v).is_empty());
        assert_eq!(
            notes(&with(Certainty::Refuted, Status::Inactive)),
            [CAUSE_RULED_OUT]
        );

        // Not on the list, or not exported: nothing points at it, and the reader is told that there is one.
        for v in [
            sent(&effect, &[effect.clone()]),
            with(Certainty::Confirmed, Status::EnteredInError),
        ] {
            assert!(v.get("extension").is_none(), "{v}");
            assert_eq!(notes(&v), [CAUSE_NOT_SHOWN]);
            assert!(
                !v.to_string()
                    .to_ascii_lowercase()
                    .contains(&CAUSE.to_ascii_lowercase()),
                "{v}"
            );
        }
    }

    #[test]
    fn one_entered_in_error_is_sent_only_when_asked_for_and_says_only_that_it_is_withdrawn() {
        let mistake = problem("p1", Certainty::Confirmed, Status::EnteredInError);
        assert!(to_fhir(&mistake, PATIENT, &[]).unwrap().is_none());
        let v = json!(
            retracted_to_fhir(&mistake, PATIENT)
                .unwrap()
                .expect("withdrawn")
        );
        assert_eq!(
            v["verificationStatus"]["coding"][0]["code"],
            "entered-in-error"
        );
        assert_eq!(v["meta"]["versionId"], "3");
        for key in ["clinicalStatus", "code", "note"] {
            assert!(v.get(key).is_none(), "{key}: {v}");
        }
        for status in Status::ALL
            .into_iter()
            .filter(|s| *s != Status::EnteredInError)
        {
            let stands = problem("p1", Certainty::Refuted, status);
            assert!(retracted_to_fhir(&stands, PATIENT).unwrap().is_none());
        }
    }
}

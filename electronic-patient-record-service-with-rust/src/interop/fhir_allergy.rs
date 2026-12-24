//! The service's allergy records as FHIR R4 `AllergyIntolerance` (crate `fhir`, R4 model).
//!
//! One direction only: a stored allergy goes out as FHIR. Nothing reads FHIR in, because an
//! incoming resource would have to be fitted to a record that cannot hold most of its elements.
//!
//! What is *not* said is as deliberate as what is. The service records neither whether an
//! allergy is confirmed nor whether it is an allergy or an intolerance, so `verificationStatus`
//! and `type` are left out rather than guessed. A criticality nobody stated is left out, never
//! `low`. An allergy entered in error is not exported with the rest: it never happened. A receiver that took it before
//! can ask for those alone, and is told only that they are withdrawn ([`retracted_to_fhir`]). **A recorded code is withheld**: its
//! shape is checked and its meaning is not, so it goes out as a note that says so and never as a `coding` (AG-3). A
//! receiver that indexes only codes then finds none, which the note cannot help (OQ-AG3).
//!
//! "No known allergies" is exported as the SNOMED CT concept `716186003`, and only while the
//! summary says it still holds ([`crate::allergies::Summary::NoKnown`]).

use crate::allergies::{AllergyRecord, Category, Criticality, Status, StoredAllergy};
use fhir::r4::resources::Resource;
use fhir::r4::validate::Validate;
use serde_json::{Value, json};

/// SNOMED CT: |No known allergy|.
pub const NO_KNOWN_ALLERGY: &str = "716186003";

/// What a reader of the export is told when a code was recorded and is withheld (AG-3).
pub const UNVERIFIED_CODE: &str = "A code was recorded with this allergy. It has not been checked against the words and is not exported.";

const CLINICAL_STATUS: &str = "http://terminology.hl7.org/CodeSystem/allergyintolerance-clinical";
const VERIFICATION_STATUS: &str =
    "http://terminology.hl7.org/CodeSystem/allergyintolerance-verification";

/// The FHIR category code for an allergy category.
fn category(c: Category) -> &'static str {
    match c {
        Category::Food => "food",
        Category::Medication => "medication",
        Category::Environment => "environment",
        Category::Biologic => "biologic",
    }
}

/// The FHIR criticality code. A criticality that was not stated is left out elsewhere, never defaulted to low.
fn criticality(c: Criticality) -> &'static str {
    match c {
        Criticality::Low => "low",
        Criticality::High => "high",
        Criticality::UnableToAssess => "unable-to-assess",
    }
}

/// A `CodeableConcept` holding one coding in `system` with `code`.
fn status_coding(system: &str, code: &str) -> Value {
    json!({ "coding": [{ "system": system, "code": code }] })
}

/// Read a built JSON value back as a FHIR `AllergyIntolerance` and run the model's own validation, so a resource the model
/// rejects is never returned.
///
/// # Errors
///
/// The parse error or the validation issues, as text.
fn parse(json: Value) -> Result<Resource, String> {
    let resource: Resource = serde_json::from_value(json).map_err(|e| e.to_string())?;
    let issues = resource.validate();
    if issues.is_empty() {
        Ok(resource)
    } else {
        Err(format!("the FHIR model rejects the result: {issues:?}"))
    }
}

/// One stored allergy as an `AllergyIntolerance` for `patient` (the record the caller asked
/// about: an allergy merged in from another record is reported under the surviving one).
///
/// Returns `Ok(None)` for an allergy entered in error.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn to_fhir(
    stored: &StoredAllergy,
    patient: &str,
    notices: &[crate::amendment::Notice],
) -> Result<Option<Resource>, String> {
    let a: &AllergyRecord = &stored.allergy;
    let clinical = match a.status {
        Status::Active => "active",
        Status::Inactive => "inactive",
        Status::EnteredInError => return Ok(None),
    };
    // The words only. A code is checked for its shape and never against the words, and a system that indexes it would
    // act on it: so it is withheld from every export until a pinned terminology can say what it means (AG-3, RC-7).
    let code = json!({ "text": a.substance });
    let mut out = json!({
        "resourceType": "AllergyIntolerance",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "clinicalStatus": status_coding(CLINICAL_STATUS, clinical),
        "code": code,
        "patient": { "reference": format!("Patient/{patient}") },
        "recordedDate": stored.recorded_at,
    });
    if let Some(c) = a.category {
        crate::json::set(&mut out, "category", json!([category(c)]));
    }
    if let Some(c) = a.criticality {
        crate::json::set(&mut out, "criticality", json!(criticality(c)));
    }
    if let Some(onset) = &a.onset {
        crate::json::set(&mut out, "onsetDateTime", json!(onset));
    }
    if let Some(reaction) = &a.reaction {
        crate::json::set(
            &mut out,
            "reaction",
            json!([{ "manifestation": [{ "text": reaction }] }]),
        );
    }
    // A reader of the export is told the record is disputed, in the same words as a reader of the page.
    let mut notes: Vec<Value> = notices
        .iter()
        .map(crate::amendment::Notice::fhir_annotation)
        .collect();
    if a.coding.is_some() {
        notes.push(json!({ "text": UNVERIFIED_CODE }));
    }
    // `recordedDate` is when it was typed: an entry made later also says when it was found (CA-9, H-103).
    if let Some(late) = &a.late_entry {
        notes.push(json!({ "text": late.describe() }));
        crate::json::set(&mut out, "extension", json!([late.fhir_extension()]));
    }
    if !notes.is_empty() {
        crate::json::set(&mut out, "note", Value::Array(notes));
    }
    parse(out).map(Some)
}

/// One allergy that was entered in error, for a receiver that asks for those (AG-3): that this id is withdrawn, at which
/// version and when, and nothing else. The substance and the reaction are left out, because a reader that ignores
/// `verificationStatus` would show them as an allergy; a receiver that has the original knows it by its id. There is no
/// `clinicalStatus`: R4 forbids one here (`ait-2`).
///
/// Returns `Ok(None)` for an allergy that stands.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn retracted_to_fhir(
    stored: &StoredAllergy,
    patient: &str,
) -> Result<Option<Resource>, String> {
    if stored.allergy.status != Status::EnteredInError {
        return Ok(None);
    }
    parse(json!({
        "resourceType": "AllergyIntolerance",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "verificationStatus": status_coding(VERIFICATION_STATUS, "entered-in-error"),
        "patient": { "reference": format!("Patient/{patient}") },
        "recordedDate": stored.recorded_at,
    }))
    .map(Some)
}

/// How the id of the statement "no known allergies" starts; the patient's id follows.
pub const NO_KNOWN_ALLERGIES_ID: &str = "no-known-allergies-";

/// The statement "no known allergies" as an `AllergyIntolerance`, with its own version. Call it only while the summary
/// is `NoKnown`: a withdrawn or outdated statement must not be exported.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn no_known_allergies(
    patient: &str,
    asserted_at: &str,
    version: i32,
) -> Result<Resource, String> {
    parse(json!({
        "resourceType": "AllergyIntolerance",
        "id": format!("{NO_KNOWN_ALLERGIES_ID}{patient}"),
        "meta": { "versionId": version.to_string() },
        "clinicalStatus": status_coding(CLINICAL_STATUS, "active"),
        "verificationStatus": status_coding(VERIFICATION_STATUS, "confirmed"),
        "code": {
            "coding": [{
                "system": crate::interop::terminology::SNOMED_SYSTEM,
                "code": NO_KNOWN_ALLERGY,
                "display": "No known allergy",
            }],
            "text": "No known allergies",
        },
        "patient": { "reference": format!("Patient/{patient}") },
        "recordedDate": asserted_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allergies::Coding;

    fn stored(status: Status) -> StoredAllergy {
        StoredAllergy {
            id: "22222222-2222-4222-8222-222222222222".into(),
            patient_id: "11111111-1111-4111-8111-111111111111".into(),
            version: 2,
            author: "someone".into(),
            recorded_at: "2026-10-21T09:30:00.123456Z".into(),
            allergy: AllergyRecord {
                substance: "Penicillin".into(),
                coding: None,
                category: Some(Category::Medication),
                criticality: Some(Criticality::High),
                reaction: Some("Hives".into()),
                onset: Some("2019-04".into()),
                status,
                late_entry: None,
            },
        }
    }

    fn json_of(r: &Resource) -> Value {
        serde_json::to_value(r).unwrap()
    }

    #[test]
    fn an_active_allergy_carries_what_was_recorded() {
        let r = to_fhir(&stored(Status::Active), "P1", &[])
            .unwrap()
            .unwrap();
        let j = json_of(&r);
        assert_eq!(j["resourceType"], "AllergyIntolerance");
        assert_eq!(j["meta"]["versionId"], "2");
        assert_eq!(j["clinicalStatus"]["coding"][0]["code"], "active");
        assert_eq!(j["criticality"], "high");
        assert_eq!(j["category"][0], "medication");
        assert_eq!(j["code"]["text"], "Penicillin");
        assert!(j["code"].get("coding").is_none() && j.get("note").is_none());
        assert_eq!(j["patient"]["reference"], "Patient/P1");
        assert_eq!(j["onsetDateTime"], "2019-04");
        assert_eq!(j["reaction"][0]["manifestation"][0]["text"], "Hives");
    }

    /// The audit's negative case (AG-3), kept on purpose: the words say penicillin and the code says myocardial
    /// infarction. The shape check passes it, so the export must not.
    #[tokio::test]
    async fn a_code_that_means_something_else_never_leaves_beside_the_words() {
        use crate::terminology::{FIXTURE_VERSION, Fixture, SNOMED, TerminologyService};
        let mut s = stored(Status::Active);
        s.allergy.coding = Some(Coding {
            system: SNOMED.into(),
            code: "22298006".into(),
        });
        assert!(
            crate::allergies::validate(&s.allergy).is_empty(),
            "the input check is of shape only"
        );
        let meant = Fixture
            .validate_code(
                SNOMED,
                Some(FIXTURE_VERSION),
                "22298006",
                Some(&s.allergy.substance),
            )
            .await
            .unwrap();
        assert!(!meant.result, "a terminology that holds it says so");
        let j = json_of(&to_fhir(&s, "P1", &[]).unwrap().unwrap());
        assert_eq!(j["code"]["text"], "Penicillin", "the reporter's words stay");
        assert!(!j.to_string().contains("22298006"), "{j}");
        assert_eq!(j["note"][0]["text"], UNVERIFIED_CODE);
        // A note about a dispute is kept beside it.
        let j = json_of(
            &to_fhir(&s, "P1", &[crate::amendment::Notice::Pending])
                .unwrap()
                .unwrap(),
        );
        assert_eq!(j["note"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn what_was_not_recorded_is_not_invented() {
        let mut s = stored(Status::Active);
        s.allergy.criticality = None;
        s.allergy.category = None;
        s.allergy.coding = None;
        s.allergy.reaction = None;
        s.allergy.onset = None;
        let j = json_of(&to_fhir(&s, "P1", &[]).unwrap().unwrap());
        for absent in [
            "criticality",
            "category",
            "reaction",
            "onsetDateTime",
            // The service records neither of these, so it must not state them.
            "verificationStatus",
            "type",
        ] {
            assert!(j.get(absent).is_none(), "{absent} must be absent: {j}");
        }
        assert!(j["code"].get("coding").is_none());
    }

    #[test]
    fn an_unassessed_criticality_is_not_low() {
        let mut s = stored(Status::Active);
        s.allergy.criticality = Some(Criticality::UnableToAssess);
        let j = json_of(&to_fhir(&s, "P1", &[]).unwrap().unwrap());
        assert_eq!(j["criticality"], "unable-to-assess");
    }

    #[test]
    fn an_ended_allergy_is_inactive_and_one_entered_in_error_is_not_exported() {
        let j = json_of(
            &to_fhir(&stored(Status::Inactive), "P1", &[])
                .unwrap()
                .unwrap(),
        );
        assert_eq!(j["clinicalStatus"]["coding"][0]["code"], "inactive");
        assert!(
            to_fhir(&stored(Status::EnteredInError), "P1", &[])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_retracted_allergy_says_only_that_it_is_withdrawn() {
        for standing in [Status::Active, Status::Inactive] {
            assert!(
                retracted_to_fhir(&stored(standing), "P1")
                    .unwrap()
                    .is_none()
            );
        }
        let j = json_of(
            &retracted_to_fhir(&stored(Status::EnteredInError), "P1")
                .unwrap()
                .unwrap(),
        );
        assert_eq!(
            j["verificationStatus"]["coding"][0]["code"],
            "entered-in-error"
        );
        assert_eq!(j["meta"]["versionId"], "2");
        assert_eq!(j["patient"]["reference"], "Patient/P1");
        let keys: Vec<&str> = j.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(
            keys.len(),
            6,
            "nothing a careless reader could show: {keys:?}"
        );
        for words in ["Penicillin", "Hives", "clinicalStatus", "high"] {
            assert!(!j.to_string().contains(words), "{words}: {j}");
        }
    }

    #[test]
    fn the_none_known_statement_is_a_confirmed_snomed_concept() {
        let j = json_of(&no_known_allergies("P1", "2026-10-21T09:30:00Z", 3).unwrap());
        assert_eq!(j["code"]["coding"][0]["code"], NO_KNOWN_ALLERGY);
        assert_eq!(j["verificationStatus"]["coding"][0]["code"], "confirmed");
        // The concept id the export uses is itself a valid SCTID naming a concept.
        assert_eq!(
            crate::interop::terminology::validate_coding(
                crate::interop::terminology::SNOMED_SYSTEM,
                NO_KNOWN_ALLERGY
            ),
            Ok(())
        );
    }

    #[test]
    fn an_allergy_entered_later_says_when_it_was_found_apart_from_when_it_was_typed() {
        use crate::late_entry::{LATE_ENTRY_URL, LateEntry, LateSource};
        let mut s = stored(Status::Active);
        let plain = json_of(&to_fhir(&s, "P1", &[]).unwrap().unwrap());
        assert!(plain.get("extension").is_none() && plain.get("note").is_none());
        s.allergy.late_entry = Some(LateEntry {
            occurred_at: "2026-10-20T22:15:00.000000Z".into(),
            source: LateSource::Downtime,
        });
        let j = json_of(&to_fhir(&s, "P1", &[]).unwrap().unwrap());
        assert_eq!(j["recordedDate"], plain["recordedDate"]);
        assert_eq!(j["onsetDateTime"], plain["onsetDateTime"]);
        assert_eq!(j["extension"][0]["url"], LATE_ENTRY_URL);
        assert_eq!(
            j["extension"][0]["extension"],
            json!([
                { "url": "occurredAt", "valueDateTime": "2026-10-20T22:15:00.000000Z" },
                { "url": "source", "valueCode": "downtime" },
            ])
        );
        let said = j["note"][0]["text"].as_str().unwrap();
        assert!(
            said.contains("2026-10-20T22:15:00") && said.contains("downtime"),
            "{said}"
        );
    }

    #[test]
    fn a_disputed_allergy_carries_the_notice_as_a_note() {
        use crate::amendment::Notice;
        let r = to_fhir(
            &stored(Status::Active),
            "P1",
            &[Notice::Amended { version: 4 }],
        )
        .unwrap()
        .unwrap();
        let j = json_of(&r);
        assert!(j["note"][0]["text"].as_str().unwrap().contains("version 4"));
        let r = to_fhir(&stored(Status::Active), "P1", &[])
            .unwrap()
            .unwrap();
        assert!(json_of(&r).get("note").is_none());
    }
}

//! The service's observations (vital signs) as FHIR R4 `Observation` (crate `fhir`, R4 model).
//!
//! One direction only, like the allergy mapping. An observation entered in error is not exported with the rest:
//! it never happened; a receiver that took it before can ask for those alone ([`retracted_to_fhir`]). A missing value is `dataAbsentReason`, never a quantity of zero. The flag is
//! the one computed when read ([`crate::observations::flag`]) and goes out as `interpretation`;
//! no flag, no `interpretation`. The critical range has no element in `Observation`, so it is not
//! exported (its effect survives as the `LL`/`HH` interpretation). A reassessment goes out with the score it follows
//! (PN-8), but not with the time of the intervention between them, which has no element either.
//!
//! Systolic and diastolic pressure stay two observations, as stored; they are not folded into a
//! FHIR blood-pressure panel.

use crate::observations::{AbsentReason, Flag, Range, is_score};
use crate::observations_store::{Status, StoredObservation};
use fhir::r4::resources::Resource;
use fhir::r4::validate::Validate;
use serde_json::{Value, json};

const LOINC: &str = "http://loinc.org";
const UCUM: &str = "http://unitsofmeasure.org";
const CATEGORY: &str = "http://terminology.hl7.org/CodeSystem/observation-category";
const INTERPRETATION: &str = "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation";
/// "This observation follows the target observation" (FHIR R4 4.0.1).
const SEQUEL_TO: &str = "http://hl7.org/fhir/StructureDefinition/observation-sequelTo";
const ABSENT: &str = "http://terminology.hl7.org/CodeSystem/data-absent-reason";

/// The FHIR `data-absent-reason` code for why a value is missing, and words when the code alone does not say it
/// (`spec/pain`, section 3). Absence is stated with a reason, never as zero.
fn absent_code(r: AbsentReason) -> (&'static str, Option<&'static str>) {
    match r {
        AbsentReason::NotDone => ("not-performed", None),
        AbsentReason::Declined => ("asked-declined", None),
        AbsentReason::Failed => ("error", None),
        AbsentReason::Unknown => ("unknown", None),
        AbsentReason::NotAsked => ("not-asked", None),
        AbsentReason::UnableToSelfReport => ("not-performed", Some("unable to self-report")),
        AbsentReason::Asleep => ("not-performed", Some("asleep")),
    }
}

/// A score as a FHIR integer. One that is not a whole number is refused, never rounded.
fn whole(value: f64) -> Result<Value, String> {
    if value.fract().abs() > 0.0_f64 {
        return Err(format!("a score of {value} is not a whole number"));
    }
    let n: i64 = format!("{value:.0}")
        .parse()
        .map_err(|_| format!("a score of {value} is not a whole number"))?;
    Ok(json!(n))
}

/// The FHIR interpretation code and its display text for a computed flag (`LL`, `L`, `N`, `H`, `HH`).
fn interpretation(f: Flag) -> (&'static str, &'static str) {
    match f {
        Flag::CriticalLow => ("LL", "Critically low"),
        Flag::Low => ("L", "Low"),
        Flag::Normal => ("N", "Normal"),
        Flag::High => ("H", "High"),
        Flag::CriticalHigh => ("HH", "Critically high"),
    }
}

/// A UCUM quantity: the value with its unit as both the display and the code.
fn quantity(value: f64, unit: &str) -> Value {
    json!({ "value": value, "unit": unit, "system": UCUM, "code": unit })
}

/// The reference range as FHIR low and high quantities, or `None` when there is no unit, because a bound without a unit
/// would be a bare number.
fn reference_range(r: &Range, unit: Option<&str>) -> Option<Value> {
    // A bound without a unit would be a bare number; leave the range out instead.
    let unit = unit?;
    let mut out = json!({});
    if let Some(l) = r.low {
        crate::json::set(&mut out, "low", quantity(l, unit));
    }
    if let Some(h) = r.high {
        crate::json::set(&mut out, "high", quantity(h, unit));
    }
    (r.low.is_some() || r.high.is_some()).then_some(out)
}

/// Read a built JSON value back as a FHIR `Observation` and run the model's own validation, so a resource the model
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

/// One observation that was entered in error, for a receiver that asks for those (AG-3): that this id is withdrawn, at
/// which version and when. No value, time or flag. R4 requires a `code`, so it says in words what this is: with the LOINC
/// code it would have to meet the vital signs profile, and so state a time and a value, or why there is none.
///
/// Returns `Ok(None)` for an observation that stands.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn retracted_to_fhir(
    stored: &StoredObservation,
    patient: &str,
) -> Result<Option<Resource>, String> {
    if stored.record.status != Status::EnteredInError {
        return Ok(None);
    }
    parse(json!({
        "resourceType": "Observation",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": "entered-in-error",
        "code": { "text": "Entered in error" },
        "subject": { "reference": format!("Patient/{patient}") },
        "issued": stored.recorded_at,
    }))
    .map(Some)
}

/// One stored observation as an `Observation` for `patient` (the record the caller asked about: an
/// observation merged in from another record is reported under the surviving one).
///
/// Returns `Ok(None)` for an observation entered in error.
///
/// # Errors
///
/// A message when the typed model refuses the result.
pub fn to_fhir(
    stored: &StoredObservation,
    patient: &str,
    notices: &[crate::amendment::Notice],
) -> Result<Option<Resource>, String> {
    let r = &stored.record;
    if r.status == Status::EnteredInError {
        return Ok(None);
    }
    let mut out = json!({
        "resourceType": "Observation",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": "final",
        "category": [{ "coding": [{ "system": CATEGORY, "code": "vital-signs", "display": "Vital Signs" }] }],
        "code": { "coding": [{ "system": LOINC, "code": r.code }] },
        "subject": { "reference": format!("Patient/{patient}") },
        "effectiveDateTime": r.effective_at,
        "issued": stored.recorded_at,
    });
    match (r.value, r.unit.as_deref(), r.absent_reason) {
        (Some(v), Some(_), _) if is_score(&r.code) => {
            crate::json::set(&mut out, "valueInteger", whole(v)?);
        }
        (Some(v), Some(u), _) => crate::json::set(&mut out, "valueQuantity", quantity(v, u)),
        (_, _, Some(reason)) => {
            let (code, words) = absent_code(reason);
            let mut absent = json!({ "coding": [{ "system": ABSENT, "code": code }] });
            if let Some(words) = words {
                crate::json::set(&mut absent, "text", json!(words));
            }
            crate::json::set(&mut out, "dataAbsentReason", absent);
        }
        // Stored records always have one or the other; refuse rather than guess.
        _ => return Err("an observation has neither a value with a unit nor a reason".into()),
    }
    if let Some(f) = stored.flag {
        let (code, display) = interpretation(f);
        crate::json::set(
            &mut out,
            "interpretation",
            json!([{ "coding": [{ "system": INTERPRETATION, "code": code, "display": display }] }]),
        );
    }
    if let Some(range) = r
        .range
        .as_ref()
        .and_then(|x| reference_range(x, r.unit.as_deref()))
    {
        crate::json::set(&mut out, "referenceRange", json!([range]));
    }
    // Not `derivedFrom`, which says a value was worked out from another. When the intervention was has no element.
    if let Some(link) = &r.reassesses {
        crate::json::set(
            &mut out,
            "extension",
            json!([{ "url": SEQUEL_TO, "valueReference": { "reference": format!("Observation/{}", link.observation_id) } }]),
        );
    }
    // A reader of the export is told the record is disputed, in the same words as a reader of the page.
    if !notices.is_empty() {
        crate::json::set(
            &mut out,
            "note",
            notices
                .iter()
                .map(crate::amendment::Notice::fhir_annotation)
                .collect(),
        );
    }
    parse(out).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observations_store::ObservationRecord;

    fn stored() -> StoredObservation {
        StoredObservation {
            id: "33333333-3333-4333-8333-333333333333".into(),
            patient_id: "11111111-1111-4111-8111-111111111111".into(),
            version: 3,
            author: "someone".into(),
            recorded_at: "2026-10-26T09:31:00.123456Z".into(),
            site_zone: "Europe/London".into(),
            record: ObservationRecord {
                reassesses: None,
                code: "8867-4".into(),
                value: Some(130.0),
                unit: Some("/min".into()),
                absent_reason: None,
                range: Some(Range {
                    low: Some(60.0),
                    high: Some(100.0),
                }),
                critical: Some(Range {
                    low: Some(40.0),
                    high: Some(150.0),
                }),
                effective_at: "2026-10-26T09:30:00Z".into(),
                status: Status::Final,
            },
            flag: Some(Flag::High),
        }
    }

    fn json_of(s: &StoredObservation) -> Value {
        serde_json::to_value(to_fhir(s, "P1", &[]).unwrap().unwrap()).unwrap()
    }

    #[test]
    fn a_vital_sign_carries_value_unit_flag_and_range() {
        let j = json_of(&stored());
        assert_eq!(j["resourceType"], "Observation");
        assert_eq!(j["meta"]["versionId"], "3");
        assert_eq!(j["status"], "final");
        assert_eq!(j["category"][0]["coding"][0]["code"], "vital-signs");
        assert_eq!(j["code"]["coding"][0]["code"], "8867-4");
        assert_eq!(j["subject"]["reference"], "Patient/P1");
        assert_eq!(j["valueQuantity"]["value"], 130.0);
        assert_eq!(j["valueQuantity"]["code"], "/min");
        assert_eq!(j["interpretation"][0]["coding"][0]["code"], "H");
        assert_eq!(j["referenceRange"][0]["low"]["value"], 60.0);
        assert_eq!(j["referenceRange"][0]["high"]["value"], 100.0);
    }

    #[test]
    fn a_reassessment_names_the_score_it_follows_and_any_other_names_none() {
        let mut s = stored();
        assert!(json_of(&s).get("extension").is_none());
        s.record.reassesses = Some(crate::observations_store::Reassessment {
            observation_id: "44444444-4444-4444-8444-444444444444".into(),
            intervention_at: "2026-10-26T09:10:00Z".into(),
        });
        let j = json_of(&s);
        assert_eq!(
            j["extension"],
            json!([{
                "url": "http://hl7.org/fhir/StructureDefinition/observation-sequelTo",
                "valueReference": { "reference": "Observation/44444444-4444-4444-8444-444444444444" },
            }])
        );
        assert!(j.get("derivedFrom").is_none());
    }

    #[test]
    fn critical_flags_map_to_ll_and_hh_and_the_critical_range_is_not_exported() {
        let mut s = stored();
        s.flag = Some(Flag::CriticalHigh);
        let j = json_of(&s);
        assert_eq!(j["interpretation"][0]["coding"][0]["code"], "HH");
        s.flag = Some(Flag::CriticalLow);
        assert_eq!(json_of(&s)["interpretation"][0]["coding"][0]["code"], "LL");
        assert!(!j.to_string().contains("150"));
    }

    #[test]
    fn a_missing_value_is_a_reason_never_zero() {
        let mut s = stored();
        s.record.value = None;
        s.record.unit = None;
        s.record.absent_reason = Some(AbsentReason::Declined);
        s.record.range = None;
        s.flag = None;
        let j = json_of(&s);
        assert!(j.get("valueQuantity").is_none());
        assert_eq!(j["dataAbsentReason"]["coding"][0]["code"], "asked-declined");
        assert!(j.get("interpretation").is_none());
        assert!(j.get("referenceRange").is_none());
    }

    #[test]
    fn every_absent_reason_has_its_own_code_or_words() {
        let codes: Vec<_> = [
            AbsentReason::NotDone,
            AbsentReason::Declined,
            AbsentReason::Failed,
            AbsentReason::Unknown,
            AbsentReason::NotAsked,
            AbsentReason::UnableToSelfReport,
            AbsentReason::Asleep,
        ]
        .into_iter()
        .map(absent_code)
        .collect();
        assert_eq!(
            codes,
            [
                ("not-performed", None),
                ("asked-declined", None),
                ("error", None),
                ("unknown", None),
                ("not-asked", None),
                ("not-performed", Some("unable to self-report")),
                ("not-performed", Some("asleep")),
            ]
        );
    }

    #[test]
    fn a_pain_score_is_an_integer_under_its_scale_and_none_is_a_reason() {
        let mut s = stored();
        s.record.code = crate::observations::PAIN_NUMERIC.into();
        s.record.unit = Some("{score}".into());
        s.record.range = None;
        s.record.critical = None;
        s.flag = None;
        for (value, sent) in [(0.0, 0), (6.0, 6), (10.0, 10)] {
            s.record.value = Some(value);
            let j = json_of(&s);
            assert_eq!(j["code"]["coding"][0]["code"], "72514-3");
            assert_eq!(j["valueInteger"], sent);
            assert!(j.get("valueQuantity").is_none());
            assert!(j.get("interpretation").is_none());
        }
        s.record.value = Some(5.5);
        assert!(to_fhir(&s, "P1", &[]).is_err(), "never rounded");
        s.record.value = None;
        s.record.unit = None;
        s.record.absent_reason = Some(AbsentReason::Asleep);
        let j = json_of(&s);
        assert!(j.get("valueInteger").is_none() && j.get("valueQuantity").is_none());
        assert_eq!(j["dataAbsentReason"]["coding"][0]["code"], "not-performed");
        assert_eq!(j["dataAbsentReason"]["text"], "asleep");
    }

    #[test]
    fn no_flag_means_no_interpretation() {
        let mut s = stored();
        s.flag = None;
        assert!(json_of(&s).get("interpretation").is_none());
    }

    #[test]
    fn one_entered_in_error_is_not_exported() {
        let mut s = stored();
        s.record.status = Status::EnteredInError;
        assert!(to_fhir(&s, "P1", &[]).unwrap().is_none());
    }

    #[test]
    fn a_record_with_neither_value_nor_reason_is_refused() {
        let mut s = stored();
        s.record.value = None;
        s.record.unit = None;
        assert!(to_fhir(&s, "P1", &[]).is_err());
    }

    #[test]
    fn a_disputed_vital_sign_carries_the_notice_as_a_note_and_an_undisputed_one_carries_none() {
        use crate::amendment::{Ground, Notice};
        let none = serde_json::to_value(to_fhir(&stored(), "P1", &[]).unwrap().unwrap()).unwrap();
        assert!(none.get("note").is_none());
        let notices = [
            Notice::Pending,
            Notice::Refused {
                ground: Ground::AccurateAndComplete,
                disagreement: Some("I was not feverish.".into()),
            },
        ];
        let j = serde_json::to_value(to_fhir(&stored(), "P1", &notices).unwrap().unwrap()).unwrap();
        let notes = j["note"].as_array().unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(
            notes[0]["extension"][0]["url"],
            crate::amendment::AMENDMENT_NOTICE_URL
        );
        assert_eq!(
            notes[1]["extension"][0]["extension"][1]["valueCode"],
            "accurate-and-complete"
        );
        assert!(
            notes[0]["text"]
                .as_str()
                .unwrap()
                .contains("No decision has been recorded.")
        );
        assert!(
            notes[1]["text"]
                .as_str()
                .unwrap()
                .contains("I was not feverish.")
        );
    }
}

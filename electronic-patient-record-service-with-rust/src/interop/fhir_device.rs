//! The service's implants as FHIR R4 `Device` (crate `fhir`, R4 model), one direction only (OM-8).
//!
//! An implant in place is an `active` device, one removed `inactive`, one entered in error `entered-in-error`. The
//! device's words go out as its user-friendly name and the UDI as printed in `udiCarrier.carrierHRF`. MRI safety goes in
//! `safety` with this project's own code (no national code system's licence has been checked), and the conditions of a
//! conditional status as its text. R4 `Device` has no element for the body site or the days in and out (US Core carries
//! them on a `Procedure`), so they go out as a note. Where the facts are known from stays here, as an adjustment's reason
//! does: it says how we came to know, not what the device is.
//!
//! R5 (decided by the maintainer 2026-12-09) is written here too, not converted: R5 `Device` has no `patient`, names
//! the device in `name`, and its `udiCarrier` needs a parsed device identifier and issuer that a UDI as printed does not
//! give. So in R5 the device is a `Device` (`name`, the UDI as printed in `identifier` with the text "UDI as printed",
//! the same `safety` and note) and the patient link is a `DeviceAssociation` (`implanted`, `explanted` or
//! `entered-in-error`, with the days in and out as its `period`).

use crate::implant::MriSafety;
use crate::implants_store::{State, StoredImplant};
use fhir::r4::resources::Resource;
use fhir::r4::validate::Validate;
use serde_json::{Value, json};

/// This project's own code system for MRI safety (the ASTM F2503 terms).
pub const MRI_SYSTEM: &str = "urn:epr:mri-safety";

fn mri_display(m: MriSafety) -> &'static str {
    match m {
        MriSafety::Safe => "MR Safe",
        MriSafety::Conditional => "MR Conditional",
        MriSafety::Unsafe => "MR Unsafe",
        MriSafety::NotKnown => "MRI safety not known",
    }
}

/// The device's status, the same words in R4 and R5.
fn status(stored: &StoredImplant) -> &'static str {
    match (stored.state, stored.implant.in_place()) {
        (State::EnteredInError, _) => "entered-in-error",
        (State::Stands, true) => "active",
        (State::Stands, false) => "inactive",
    }
}

/// MRI safety as recorded, with the conditions of a conditional status as its text.
fn safety(stored: &StoredImplant) -> Value {
    let i = &stored.implant;
    let mut safety = json!({ "coding": [{ "system": MRI_SYSTEM, "code": i.mri.as_str(), "display": mri_display(i.mri) }] });
    if let Some(conditions) = &i.mri_conditions {
        crate::json::set(&mut safety, "text", json!(conditions));
    }
    safety
}

/// The site and the days in and out, as words.
fn note(stored: &StoredImplant) -> String {
    let i = &stored.implant;
    let went_in = match (&i.implanted_on, &i.implanted_on_not_known_because) {
        (Some(day), _) => format!("implanted {day}"),
        (None, Some(why)) => format!("day implanted not known: {why}"),
        (None, None) => "day implanted not recorded".to_string(),
    };
    let mut note = format!("Site: {}; {went_in}", i.site);
    if let Some(out) = &i.removed_on {
        note.push_str(&format!("; removed {out}"));
    }
    note
}

/// One implant as a `Device`, checked against the FHIR model.
///
/// # Errors
///
/// When the FHIR model refuses the result.
pub fn to_fhir(stored: &StoredImplant, patient: &str) -> Result<Value, String> {
    let i = &stored.implant;
    let mut out = json!({
        "resourceType": "Device",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": status(stored),
        "deviceName": [{ "name": i.device, "type": "user-friendly-name" }],
        "patient": { "reference": format!("Patient/{patient}") },
        "safety": [safety(stored)],
        "note": [{ "text": note(stored) }],
    });
    if let Some(udi) = &i.udi {
        crate::json::set(&mut out, "udiCarrier", json!([{ "carrierHRF": udi }]));
    }
    let resource: Resource = serde_json::from_value(out.clone()).map_err(|e| e.to_string())?;
    let issues = resource.validate();
    if issues.is_empty() {
        Ok(out)
    } else {
        Err(format!("the FHIR model rejects the result: {issues:?}"))
    }
}

/// The R5 code system for a device association's status.
pub const ASSOCIATION_STATUS: &str = "http://hl7.org/fhir/deviceassociation-status";

/// Check a resource against the R5 model.
fn r5_checked(value: Value) -> Result<Value, String> {
    use fhir::r5::validate::Validate;
    let resource: fhir::r5::resources::Resource =
        serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    let issues = resource.validate();
    if issues.is_empty() {
        Ok(value)
    } else {
        Err(format!("the FHIR R5 model rejects the result: {issues:?}"))
    }
}

/// One implant in R5: its `Device` and the `DeviceAssociation` that ties it to the patient. Each is checked against the
/// R5 model.
///
/// # Errors
///
/// When the FHIR model refuses either.
pub fn to_fhir_r5(stored: &StoredImplant, patient: &str) -> Result<(Value, Value), String> {
    let i = &stored.implant;
    let mut device = json!({
        "resourceType": "Device",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": status(stored),
        "name": [{ "value": i.device, "type": "user-friendly-name" }],
        "safety": [safety(stored)],
        "note": [{ "text": note(stored) }],
    });
    if let Some(udi) = &i.udi {
        crate::json::set(
            &mut device,
            "identifier",
            json!([{ "type": { "text": "UDI as printed" }, "value": udi }]),
        );
    }
    let association_status = match (stored.state, i.in_place()) {
        (State::EnteredInError, _) => "entered-in-error",
        (State::Stands, true) => "implanted",
        (State::Stands, false) => "explanted",
    };
    let mut association = json!({
        "resourceType": "DeviceAssociation",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": { "coding": [{ "system": ASSOCIATION_STATUS, "code": association_status }] },
        "device": { "reference": format!("Device/{}", stored.id) },
        "subject": { "reference": format!("Patient/{patient}") },
    });
    let mut period = serde_json::Map::new();
    if let Some(day) = &i.implanted_on {
        period.insert("start".into(), json!(day));
    }
    if let Some(day) = &i.removed_on {
        period.insert("end".into(), json!(day));
    }
    if !period.is_empty() {
        crate::json::set(&mut association, "period", Value::Object(period));
    }
    Ok((r5_checked(device)?, r5_checked(association)?))
}

/// `GET /fhir/R5/DeviceAssociation?patient=` as a search set: each association a match, its device included. With none
/// recorded, a warning in `Bundle.issues` that this does not mean the patient has none, never an empty "none".
/// `request` is the self link.
///
/// # Errors
///
/// When the FHIR model refuses a resource.
pub fn r5_bundle(patient: &str, all: &[StoredImplant], request: &str) -> Result<Value, String> {
    let mut entries = Vec::new();
    for stored in all {
        let (device, association) = to_fhir_r5(stored, patient)?;
        entries.push(json!({
            "fullUrl": crate::public_base::full_url(&format!("/fhir/R5/DeviceAssociation/{}", stored.id)),
            "resource": association,
            "search": { "mode": "match" },
        }));
        entries.push(json!({
            "fullUrl": crate::public_base::full_url(&format!("/fhir/R5/Device/{}", stored.id)),
            "resource": device,
            "search": { "mode": "include" },
        }));
    }
    let mut bundle = json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "link": [{ "relation": "self", "url": request }],
    });
    if entries.is_empty() {
        // R5 carries a warning about the search set itself in `issues`, not as an entry.
        crate::json::set(
            &mut bundle,
            "issues",
            json!({
                "resourceType": "OperationOutcome",
                "id": "none-recorded",
                "issue": [{
                    "severity": "warning",
                    "code": "incomplete",
                    "diagnostics": "No implant has been recorded here. This does not mean the patient has none.",
                }],
            }),
        );
    } else {
        crate::json::set(&mut bundle, "entry", Value::Array(entries));
    }
    r5_checked(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implant::Implant;

    fn stored(state: State, removed_on: Option<&str>, mri: MriSafety) -> StoredImplant {
        StoredImplant {
            id: "55555555-5555-4555-8555-555555555555".into(),
            patient_id: "11111111-1111-4111-8111-111111111111".into(),
            version: 2,
            author: "someone".into(),
            state,
            reason: None,
            implant: Implant {
                device: "dual-chamber pacemaker".into(),
                udi: Some("(01)00643169001763".into()),
                site: "left chest".into(),
                implanted_on: Some("2024-03-14".into()),
                implanted_on_not_known_because: None,
                removed_on: removed_on.map(str::to_string),
                mri,
                mri_conditions: (mri == MriSafety::Conditional).then(|| "1.5 T only".to_string()),
                source: "the implant card".into(),
            },
        }
    }

    #[test]
    fn an_implant_in_place_is_an_active_device_with_its_mri_safety() {
        let j = to_fhir(&stored(State::Stands, None, MriSafety::Conditional), "P1").unwrap();
        assert_eq!(j["resourceType"], "Device");
        assert_eq!(j["status"], "active");
        assert_eq!(j["deviceName"][0]["name"], "dual-chamber pacemaker");
        assert_eq!(j["udiCarrier"][0]["carrierHRF"], "(01)00643169001763");
        assert_eq!(j["patient"]["reference"], "Patient/P1");
        assert_eq!(j["safety"][0]["coding"][0]["code"], "conditional");
        assert_eq!(j["safety"][0]["text"], "1.5 T only");
        assert_eq!(
            j["note"][0]["text"],
            "Site: left chest; implanted 2024-03-14"
        );
        assert_eq!(j["meta"]["versionId"], "2");
    }

    #[test]
    fn removed_is_inactive_and_in_error_says_so() {
        let j = to_fhir(
            &stored(State::Stands, Some("2026-01-01"), MriSafety::Unsafe),
            "P1",
        )
        .unwrap();
        assert_eq!(j["status"], "inactive");
        assert!(
            j["note"][0]["text"]
                .as_str()
                .unwrap()
                .ends_with("removed 2026-01-01")
        );
        assert!(j["safety"][0].get("text").is_none());
        let j = to_fhir(&stored(State::EnteredInError, None, MriSafety::Safe), "P1").unwrap();
        assert_eq!(j["status"], "entered-in-error");
    }

    #[test]
    fn in_r5_the_patient_link_is_an_association_and_the_udi_an_identifier() {
        let (d, a) = to_fhir_r5(
            &stored(State::Stands, Some("2026-01-01"), MriSafety::Unsafe),
            "P1",
        )
        .unwrap();
        assert_eq!(d["resourceType"], "Device");
        assert!(d.get("patient").is_none());
        assert_eq!(d["name"][0]["value"], "dual-chamber pacemaker");
        assert_eq!(d["identifier"][0]["value"], "(01)00643169001763");
        assert_eq!(d["status"], "inactive");
        assert_eq!(d["safety"][0]["coding"][0]["code"], "unsafe");
        assert_eq!(a["resourceType"], "DeviceAssociation");
        assert_eq!(a["subject"]["reference"], "Patient/P1");
        assert_eq!(
            a["device"]["reference"],
            format!("Device/{}", "55555555-5555-4555-8555-555555555555")
        );
        assert_eq!(a["status"]["coding"][0]["code"], "explanted");
        assert_eq!(a["period"]["start"], "2024-03-14");
        assert_eq!(a["period"]["end"], "2026-01-01");
        let (_, a) = to_fhir_r5(&stored(State::Stands, None, MriSafety::Safe), "P1").unwrap();
        assert_eq!(a["status"]["coding"][0]["code"], "implanted");
        assert!(a["period"].get("end").is_none());
        let (d, a) =
            to_fhir_r5(&stored(State::EnteredInError, None, MriSafety::Safe), "P1").unwrap();
        assert_eq!(d["status"], "entered-in-error");
        assert_eq!(a["status"]["coding"][0]["code"], "entered-in-error");
    }

    #[test]
    fn an_r5_search_set_includes_each_device_and_never_says_none() {
        let b = r5_bundle(
            "P1",
            &[stored(State::Stands, None, MriSafety::Safe)],
            "/fhir/R5/x",
        )
        .unwrap();
        assert_eq!(
            b["entry"][0]["resource"]["resourceType"],
            "DeviceAssociation"
        );
        assert_eq!(b["entry"][0]["search"]["mode"], "match");
        assert_eq!(b["entry"][1]["resource"]["resourceType"], "Device");
        assert_eq!(b["entry"][1]["search"]["mode"], "include");
        assert_eq!(b["link"][0]["url"], "/fhir/R5/x");
        let b = r5_bundle("P1", &[], "/fhir/R5/x").unwrap();
        assert!(b.get("entry").is_none());
        assert_eq!(b["issues"]["resourceType"], "OperationOutcome");
        assert!(b.to_string().contains("does not mean the patient has none"));
    }

    #[test]
    fn where_it_is_known_from_stays_here() {
        let text = to_fhir(&stored(State::Stands, None, MriSafety::NotKnown), "P1")
            .unwrap()
            .to_string();
        assert!(!text.contains("implant card"), "{text}");
    }
}

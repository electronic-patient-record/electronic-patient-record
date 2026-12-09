//! The service's implants as FHIR R4 `Device` (crate `fhir`, R4 model), one direction only (OM-8).
//!
//! An implant in place is an `active` device, one removed `inactive`, one entered in error `entered-in-error`. The
//! device's words go out as its user-friendly name and the UDI as printed in `udiCarrier.carrierHRF`. MRI safety goes in
//! `safety` with this project's own code (no national code system's licence has been checked), and the conditions of a
//! conditional status as its text. R4 `Device` has no element for the body site or the days in and out (US Core carries
//! them on a `Procedure`), so they go out as a note. Where the facts are known from stays here, as an adjustment's reason
//! does: it says how we came to know, not what the device is.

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

/// One implant as a `Device`, checked against the FHIR model.
///
/// # Errors
///
/// When the FHIR model refuses the result.
pub fn to_fhir(stored: &StoredImplant, patient: &str) -> Result<Value, String> {
    let i = &stored.implant;
    let status = match (stored.state, i.in_place()) {
        (State::EnteredInError, _) => "entered-in-error",
        (State::Stands, true) => "active",
        (State::Stands, false) => "inactive",
    };
    let mut safety = json!({ "coding": [{ "system": MRI_SYSTEM, "code": i.mri.as_str(), "display": mri_display(i.mri) }] });
    if let Some(conditions) = &i.mri_conditions {
        crate::json::set(&mut safety, "text", json!(conditions));
    }
    let went_in = match (&i.implanted_on, &i.implanted_on_not_known_because) {
        (Some(day), _) => format!("implanted {day}"),
        (None, Some(why)) => format!("day implanted not known: {why}"),
        (None, None) => "day implanted not recorded".to_string(),
    };
    let mut note = format!("Site: {}; {went_in}", i.site);
    if let Some(out) = &i.removed_on {
        note.push_str(&format!("; removed {out}"));
    }
    let mut out = json!({
        "resourceType": "Device",
        "id": stored.id,
        "meta": { "versionId": stored.version.to_string() },
        "status": status,
        "deviceName": [{ "name": i.device, "type": "user-friendly-name" }],
        "patient": { "reference": format!("Patient/{patient}") },
        "safety": [safety],
        "note": [{ "text": note }],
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
    fn where_it_is_known_from_stays_here() {
        let text = to_fhir(&stored(State::Stands, None, MriSafety::NotKnown), "P1")
            .unwrap()
            .to_string();
        assert!(!text.contains("implant card"), "{text}");
    }
}

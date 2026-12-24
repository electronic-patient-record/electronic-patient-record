//! The official HL7 FHIR validator (`validator_cli.jar`, hapifhir/org.hl7.fhir.core) as a test oracle: every
//! resource kind the service writes is checked against the base R4 (4.0.1) rules. Ignored by default because
//! the jar is about 200 MB and needs Java:
//!
//! ```text
//! FHIR_VALIDATOR_JAR=$(sh ../scripts/fhir-validator.sh) cargo test --test fhir_validator -- --ignored
//! ```
//!
//! Run with `-tx n/a`: no terminology server is contacted, so structure, cardinality, types, required
//! bindings the jar carries, and invariants are checked, but a code is not looked up. UK Core and US Core
//! profile validation is a separate task (RC-2, tasks.md), as is the search-parameter oracle. An `AuditEvent`
//! that claims a BALP profile is also checked against that profile (PX-4).

use electronic_patient_record::allergies::{
    AllergyRecord, Category, Coding, Criticality, Status, StoredAllergy,
};
use electronic_patient_record::audit::AuditRow;
use electronic_patient_record::interop::{
    fhir_allergy, fhir_audit, fhir_condition, fhir_device, fhir_flag, fhir_observation,
    fhir_patient,
};
use electronic_patient_record::observations::{AbsentReason, Flag, Range};
use electronic_patient_record::observations_store::{
    ObservationRecord, Status as ObsStatus, StoredObservation,
};
use electronic_patient_record::patients_store::Stored;
use electronic_patient_record_matcher::{
    Address, AdministrativeSex, HumanName, Identifier, NATIONAL_NUMBER_SYSTEM, Patient, Telecom,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

const PATIENT: &str = "11111111-1111-4111-8111-111111111111";

fn patient() -> Stored {
    Stored {
        drill: false,
        id: PATIENT.into(),
        version: 3,
        author: "someone".into(),
        patient: Patient {
            death_date: None,
            temporary_identity: false,
            id: Some(PATIENT.into()),
            names: vec![HumanName {
                family: Some("Smith".into()),
                given: vec!["Ann".into(), "Marie".into()],
            }],
            birth_date: Some("1980-03".into()),
            sex: Some(AdministrativeSex::Female),
            identifiers: vec![Identifier {
                system: NATIONAL_NUMBER_SYSTEM.into(),
                value: "9434765919".into(),
            }],
            addresses: vec![Address {
                postal_code: Some("AB1 2CD".into()),
            }],
            telecom: vec![Telecom {
                system: "phone".into(),
                value: "01632 960001".into(),
            }],
        },
    }
}

fn observation(value: Option<f64>) -> StoredObservation {
    StoredObservation {
        id: "33333333-3333-4333-8333-333333333333".into(),
        patient_id: PATIENT.into(),
        version: 2,
        author: "someone".into(),
        recorded_at: "2026-10-26T09:31:00.123456Z".into(),
        site_zone: "Europe/London".into(),
        record: ObservationRecord {
            reassesses: None,
            code: "8867-4".into(),
            value,
            unit: value.map(|_| "/min".into()),
            absent_reason: value.is_none().then_some(AbsentReason::Declined),
            range: value.map(|_| Range {
                low: Some(60.0),
                high: Some(100.0),
            }),
            critical: None,
            effective_at: "2026-10-26T09:30:00Z".into(),
            status: ObsStatus::Final,
        },
        flag: value.map(|_| Flag::High),
    }
}

fn allergy(status: Status) -> StoredAllergy {
    StoredAllergy {
        id: "22222222-2222-4222-8222-222222222222".into(),
        patient_id: PATIENT.into(),
        version: 2,
        author: "someone".into(),
        recorded_at: "2026-10-21T09:30:00.123456Z".into(),
        allergy: AllergyRecord {
            substance: "Penicillin".into(),
            // A code is withheld from the export (AG-3); the note that says so is what the validator sees.
            coding: Some(Coding {
                system: "http://snomed.info/sct".into(),
                code: "764146007".into(),
            }),
            category: Some(Category::Medication),
            criticality: Some(Criticality::High),
            reaction: Some("Hives".into()),
            onset: Some("2019-04".into()),
            status,
            late_entry: None,
        },
    }
}

fn audit_row() -> AuditRow {
    AuditRow {
        id: 42,
        at: "2026-10-21T09:00:12.123456Z".into(),
        action: "R".into(),
        outcome: 0,
        agent: "607b683d-fd04-4a73-ba47-f4d05df3d046".into(),
        patient: Some(format!("Patient/{PATIENT}")),
        resource: Some("Patient".into()),
        purpose: Some("treatment".into()),
        break_glass: false,
        network_address: None,
        detail: None,
        digest: None,
        prev_digest: None,
    }
}

/// A problem as `/fhir/R4/Condition` serves it (EH-15), beside the cause it names.
fn condition(certainty: &str, status: &str) -> Value {
    let stored = |id: &str, record: Value| electronic_patient_record::entries_store::Stored {
        id: id.into(),
        patient_id: PATIENT.into(),
        version: 2,
        author: "someone".into(),
        recorded_at: "2026-12-18T09:00:00.000000Z".into(),
        reason: None,
        labels: Vec::new(),
        record: serde_json::from_value(record).unwrap(),
    };
    let cause = "66666666-6666-4666-8666-666666666666";
    let mut record = json!({
        "title": "chest pain", "certainty": certainty, "status": status, "severity": "moderate",
        "body_site": "chest", "onset": "2019", "due_to": cause,
        "coding": { "system": "http://snomed.info/sct", "code": "29857009" },
    });
    if status != "active" {
        record["abated"] = json!("2020-05");
    }
    let all = [
        stored(
            cause,
            json!({ "title": "angina", "certainty": "refuted", "status": "inactive" }),
        ),
        stored("77777777-7777-4777-8777-777777777777", record),
    ];
    let sent = if status == "entered-in-error" {
        fhir_condition::retracted_to_fhir(&all[1], PATIENT)
    } else {
        fhir_condition::to_fhir(&all[1], PATIENT, &all)
    };
    json!(sent.unwrap().unwrap())
}

/// An implant as `/fhir/R4/Device` serves it (OM-8): in place, removed, or entered in error.
fn device(
    state: electronic_patient_record::implants_store::State,
    removed_on: Option<&str>,
    mri: electronic_patient_record::implant::MriSafety,
) -> Value {
    fhir_device::to_fhir(
        &implant(
            "55555555-5555-4555-8555-555555555555",
            state,
            removed_on,
            mri,
        ),
        PATIENT,
    )
    .unwrap()
}

/// A stored implant, for R4 and R5 alike.
fn implant(
    id: &str,
    state: electronic_patient_record::implants_store::State,
    removed_on: Option<&str>,
    mri: electronic_patient_record::implant::MriSafety,
) -> electronic_patient_record::implants_store::StoredImplant {
    use electronic_patient_record::implant::{Implant, MriSafety};
    electronic_patient_record::implants_store::StoredImplant {
        id: id.into(),
        patient_id: PATIENT.into(),
        version: 1,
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

fn value<T: serde::Serialize>(r: &T) -> Value {
    serde_json::to_value(r).unwrap()
}

/// An entry written down after a downtime (CA-9).
fn late() -> electronic_patient_record::late_entry::LateEntry {
    electronic_patient_record::late_entry::LateEntry {
        occurred_at: "2026-10-20T22:15:00.000000Z".into(),
        source: electronic_patient_record::late_entry::LateSource::Downtime,
    }
}

/// A need, active or ended.
fn flag(status: electronic_patient_record::adjustments::Status) -> Value {
    fhir_flag::to_fhir(&need(status), PATIENT).unwrap()
}

fn need(
    status: electronic_patient_record::adjustments::Status,
) -> electronic_patient_record::adjustments_store::StoredAdjustment {
    electronic_patient_record::adjustments_store::StoredAdjustment {
        id: "44444444-4444-4444-8444-444444444444".into(),
        patient_id: PATIENT.into(),
        version: 2,
        author: "someone".into(),
        recorded_at: "2026-11-05T09:31:00.123456Z".into(),
        adjustment: electronic_patient_record::adjustments::Adjustment {
            code: "interpreter-spoken".into(),
            note: Some("Polish".into()),
            status,
            review_by: None,
            reason: "they asked".into(),
            late_entry: None,
        },
        category: "interpreting".into(),
        display: "Spoken language interpreter".into(),
        overdue: false,
    }
}

/// What the service writes, by name.
fn resources() -> Vec<(&'static str, Value)> {
    let p = value(&fhir_patient::to_fhir(&patient()).unwrap());
    let active = value(
        &fhir_allergy::to_fhir(&allergy(Status::Active), PATIENT, &[])
            .unwrap()
            .unwrap(),
    );
    let inactive = value(
        &fhir_allergy::to_fhir(&allergy(Status::Inactive), PATIENT, &[])
            .unwrap()
            .unwrap(),
    );
    let allergy_retracted = value(
        &fhir_allergy::retracted_to_fhir(&allergy(Status::EnteredInError), PATIENT)
            .unwrap()
            .unwrap(),
    );
    let mut mistaken = observation(Some(130.0));
    mistaken.record.status = ObsStatus::EnteredInError;
    let vital_retracted = value(
        &fhir_observation::retracted_to_fhir(&mistaken, PATIENT)
            .unwrap()
            .unwrap(),
    );
    let mut drill_record = patient();
    drill_record.drill = true;
    let drill = value(&fhir_patient::to_fhir(&drill_record).unwrap());
    let none =
        value(&fhir_allergy::no_known_allergies(PATIENT, "2026-10-21T09:30:00Z", 1).unwrap());
    let audit = value(&fhir_audit::to_fhir(&audit_row()).unwrap());
    let vital = value(
        &fhir_observation::to_fhir(&observation(Some(130.0)), PATIENT, &[])
            .unwrap()
            .unwrap(),
    );
    let declined = value(
        &fhir_observation::to_fhir(&observation(None), PATIENT, &[])
            .unwrap()
            .unwrap(),
    );
    // A pain score, one not given, and one taken after an intervention (PN-3, PN-8).
    let pain = |score: Option<f64>, follows: bool| {
        let mut o = observation(None);
        o.record.code = "72514-3".into();
        o.record.value = score;
        o.record.unit = score.map(|_| "{score}".into());
        o.record.absent_reason = score.is_none().then_some(AbsentReason::UnableToSelfReport);
        o.record.reassesses =
            follows.then(
                || electronic_patient_record::observations_store::Reassessment {
                    observation_id: "66666666-6666-4666-8666-666666666666".into(),
                    intervention_at: "2026-10-26T09:10:00Z".into(),
                },
            );
        value(
            &fhir_observation::to_fhir(&o, PATIENT, &[])
                .unwrap()
                .unwrap(),
        )
    };
    // A record under an amendment request carries the notice as a note.
    let disputed = [
        electronic_patient_record::amendment::Notice::Pending,
        electronic_patient_record::amendment::Notice::Refused {
            ground: electronic_patient_record::amendment::Ground::Other,
            disagreement: Some("I disagree.".into()),
        },
    ];
    let vital_disputed = value(
        &fhir_observation::to_fhir(&observation(Some(130.0)), PATIENT, &disputed)
            .unwrap()
            .unwrap(),
    );
    let allergy_disputed = value(
        &fhir_allergy::to_fhir(&allergy(Status::Active), PATIENT, &disputed)
            .unwrap()
            .unwrap(),
    );
    let mut found_earlier = allergy(Status::Active);
    found_earlier.allergy.late_entry = Some(late());
    let allergy_late = value(
        &fhir_allergy::to_fhir(&found_earlier, PATIENT, &[])
            .unwrap()
            .unwrap(),
    );
    let mut told_earlier = need(electronic_patient_record::adjustments::Status::Active);
    told_earlier.adjustment.late_entry = Some(late());
    let flag_late = fhir_flag::to_fhir(&told_earlier, PATIENT).unwrap();
    let bundle = json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": 1,
        "entry": [{ "fullUrl": format!("urn:uuid:{PATIENT}"), "resource": p.clone(), "search": { "mode": "match" } }],
    });
    // A page that more may follow: the next page as Bundle.link, and no total (`fhir.rs` `bundle`).
    let paged = json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "link": [{ "relation": "next", "url": "/fhir/R4/Patient?family=Smith&limit=20&cursor=AQAAAAAAAAAU" }],
        "entry": [{ "fullUrl": format!("urn:uuid:{PATIENT}"), "resource": p.clone(), "search": { "mode": "match" } }],
    });
    // A `$match` answer (ID-6): the search element the route sends, for both grades.
    let scored = |decision, score| electronic_patient_record_matcher::MatchResult {
        decision,
        score,
        ..electronic_patient_record_matcher::MatchingEngine::default()
            .compare(&patient().patient, &patient().patient)
    };
    let matched = json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": 2,
        "entry": [
            { "fullUrl": format!("urn:uuid:{PATIENT}"), "resource": p.clone(),
              "search": fhir_patient::match_search(&scored(electronic_patient_record_matcher::Decision::AutoLink, 0.97)) },
            { "fullUrl": "urn:uuid:22222222-2222-4222-8222-222222222222", "resource": p.clone(),
              "search": fhir_patient::match_search(&scored(electronic_patient_record_matcher::Decision::Review, 0.8)) },
        ],
    });
    vec![
        ("patient", p),
        ("patient-match", matched),
        ("patient-drill", drill),
        ("allergy-active", active),
        ("allergy-inactive", inactive),
        ("no-known-allergies", none),
        ("audit-event", audit),
        (
            "flag-active",
            flag(electronic_patient_record::adjustments::Status::Active),
        ),
        (
            "flag-ended",
            flag(electronic_patient_record::adjustments::Status::Ended),
        ),
        ("observation-vital", vital),
        ("observation-declined", declined),
        ("observation-pain", pain(Some(6.0), false)),
        ("observation-pain-not-given", pain(None, false)),
        ("observation-pain-reassessed", pain(Some(3.0), true)),
        ("observation-disputed", vital_disputed),
        ("allergy-disputed", allergy_disputed),
        ("allergy-retracted", allergy_retracted),
        ("allergy-late", allergy_late),
        (
            "condition-differential",
            condition("differential", "active"),
        ),
        ("condition-remission", condition("confirmed", "remission")),
        ("condition-refuted", condition("refuted", "inactive")),
        (
            "condition-retracted",
            condition("confirmed", "entered-in-error"),
        ),
        ("flag-late", flag_late),
        ("observation-retracted", vital_retracted),
        ("patient-searchset", bundle),
        ("patient-searchset-paged", paged),
        (
            "device-in-place",
            device(
                electronic_patient_record::implants_store::State::Stands,
                None,
                electronic_patient_record::implant::MriSafety::Conditional,
            ),
        ),
        (
            "device-removed",
            device(
                electronic_patient_record::implants_store::State::Stands,
                Some("2026-11-01"),
                electronic_patient_record::implant::MriSafety::NotKnown,
            ),
        ),
        (
            "device-entered-in-error",
            device(
                electronic_patient_record::implants_store::State::EnteredInError,
                None,
                electronic_patient_record::implant::MriSafety::Unsafe,
            ),
        ),
    ]
}

/// Keeps the validator's report for a release (OM-14): with `FHIR_VALIDATOR_REPORT_DIR` set, the text is written to
/// `<dir>/<name>.txt` for `scripts/conformance-report.sh`. Only the checks that must pass are kept, so a refusal the test
/// expects is never read as a failure of what ships.
fn keep(name: &str, files: &[PathBuf], ok: bool, text: &str) {
    let Ok(dir) = std::env::var("FHIR_VALIDATOR_REPORT_DIR") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let names: Vec<String> = files
        .iter()
        .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let body = format!(
        "result: {}\nfiles: {}\n\n{text}",
        if ok { "pass" } else { "fail" },
        names.join(" ")
    );
    std::fs::write(Path::new(&dir).join(format!("{name}.txt")), body).unwrap();
}

fn jar() -> PathBuf {
    let jar = std::env::var("FHIR_VALIDATOR_JAR")
        .expect("set FHIR_VALIDATOR_JAR (sh scripts/fhir-validator.sh prints the path)");
    assert!(Path::new(&jar).is_file(), "{jar} is not a file");
    PathBuf::from(jar)
}

/// One validator at a time: on a cold package cache each run installs `hl7.fhir.r4.core` into
/// `~/.fhir/packages` under a lock file, and two at once fail with "Failed to acquire lock".
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn validate(jar: &Path, files: &[PathBuf]) -> (bool, String) {
    validate_as(jar, "4.0.1", true, files)
}

/// `version` is the release to check against. The amendment-notice and late-entry extensions are loaded for both:
/// each is the same definition, and R5 needs it to know the extension a resource carries.
fn validate_as(jar: &Path, version: &str, with_profile: bool, files: &[PathBuf]) -> (bool, String) {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut command = Command::new("java");
    command
        .arg("-jar")
        .arg(jar)
        .args(["-version", version, "-tx", "n/a"]);
    if with_profile {
        for definition in [
            "StructureDefinition-amendment-notice.json",
            "StructureDefinition-late-entry.json",
        ] {
            command.arg("-ig").arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("fhir")
                    .join(definition),
            );
        }
    }
    let out = command
        .args(files)
        .output()
        .expect("java must be on the PATH");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The IHE BALP package the claims are checked against. Bump it with `spec/audit/index.md`.
const BALP_PACKAGE: &str = "ihe.iti.balp#1.1.4";

/// The validator on `files`, with the BALP package loaded so that `meta.profile` is enforced.
fn validate_balp(jar: &Path, files: &[PathBuf]) -> (bool, String) {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let out = Command::new("java")
        .arg("-jar")
        .arg(jar)
        .args(["-version", "4.0.1", "-tx", "n/a", "-ig", BALP_PACKAGE])
        .args(files)
        .output()
        .expect("java must be on the PATH");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// An audit row for `action` and `interaction` that meets its BALP profile.
fn claiming_row(action: &str, interaction: &str) -> AuditRow {
    let mut row = audit_row();
    row.action = action.into();
    row.network_address = Some("192.0.2.7".into());
    row.detail =
        Some(json!({ "interaction": interaction, "server": "https://epr.example.org/fhir" }));
    row
}

fn write_resource(name: &str, resource: &Value) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fhir-validator-balp");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec_pretty(resource).unwrap()).unwrap();
    path
}

#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_accepts_every_event_that_claims_a_balp_profile() {
    let jar = jar();
    let files: Vec<PathBuf> = [
        ("R", "read"),
        ("C", "create"),
        ("U", "update"),
        ("U", "patch"),
    ]
    .iter()
    .map(|(action, interaction)| {
        let row = claiming_row(action, interaction);
        assert!(fhir_audit::violations(&row).is_empty());
        let event = value(&fhir_audit::to_fhir(&row).unwrap());
        assert!(event["meta"]["profile"][0].is_string(), "{interaction}");
        write_resource(&format!("claims-{interaction}"), &event)
    })
    .collect();
    let (ok, text) = validate_balp(&jar, &files);
    keep("r4-audit-event-balp", &files, ok, &text);
    assert!(ok, "the validator refused a claim:\n{text}");
    assert!(
        !text.contains("Error @"),
        "the validator reported errors:\n{text}"
    );
    assert!(
        text.contains("IHE.BasicAudit.Patient"),
        "the validator did not check the profile:\n{text}"
    );
}

/// The check above is worth nothing if the validator would pass anything: an event that claims the
/// profile and has lost its server agent must fail.
#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_refuses_a_claim_the_event_does_not_meet() {
    let jar = jar();
    let mut event = value(&fhir_audit::to_fhir(&claiming_row("R", "read")).unwrap());
    event["agent"].as_array_mut().unwrap().remove(1);
    let file = write_resource("claims-without-server", &event);
    let (ok, text) = validate_balp(&jar, &[file]);
    assert!(!ok, "a broken claim passed:\n{text}");
    assert!(
        text.contains("agent:server"),
        "refused for another reason:\n{text}"
    );
}

#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_accepts_every_resource_the_service_writes() {
    let jar = jar();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fhir-validator");
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for (name, v) in resources() {
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        files.push(path);
    }
    let (ok, text) = validate(&jar, &files);
    keep("r4-base", &files, ok, &text);
    assert!(ok, "the validator reported errors:\n{text}");
    assert!(
        !text.contains("Error @"),
        "the validator reported errors:\n{text}"
    );
}

/// A control: the oracle must be able to fail. A Patient with an invalid `gender` code and a stray
/// element is refused, so a green run above means something.
#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_refuses_a_broken_patient() {
    let jar = jar();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fhir-validator");
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = value(&fhir_patient::to_fhir(&patient()).unwrap());
    v["gender"] = json!("not-a-code");
    v["noSuchElement"] = json!(true);
    let path = dir.join("broken-patient.json");
    std::fs::write(&path, v.to_string()).unwrap();
    let (ok, text) = validate(&jar, &[path]);
    assert!(!ok, "the broken patient passed:\n{text}");
}

/// `/fhir/R5` serves the R4 body converted (IO-16). Every resource it can serve is converted exactly
/// as the route does and checked against base R5 (5.0.0). `AuditEvent` is not served in R5; implants are written as R5
/// directly, as `DeviceAssociation` and `Device`.
#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_accepts_every_resource_the_r5_facade_serves() {
    let jar = jar();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fhir-validator-r5");
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for (name, v) in resources() {
        // `AuditEvent` is not served in R5, by design; the R4 `Device` is not converted, implants are written below.
        if name == "audit-event" || name.starts_with("device-") {
            continue;
        }
        let converted = electronic_patient_record::controllers::fhir_r5::to_r5(
            &v,
            "/fhir/R5/Patient?family=Smith",
        )
        .unwrap_or_else(|e| panic!("{name} does not convert to R5 without loss: {e:?}"));
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&converted).unwrap()).unwrap();
        files.push(path);
    }
    // Implants are written as R5 directly (OM-8, decided 2026-12-09): the search set of each association with its
    // device, in place, removed and entered in error, and the warning when none is recorded.
    use electronic_patient_record::implant::MriSafety;
    use electronic_patient_record::implants_store::State;
    let all = [
        implant(
            "55555555-5555-4555-8555-555555555551",
            State::Stands,
            None,
            MriSafety::Conditional,
        ),
        implant(
            "55555555-5555-4555-8555-555555555552",
            State::Stands,
            Some("2026-11-01"),
            MriSafety::NotKnown,
        ),
        implant(
            "55555555-5555-4555-8555-555555555553",
            State::EnteredInError,
            None,
            MriSafety::Unsafe,
        ),
    ];
    let request = format!("/fhir/R5/DeviceAssociation?patient={PATIENT}");
    for (name, implants) in [
        ("device-association-searchset", &all[..]),
        ("device-association-none", &[][..]),
    ] {
        let mut bundle = fhir_device::r5_bundle(PATIENT, implants, &request).unwrap();
        // A `fullUrl` is absolute only on the public base (`EPR_PUBLIC_BASE_URL`), which a test with no runtime does
        // not have: this one is put on an example base, as the route does when it is set.
        for entry in bundle
            .get_mut("entry")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(url) = entry.get("fullUrl").and_then(Value::as_str) {
                entry["fullUrl"] = json!(format!("https://epr.example.org{url}"));
            }
        }
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&bundle).unwrap()).unwrap();
        files.push(path);
    }
    let (ok, text) = validate_as(&jar, "5.0.0", true, &files);
    keep("r5-base", &files, ok, &text);
    assert!(ok, "the validator reported errors:\n{text}");
    assert!(
        !text.contains("Error @"),
        "the validator reported errors:\n{text}"
    );
}

/// A control for the late-entry definition: it is read, so an entry that does not say when it happened is refused.
#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_refuses_a_late_entry_with_no_time() {
    let jar = jar();
    let mut told_earlier = need(electronic_patient_record::adjustments::Status::Active);
    told_earlier.adjustment.late_entry = Some(late());
    let mut v = fhir_flag::to_fhir(&told_earlier, PATIENT).unwrap();
    v["extension"][0]["extension"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let file = write_resource("flag-late-no-time", &v);
    let (ok, text) = validate(&jar, &[file]);
    assert!(!ok, "a late entry with no time passed:\n{text}");
    assert!(
        text.contains("occurredAt"),
        "refused for another reason:\n{text}"
    );
}

/// A control for the R5 run: the oracle must be able to fail on R5.
#[test]
#[ignore = "needs Java and the validator jar: set FHIR_VALIDATOR_JAR"]
fn fhir_validator_refuses_a_broken_r5_patient() {
    let jar = jar();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fhir-validator-r5");
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = value(&fhir_patient::to_fhir(&patient()).unwrap());
    v["gender"] = json!("not-a-code");
    let mut converted =
        electronic_patient_record::controllers::fhir_r5::to_r5(&v, "/fhir/R5/Patient?family=Smith")
            .unwrap();
    converted["noSuchElement"] = json!(true);
    let path = dir.join("broken-patient.json");
    std::fs::write(&path, converted.to_string()).unwrap();
    let (ok, text) = validate_as(&jar, "5.0.0", true, &[path]);
    assert!(!ok, "the broken R5 patient passed:\n{text}");
}

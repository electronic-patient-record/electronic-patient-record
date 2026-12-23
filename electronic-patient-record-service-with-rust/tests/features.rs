//! The feature files in `spec/features/` run against the code (EC-13). The file is the rule: a step this runner does not
//! know fails, so a sentence can never be there without being checked.
//!
//! A subset of Gherkin, read here and not by a library: `Feature`, `Scenario`, `Given`, `When`, `Then`, `And`, comments and
//! one hazard tag. No outlines, tables or backgrounds: each scenario is read whole.

use electronic_patient_record::allergies::{Assertion, StoredAllergy, Summary, summarise};
use electronic_patient_record::policy::{
    Action, BreakGlass, Consent, Decision, DenyReason, Obligation, Purpose, Relationship, Request,
    Resource, Role, Subject, evaluate,
};
use serde_json::json;
use std::{collections::BTreeSet, fs, path::Path};

struct Scenario {
    name: String,
    steps: Vec<(&'static str, String)>,
}

/// The scenarios of a file and the hazard it is about. `And` takes the kind of the step before it.
fn parse(text: &str) -> Result<(String, Vec<Scenario>), String> {
    let (mut hazard, mut feature, mut out) = (None, false, Vec::<Scenario>::new());
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(tag) = line.strip_prefix('@') {
            hazard = Some(tag).filter(|t| {
                t.strip_prefix("H-")
                    .is_some_and(|n| n.len() == 3 && n.chars().all(|c| c.is_ascii_digit()))
            });
        } else if line.starts_with("Feature: ") {
            feature = true;
        } else if let Some(name) = line.strip_prefix("Scenario: ") {
            out.push(Scenario {
                name: name.into(),
                steps: Vec::new(),
            });
        } else if let Some(scenario) = out.last_mut() {
            let (word, rest) = line
                .split_once(' ')
                .ok_or_else(|| format!("not a step: {line}"))?;
            let kind = match (word, scenario.steps.last()) {
                ("Given", None | Some(("Given", _))) => "Given",
                ("When", Some(("Given", _))) => "When",
                ("Then", Some(("When", _))) => "Then",
                ("And", Some((kind @ ("Given" | "Then"), _))) => kind,
                _ => return Err(format!("{}: out of place: {line}", scenario.name)),
            };
            scenario.steps.push((kind, rest.into()));
        } else if !feature {
            return Err(format!("before the feature: {line}"));
        }
    }
    if let Some(s) = out
        .iter()
        .find(|s| s.steps.last().is_none_or(|(k, _)| *k != "Then"))
    {
        return Err(format!("{}: ends without a Then", s.name));
    }
    if out.is_empty() {
        return Err("no scenario".into());
    }
    Ok((hazard.ok_or("no hazard tag")?.to_string(), out))
}

/// What the steps of one scenario build up and read.
#[derive(Default)]
struct World {
    allergies: Vec<StoredAllergy>,
    statement: Option<Assertion>,
    summary: Option<Summary>,
    role: Option<Role>,
    relationship: Option<Relationship>,
    consent: Option<Consent>,
    emergency: bool,
    decision: Option<Decision>,
}

/// `09:00` on one day, as the record writes a time.
fn at(clock: &str) -> String {
    format!("2026-10-21T{clock}:00.000000Z")
}

impl World {
    fn allergy(&mut self, status: &str, rest: &str, between: &str) -> Result<(), String> {
        let (substance, clock) = rest.split_once(between).ok_or("no time")?;
        self.allergies.push(StoredAllergy {
            id: substance.into(),
            patient_id: "p".into(),
            version: 1,
            author: "a".into(),
            recorded_at: at(clock),
            allergy: serde_json::from_value(json!({"substance": substance, "status": status}))
                .map_err(|e| e.to_string())?,
        });
        Ok(())
    }

    fn given(&mut self, step: &str) -> Result<(), String> {
        if let Some(rest) = step.strip_prefix("an active allergy to ") {
            return self.allergy("active", rest, " was recorded at ");
        }
        if let Some(rest) = step.strip_prefix("an ended allergy to ") {
            return self.allergy("inactive", rest, " was recorded at ");
        }
        if let Some(rest) = step.strip_prefix("an allergy to ") {
            return self.allergy("entered-in-error", rest, " was entered in error at ");
        }
        if let Some(clock) = step.strip_prefix("no known allergies was stated at ") {
            self.statement = Some(Assertion {
                version: 1,
                author: "a".into(),
                recorded_at: at(clock),
                no_known_allergies: true,
            });
            return Ok(());
        }
        match step {
            "nothing is recorded about allergies" => {}
            "the reader is a clinician" => self.role = Some(Role::Clinician),
            "the reader is a nurse" => self.role = Some(Role::Nurse),
            "the reader is the patient" => {
                self.role = Some(Role::Patient);
                self.relationship = Some(Relationship::SelfPatient);
            }
            "the reader cares for the patient" => self.relationship = Some(Relationship::CareTeam),
            "the reader has opened the record in an emergency" => self.emergency = true,
            "the patient refuses disclosure" => self.consent = Some(Consent::Deny),
            "the patient agrees to disclosure" => self.consent = Some(Consent::Permit),
            "the patient has not said" => self.consent = Some(Consent::NotRecorded),
            _ => return Err(format!("no such Given: {step}")),
        }
        Ok(())
    }

    fn when(&mut self, step: &str) -> Result<(), String> {
        match step {
            "the summary is read" => {
                self.summary = Some(summarise(&self.allergies, self.statement.as_ref()))
            }
            "the reader asks for the patient's problems" | "the reader adds an allergy" => {
                let (resource, action) = if step == "the reader adds an allergy" {
                    (Resource::AllergyIntolerance, Action::Create)
                } else {
                    (Resource::Condition, Action::Read)
                };
                let role = self.role.ok_or("who is the reader?")?;
                self.decision = Some(evaluate(&Request {
                    subject: Subject {
                        roles: BTreeSet::from([role]),
                        ..Subject::default()
                    },
                    resource,
                    action,
                    labels: BTreeSet::new(),
                    relationship: self.relationship.unwrap_or(Relationship::None),
                    purpose: if role == Role::Patient {
                        Purpose::PatientAccess
                    } else {
                        Purpose::Treatment
                    },
                    consent: self.consent.ok_or("what did the patient say?")?,
                    break_glass: self.emergency.then(|| BreakGlass {
                        reason: "collapsed".into(),
                        expires_at: 10,
                    }),
                    now: 0,
                }));
            }
            _ => return Err(format!("no such When: {step}")),
        }
        Ok(())
    }

    fn then(&self, step: &str) -> Result<(), String> {
        if let Some(substance) = step.strip_prefix("it lists ") {
            let listed = matches!(&self.summary, Some(Summary::Active { items })
                if items.iter().map(|i| i.substance.as_str()).eq([substance]));
            return if listed {
                Ok(())
            } else {
                Err(format!("{:?}", self.summary))
            };
        }
        let refused = |why: DenyReason| matches!(&self.decision, Some(Decision::Deny { reason, .. }) if *reason == why);
        let offered = |yes: bool| matches!(&self.decision, Some(Decision::Deny { btg_offer, .. }) if *btg_offer == yes);
        let held = match step {
            "it says that allergies are not recorded" => self.summary == Some(Summary::NotRecorded),
            "it says that there are no known allergies" => {
                matches!(self.summary, Some(Summary::NoKnown { .. }))
            }
            "it says that none is active and some have ended" => {
                matches!(self.summary, Some(Summary::NoneActive { .. }))
            }
            "the entry is accepted" => matches!(&self.decision, Some(Decision::Allow(_))),
            "the record is shown" => {
                matches!(&self.decision, Some(Decision::Allow(o)) if !o.iter().any(|o| matches!(o, Obligation::Mask(_))))
            }
            "the access is written in the audit log" => {
                matches!(&self.decision, Some(Decision::Allow(o)) if o.contains(&Obligation::Audit))
            }
            "the reader is refused because the patient said no" => {
                refused(DenyReason::ConsentDenied)
            }
            "the reader is refused because they have no part in the patient's care" => {
                refused(DenyReason::NoRelationship)
            }
            "opening the record in an emergency is offered" => offered(true),
            "opening the record in an emergency is not offered" => offered(false),
            _ => return Err(format!("no such Then: {step}")),
        };
        if held {
            Ok(())
        } else {
            Err(format!("{:?} {:?}", self.summary, self.decision))
        }
    }
}

#[test]
fn every_scenario_in_every_feature_file_holds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut files, mut failures) = (0_u32, Vec::new());
    for entry in fs::read_dir(root.join("spec/features")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "feature") {
            continue;
        }
        files = files.saturating_add(1);
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let (_, scenarios) =
            parse(&fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{file}: {e}"));
        for s in scenarios {
            let mut world = World::default();
            for (kind, step) in &s.steps {
                let done = match *kind {
                    "Given" => world.given(step),
                    "When" => world.when(step),
                    _ => world.then(step),
                };
                if let Err(e) = done {
                    failures.push(format!("{file}: {}: {kind} {step}: {e}", s.name));
                    break;
                }
            }
        }
    }
    assert!(files >= 2, "the feature files were not found");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_file_that_would_check_nothing_is_refused() {
    let ok = "@H-001\nFeature: f\nScenario: s\nGiven a\nWhen b\nThen c\nAnd d\n";
    assert_eq!(parse(ok).unwrap().1[0].steps.len(), 4);
    for (what, text) in [
        ("no scenario", "@H-001\nFeature: f\n"),
        (
            "no hazard",
            "Feature: f\nScenario: s\nGiven a\nWhen b\nThen c\n",
        ),
        (
            "no Then",
            "@H-001\nFeature: f\nScenario: s\nGiven a\nWhen b\n",
        ),
        ("no steps", "@H-001\nFeature: f\nScenario: s\n"),
        (
            "no When",
            "@H-001\nFeature: f\nScenario: s\nGiven a\nThen c\n",
        ),
        (
            "a stray line",
            "@H-001\nFeature: f\nScenario: s\nGiven a\nBut b\nWhen c\nThen d\n",
        ),
    ] {
        assert!(parse(text).is_err(), "{what}");
    }
}

//! Two patients as anyone could type them: comparing them must not panic, must not depend on which comes first, and
//! must never link two records automatically without a verified identifier both carry (spec/index.md, section 2).
//!
//! The input is lines, each a one-byte tag and a value. A lower-case tag adds to the first patient, the same letter in
//! upper case to the second, so that a small change by the fuzzer is a small change to a record.
#![no_main]

use electronic_patient_record_matcher::{
    Address, AdministrativeSex, Decision, HumanName, IHI_SYSTEM, Identifier, MatchConfig,
    MatchingEngine, NATIONAL_NUMBER_SYSTEM, Patient, Telecom,
};
use libfuzzer_sys::fuzz_target;

fn add(p: &mut Patient, tag: char, value: &str) {
    let text = value.to_string();
    let identifier = |system: &str| Identifier {
        system: system.to_string(),
        value: value.to_string(),
    };
    let telecom = |system: &str| Telecom {
        system: system.to_string(),
        value: value.to_string(),
    };
    match tag {
        // A family name starts a new name; given names join the latest.
        'f' => p.names.push(HumanName {
            family: Some(text),
            given: Vec::new(),
        }),
        'g' => match p.names.last_mut() {
            Some(name) => name.given.push(text),
            None => p.names.push(HumanName {
                family: None,
                given: vec![text],
            }),
        },
        'b' => p.birth_date = Some(text),
        'd' => p.death_date = Some(text),
        's' => {
            p.sex = Some(match value {
                "m" => AdministrativeSex::Male,
                "f" => AdministrativeSex::Female,
                "o" => AdministrativeSex::Other,
                _ => AdministrativeSex::Unknown,
            });
        }
        'n' => p.identifiers.push(identifier(NATIONAL_NUMBER_SYSTEM)),
        'i' => p.identifiers.push(identifier(IHI_SYSTEM)),
        'p' => p.addresses.push(Address {
            postal_code: Some(text),
        }),
        't' => p.telecom.push(telecom("phone")),
        'e' => p.telecom.push(telecom("email")),
        'x' => p.temporary_identity = true,
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let (mut a, mut b) = (Patient::default(), Patient::default());
    for line in text.lines() {
        let mut chars = line.chars();
        let Some(tag) = chars.next() else { continue };
        let patient = if tag.is_ascii_uppercase() {
            &mut b
        } else {
            &mut a
        };
        add(patient, tag.to_ascii_lowercase(), chars.as_str());
    }

    for use_ihi in [false, true] {
        let engine = MatchingEngine::try_new(MatchConfig {
            use_ihi,
            ..MatchConfig::default()
        })
        .expect("the default configuration is valid");
        let result = engine.compare(&a, &b);

        assert_eq!(
            result,
            engine.compare(&b, &a),
            "the order changed the result"
        );
        assert_eq!(result, engine.compare(&a, &b), "a second run differs");
        assert!(
            (0.0..=1.0).contains(&result.score),
            "score {} is outside 0 to 1",
            result.score
        );
        for field in &result.fields {
            assert!(!field.note.is_empty(), "{} has no note", field.field);
            if let Some(s) = field.similarity {
                assert!(
                    (0.0..=1.0).contains(&s),
                    "{} similarity {s} is outside 0 to 1",
                    field.field
                );
            }
        }
        let messages: Vec<String> = result.conflict_codes.iter().map(|c| c.message()).collect();
        assert_eq!(result.conflicts, messages, "the words and codes differ");

        if result.decision == Decision::AutoLink {
            assert!(
                result.deterministic.is_some(),
                "linked with no shared verified identifier"
            );
            assert!(result.conflicts.is_empty(), "linked with a conflict");
            assert!(
                !a.temporary_identity && !b.temporary_identity,
                "linked a temporary identity"
            );
            for name in ["given_name", "family_name", "birth_date"] {
                assert!(
                    result
                        .fields
                        .iter()
                        .any(|f| f.field == name && f.similarity.is_some()),
                    "linked with no {name} to check"
                );
            }
        }
    }
});

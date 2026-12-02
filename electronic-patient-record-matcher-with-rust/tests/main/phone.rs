//! E.164 phone normalisation (CQ-19): one number written three ways is one number.

use electronic_patient_record_matcher::normalize::normalize_phone;
use electronic_patient_record_matcher::*;

#[test]
fn national_international_and_00_forms_agree() {
    for v in [
        "+44 7700 900123",
        "0044 7700 900123",
        "07700 900123",
        "+44 (0)7700 900123",
        "(07700) 900-123",
    ] {
        assert_eq!(normalize_phone(v, 44), "447700900123", "{v}");
    }
}

#[test]
fn a_different_country_code_is_a_different_number() {
    assert_ne!(
        normalize_phone("+353 7700 900123", 44),
        normalize_phone("07700 900123", 44)
    );
}

#[test]
fn a_number_with_no_prefix_is_kept_as_written_and_a_short_one_is_not_evidence() {
    assert_eq!(normalize_phone("7700 900123", 44), "7700900123");
    assert_eq!(normalize_phone("999", 44), "");
    assert_eq!(normalize_phone("+44 12", 44), "");
}

fn with_phone(v: &str) -> Patient {
    Patient {
        names: vec![HumanName {
            family: Some("Ng".into()),
            given: vec!["Ann".into()],
        }],
        telecom: vec![Telecom {
            system: "phone".into(),
            value: v.into(),
        }],
        ..Default::default()
    }
}

fn telecom(a: &Patient, b: &Patient, code: u16) -> Option<f64> {
    let e = MatchingEngine::new(MatchConfig {
        default_calling_code: code,
        ..Default::default()
    });
    e.compare(a, b)
        .fields
        .iter()
        .find(|f| f.field == "telecom")
        .unwrap()
        .similarity
}

#[test]
fn the_engine_matches_a_national_number_to_its_international_form() {
    let (a, b) = (with_phone("07700 900123"), with_phone("+44 7700 900123"));
    assert_eq!(telecom(&a, &b, 44), Some(1.0));
    assert_eq!(telecom(&b, &a, 44), Some(1.0));
}

#[test]
fn the_configured_calling_code_decides_what_a_leading_zero_means() {
    let (a, b) = (with_phone("07700 900123"), with_phone("+44 7700 900123"));
    assert_eq!(telecom(&a, &b, 353), Some(0.0));
}

#[test]
fn a_number_too_short_to_be_evidence_is_absent_not_a_match() {
    let (a, b) = (with_phone("999"), with_phone("999"));
    assert_eq!(telecom(&a, &b, 44), None);
}

#[test]
fn a_calling_code_outside_1_to_999_is_refused() {
    for bad in [0, 1000] {
        let c = MatchConfig {
            default_calling_code: bad,
            ..Default::default()
        };
        assert_eq!(c.validate(), Err(ConfigError::InvalidCallingCode));
    }
}

#[test]
fn short_national_numbers_are_not_padded_into_valid_evidence() {
    assert_eq!(normalize_phone("012345", 44), "");
    assert_eq!(normalize_phone("01234", 353), "");
}

#[test]
fn explicit_parenthesised_trunk_zero_is_dropped_for_any_international_country_code() {
    assert_eq!(normalize_phone("+33 (0)6 12 34 56 78", 44), "33612345678");
    assert_eq!(normalize_phone("0033 (0)6 12 34 56 78", 44), "33612345678");
    assert_eq!(normalize_phone("+49 (0)30 123456", 44), "4930123456");
    // Bare leading zeros in other countries (e.g. Italian geographic numbers) are preserved.
    assert_eq!(normalize_phone("+39 06 12345678", 44), "390612345678");
}

#[test]
fn email_only_vs_phone_only_is_absent_and_urls_are_not_phones() {
    let email_only = Patient {
        names: vec![HumanName {
            family: Some("Ng".into()),
            given: vec!["Ann".into()],
        }],
        telecom: vec![Telecom {
            system: "email".into(),
            value: "ann@example.com".into(),
        }],
        ..Default::default()
    };
    let phone_only = with_phone("07700 900123");
    assert_eq!(telecom(&email_only, &phone_only, 44), None);
    assert_eq!(telecom(&phone_only, &email_only, 44), None);

    let url_only = Patient {
        names: vec![HumanName {
            family: Some("Ng".into()),
            given: vec!["Ann".into()],
        }],
        telecom: vec![Telecom {
            system: "url".into(),
            value: "https://example.com/7700900123".into(),
        }],
        ..Default::default()
    };
    assert_eq!(telecom(&url_only, &with_phone("7700 900123"), 44), None);
}

#[test]
fn placeholder_and_malformed_emails_are_absent_evidence() {
    for bad in [
        "-",
        "unknown",
        "none",
        "n/a",
        "@",
        "ann@",
        "@example.com",
        "ann @example.com",
        "ann@localhost",
    ] {
        let p = Patient {
            names: vec![HumanName {
                family: Some("Ng".into()),
                given: vec!["Ann".into()],
            }],
            telecom: vec![Telecom {
                system: "email".into(),
                value: bad.into(),
            }],
            ..Default::default()
        };
        assert_eq!(
            telecom(&p, &p, 44),
            None,
            "bad email should be absent: {bad:?}"
        );
    }
}

#[test]
fn decomposed_latin_marks_and_strict_iso_dates() {
    use electronic_patient_record_matcher::normalize::{fold_name, parse_date, transliterate};
    assert_eq!(transliterate(&fold_name("İbrahim")), "ibrahim");
    assert_eq!(transliterate(&fold_name("Ọ̀kafor")), "okafor");
    assert_eq!(parse_date("+1980-+03-+14"), None);
    assert_eq!(parse_date("00001980-0003-00014"), None);
    assert!(parse_date("1980-03-14").is_some());
}

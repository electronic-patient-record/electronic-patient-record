//! Under a shared verified number a given name that disagrees goes to a person (CQ-81, AC-4), and somebody known by a
//! middle name is not taken for somebody else where the records hold that name.

use electronic_patient_record_matcher::*;

fn person(family: &str, given: &[&str], system: &str, number: &str) -> Patient {
    Patient {
        names: vec![HumanName {
            family: Some(family.into()),
            given: given.iter().map(|g| (*g).into()).collect(),
        }],
        birth_date: Some("1980-03-14".into()),
        identifiers: vec![Identifier {
            system: system.into(),
            value: number.into(),
        }],
        ..Default::default()
    }
}

fn numbered(family: &str, given: &[&str]) -> Patient {
    person(family, given, NATIONAL_NUMBER_SYSTEM, "9434765919")
}

/// The result, which has to be the same in the other order.
fn compare(a: &Patient, b: &Patient) -> MatchResult {
    let engine = MatchingEngine::default();
    let result = engine.compare(a, b);
    assert_eq!(result, engine.compare(b, a), "order of the records");
    result
}

fn given_below_minimum(r: &MatchResult) -> bool {
    r.conflict_codes.iter().any(|c| {
        matches!(
            c,
            ConflictCode::FieldBelowMinimum {
                field: GuardField::GivenName,
                ..
            }
        )
    })
}

#[test]
fn twins_who_carry_one_number_are_for_a_person_to_decide() {
    for (a, b) in [
        (&["Sam"][..], &["Olive"][..]),
        (&["Mary"], &["Zoe"]),
        // Alike, and still two names.
        (&["Jon"], &["Jan"]),
        // Brothers and sisters often share a middle name.
        (&["Anna", "Maria"], &["Eva", "Maria"]),
    ] {
        let r = compare(&numbered("Smith", a), &numbered("Smith", b));
        assert_eq!(r.decision, Decision::Review, "{a:?} {b:?}: {r:?}");
        assert!(given_below_minimum(&r), "{a:?} {b:?}: {r:?}");
        assert_eq!(r.conflict_codes.len(), 1, "one reason, said once: {r:?}");
        // The number is still the stated basis, and the score says so.
        assert!(r.deterministic.is_some());
        assert!(r.score.total_cmp(&1.0).is_eq());
    }
}

#[test]
fn a_short_form_or_an_initial_alone_is_for_a_person_too() {
    for (a, b) in [("Bill", "William"), ("J", "James")] {
        let r = compare(&numbered("Smith", &[a]), &numbered("Smith", &[b]));
        assert_eq!(r.decision, Decision::Review, "{a} {b}: {r:?}");
        assert!(given_below_minimum(&r), "{a} {b}: {r:?}");
    }
}

#[test]
fn transliteration_cannot_turn_an_initial_into_a_full_given_name() {
    for (a, b) in [
        ("E", "É"),
        ("A", "Á"),
        ("Ä", "Ae"),
        ("İ", "i"),
        ("Q\u{301}", "Q"),
    ] {
        let r = compare(&numbered("Smith", &[a]), &numbered("Smith", &[b]));
        assert_eq!(r.decision, Decision::Review, "{a} {b}: {r:?}");
        assert!(given_below_minimum(&r), "{a} {b}: {r:?}");
        let field = r.fields.iter().find(|f| f.field == "given_name").unwrap();
        assert_eq!(field.similarity, Some(0.8), "{a} {b}");
    }
    let r = compare(&numbered("Smith", &["E"]), &numbered("Smith", &["Z"]));
    assert_eq!(
        r.fields
            .iter()
            .find(|f| f.field == "given_name")
            .unwrap()
            .similarity,
        Some(0.0)
    );
}

#[test]
fn one_person_spelled_a_little_differently_or_married_still_agrees() {
    for (a, b) in [
        (numbered("Smith", &["Jane"]), numbered("Smith", &["Janet"])),
        (numbered("Smith", &["José"]), numbered("Smith", &["Jose"])),
        (numbered("Smith", &["Mary"]), numbered("Okafor", &["Mary"])),
    ] {
        let r = compare(&a, &b);
        assert_eq!(r.decision, Decision::AutoLink, "{r:?}");
        assert!(r.conflicts.is_empty(), "{r:?}");
    }
}

#[test]
fn both_names_disagreeing_is_said_once_and_as_before() {
    let r = compare(&numbered("Smith", &["Sam"]), &numbered("Demir", &["Olive"]));
    assert_eq!(r.decision, Decision::Review);
    assert_eq!(
        r.conflict_codes,
        [ConflictCode::SameNationalNumberDifferentNames]
    );
}

#[test]
fn a_shared_ihi_follows_the_same_rule() {
    let ihi = |given: &str| person("Smith", &[given], IHI_SYSTEM, "8003608166690503");
    assert!(is_valid_ihi("8003608166690503"));
    let engine = MatchingEngine::try_new(MatchConfig {
        use_ihi: true,
        ..Default::default()
    })
    .unwrap();
    let initial = engine.compare(&ihi("E"), &ihi("É"));
    assert_eq!(initial.decision, Decision::Review);
    assert!(given_below_minimum(&initial));
    let r = engine.compare(&ihi("Sam"), &ihi("Olive"));
    assert_eq!(r.decision, Decision::Review, "{r:?}");
    assert!(given_below_minimum(&r), "{r:?}");
    assert_eq!(
        engine.compare(&ihi("Sam"), &ihi("Sam")).decision,
        Decision::AutoLink
    );
}

/// James Robert Smith, who goes by Robert.
#[test]
fn somebody_known_by_a_middle_name_agrees_where_both_records_hold_it() {
    let full = numbered("Smith", &["James", "Robert"]);
    // Every name on both, in whichever order they were typed, or the first one as an initial.
    for other in [&["Robert", "James"][..], &["J", "Robert"]] {
        let r = compare(&full, &numbered("Smith", other));
        assert_eq!(r.decision, Decision::AutoLink, "{other:?}: {r:?}");
    }
    // Only the name he goes by: a full match on it, and a person decides because a name is left over.
    let r = compare(&full, &numbered("Smith", &["Robert"]));
    assert_eq!(r.decision, Decision::Review);
    assert_eq!(r.conflict_codes, [ConflictCode::ExtraGivenName]);
    // One record with only the first name and one with only the middle: nothing says that they are one person.
    let r = compare(
        &numbered("Smith", &["James"]),
        &numbered("Smith", &["Robert"]),
    );
    assert_eq!(r.decision, Decision::Review);
    assert!(given_below_minimum(&r), "{r:?}");
}

/// With no number in common a duplicate is found only when one of the records holds both names. Why every given name
/// is worth recording.
#[test]
fn without_a_number_the_middle_name_is_what_finds_the_duplicate() {
    let plain = |given: &[&str]| Patient {
        identifiers: vec![],
        ..numbered("Smith", given)
    };
    let found = compare(&plain(&["Emma", "Louise"]), &plain(&["Louise"]));
    assert_eq!(found.decision, Decision::Review, "{found:?}");
    let missed = compare(&plain(&["Emma"]), &plain(&["Louise"]));
    assert_eq!(missed.decision, Decision::NonMatch, "{missed:?}");
}

/// RV-42, H-001: several initials written together, and a single letter of any script with capitals, are initials.
/// Two records that hold nothing more of the given name go to a person.
#[test]
fn every_initial_is_an_initial() {
    for (a, b) in [
        ("J.", "J."),
        ("J.P.", "J.P."),
        ("J-P", "J.P."),
        ("J. P.", "J.P."),
        ("Ə.", "Ə."),
        ("Ŋ", "Ŋ"),
        ("Ɔ.", "Ɔ."),
        ("Ж.", "Ж."),
        ("Ω", "Ω"),
    ] {
        let r = compare(&numbered("Smith", &[a]), &numbered("Smith", &[b]));
        assert_eq!(r.decision, Decision::Review, "{a} {b}: {r:?}");
        assert!(given_below_minimum(&r), "{a} {b}: {r:?}");
    }
    // One character of a script without capitals is a whole name, and short names are names.
    for name in ["伟", "Jo", "Al"] {
        let r = compare(&numbered("Smith", &[name]), &numbered("Smith", &[name]));
        assert_eq!(r.decision, Decision::AutoLink, "{name}: {r:?}");
    }
}

/// RV-43, H-001: babies are registered before they are named, with a number or a letter for their place at the birth.
/// Two records whose numbers or letters differ are two babies, whatever else agrees.
#[test]
fn numbered_newborn_names_that_differ_go_to_a_person() {
    for (a, b) in [
        (&["Twin 1"][..], &["Twin 2"][..]),
        (&["Twin", "1"], &["Twin", "2"]),
        (&["Twin1"], &["Twin2"]),
        (&["Baby A"], &["Baby B"]),
        (&["Twin I"], &["Twin II"]),
        (&["Triplet 2"], &["Triplet 3"]),
    ] {
        let r = compare(&numbered("Smith", a), &numbered("Smith", b));
        assert_eq!(r.decision, Decision::Review, "{a:?} {b:?}: {r:?}");
        assert!(given_below_minimum(&r), "{a:?} {b:?}: {r:?}");
    }
    // The number in the family name says the same.
    let r = compare(
        &numbered("Smith 1", &["Baby"]),
        &numbered("Smith 2", &["Baby"]),
    );
    assert_eq!(r.decision, Decision::Review, "{r:?}");
    // The same baby, and a number that only one record carries, are as before.
    for (a, b) in [
        (&["Twin 1"][..], &["Twin 1"][..]),
        (&["Twin 01"], &["Twin 1"]),
        (&["Baby A"], &["Baby A"]),
        (&["John"], &["John 2"]),
    ] {
        let r = compare(&numbered("Smith", a), &numbered("Smith", b));
        assert_eq!(r.decision, Decision::AutoLink, "{a:?} {b:?}: {r:?}");
    }
}

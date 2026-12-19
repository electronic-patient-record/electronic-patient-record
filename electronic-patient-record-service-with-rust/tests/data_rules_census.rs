//! The catalogue of data rules (DX-4), `spec/data-quality/rules.csv`: every row names a test that exists, and every
//! stable code the identity and vital sign checks answer with has a row, so a rule cannot be added or dropped unseen.
//!
//! The rows with no code are for checks that answer in sentences; nothing here finds one of those that is missing.

use std::{collections::BTreeSet, fs, path::Path};

const CODED: [&str; 3] = [
    include_str!("../src/patients_store.rs"),
    include_str!("../src/observations_store.rs"),
    include_str!("../electronic-patient-record-domain/src/observations.rs"),
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

/// The rows, each split into its nine fields. No field holds a comma.
fn rows(text: &str) -> Vec<Vec<&str>> {
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("id,code,field,category,when,effect,owner,test,rule")
    );
    lines.map(|l| l.split(',').collect()).collect()
}

/// The codes in the code: the first word of a tuple, `("like_this",`, before the file's own tests.
fn codes_in(source: &str) -> BTreeSet<&str> {
    let live = source.split("#[cfg(test)]").next().unwrap();
    live.split('(')
        .filter_map(|after| after.trim_start().strip_prefix('"')?.split_once("\","))
        .map(|(word, _)| word)
        .filter(|w| w.contains('_') && w.chars().all(|c| c == '_' || c.is_ascii_lowercase()))
        .filter(|w| *w != "error_codes") // the field the codes are sent in
        .collect()
}

#[test]
fn every_rule_is_whole_and_names_a_test_that_exists() {
    let text = fs::read_to_string(root().join("spec/data-quality/rules.csv")).unwrap();
    let rows = rows(&text);
    let mut ids = BTreeSet::new();
    for r in &rows {
        let [id, _, field, category, when, effect, owner, test, rule] = r[..] else {
            panic!("a row needs nine fields: {r:?}");
        };
        assert!(ids.insert(id), "{id} is there twice");
        assert!(
            ["conformance", "completeness", "plausibility"].contains(&category),
            "{id}: {category}"
        );
        assert!(["entry", "batch"].contains(&when), "{id}: {when}");
        assert!(
            ["refused", "asks-for-reason", "listed-for-a-person"].contains(&effect),
            "{id}: {effect}"
        );
        assert!(
            ![field, owner, rule].contains(&""),
            "{id} has an empty field"
        );
        let (file, name) = test.split_once("::").expect("path::test");
        let source =
            fs::read_to_string(root().join(file)).unwrap_or_else(|e| panic!("{id}: {file}: {e}"));
        assert!(
            source.contains(&format!("fn {name}()")),
            "{id}: no test {name} in {file}"
        );
    }
}

#[test]
fn every_code_a_check_answers_with_is_in_the_catalogue() {
    let text = fs::read_to_string(root().join("spec/data-quality/rules.csv")).unwrap();
    let listed: BTreeSet<&str> = rows(&text)
        .iter()
        .map(|r| r[1])
        .filter(|c| !c.is_empty())
        .collect();
    let answered: BTreeSet<&str> = CODED.into_iter().flat_map(codes_in).collect();
    assert!(
        answered.len() > 20,
        "the codes are no longer found: {answered:?}"
    );
    assert_eq!(listed, answered);
}

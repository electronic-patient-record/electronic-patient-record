//! The first tutorial's example files (`docs/tutorials/01-match-two-records` at the repository root) give the
//! decisions the page says they give. The files live outside this crate, so a copy of the crate alone (from
//! crates.io) has nothing to check and the test says so.

use std::process::Command;

fn decision(dir: &std::path::Path, a: &str, b: &str) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_electronic-patient-record-matcher"))
        .args([dir.join(a), dir.join(b)])
        .output()
        .unwrap();
    assert!(out.status.success(), "{a} against {b}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn codes(result: &serde_json::Value) -> Vec<&str> {
    result["conflict_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["code"].as_str().unwrap())
        .collect()
}

#[test]
fn the_tutorial_files_give_the_decisions_the_tutorial_states() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/tutorials/01-match-two-records");
    if !dir.join("index.md").exists() {
        eprintln!("the tutorial is not beside this crate: nothing to check");
        return;
    }
    // Step 3: a typing error, and no identifier in common: a person decides.
    let typo = decision(&dir, "a.json", "b.json");
    assert_eq!(typo["decision"], "review");
    assert_eq!(codes(&typo), ["no_shared_identifier"]);
    // Step 4: the birth date is absent, which is never agreement.
    let no_date = decision(&dir, "a.json", "c.json");
    assert_eq!(no_date["decision"], "review");
    assert_eq!(
        codes(&no_date),
        ["field_unavailable", "evidence_thin", "no_shared_identifier"]
    );
    assert!(no_date["fields"][2]["similarity"].is_null());
    // Step 5: the same verified number on both, and names and date that agree.
    let linked = decision(&dir, "a-numbered.json", "b-numbered.json");
    assert_eq!(linked["decision"], "auto_link");
    assert_eq!(
        linked["deterministic"],
        "shared verified national health number"
    );
    // Step 6: two different verified numbers are two people, whatever else agrees.
    let apart = decision(&dir, "a-numbered.json", "d-numbered.json");
    assert_eq!(apart["decision"], "non_match");
    assert_eq!(codes(&apart), ["different_national_numbers"]);
    // The page quotes these two sentences.
    for said in [
        "no verified identifier is shared, so a person must decide",
        "birth date not available to confirm the link",
    ] {
        assert!(
            no_date["conflicts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == said),
            "{said}"
        );
    }
}

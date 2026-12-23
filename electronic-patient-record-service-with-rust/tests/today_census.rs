//! "In the future" census (AD-8, AD-28): a day is judged by the site's day (`site::today()`) and a time by
//! `clock::in_future`, with its one allowance. A file that takes the UTC day of now, or compares a given time with now
//! itself, fails here. It reads the source for the spellings that were used before, so a new spelling can pass it.

use std::path::{Path, PathBuf};

/// Lines that may stay, by file and the text that makes them right.
const REVIEWED: &[(&str, &str)] = &[
    // The rule itself.
    ("electronic-patient-record-domain/src/clock.rs", ""),
    // Before 1900: a day either way makes no difference.
    (
        "electronic-patient-record-domain/src/late_entry.rs",
        ".year() < 1900",
    ),
    ("src/observations_store.rs", ".year() < 1900"),
    // Reading the record as at a time: not a time that somebody gives for what happened.
    ("src/controllers/common.rs", "if at > now {"),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn judges_now_itself(line: &str) -> bool {
    !line.trim_start().starts_with("//")
        && (line.contains("utc_date(") || line.contains("at > now"))
}

#[test]
fn a_day_or_a_time_in_the_future_is_judged_in_one_place() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(
        &root.join("electronic-patient-record-domain/src"),
        &mut files,
    );
    let mut used = vec![false; REVIEWED.len()];
    let mut wrong = Vec::new();
    for path in &files {
        let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        let live = text.split("#[cfg(test)]").next().unwrap();
        for (n, line) in live
            .lines()
            .enumerate()
            .filter(|(_, l)| judges_now_itself(l))
        {
            match REVIEWED
                .iter()
                .position(|(file, says)| *file == name && line.contains(says))
            {
                Some(i) => used[i] = true,
                None => wrong.push(format!("{name}:{}: {}", n + 1, line.trim())),
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "use site::today() or clock::in_future: {wrong:#?}"
    );
    assert!(used.iter().all(|u| *u), "a reviewed line is gone: {used:?}");
}

#[test]
fn the_spellings_it_looks_for_are_found() {
    assert!(judges_now_itself("Some(at) if at > now => {}"));
    assert!(judges_now_itself(
        "let today = crate::clock::utc_date(now);"
    ));
    assert!(!judges_now_itself(
        "Some(at) if crate::clock::in_future(at, now) => {}"
    ));
    assert!(!judges_now_itself("    /// WHERE expires_at > now()"));
}

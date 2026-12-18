//! Built-SQL census (QA-9, ASVS V1): every place the service hands `sqlx` a query it built with `format!`, wrapped in
//! `AssertSqlSafe`, is counted here per file, and a new one fails this test until someone has read it and raised the
//! count. The review of 2026-12-12 (`docs/security/built-sql.md`) found that every value spliced into those queries is
//! a constant, a fragment built from constants, a number, a timestamp the code formats itself, a setting checked
//! against a fixed list at start-up, or an archive partition name checked by `plain_name`; none comes from a request.
//! Values from a request are bound (`$1`, `$2`, …). It reads the source, so it counts calls, not what they splice.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Files that build SQL, with how many `AssertSqlSafe(` calls each holds. Raise a count only after reading the new
/// call and checking that nothing from a request reaches its text.
const REVIEWED: &[(&str, usize)] = &[
    ("src/adjustments_store.rs", 7),
    ("src/allergies.rs", 8),
    ("src/amendments_store.rs", 4),
    ("src/api_tokens_store.rs", 2),
    ("src/asking_now_store.rs", 4),
    ("src/assessments_store.rs", 2),
    ("src/audit.rs", 6),
    ("src/break_glass.rs", 5),
    ("src/consents_store.rs", 5),
    ("src/death_store.rs", 5),
    ("src/decision_ability_store.rs", 4),
    ("src/declined_refusals_store.rs", 4),
    ("src/disclosures_store.rs", 6),
    ("src/entries_store.rs", 6),
    ("src/exports.rs", 2),
    ("src/feed_queue.rs", 2),
    ("src/hazard_store.rs", 4),
    ("src/implants_store.rs", 5),
    ("src/links.rs", 4),
    ("src/observations_store.rs", 6),
    ("src/patients_store.rs", 6),
    ("src/photos_store.rs", 2),
    ("src/referral_unmatched.rs", 2),
    ("src/referral_worklist.rs", 2),
    ("src/referrals_store.rs", 6),
    ("src/relationships.rs", 5),
    ("src/results_store.rs", 10),
    ("src/speakers_store.rs", 4),
    ("src/suspicions_store.rs", 2),
    ("src/tasks_store.rs", 4),
    ("src/treatment_refusals_store.rs", 6),
    ("src/watch_list_store.rs", 3),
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

#[test]
fn every_built_query_is_in_a_reviewed_file_and_count() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(
        &root.join("electronic-patient-record-domain/src"),
        &mut files,
    );
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for path in &files {
        let n = std::fs::read_to_string(path)
            .unwrap()
            .matches("AssertSqlSafe(")
            .count();
        if n > 0 {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            found.insert(name, n);
        }
    }
    let reviewed: BTreeMap<String, usize> = REVIEWED
        .iter()
        .map(|(f, n)| ((*f).to_string(), *n))
        .collect();
    assert_eq!(
        found, reviewed,
        "built SQL changed: read each new AssertSqlSafe call (docs/security/built-sql.md), then update REVIEWED"
    );
}

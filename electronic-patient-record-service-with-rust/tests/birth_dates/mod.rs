//! Birth dates for made-up patients that no other test in this program is given.
//!
//! The duplicate check compares a new patient with everyone who has the same birth date (or the same one with day and
//! month swapped), and the names these tests make from the clock end alike. When each test drew its own date at random,
//! two sometimes drew the same one, and a registration was refused with 409 "possible duplicate": three CI runs failed so.
//!
//! The day is always 16 to 28. No date with such a day can be read with day and month swapped, and a test that writes its
//! own date in full uses another day (the second test below holds that), so neither can meet one of these.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const YEARS: u64 = 100;
const MONTHS: u64 = 12;
const DAYS: u64 = 13;
const FIRST_DAY: u64 = 16;

/// The next date. The first depends on the clock, so that runs on one kept database seldom meet.
pub fn unshared() -> String {
    static FIRST: OnceLock<u64> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let first = *FIRST.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            * 997
    });
    date(first + NEXT.fetch_add(1, Ordering::Relaxed))
}

fn date(n: u64) -> String {
    format!(
        "{}-{:02}-{:02}",
        1900 + n % YEARS,
        1 + n / YEARS % MONTHS,
        FIRST_DAY + n / (YEARS * MONTHS) % DAYS
    )
}

#[test]
fn no_date_is_given_twice_until_every_one_has_been() {
    let all = YEARS * MONTHS * DAYS;
    let dates: std::collections::HashSet<String> = (0..all).map(date).collect();
    assert_eq!(dates.len() as u64, all);
    assert!(dates.iter().all(|d| d[8..].parse::<u64>().unwrap() > 12));
    assert_ne!(unshared(), unshared());
}

/// A test draws its dates here, and one that writes a birth date out leaves these days alone.
#[test]
fn no_test_makes_its_own_random_birth_date_or_writes_out_one_of_these_days() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut read = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let at = format!("{}:{}: {line}", path.display(), n + 1);
            // `consents_store.rs` makes two people alike on purpose, from their name, on days 1 to 15; `candidate_recall.rs`
            // has a database of its own.
            let own = path.ends_with("consents_store.rs") || path.ends_with("candidate_recall.rs");
            let random =
                line.contains("1900 + ") || line.contains("1930 + ") || line.contains("19{:02}-");
            assert!(own || !random, "use crate::birth_dates::unshared: {at}");
            let Some((_, after)) = line.split_once("birth_date") else {
                continue;
            };
            let day = after.split('"').find_map(|word| {
                (word.len() == 10 && word.as_bytes()[4] == b'-' && word.as_bytes()[7] == b'-')
                    .then(|| word[8..].parse::<u64>().ok())
                    .flatten()
            });
            assert!(
                day.is_none_or(|d| !(FIRST_DAY..FIRST_DAY + DAYS).contains(&d)),
                "days 16 to 28 are for crate::birth_dates: {at}"
            );
        }
    }
    assert!(read > 50, "only {read} test files read");
}

//! The tenant's pack of refusal-of-treatment rules (RF-3): `EPR_REFUSAL_RULES_FILE`, read and checked at start. A pack that
//! does not load stops the service and says why; **no file is no rule**, and nothing is then said of what the place's law
//! asks. The author's pack for England and Wales ships in the domain crate (`refusal_rules::ENGLAND_WALES`) unreviewed; it
//! is read only when a deployment names a file. Nothing here says whether a person may be treated, and no withdrawal is
//! ended by a pack yet (`treatment_refusals_store` still keeps every withdrawal heard as doubted).

use crate::refusal_rules::{self, Pack};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// The setting's name.
pub const SETTING: &str = "EPR_REFUSAL_RULES_FILE";

/// Maximum pack file size in bytes (1 MiB), matching the task rules catalogue cap.
const MAX_PACK_BYTES: u64 = 1 << 20;

type CacheKey = (String, u64, Option<SystemTime>);

fn cache() -> &'static Mutex<HashMap<CacheKey, Pack>> {
    static CACHE: OnceLock<Mutex<HashMap<CacheKey, Pack>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The pack at `path`, or none when no path is set. Cached by `(path, len, mtime)` so repeated
/// requests do not re-read and re-parse TOML on async worker threads.
///
/// # Errors
///
/// A blank path, an oversize or unreadable file, or a pack that [`refusal_rules::parse`] refuses
/// (a contradiction, an unknown key or value, a rule with no source), each naming the setting.
pub fn load_from(path: Option<&str>) -> Result<Option<Pack>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    if path.trim().is_empty() {
        return Err(format!(
            "{SETTING} is set but blank: unset it, or name the pack"
        ));
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("{SETTING}: {path}: {e}"))?;
    if meta.len() > MAX_PACK_BYTES {
        return Err(format!(
            "{SETTING}: {path}: pack exceeds {MAX_PACK_BYTES} bytes"
        ));
    }
    let key: CacheKey = (path.to_string(), meta.len(), meta.modified().ok());
    if let Ok(guard) = cache().lock()
        && let Some(hit) = guard.get(&key)
    {
        return Ok(Some(hit.clone()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{SETTING}: {path}: {e}"))?;
    let pack = refusal_rules::parse(&text, &format!("{SETTING} {path}"))?;
    if let Ok(mut guard) = cache().lock() {
        guard.insert(key, pack.clone());
    }
    Ok(Some(pack))
}

/// The pack in force for the current runtime.
///
/// # Errors
///
/// As [`load_from`].
pub fn load() -> Result<Option<Pack>, String> {
    load_from(crate::runtime::setting(SETTING).as_deref())
}

/// Check the pack at start: one that does not load stops the service (RCA-IN-4).
///
/// # Errors
///
/// As [`load_from`].
pub fn check_settings() -> Result<(), String> {
    load().map(|_| ())
}

/// The pack in force as a reader is shown it beside what it is used for: its place, the day the law was read, who
/// reviewed it and whether that review stands on `today`. Never the rules' verdict on a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InForce {
    /// The pack's head: id, place, the day the law was read, the lawyer, the clinician and the days.
    #[serde(flatten)]
    pub head: refusal_rules::Head,
    /// `unreviewed`, `lapsed` or `current`.
    pub review: refusal_rules::Review,
}

impl InForce {
    /// What `pack` is shown as on `today`.
    #[must_use]
    pub fn of(pack: &Pack, today: jiff::civil::Date) -> Self {
        InForce {
            head: pack.head.clone(),
            review: pack.review(today),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(name: &str, text: &str) -> String {
        let path = std::env::temp_dir().join(format!("epr-rf3-{name}-{}.toml", std::process::id()));
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn no_file_is_no_rule_and_the_shipped_pack_loads_unreviewed() {
        assert_eq!(load_from(None).unwrap(), None);
        let path = written("ew", refusal_rules::ENGLAND_WALES);
        let pack = load_from(Some(&path)).unwrap().expect("a pack");
        let today = crate::clock::parse_day("2026-11-28").unwrap();
        let shown = InForce::of(&pack, today);
        assert_eq!(shown.review, refusal_rules::Review::Unreviewed);
        let json = serde_json::to_value(&shown).unwrap();
        assert_eq!(json["place"], pack.head.place.as_str());
        assert_eq!(json["review"], "unreviewed");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_blank_path_a_missing_file_and_a_bad_pack_stop_the_start_and_say_why() {
        assert!(load_from(Some(" ")).unwrap_err().contains("blank"));
        let missing = load_from(Some("/nonexistent/epr-rf3.toml")).unwrap_err();
        assert!(missing.starts_with(SETTING), "{missing}");
        let unknown = written(
            "unknown",
            &format!(
                "{}\n[[rule]]\nkey = \"no-such-rule\"\nvalue = \"x\"\nsource = \"s\"\n",
                refusal_rules::ENGLAND_WALES
            ),
        );
        let e = load_from(Some(&unknown)).unwrap_err();
        assert!(e.starts_with(SETTING), "{e}");
        let _ = std::fs::remove_file(unknown);

        let huge = written(
            "huge",
            &"x".repeat(usize::try_from(MAX_PACK_BYTES).unwrap() + 1),
        );
        let err = load_from(Some(&huge)).unwrap_err();
        assert!(err.contains("exceeds"), "{err}");
        let _ = std::fs::remove_file(huge);
    }

    #[tokio::test]
    async fn load_and_check_settings_use_runtime_and_cache_repeated_reads() {
        let path = written("ew-cached", refusal_rules::ENGLAND_WALES);
        let rt = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(SETTING, path.as_str())]),
        ));
        crate::runtime::Runtime::scope(rt, async {
            assert!(check_settings().is_ok());
            let second = load().unwrap().expect("cached pack");
            assert_eq!(second.head.id, "england-wales");
        })
        .await;
        let _ = std::fs::remove_file(path);
    }
}

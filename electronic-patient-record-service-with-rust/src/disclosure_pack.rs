//! The tenant's disclosure pack (DR-3): `EPR_DISCLOSURE_RULES_FILE`, read and checked at start. A pack that does not
//! load stops the service and says why; no file is no pack, and every setting is then the spec's default, said as one
//! ([`crate::disclosure_rules::Setting::Default`]). **Nothing reads the pack to decide a read yet.**

use crate::disclosure_rules::{self, Pack};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// The setting's name.
pub const SETTING: &str = "EPR_DISCLOSURE_RULES_FILE";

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
/// A blank path, an oversize or unreadable file, or a pack that [`disclosure_rules::parse`] refuses,
/// each naming the setting.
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
    let pack = disclosure_rules::parse(&text, &format!("{SETTING} {path}"))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn written(name: &str, text: &str) -> String {
        let path = std::env::temp_dir().join(format!("epr-dr3-{name}-{}.toml", std::process::id()));
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn no_file_is_no_pack_and_a_good_one_loads() {
        assert_eq!(load_from(None).unwrap(), None);
        let good = written(
            "good",
            "[pack]\nid = \"x\"\nplace = \"P\"\nlaw_as_of = \"2026-11-26\"\n",
        );
        let pack = load_from(Some(&good)).unwrap().expect("a pack");
        assert!(pack.version().starts_with("x@2026-11-26#"));
        let _ = std::fs::remove_file(good);
    }

    #[test]
    fn a_blank_path_a_missing_file_and_a_contradiction_stop_the_start_and_say_why() {
        assert!(load_from(Some(" ")).unwrap_err().contains("blank"));
        let missing = load_from(Some("/nonexistent/epr-dr3.toml")).unwrap_err();
        assert!(missing.starts_with(SETTING), "{missing}");
        let bad = written(
            "bad",
            "[pack]\nid = \"x\"\nplace = \"P\"\nlaw_as_of = \"2026-11-26\"\n[[rule]]\nkey = \"emergency-beats-refusal\"\nvalue = \"yes\"\nsource = \"s\"\n",
        );
        let e = load_from(Some(&bad)).unwrap_err();
        assert!(e.contains("patient-may-close-emergency"), "{e}");
        let _ = std::fs::remove_file(bad);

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
        let good = written(
            "cached",
            "[pack]\nid = \"x\"\nplace = \"P\"\nlaw_as_of = \"2026-11-26\"\n",
        );
        let rt = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(SETTING, good.as_str())]),
        ));
        crate::runtime::Runtime::scope(rt, async {
            assert!(check_settings().is_ok());
            // Second read hits the in-process cache.
            let second = load().unwrap().expect("cached pack");
            assert!(second.version().starts_with("x@2026-11-26#"));
        })
        .await;
        let _ = std::fs::remove_file(good);
    }
}

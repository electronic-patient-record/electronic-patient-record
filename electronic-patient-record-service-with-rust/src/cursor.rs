//! Signed cursor pages for lists that a record policy filters row by row (`axa::cursor_pagination` 0.1.4).
//!
//! A list whose rows the caller may or may not see, one by one, must not fetch one page and drop what the caller may not
//! see: the page comes back short, which says that rows were hidden, and how many. [`axa::cursor_pagination::CursorPage::fill`] reads on in
//! batches until the page is full, up to a read budget, and the next page starts right after the last row it returned.
//! Patient search is such a list: a patient's refusal of disclosure hides them from some callers.
//!
//! The key is `EPR_CURSOR_KEY` (or a file named by `EPR_CURSOR_KEY_FILE`), at least 32 bytes as hex. Without it a random key is made for the process, so a cursor
//! does not outlive a restart and is refused (400) by another replica, which is safe, and the start says nothing. A
//! cursor holds only for the caller and purpose of use it was made for ([`context`]).

use axa::cursor_pagination::{CursorKey, CursorLimits, MIN_KEY_LEN};
use std::sync::LazyLock;

/// The setting's name.
pub const SETTING: &str = "EPR_CURSOR_KEY";

/// The secret-file setting's name.
pub const FILE_SETTING: &str = "EPR_CURSOR_KEY_FILE";

/// Patient search: 50 a page, as before, and no more.
pub const SEARCH_LIMITS: CursorLimits = CursorLimits {
    default_limit: 50,
    max_limit: 50,
};

/// The most rows one search request reads to fill its page: ten pages. A caller who may see almost nothing cannot make
/// every request read the whole table; a page that spent the budget may come back short with a next link.
pub const SEARCH_MAX_SCAN: u64 = 500;

fn from_hex(text: &str) -> Option<Vec<u8>> {
    text.trim()
        .as_bytes()
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .filter(|p| p.len() == 2)
                .and_then(|p| u8::from_str_radix(p, 16).ok())
        })
        .collect()
}

/// The key in `text` (hex), or why not.
///
/// # Errors
///
/// Not hex, or shorter than [`MIN_KEY_LEN`] bytes.
pub fn key_from(text: &str) -> Result<CursorKey, String> {
    let bytes = from_hex(text).ok_or_else(|| format!("{SETTING} must be hex"))?;
    CursorKey::new(&bytes)
        .map_err(|e| format!("{SETTING}: {e}; give at least {MIN_KEY_LEN} bytes as hex"))
}

/// A key for this process alone, from two random UUIDs (32 bytes, 244 random bits). `None` only if 32 bytes were ever
/// too short for a key, which [`MIN_KEY_LEN`] says they are not.
static PROCESS_KEY: LazyLock<Option<CursorKey>> = LazyLock::new(|| {
    let mut bytes = Vec::with_capacity(32);
    bytes.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    bytes.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    CursorKey::new(&bytes).ok()
});

/// The key in force: `EPR_CURSOR_KEY` (or `EPR_CURSOR_KEY_FILE`), or the process's own.
///
/// # Errors
///
/// As [`key_from`], for a setting that is set and wrong (the start refuses it first), or when the key file cannot be read.
pub fn key() -> Result<CursorKey, String> {
    let source = integrity_mac::resolve_root_key(
        crate::runtime::setting(SETTING).as_deref(),
        crate::runtime::setting(FILE_SETTING).as_deref(),
    );
    if let Some(warning) = &source.warning {
        tracing::warn!("{warning}");
    }
    if let Some(error) = source.error {
        return Err(error);
    }
    match source.key.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(text) => key_from(text),
        None => PROCESS_KEY
            .clone()
            .ok_or_else(|| "no cursor key could be made for this process".to_string()),
    }
}

/// Check the key at start: one that is set and wrong stops the service.
///
/// # Errors
///
/// As [`key_from`].
pub fn check_settings() -> Result<(), String> {
    key().map(|_| ())
}

/// What a cursor is bound to: the caller and the purpose of use, so that a cursor carried to another caller, who may see
/// other rows, is refused.
#[must_use]
pub fn context(subject: &str, purpose: crate::policy::Purpose) -> String {
    format!("{subject}|{purpose:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_hex_of_at_least_32_bytes() {
        assert!(key_from(&"ab".repeat(32)).is_ok());
        assert!(key_from(&"AB".repeat(40)).is_ok());
        assert!(
            key_from(&"ab".repeat(31))
                .unwrap_err()
                .contains("at least 32")
        );
        assert!(
            key_from("not hex at all, not at all, no")
                .unwrap_err()
                .contains("hex")
        );
        assert!(key_from("abc").unwrap_err().contains("hex"));
    }

    #[test]
    fn a_cursor_holds_only_for_its_caller_and_purpose() {
        use crate::policy::Purpose;
        assert_ne!(
            context("a", Purpose::Treatment),
            context("b", Purpose::Treatment)
        );
        assert_ne!(
            context("a", Purpose::Treatment),
            context("a", Purpose::Operations)
        );
    }

    #[tokio::test]
    async fn runtime_cursor_key_uses_process_default_or_configured_hex() {
        let unset = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[]),
        ));
        crate::runtime::Runtime::scope(unset, async {
            assert!(check_settings().is_ok());
        })
        .await;

        let hex_key = "ab".repeat(32);
        let valid = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(SETTING, hex_key.as_str())]),
        ));
        crate::runtime::Runtime::scope(valid, async {
            assert!(check_settings().is_ok());
        })
        .await;

        let bad = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(SETTING, "not-hex")]),
        ));
        crate::runtime::Runtime::scope(bad, async {
            assert!(check_settings().is_err());
        })
        .await;

        let blank = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(SETTING, "   ")]),
        ));
        crate::runtime::Runtime::scope(blank, async {
            assert!(check_settings().is_ok());
        })
        .await;
    }

    #[tokio::test]
    async fn runtime_cursor_key_reads_from_file_and_refuses_unreadable_or_invalid() {
        let dir = std::env::temp_dir().join(format!("epr-cursor-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let valid_path = dir.join("valid.key");
        std::fs::write(&valid_path, format!("{}\n", "cd".repeat(32))).unwrap();
        let bad_path = dir.join("bad.key");
        std::fs::write(&bad_path, "not-hex").unwrap();
        let missing_path = dir.join("missing.key");

        let from_file = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(FILE_SETTING, valid_path.to_str().unwrap())]),
        ));
        crate::runtime::Runtime::scope(from_file, async {
            assert!(check_settings().is_ok());
        })
        .await;

        let both = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[
                (SETTING, "ab".repeat(32).as_str()),
                (FILE_SETTING, valid_path.to_str().unwrap()),
            ]),
        ));
        crate::runtime::Runtime::scope(both, async {
            assert!(check_settings().is_ok());
        })
        .await;

        let invalid_file = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(FILE_SETTING, bad_path.to_str().unwrap())]),
        ));
        crate::runtime::Runtime::scope(invalid_file, async {
            assert!(check_settings().is_err());
        })
        .await;

        let missing_file = std::sync::Arc::new(crate::runtime::Runtime::with_settings(
            crate::runtime::Settings::from_pairs(&[(FILE_SETTING, missing_path.to_str().unwrap())]),
        ));
        crate::runtime::Runtime::scope(missing_file, async {
            assert!(check_settings().is_err());
        })
        .await;

        let _ = std::fs::remove_dir_all(&dir);
    }
}

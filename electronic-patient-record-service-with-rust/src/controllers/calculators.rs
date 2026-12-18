//! The switch on features that calculate a value a clinician may decide on (OQ-6), such as an average of blood pressures
//! (OM-10). `plan.md` keeps calculators behind a flag until somebody has assessed whether they are a medical device
//! where they are used, so they are **off** unless a deployment sets `EPR_CALCULATORS`.

use crate::api_error::ApiError;

/// The setting.
pub const SETTING: &str = "EPR_CALCULATORS";

/// The setting's value: unset, blank, `false` or `0` is off; `true` or `1` is on.
///
/// # Errors
///
/// Anything else, so that a typo stops the service starting.
fn parse(raw: Option<&str>) -> Result<bool, String> {
    match raw.map(str::trim) {
        None | Some("" | "false" | "0") => Ok(false),
        Some("true" | "1") => Ok(true),
        Some(other) => Err(format!("{SETTING} must be true or false, not {other:?}")),
    }
}

/// Check the setting at start-up.
///
/// # Errors
///
/// A value that is neither on nor off.
pub fn init() -> Result<bool, String> {
    parse(crate::runtime::setting(SETTING).as_deref())
}

/// Refuse when calculators are off. A value that cannot be read is off.
///
/// # Errors
///
/// 404, saying that the feature is off here, so that it is not read as "this patient has none".
pub(super) fn require_on() -> Result<(), ApiError> {
    if init().unwrap_or(false) {
        return Ok(());
    }
    Err(ApiError::new(
        axum::http::StatusCode::NOT_FOUND,
        "calculated values are switched off on this service",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculators_are_off_unless_a_deployment_says_so() {
        for off in [None, Some(""), Some(" "), Some("false"), Some("0")] {
            assert_eq!(parse(off), Ok(false), "{off:?}");
        }
        for on in ["true", "1", " true "] {
            assert_eq!(parse(Some(on)), Ok(true), "{on:?}");
        }
        assert!(parse(Some("yes")).is_err());
    }
}

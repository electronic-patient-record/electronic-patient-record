//! Anonymous aggregates (AR-1): what the `aggregate-reporter` role may read about the application as a whole, for
//! auditing, statutory and government returns and a jurisdiction's legal requirements.
//!
//! A count is the only thing shown, and a small count is not: a count from 1 up to [`SUPPRESS_BELOW`] less one is
//! suppressed (shown as `null` with a reason, never as zero), because a small number can point at a person. Every count
//! shown is rounded to the nearest [`ROUND_TO`], so two reports a day apart cannot be subtracted to find one person. A
//! true zero is shown as zero: nothing happened, and nothing about a person is told by it.
//!
//! **The threshold and the rounding are an engineer's first draft, not a privacy officer's decision** (OQ-AR1). Rules
//! differ by jurisdiction and by the use of the figures; a deployment must have them reviewed before any return is made.

use serde::Serialize;

/// The smallest count shown. Counts from 1 to this less one are suppressed.
pub const SUPPRESS_BELOW: u64 = 11;

/// Shown counts are rounded to the nearest multiple of this.
pub const ROUND_TO: u64 = 5;

/// One measure as it may be shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    /// The measure's stable name, such as `patients-on-record`.
    pub name: &'static str,
    /// The count after suppression and rounding, or `None` when suppressed.
    pub value: Option<u64>,
    /// Why there is no value, when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

/// The reason a suppressed count gives.
pub const SUPPRESSED: &str = "suppressed: a small number could identify a person";

/// Show one count: zero as zero, a small count suppressed, any other rounded to the nearest [`ROUND_TO`].
#[must_use]
pub fn show(name: &'static str, count: u64) -> Shown {
    if count == 0 {
        return Shown {
            name,
            value: Some(0),
            reason: None,
        };
    }
    if count < SUPPRESS_BELOW {
        return Shown {
            name,
            value: None,
            reason: Some(SUPPRESSED),
        };
    }
    let half = ROUND_TO.checked_div(2).unwrap_or(0);
    // At the very top of the range, where adding half would overflow, the count is rounded down instead.
    let rounded = count
        .checked_add(half)
        .unwrap_or(count)
        .checked_div(ROUND_TO)
        .and_then(|n| n.checked_mul(ROUND_TO))
        .unwrap_or(count);
    // 11 and 12 show as 10. A true 10 is suppressed, so a shown 10 means 11 or 12 and tells nothing suppression hid.
    Shown {
        name,
        value: Some(rounded),
        reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_zero_and_never_suppressed() {
        assert_eq!(show("x", 0).value, Some(0));
        assert_eq!(show("x", 0).reason, None);
    }

    #[test]
    fn one_to_ten_are_suppressed_with_a_reason_never_zero() {
        for n in 1..SUPPRESS_BELOW {
            let s = show("x", n);
            assert_eq!(s.value, None, "{n}");
            assert_eq!(s.reason, Some(SUPPRESSED), "{n}");
        }
    }

    #[test]
    fn eleven_and_more_are_rounded_to_the_nearest_five() {
        assert_eq!(show("x", 11).value, Some(10));
        assert_eq!(show("x", 12).value, Some(10));
        assert_eq!(show("x", 13).value, Some(15));
        assert_eq!(show("x", 17).value, Some(15));
        assert_eq!(show("x", 18).value, Some(20));
        assert_eq!(show("x", 1_000_002).value, Some(1_000_000));
        assert_eq!(show("x", u64::MAX).value.map(|v| v % ROUND_TO), Some(0));
        for n in SUPPRESS_BELOW..1_000 {
            let v = show("x", n).value.unwrap();
            assert_eq!(v % ROUND_TO, 0, "{n}");
            assert!(v.abs_diff(n) <= ROUND_TO / 2, "{n} shown as {v}");
        }
    }

    #[test]
    fn a_suppressed_count_serialises_as_null_with_its_reason() {
        let json = serde_json::to_value(show("patients-on-record", 3)).unwrap();
        assert_eq!(json["value"], serde_json::Value::Null);
        assert_eq!(json["reason"], SUPPRESSED);
        let json = serde_json::to_value(show("patients-on-record", 40)).unwrap();
        assert_eq!(json["value"], 40);
        assert!(json.get("reason").is_none());
    }
}

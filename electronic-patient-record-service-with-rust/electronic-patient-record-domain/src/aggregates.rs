//! Anonymous aggregates (AR-1): what the `aggregate-reporter` role may read about the application as a whole, for
//! auditing, statutory and government returns and a jurisdiction's legal requirements.
//!
//! A count is the only thing shown, and a small count is not: a count from 1 up to [`SUPPRESS_BELOW`] less one is
//! suppressed (shown as `null` with a reason, never as zero), because a small number can point at a person. Every count
//! shown is rounded to the nearest [`ROUND_TO`]. This limits precision but comparisons between reports can still
//! reveal information. A true zero is shown as zero.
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

/// Choose the closer multiple, rounding a tie upwards. Only add the distance to the chosen multiple
/// so a representable result near `u64::MAX` never needs an out-of-range intermediate value.
fn nearest_multiple(count: u64, step: u64) -> Option<u64> {
    let down = count.checked_rem(step)?;
    let up = step.checked_sub(down)?;
    if down < up {
        count.checked_sub(down)
    } else {
        count.checked_add(up)
    }
}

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
    let value = nearest_multiple(count, ROUND_TO);
    Shown {
        name,
        value,
        reason: value
            .is_none()
            .then_some("unavailable: count could not be rounded"),
    }
}

/// The reason a part gives when it is hidden only so that a suppressed part cannot be worked out by difference.
pub const SUPPRESSED_COMPLEMENT: &str =
    "suppressed: shown, it would let a suppressed count be worked out from the total";

/// Show a total and the parts it is made of (RD-4). Each is first shown as by [`show`]. Then, while some part is
/// suppressed and the suppressed parts together count fewer than [`SUPPRESS_BELOW`], the smallest part still shown
/// (a true zero excepted, which tells nothing) is suppressed too, with [`SUPPRESSED_COMPLEMENT`]: so the total less
/// the shown parts never leaves one small count to be read. When no further part can be hidden, the total is
/// suppressed instead. A total that is not the sum of its parts is not checked here; the caller passes the sum.
#[must_use]
pub fn show_parts(
    total: (&'static str, u64),
    parts: &[(&'static str, u64)],
) -> (Shown, Vec<Shown>) {
    let mut shown: Vec<Shown> = parts.iter().map(|(n, c)| show(n, *c)).collect();
    let mut total_shown = show(total.0, total.1);
    loop {
        // An overflowing sum is far past the threshold: enough is hidden.
        let hidden = parts
            .iter()
            .zip(&shown)
            .filter(|(_, s)| s.value.is_none())
            .try_fold(0_u64, |sum, ((_, c), _)| sum.checked_add(*c));
        match hidden {
            Some(h) if h > 0 && h < SUPPRESS_BELOW => {}
            _ => break,
        }
        let next = parts
            .iter()
            .zip(&shown)
            .enumerate()
            .filter(|(_, ((_, c), s))| s.value.is_some() && *c > 0)
            .min_by_key(|(_, ((_, c), _))| *c)
            .map(|(i, _)| i);
        match next.and_then(|i| shown.get_mut(i)) {
            Some(s) => {
                s.value = None;
                s.reason = Some(SUPPRESSED_COMPLEMENT);
            }
            None => {
                if total_shown.value.is_some() {
                    total_shown.value = None;
                    total_shown.reason = Some(SUPPRESSED_COMPLEMENT);
                }
                break;
            }
        }
    }
    (total_shown, shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shown figures leave for the suppressed parts: the shown total less the shown parts. `None` when the
    /// total is hidden too.
    fn left_over(total: &Shown, parts: &[Shown]) -> Option<i128> {
        let shown = parts
            .iter()
            .filter_map(|p| p.value)
            .try_fold(0_i128, |s, v| s.checked_add(i128::from(v)))?;
        total.value.and_then(|t| i128::from(t).checked_sub(shown))
    }

    #[test]
    fn a_breakdown_with_no_small_part_is_shown_whole() {
        let (t, p) = show_parts(("all", 60), &[("a", 30), ("b", 30)]);
        assert_eq!(t.value, Some(60));
        assert_eq!(
            p.iter().map(|s| s.value).collect::<Vec<_>>(),
            [Some(30), Some(30)]
        );
    }

    #[test]
    fn cohorts_of_zero_one_and_one_under_the_threshold() {
        let k1 = SUPPRESS_BELOW - 1;
        for small in [0, 1, k1] {
            let (t, p) = show_parts(("all", 40 + small), &[("a", 40), ("b", small)]);
            if small == 0 {
                assert_eq!(p[1].value, Some(0), "a true zero is shown");
                assert_eq!(p[0].value, Some(40));
                continue;
            }
            assert_eq!(p[1].value, None, "{small}");
            assert_eq!(p[1].reason, Some(SUPPRESSED));
            assert_eq!(p[0].value, None, "{small}: its complement is hidden too");
            assert_eq!(p[0].reason, Some(SUPPRESSED_COMPLEMENT));
            assert!(t.value.is_some(), "the total alone tells nothing small");
        }
    }

    /// The differencing attempt: subtract the shown parts from the shown total. Whatever is left covers suppressed
    /// parts that together are never fewer than the threshold, so no one small count can be read from it.
    #[test]
    fn a_differencing_attempt_never_isolates_a_small_count() {
        let sizes = [
            0_u64,
            1,
            2,
            5,
            SUPPRESS_BELOW - 1,
            SUPPRESS_BELOW,
            12,
            25,
            60,
        ];
        for &a in &sizes {
            for &b in &sizes {
                for &c in &sizes {
                    let parts = [("a", a), ("b", b), ("c", c)];
                    let (t, p) = show_parts(("all", a + b + c), &parts);
                    let hidden = parts
                        .iter()
                        .zip(&p)
                        .filter(|(_, s)| s.value.is_none())
                        .try_fold(0_u64, |s, ((_, n), _)| s.checked_add(*n))
                        .unwrap();
                    if let Some(rest) = left_over(&t, &p)
                        && hidden > 0
                    {
                        assert!(
                            hidden >= SUPPRESS_BELOW,
                            "{parts:?}: {hidden} hidden, {rest} left over"
                        );
                    }
                    for (s, (_, n)) in p.iter().zip(&parts) {
                        if (1..SUPPRESS_BELOW).contains(n) {
                            assert_eq!(s.value, None, "{parts:?}: a small part was shown");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn when_no_part_is_left_to_hide_the_total_goes() {
        // Two small parts summing under the threshold: both suppressed, nothing else to hide, so the total is too
        // (it is small itself here, and suppressed by the first rule).
        let (t, p) = show_parts(("all", 7), &[("a", 3), ("b", 4)]);
        assert_eq!((t.value, p[0].value, p[1].value), (None, None, None));
        // A small part beside true zeros only: the zeros tell nothing, so the total, which would give it away, goes.
        let (t, p) = show_parts(("all", 3), &[("a", 3), ("b", 0)]);
        assert_eq!(p[1].value, Some(0));
        assert_eq!(t.value, None);
    }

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
    fn rounding_stays_nearest_at_the_top_of_the_count_range() {
        // Use wider arithmetic as an independent reference at the SQL and domain limits.
        for top in [i64::MAX.unsigned_abs(), u64::MAX] {
            for n in top - 100..=top {
                let expected = (u128::from(n) + 2) / 5 * 5;
                let shown = show("x", n);
                assert_eq!(shown.value.map(u128::from), Some(expected), "{n}");
                assert_eq!(shown.reason, None, "{n}");
            }
        }
    }

    #[test]
    fn invalid_or_unrepresentable_rounding_has_no_fallback() {
        assert_eq!(nearest_multiple(19, 0), None);
        assert_eq!(nearest_multiple(19, 2), Some(20));
        assert_eq!(nearest_multiple(u64::MAX, 2), None);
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

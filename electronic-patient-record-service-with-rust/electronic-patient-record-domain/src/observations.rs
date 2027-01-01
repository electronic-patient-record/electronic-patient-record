//! Vitals and observations (RC-6): the rules, pure.
//!
//! An [`Observation`] is one measured value for one LOINC code, with its UCUM unit and, if the sender gave
//! them, a reference range and a critical range. [`validate`] says what is wrong with one before it is
//! stored, as a stable code plus a sentence; [`flag`] says whether the value is low, high or critical.
//!
//! The rules, each written down because each could mislead a clinician if it went wrong:
//!
//! - **Only the standard vital signs are accepted** ([`SUPPORTED`]). Any other code is refused as
//!   unsupported, never stored on a guess.
//! - **One unit per code, no conversion.** A unit other than the code's own is refused (`unit_mismatch`):
//!   converting °F to °C or lb to kg here would be a second place for an error to hide.
//! - **Absent evidence is `null` with a reason, never zero.** No value needs an [`AbsentReason`]; a value
//!   and a reason together are refused; zero is a value like any other and must pass the plausibility bounds.
//! - **A pain score names its scale** (PN-3): the code is the instrument. It is a whole number, has reasons of its own
//!   for no score ("asleep" is not "declined"), and takes no range, so it is never called normal ([`is_score`]).
//! - **Implausible values are refused**, not flagged (a systolic pressure of 3 is a slip of the keys). The
//!   bounds in [`SUPPORTED`] are wide guesses at what is physically possible, **not clinical limits**.
//! - **The range is the sender's.** No table of normal values is held, so with no range the flag is `None`
//!   ("not assessed"), never "normal", and a range with neither bound is no range. A value on the edge of a range is
//!   normal; only strictly outside is low or high, and strictly outside the critical range is critical, with or
//!   without a reference range (AG-2, a first draft: OQ-AG2).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A supported vital sign.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Supported {
    /// LOINC code.
    pub loinc: &'static str,
    /// The one UCUM unit accepted.
    pub unit: &'static str,
    /// Smallest value accepted (a guess at what is physically possible).
    pub min: f64,
    /// Largest value accepted (as above).
    pub max: f64,
}

/// The vital signs this accepts. Bounds are guesses, not clinical limits, and nobody has reviewed them.
pub const SUPPORTED: &[Supported] = &[
    Supported {
        loinc: "8480-6",
        unit: "mm[Hg]",
        min: 30.0,
        max: 350.0,
    }, // systolic blood pressure
    Supported {
        loinc: "8462-4",
        unit: "mm[Hg]",
        min: 10.0,
        max: 250.0,
    }, // diastolic blood pressure
    Supported {
        loinc: "8867-4",
        unit: "/min",
        min: 10.0,
        max: 350.0,
    }, // heart rate
    Supported {
        loinc: "9279-1",
        unit: "/min",
        min: 1.0,
        max: 120.0,
    }, // respiratory rate
    Supported {
        loinc: "8310-5",
        unit: "Cel",
        min: 20.0,
        max: 50.0,
    }, // body temperature
    Supported {
        loinc: "59408-5",
        unit: "%",
        min: 1.0,
        max: 100.0,
    }, // oxygen saturation, pulse oximetry
    Supported {
        loinc: "29463-7",
        unit: "kg",
        min: 0.2,
        max: 700.0,
    }, // body weight
    Supported {
        loinc: "8302-2",
        unit: "cm",
        min: 20.0,
        max: 280.0,
    }, // body height
    Supported {
        loinc: PAIN_NUMERIC,
        unit: "{score}",
        min: 0.0,
        max: 10.0,
    }, // pain, the patient's own number from 0 to 10
];

/// Pain as the patient's own number from 0 to 10 (PN-3, `spec/pain`). The code is the instrument, so a number can not be
/// sent without one, and the codes of other pain scales are refused until each is decided (OQ-P1 to OQ-P3).
pub const PAIN_NUMERIC: &str = "72514-3";

/// Whether the code is a score a patient gives: a whole number with no normal range, and its own reasons for none.
#[must_use]
pub fn is_score(loinc: &str) -> bool {
    loinc == PAIN_NUMERIC
}

/// The entry for a LOINC code, if supported.
#[must_use]
pub fn supported(loinc: &str) -> Option<&'static Supported> {
    SUPPORTED.iter().find(|s| s.loinc == loinc)
}

/// Why there is no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AbsentReason {
    /// Not measured.
    NotDone,
    /// The patient declined.
    Declined,
    /// The attempt failed (a sensor off the finger, a cuff that would not hold).
    Failed,
    /// The result is not known.
    Unknown,
    /// Nobody asked the patient. For a score only, as are the two below.
    NotAsked,
    /// The patient could not say.
    UnableToSelfReport,
    /// The patient was asleep.
    Asleep,
}

impl AbsentReason {
    /// Whether the reason is one for a score (`score`) or for a measurement. A pain score that "failed" would not say
    /// whether the patient was asked, and a heart rate is not missing because nobody asked.
    #[must_use]
    pub fn fits(self, score: bool) -> bool {
        match self {
            AbsentReason::Declined => true,
            AbsentReason::NotDone | AbsentReason::Failed | AbsentReason::Unknown => !score,
            AbsentReason::NotAsked | AbsentReason::UnableToSelfReport | AbsentReason::Asleep => {
                score
            }
        }
    }
}

/// A range of values. Either end may be absent; an absent end is unbounded.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range {
    /// Lower end, inclusive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    /// Upper end, inclusive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
}

/// One observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// LOINC code.
    pub code: String,
    /// The measured value, or `None` with an `absent_reason`. Never zero for "none".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// UCUM unit; required with a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Why there is no value; required without one, refused with one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absent_reason: Option<AbsentReason>,
    /// The reference range the sender gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    /// The critical range the sender gave: outside it is critical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub critical: Option<Range>,
}

/// Where a value sits against its ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flag {
    /// Below the critical range.
    CriticalLow,
    /// Below the reference range.
    Low,
    /// Within the reference range, ends included.
    Normal,
    /// Above the reference range.
    High,
    /// Above the critical range.
    CriticalHigh,
}

impl Flag {
    /// The kebab-case word, as serialised.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Flag::CriticalLow => "critical-low",
            Flag::Low => "low",
            Flag::Normal => "normal",
            Flag::High => "high",
            Flag::CriticalHigh => "critical-high",
        }
    }
}

/// Whether `o` is outside its reference or critical range. No value, no range, or a range that makes no sense is not
/// out of range: [`flag`] gives no flag, and no flag is never read as abnormal or as normal.
#[must_use]
pub fn out_of_range(o: &Observation) -> bool {
    flag(o).is_some_and(|f| f != Flag::Normal)
}

/// The facts an observation's task events carry (TL-3): `code`, the LOINC code, and `flag`, the [`Flag`] word, only
/// when there is a flag.
#[must_use]
pub fn task_facts(o: &Observation) -> BTreeMap<String, String> {
    let mut facts = BTreeMap::from([("code".to_string(), o.code.clone())]);
    if let Some(f) = flag(o) {
        facts.insert("flag".to_string(), f.word().to_string());
    }
    facts
}

/// `r`, unless it has neither bound: a range with no bounds is no range (AG-2), so it is kept as absent.
#[must_use]
pub fn bounded(r: Option<Range>) -> Option<Range> {
    r.filter(|r| r.low.is_some() || r.high.is_some())
}

/// Whether a bound is absent or a finite number (not infinity or NaN).
fn finite(x: Option<f64>) -> bool {
    x.is_none_or(f64::is_finite)
}

/// What is wrong with a reference range, if anything: a bound that is not finite, or a low end above the high end.
fn range_problem(name: &str, r: &Range) -> Option<String> {
    if !finite(r.low) || !finite(r.high) {
        return Some(format!("the {name} range has a number that is not finite"));
    }
    match (r.low, r.high) {
        (Some(l), Some(h)) if l > h => Some(format!(
            "the {name} range has its low end above its high end"
        )),
        _ => None,
    }
}

/// What is wrong with an observation, each as a stable code and a sentence, in a fixed order; empty if
/// nothing. Codes: `code_unsupported`, `value_missing`, `value_and_reason`, `value_not_finite`,
/// `unit_missing`, `unit_mismatch`, `value_implausible`, `value_not_whole`, `reason_not_used`, `range_not_used`,
/// `range_invalid`, `critical_range_invalid`, `critical_inside_range`.
#[must_use]
pub fn validate(o: &Observation) -> Vec<(&'static str, String)> {
    let mut problems = Vec::new();
    let spec = supported(&o.code);
    if spec.is_none() {
        problems.push((
            "code_unsupported",
            format!(
                "LOINC code {:?} is not one of the supported vital signs",
                o.code
            ),
        ));
    }
    match (o.value, o.absent_reason) {
        (None, None) => problems.push((
            "value_missing",
            "there is no value and no reason for none".to_string(),
        )),
        (Some(_), Some(_)) => problems.push((
            "value_and_reason",
            "a value and a reason for having none cannot both be given".to_string(),
        )),
        _ => {}
    }
    if let Some(v) = o.value {
        if !v.is_finite() {
            problems.push((
                "value_not_finite",
                "the value is not a finite number".to_string(),
            ));
        }
        match (&o.unit, spec) {
            (None, _) => problems.push(("unit_missing", "a value needs a unit".to_string())),
            (Some(u), Some(s)) if u != s.unit => problems.push((
                "unit_mismatch",
                format!(
                    "the unit {u:?} does not fit this code, which takes {:?}",
                    s.unit
                ),
            )),
            _ => {}
        }
        // The bounds are in the code's own unit, so they say nothing about a value in another one.
        if let Some(s) = spec
            && v.is_finite()
            && o.unit.as_deref() == Some(s.unit)
            && (v < s.min || v > s.max)
        {
            problems.push((
                "value_implausible",
                format!(
                    "{v} is outside what is possible for this code ({} to {})",
                    s.min, s.max
                ),
            ));
        }
    }
    if let Some(s) = spec {
        let score = is_score(s.loinc);
        if score && o.value.is_some_and(|v| v.fract().abs() > 0.0_f64) {
            problems.push(("value_not_whole", "a score is a whole number".to_string()));
        }
        if o.absent_reason.is_some_and(|r| !r.fits(score)) {
            problems.push((
                "reason_not_used",
                "this reason for no value is not one for this code".to_string(),
            ));
        }
        // A range would give a flag, and "normal" beside a pain score would be read as no need to act.
        if score && (bounded(o.range).is_some() || bounded(o.critical).is_some()) {
            problems.push((
                "range_not_used",
                "a pain score has no reference or critical range".to_string(),
            ));
        }
    }
    if let Some(m) = o.range.as_ref().and_then(|r| range_problem("reference", r)) {
        problems.push(("range_invalid", m));
    }
    if let Some(m) = o
        .critical
        .as_ref()
        .and_then(|r| range_problem("critical", r))
    {
        problems.push(("critical_range_invalid", m));
    }
    if let (Some(r), Some(c)) = (&o.range, &o.critical)
        && range_problem("reference", r).is_none()
        && range_problem("critical", c).is_none()
    {
        let low_inside = matches!((r.low, c.low), (Some(rl), Some(cl)) if cl > rl);
        let high_inside = matches!((r.high, c.high), (Some(rh), Some(ch)) if ch < rh);
        // With one bound a side missing, the opposite bounds can still cross (RV-59).
        let crossed = matches!((r.high, c.low), (Some(rh), Some(cl)) if cl > rh)
            || matches!((r.low, c.high), (Some(rl), Some(ch)) if ch < rl);
        if low_inside || high_inside || crossed {
            problems.push((
                "critical_inside_range",
                "the critical range must lie outside the reference range".to_string(),
            ));
        }
    }
    problems
}

/// Where the value sits, or `None` when it cannot be said: no value, a value that is not finite, no reference range to
/// judge it by, or a range that [`validate`] would refuse. `None` means "not assessed", never normal. A range with no
/// bounds is no range ([`bounded`]). A crossed critical limit is the sender's own and is said whether or not there is a
/// usable reference range (AG-2); a critical limit that is not crossed says nothing about normal.
#[must_use]
pub fn flag(o: &Observation) -> Option<Flag> {
    let v = o.value.filter(|v| v.is_finite())?;
    if let Some(c) = bounded(o.critical) {
        if range_problem("critical", &c).is_some() {
            return None;
        }
        if c.low.is_some_and(|l| v < l) {
            return Some(Flag::CriticalLow);
        }
        if c.high.is_some_and(|h| v > h) {
            return Some(Flag::CriticalHigh);
        }
    }
    let r = bounded(o.range).filter(|r| range_problem("reference", r).is_none())?;
    if r.low.is_some_and(|l| v < l) {
        return Some(Flag::Low);
    }
    if r.high.is_some_and(|h| v > h) {
        return Some(Flag::High);
    }
    Some(Flag::Normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(code: &str, value: f64, unit: &str) -> Observation {
        Observation {
            code: code.into(),
            value: Some(value),
            unit: Some(unit.into()),
            absent_reason: None,
            range: None,
            critical: None,
        }
    }
    fn heart(value: f64) -> Observation {
        obs("8867-4", value, "/min")
    }
    fn with_ranges(mut o: Observation) -> Observation {
        o.range = Some(Range {
            low: Some(60.0),
            high: Some(100.0),
        });
        o.critical = Some(Range {
            low: Some(40.0),
            high: Some(140.0),
        });
        o
    }
    fn codes(o: &Observation) -> Vec<&'static str> {
        validate(o).into_iter().map(|(c, _)| c).collect()
    }

    #[test]
    fn every_supported_code_accepts_a_value_at_each_bound_and_refuses_just_outside() {
        for s in SUPPORTED {
            // The next number outside: a score is whole, so a fraction would be refused for that as well.
            let step = if is_score(s.loinc) { 1.0 } else { 0.001 };
            assert!(
                validate(&obs(s.loinc, s.min, s.unit)).is_empty(),
                "{} min",
                s.loinc
            );
            assert!(
                validate(&obs(s.loinc, s.max, s.unit)).is_empty(),
                "{} max",
                s.loinc
            );
            assert_eq!(
                codes(&obs(s.loinc, s.min - step, s.unit)),
                ["value_implausible"],
                "{}",
                s.loinc
            );
            assert_eq!(
                codes(&obs(s.loinc, s.max + step, s.unit)),
                ["value_implausible"],
                "{}",
                s.loinc
            );
        }
    }

    #[test]
    fn zero_is_a_value_not_an_absence_and_is_refused_for_every_vital_but_a_pain_score() {
        let takes_zero: Vec<&str> = SUPPORTED
            .iter()
            .filter(|s| match codes(&obs(s.loinc, 0.0, s.unit)).as_slice() {
                [] => true,
                other => {
                    assert_eq!(other, ["value_implausible"], "{}", s.loinc);
                    false
                }
            })
            .map(|s| s.loinc)
            .collect();
        assert_eq!(takes_zero, [PAIN_NUMERIC], "no pain is a score");
    }

    #[test]
    fn the_codes_are_the_standard_vitals_and_each_has_a_unique_loinc() {
        let mut seen: Vec<&str> = SUPPORTED.iter().map(|s| s.loinc).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), SUPPORTED.len());
        assert_eq!(SUPPORTED.len(), 9);
        let scores: Vec<&str> = SUPPORTED
            .iter()
            .map(|s| s.loinc)
            .filter(|c| is_score(c))
            .collect();
        assert_eq!(scores, [PAIN_NUMERIC]);
        assert_eq!(supported("8310-5").map(|s| s.unit), Some("Cel"));
        assert!(supported("2160-0").is_none());
    }

    #[test]
    fn an_unsupported_code_is_refused() {
        assert_eq!(codes(&obs("2160-0", 1.0, "mg/dL")), ["code_unsupported"]);
        assert_eq!(codes(&obs("", 1.0, "/min")), ["code_unsupported"]);
    }

    #[test]
    fn a_unit_that_does_not_fit_the_code_is_refused_and_never_converted() {
        // 98.6 is a fine Fahrenheit temperature: it is refused for its unit, not called implausible.
        assert_eq!(codes(&obs("8310-5", 98.6, "[degF]")), ["unit_mismatch"]);
        assert_eq!(codes(&obs("29463-7", 70.0, "[lb_av]")), ["unit_mismatch"]);
        assert_eq!(codes(&obs("8867-4", 70.0, "mm[Hg]")), ["unit_mismatch"]);
        assert_eq!(codes(&obs("8867-4", 70.0, "")), ["unit_mismatch"]);
        assert_eq!(codes(&obs("8867-4", 70.0, "/MIN")), ["unit_mismatch"]);
    }

    #[test]
    fn a_value_needs_a_unit() {
        let mut o = heart(70.0);
        o.unit = None;
        assert_eq!(codes(&o), ["unit_missing"]);
    }

    #[test]
    fn no_value_needs_a_reason_and_a_value_refuses_one() {
        let mut none = heart(70.0);
        none.value = None;
        none.unit = None;
        assert_eq!(codes(&none), ["value_missing"]);
        for reason in [
            AbsentReason::NotDone,
            AbsentReason::Declined,
            AbsentReason::Failed,
            AbsentReason::Unknown,
        ] {
            none.absent_reason = Some(reason);
            assert!(validate(&none).is_empty(), "{reason:?}");
        }
        let mut both = heart(70.0);
        both.absent_reason = Some(AbsentReason::Failed);
        assert_eq!(codes(&both), ["value_and_reason"]);
    }

    #[test]
    fn a_value_that_is_not_a_finite_number_is_refused() {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(codes(&heart(v)), ["value_not_finite"], "{v}");
        }
    }

    #[test]
    fn several_problems_come_together_in_a_fixed_order() {
        let o = Observation {
            code: "nope".into(),
            value: Some(1.0),
            unit: None,
            absent_reason: Some(AbsentReason::Failed),
            range: Some(Range {
                low: Some(2.0),
                high: Some(1.0),
            }),
            critical: None,
        };
        assert_eq!(
            codes(&o),
            [
                "code_unsupported",
                "value_and_reason",
                "unit_missing",
                "range_invalid"
            ]
        );
    }

    #[test]
    fn a_range_must_be_finite_and_ordered_and_the_critical_range_must_lie_outside_it() {
        let mut o = heart(70.0);
        o.range = Some(Range {
            low: Some(100.0),
            high: Some(60.0),
        });
        assert_eq!(codes(&o), ["range_invalid"]);
        o.range = Some(Range {
            low: Some(f64::NAN),
            high: None,
        });
        assert_eq!(codes(&o), ["range_invalid"]);
        o.range = Some(Range {
            low: Some(60.0),
            high: Some(60.0),
        });
        assert!(validate(&o).is_empty(), "a one-point range is allowed");
        o.range = Some(Range {
            low: Some(60.0),
            high: Some(100.0),
        });
        o.critical = Some(Range {
            low: Some(70.0),
            high: Some(140.0),
        });
        assert_eq!(codes(&o), ["critical_inside_range"]);
        o.critical = Some(Range {
            low: Some(40.0),
            high: Some(90.0),
        });
        assert_eq!(codes(&o), ["critical_inside_range"]);
        o.critical = Some(Range {
            low: Some(60.0),
            high: Some(100.0),
        });
        assert!(
            validate(&o).is_empty(),
            "a critical range equal to the reference range is allowed"
        );
        // RV-59: one bound each side contradicts too. A critical low above the reference high makes every normal value
        // critical, and so does a critical high below the reference low.
        for (range, critical) in [
            ((None, Some(100.0)), (Some(110.0), None)),
            ((Some(60.0), None), (None, Some(50.0))),
        ] {
            o.range = Some(Range {
                low: range.0,
                high: range.1,
            });
            o.critical = Some(Range {
                low: critical.0,
                high: critical.1,
            });
            assert_eq!(
                codes(&o),
                ["critical_inside_range"],
                "{range:?} {critical:?}"
            );
        }
        o.range = Some(Range {
            low: Some(60.0),
            high: Some(100.0),
        });
        o.critical = Some(Range {
            low: Some(140.0),
            high: Some(40.0),
        });
        assert_eq!(codes(&o), ["critical_range_invalid"]);
    }

    #[test]
    fn the_flag_moves_exactly_at_each_boundary() {
        let f = |v: f64| flag(&with_ranges(heart(v)));
        assert_eq!(f(39.9), Some(Flag::CriticalLow));
        assert_eq!(
            f(40.0),
            Some(Flag::Low),
            "the critical end itself is not critical"
        );
        assert_eq!(f(59.9), Some(Flag::Low));
        assert_eq!(f(60.0), Some(Flag::Normal), "the low end is normal");
        assert_eq!(f(80.0), Some(Flag::Normal));
        assert_eq!(f(100.0), Some(Flag::Normal), "the high end is normal");
        assert_eq!(f(100.1), Some(Flag::High));
        assert_eq!(
            f(140.0),
            Some(Flag::High),
            "the critical end itself is not critical"
        );
        assert_eq!(f(140.1), Some(Flag::CriticalHigh));
    }

    #[test]
    fn a_half_open_range_flags_only_the_side_it_has() {
        let mut o = heart(200.0);
        o.range = Some(Range {
            low: None,
            high: Some(100.0),
        });
        assert_eq!(flag(&o), Some(Flag::High));
        o.value = Some(20.0);
        assert_eq!(flag(&o), Some(Flag::Normal));
        o.range = Some(Range {
            low: Some(60.0),
            high: None,
        });
        assert_eq!(flag(&o), Some(Flag::Low));
        o.value = Some(500.0);
        assert_eq!(flag(&o), Some(Flag::Normal));
    }

    #[test]
    fn with_no_range_no_value_or_a_broken_range_the_flag_is_none_never_normal() {
        assert_eq!(flag(&heart(70.0)), None);
        let mut none = with_ranges(heart(70.0));
        none.value = None;
        none.absent_reason = Some(AbsentReason::Failed);
        assert_eq!(flag(&none), None);
        assert_eq!(flag(&with_ranges(heart(f64::NAN))), None);
        let mut bad = heart(70.0);
        bad.range = Some(Range {
            low: Some(100.0),
            high: Some(60.0),
        });
        assert_eq!(flag(&bad), None);
        let mut bad_critical = with_ranges(heart(70.0));
        bad_critical.critical = Some(Range {
            low: Some(f64::NAN),
            high: None,
        });
        assert_eq!(flag(&bad_critical), None);
    }

    #[test]
    fn a_crossed_critical_limit_is_said_with_no_reference_range_and_nothing_else_is() {
        // AG-2: the sender's own limit was crossed, so it is said; where the value sits otherwise is not known.
        for (v, want) in [
            (10.0, Some(Flag::CriticalLow)),
            (40.0, None),
            (70.0, None),
            (140.0, None),
            (141.0, Some(Flag::CriticalHigh)),
        ] {
            let mut o = heart(v);
            o.critical = Some(Range {
                low: Some(40.0),
                high: Some(140.0),
            });
            assert_eq!(flag(&o), want, "{v}");
            assert_eq!(out_of_range(&o), want.is_some(), "{v}");
        }
        // One critical limit, as in the audit: 130 against an upper 120.
        let mut o = heart(130.0);
        o.critical = Some(Range {
            low: None,
            high: Some(120.0),
        });
        assert_eq!(flag(&o), Some(Flag::CriticalHigh));
        // A reference range that makes no sense does not hide a crossed critical limit, and is never normal.
        o.range = Some(Range {
            low: Some(100.0),
            high: Some(60.0),
        });
        assert_eq!(flag(&o), Some(Flag::CriticalHigh));
        o.value = Some(80.0);
        assert_eq!(flag(&o), None);
    }

    #[test]
    fn a_range_with_no_bounds_is_no_range_and_never_gives_normal() {
        let empty = Some(Range {
            low: None,
            high: None,
        });
        for (range, critical) in [(empty, None), (None, empty), (empty, empty)] {
            let mut o = heart(130.0);
            o.range = range;
            o.critical = critical;
            assert_eq!(flag(&o), None, "{range:?} {critical:?}");
            assert!(!out_of_range(&o));
            assert!(!task_facts(&o).contains_key("flag"));
        }
        // An empty critical range changes nothing about a usable reference range, and the reverse.
        let mut o = heart(130.0);
        o.range = Some(Range {
            low: None,
            high: Some(100.0),
        });
        o.critical = empty;
        assert_eq!(flag(&o), Some(Flag::High));
        o.range = empty;
        o.critical = Some(Range {
            low: None,
            high: Some(120.0),
        });
        assert_eq!(flag(&o), Some(Flag::CriticalHigh));
        // It is stored as absent.
        assert_eq!(bounded(empty), None);
        let one = Some(Range {
            low: Some(1.0),
            high: None,
        });
        assert_eq!(bounded(one), one);
        assert_eq!(bounded(None), None);
    }

    fn pain(value: Option<f64>, absent_reason: Option<AbsentReason>) -> Observation {
        Observation {
            code: PAIN_NUMERIC.into(),
            value,
            unit: value.map(|_| "{score}".into()),
            absent_reason,
            range: None,
            critical: None,
        }
    }

    #[test]
    fn a_pain_score_is_a_whole_number_from_0_to_10_and_0_is_a_score() {
        for v in 0..=10 {
            assert!(validate(&pain(Some(f64::from(v)), None)).is_empty(), "{v}");
        }
        assert_eq!(codes(&pain(Some(5.5), None)), ["value_not_whole"]);
        for v in [-1.0, 11.0] {
            assert_eq!(codes(&pain(Some(v), None)), ["value_implausible"], "{v}");
        }
        assert!(
            validate(&heart(71.5)).is_empty(),
            "a measurement need not be whole"
        );
    }

    #[test]
    fn a_pain_number_without_a_scale_or_on_one_not_decided_is_refused() {
        // Pain severity with no scale named, then Wong-Baker FACES, which is refused whole until OQ-P1 and OQ-P2.
        for code in ["38208-5", "38221-8"] {
            for v in [5.0, 6.0] {
                let mut o = pain(Some(v), None);
                o.code = code.into();
                assert_eq!(codes(&o), ["code_unsupported"], "{code} {v}");
            }
        }
    }

    #[test]
    fn a_score_and_a_measurement_have_their_own_reasons_for_none() {
        use AbsentReason::{
            Asleep, Declined, Failed, NotAsked, NotDone, UnableToSelfReport, Unknown,
        };
        for (reason, score, measurement) in [
            (Declined, true, true),
            (NotAsked, true, false),
            (UnableToSelfReport, true, false),
            (Asleep, true, false),
            (NotDone, false, true),
            (Failed, false, true),
            (Unknown, false, true),
        ] {
            let mut beat = heart(70.0);
            beat.value = None;
            beat.unit = None;
            beat.absent_reason = Some(reason);
            for (o, fits) in [(pain(None, Some(reason)), score), (beat, measurement)] {
                let want: &[&str] = if fits { &[] } else { &["reason_not_used"] };
                assert_eq!(codes(&o), want, "{reason:?} {}", o.code);
            }
        }
        assert_eq!(codes(&pain(None, None)), ["value_missing"]);
        let both = pain(Some(0.0), Some(Asleep));
        assert_eq!(codes(&both), ["value_and_reason"]);
    }

    #[test]
    fn a_pain_score_takes_no_range_so_it_is_never_called_normal() {
        let range = Some(Range {
            low: Some(0.0),
            high: Some(3.0),
        });
        let mut o = pain(Some(2.0), None);
        o.range = range;
        assert_eq!(codes(&o), ["range_not_used"]);
        o.range = None;
        o.critical = range;
        assert_eq!(codes(&o), ["range_not_used"]);
        assert_eq!(flag(&pain(Some(2.0), None)), None);
    }

    #[test]
    fn it_round_trips_through_json_with_absent_fields_left_out() {
        let o = heart(70.0);
        let text = serde_json::to_string(&o).unwrap();
        assert_eq!(text, r#"{"code":"8867-4","value":70.0,"unit":"/min"}"#);
        assert_eq!(serde_json::from_str::<Observation>(&text).unwrap(), o);
        let none: Observation =
            serde_json::from_str(r#"{"code":"8867-4","absent_reason":"declined"}"#).unwrap();
        assert_eq!(none.value, None);
        assert_eq!(none.absent_reason, Some(AbsentReason::Declined));
    }

    #[test]
    fn task_facts_carry_the_flag_only_when_there_is_one_and_out_of_range_is_never_a_guess() {
        let mut o = Observation {
            code: "8867-4".into(),
            value: Some(130.0),
            unit: Some("/min".into()),
            absent_reason: None,
            range: Some(Range {
                low: Some(60.0),
                high: Some(100.0),
            }),
            critical: Some(Range {
                low: Some(40.0),
                high: Some(140.0),
            }),
        };
        for (v, word, out) in [
            (30.0, "critical-low", true),
            (50.0, "low", true),
            (60.0, "normal", false),
            (130.0, "high", true),
            (150.0, "critical-high", true),
        ] {
            o.value = Some(v);
            assert_eq!(task_facts(&o).get("flag").map(String::as_str), Some(word));
            assert_eq!(out_of_range(&o), out, "{v}");
            assert_eq!(serde_json::to_value(flag(&o).unwrap()).unwrap(), word);
        }
        o.range = None;
        o.critical = None;
        assert!(!task_facts(&o).contains_key("flag"), "no range, no flag");
        assert!(!out_of_range(&o));
        assert_eq!(
            task_facts(&o).get("code").map(String::as_str),
            Some("8867-4")
        );
        for fact in task_facts(&o).keys().chain(["flag".to_string()].iter()) {
            assert!(
                crate::task_rules::Event::ObservationOutOfRange
                    .facts()
                    .contains(&fact.as_str())
            );
        }
    }
}

//! An average of readings that names its inputs (OM-10, `spec/openemr/index.md`; with `spec/device-readings`).
//!
//! A derived value, such as the average of a week of home blood pressure readings, is only as good as what went into
//! it. So the answer names every reading it used and every one it dropped, with why, and the rule and its version, so
//! that anyone can recompute it from the named inputs and get the same value. A reading with no value is dropped as
//! missing, never counted as zero. Too few readings give no value, with a reason, never a smaller average.
//!
//! The first rule is NICE NG136's home blood pressure monitoring (recommendation 1.2.6 in the 2019 text): readings on at
//! least 4 days, the first day's discarded, the rest averaged. Each component (systolic, diastolic) is averaged on its
//! own, by a call for each. Nothing here checks that two readings a day were taken a minute apart, seated, morning and
//! evening: the rule as built counts days and drops the first.

use crate::source_attributes::{Predictive, SourceAttributes};
use jiff::tz::TimeZone;
use serde::Serialize;

/// One reading of one quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reading {
    /// The reading's own id (an observation id).
    pub id: String,
    /// Its value, or `None` when it has none (a missing reading).
    pub value: Option<f64>,
    /// When it was taken (RFC 3339).
    pub taken_at: String,
}

/// A rule for averaging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AverageRule {
    /// Its id.
    pub id: &'static str,
    /// Its version: a change to what it counts is a new version.
    pub version: &'static str,
    /// The LOINC codes it averages, each on its own. A reading of any other code is not for this rule.
    pub codes: &'static [&'static str],
    /// The fewest local days with a reading, the first day included, before a value is given.
    pub min_days: usize,
    /// Whether the first day's readings are discarded.
    pub drop_first_day: bool,
    /// Where it comes from (OM-1).
    pub source: SourceAttributes,
}

impl AverageRule {
    /// `id@version`, as the answer names it.
    #[must_use]
    pub fn named(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

/// NICE NG136's home blood pressure monitoring average.
#[must_use]
pub fn nice_home_blood_pressure() -> AverageRule {
    AverageRule {
        id: "nice-ng136-home-blood-pressure",
        version: "2",
        codes: &["8480-6", "8462-4"],
        min_days: 4,
        drop_first_day: true,
        source: SourceAttributes {
            author: "NICE".into(),
            evidence: "NICE guideline NG136, Hypertension in adults: diagnosis and management, recommendation 1.2.6".into(),
            evidence_on: "2019-08-28".into(),
            population: "adults being diagnosed with hypertension, measuring at home".into(),
            limits: "counts days and drops the first; does not check two readings a minute apart, seated, morning and evening".into(),
            predictive: Predictive::No,
        },
    }
}

/// The rule with this id, or `None` when there is none. There is no default rule: whoever asks names one.
#[must_use]
pub fn rule(id: &str) -> Option<AverageRule> {
    [nice_home_blood_pressure()]
        .into_iter()
        .find(|r| r.id == id)
}

/// Why a reading was not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dropped {
    /// It has no value.
    Missing,
    /// Its value is not a finite number.
    NotFinite,
    /// Its time is not a readable RFC 3339 time.
    TimeNotReadable,
    /// It was taken on the first day, which the rule discards.
    FirstDay,
}

/// Why there is no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoValue {
    /// Readings fall on fewer local days than the rule needs.
    TooFewDays,
}

/// The derived value, with everything needed to recompute it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Derived {
    /// The average, or `None` with [`Derived::no_value`].
    pub value: Option<f64>,
    /// Why there is no value.
    pub no_value: Option<NoValue>,
    /// The ids of the readings averaged, by time then id.
    pub used: Vec<String>,
    /// The readings not averaged, with why, by id.
    pub dropped: Vec<(String, Dropped)>,
    /// The local days with a reading, counted against the rule.
    pub days: usize,
    /// The rule, as `id@version`.
    pub rule: String,
}

/// The mean of some values: `None` for none, or when the sum is not a finite number.
#[must_use]
pub fn mean(values: &[f64]) -> Option<f64> {
    let n = u32::try_from(values.len()).ok().filter(|n| *n > 0)?;
    let sum = values
        .iter()
        .try_fold(0.0_f64, |acc, v| Some(acc + v).filter(|s| s.is_finite()))?;
    Some(sum / f64::from(n)).filter(|m| m.is_finite())
}

/// Average `readings` under `rule`, with days in `zone` (the site's zone). The order of `readings` does not matter.
#[must_use]
pub fn average(rule: &AverageRule, readings: &[Reading], zone: &TimeZone) -> Derived {
    let mut dropped: Vec<(String, Dropped)> = Vec::new();
    let mut timed: Vec<(jiff::Timestamp, &Reading, f64)> = Vec::new();
    for r in readings {
        match (r.value, crate::clock::parse_rfc3339(&r.taken_at)) {
            (None, _) => dropped.push((r.id.clone(), Dropped::Missing)),
            (Some(v), _) if !v.is_finite() => dropped.push((r.id.clone(), Dropped::NotFinite)),
            (Some(_), None) => dropped.push((r.id.clone(), Dropped::TimeNotReadable)),
            (Some(v), Some(at)) => timed.push((at, r, v)),
        }
    }
    timed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    let day = |at: jiff::Timestamp| at.to_zoned_datetime(zone.clone()).date();
    // A clock change can repeat a date after another one has already begun.
    let mut days = std::collections::BTreeSet::new();
    let first = timed.first().map(|t| day(t.0));
    let mut used = Vec::new();
    let mut values = Vec::new();
    for (at, r, v) in &timed {
        let date = day(*at);
        days.insert(date);
        if rule.drop_first_day && Some(date) == first {
            dropped.push((r.id.clone(), Dropped::FirstDay));
        } else {
            used.push(r.id.clone());
            values.push(*v);
        }
    }
    dropped.sort();
    let enough = days.len() >= rule.min_days;
    let value = if enough { mean(&values) } else { None };
    Derived {
        no_value: value.is_none().then_some(NoValue::TooFewDays),
        value,
        used,
        dropped,
        days: days.len(),
        rule: rule.named(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: &str, value: Option<f64>, at: &str) -> Reading {
        Reading {
            id: id.into(),
            value,
            taken_at: at.into(),
        }
    }

    fn london() -> TimeZone {
        TimeZone::get("Europe/London").unwrap()
    }

    /// Two readings a day, morning and evening, for `days` days from 1 June 2026.
    fn week(days: u32) -> Vec<Reading> {
        (1..=days)
            .flat_map(|d| {
                [
                    r(
                        &format!("d{d}am"),
                        Some(130.0 + f64::from(d)),
                        &format!("2026-06-{d:02}T07:00:00+01:00"),
                    ),
                    r(
                        &format!("d{d}pm"),
                        Some(140.0 + f64::from(d)),
                        &format!("2026-06-{d:02}T19:00:00+01:00"),
                    ),
                ]
            })
            .collect()
    }

    #[test]
    fn the_rule_says_where_it_comes_from() {
        let rule = nice_home_blood_pressure();
        assert_eq!(rule.source.check(), Ok(()));
        assert_eq!(rule.named(), "nice-ng136-home-blood-pressure@2");
        assert_eq!(super::rule(rule.id), Some(rule.clone()));
        assert_eq!(super::rule("nice"), None, "no rule is guessed");
        for code in rule.codes {
            assert!(crate::observations::supported(code).is_some(), "{code}");
        }
    }

    #[test]
    fn the_first_day_is_dropped_and_the_rest_averaged_and_named() {
        let d = average(&nice_home_blood_pressure(), &week(7), &london());
        assert_eq!(d.days, 7);
        assert_eq!(d.used.len(), 12);
        assert_eq!(
            d.dropped,
            vec![
                ("d1am".into(), Dropped::FirstDay),
                ("d1pm".into(), Dropped::FirstDay)
            ]
        );
        // Days 2 to 7: mornings 132..137, evenings 142..147; mean 139.5.
        assert_eq!(d.value, Some(139.5));
        assert_eq!(d.no_value, None);
    }

    #[test]
    fn recomputing_from_the_named_inputs_gives_the_same_value_in_any_order() {
        let mut readings = week(5);
        let d = average(&nice_home_blood_pressure(), &readings, &london());
        let named: Vec<f64> = d
            .used
            .iter()
            .map(|id| {
                readings
                    .iter()
                    .find(|r| &r.id == id)
                    .unwrap()
                    .value
                    .unwrap()
            })
            .collect();
        assert_eq!(mean(&named), d.value);
        readings.reverse();
        assert_eq!(
            average(&nice_home_blood_pressure(), &readings, &london()),
            d
        );
    }

    #[test]
    fn too_few_days_give_no_value_with_a_reason_not_a_smaller_average() {
        let d = average(&nice_home_blood_pressure(), &week(3), &london());
        assert_eq!(
            (d.value, d.no_value, d.days),
            (None, Some(NoValue::TooFewDays), 3)
        );
        let none = average(&nice_home_blood_pressure(), &[], &london());
        assert_eq!(none.no_value, Some(NoValue::TooFewDays));
    }

    #[test]
    fn a_missing_reading_is_dropped_never_counted_as_zero() {
        let mut readings = week(4);
        readings.push(r("gap", None, "2026-06-04T12:00:00+01:00"));
        readings.push(r("garbled", Some(0.0), "yesterday"));
        readings.push(r("noise", Some(f64::NAN), "2026-06-04T12:00:00+01:00"));
        let d = average(&nice_home_blood_pressure(), &readings, &london());
        let base = average(&nice_home_blood_pressure(), &week(4), &london());
        assert_eq!(d.value, base.value);
        assert!(d.dropped.contains(&("gap".into(), Dropped::Missing)));
        assert!(
            d.dropped
                .contains(&("garbled".into(), Dropped::TimeNotReadable))
        );
        assert!(d.dropped.contains(&("noise".into(), Dropped::NotFinite)));
    }

    #[test]
    fn a_clock_change_across_midnight_cannot_supply_extra_days() {
        // St John's clock went from 00:01 on 1 November back to 23:01 on 31 October.
        let zone = TimeZone::get("America/St_Johns").unwrap();
        let rule = nice_home_blood_pressure();
        let mut readings = vec![
            r("a", Some(180.0), "2009-11-01T02:29:00Z"),
            r("b", Some(110.0), "2009-11-01T02:30:00Z"),
            r("c", Some(190.0), "2009-11-01T02:36:00Z"),
            r("d", Some(120.0), "2009-11-01T03:36:00Z"),
        ];
        let short = average(&rule, &readings, &zone);
        assert_eq!(short.days, 2);
        assert_eq!(short.value, None);
        assert_eq!(short.no_value, Some(NoValue::TooFewDays));
        assert_eq!(short.used, ["b", "d"]);
        assert_eq!(
            short.dropped,
            [
                ("a".into(), Dropped::FirstDay),
                ("c".into(), Dropped::FirstDay)
            ]
        );

        readings.push(r("e", Some(130.0), "2009-11-02T12:00:00Z"));
        readings.push(r("f", Some(140.0), "2009-11-03T12:00:00Z"));
        let enough = average(&rule, &readings, &zone);
        assert_eq!(enough.days, 4);
        assert_eq!(enough.used, ["b", "d", "e", "f"]);
        assert_eq!(enough.value, Some(125.0));
        readings.reverse();
        assert_eq!(average(&rule, &readings, &zone), enough);

        // When the earliest instant is just after midnight, the local calendar
        // date that reappears later still belongs to that same first day.
        readings.pop();
        let later_start = average(&rule, &readings, &zone);
        assert_eq!(later_start.days, 4);
        assert_eq!(later_start.used, ["c", "e", "f"]);
        assert_eq!(
            later_start.dropped,
            [
                ("b".into(), Dropped::FirstDay),
                ("d".into(), Dropped::FirstDay)
            ]
        );
    }

    #[test]
    fn days_are_the_sites_local_days() {
        // 23:30 in London on 1 June is 22:30 UTC: still 1 June in London, so it is the first day and dropped.
        let mut readings = week(4);
        readings.push(r("late", Some(200.0), "2026-06-01T22:30:00Z"));
        let d = average(&nice_home_blood_pressure(), &readings, &london());
        assert!(d.dropped.contains(&("late".into(), Dropped::FirstDay)));
        // In Sydney the same instant is 2 June: it is used.
        let sydney = TimeZone::get("Australia/Sydney").unwrap();
        let d = average(&nice_home_blood_pressure(), &readings, &sydney);
        assert!(d.used.contains(&"late".to_string()));
    }
}

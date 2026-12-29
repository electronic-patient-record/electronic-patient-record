//! The privacy rule for aggregates (PA-7): what a count table may show, and how many tables one caller may ask
//! for. The caller passes the counts and budget state. No report uses PA-7 yet. The whole-service
//! counts in AR-1 have a separate rule in [`crate::aggregates`].
//!
//! **Small cells.** A count from 1 to `k - 1` identifies too few people and is hidden. A zero is shown: it says
//! nobody, which discloses no one. `k` is at least [`MIN_K`]; a smaller value is raised to it.
//!
//! **Secondary suppression.** When a table also publishes its total, hiding exactly one cell lets a reader get
//! it back by subtraction. So when one cell is hidden, the smallest cell still shown is hidden with it, and a
//! reader can then recover only the sum of the two, which is at least `k`... unless that is also small, in which
//! case the loop repeats. If the entire group is small, even the total would reveal a suppressed count.
//!
//! **What this does not prevent.** *Differencing*: two tables over populations that differ by a few people
//! (this month and last month, or "all" and "all but one clinic") give those few people's count by
//! subtraction, and each table is safe alone. *Linkage* with other data a reader has. *Repeated near-identical
//! queries* that average out any noise. The [`Budget`] limits how many tables one caller can ask for, which
//! slows differencing and does not stop it. [`would_difference`] refuses the simplest case, a pair of tables over
//! nested populations whose true totals differ by 1 to `k-1`; it sees nothing else (overlapping populations,
//! tables on related measures, two callers comparing notes).

/// The least `k` the service accepts, whatever is configured.
pub const MIN_K: u64 = 5;

/// One cell of a published table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// The count is shown.
    Shown(u64),
    /// The count is hidden (it was small, or hidden to protect a small one).
    Hidden,
}

/// A labelled count, and the same after suppression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What was counted.
    pub label: String,
    /// The count, or hidden.
    pub cell: Cell,
}

/// Suppress a table whose rows add up to a published total.
///
/// Rows with `1..k` are hidden; if exactly one is hidden, or the hidden rows sum to less than `k`, the
/// smallest shown row is hidden too, until the hidden sum is at least `k` or nothing is left to hide.
/// The total is `None` when it is small, overflows or was not requested. Without a requested total
/// no secondary suppression is needed, because nothing can be subtracted from.
#[must_use]
pub fn suppress(counts: &[(String, u64)], k: u64, publish_total: bool) -> (Vec<Row>, Option<u64>) {
    let k = k.max(MIN_K);
    let mut hidden: Vec<bool> = counts.iter().map(|(_, n)| (1..k).contains(n)).collect();
    if publish_total {
        loop {
            // ARITH-3: a sum of hidden counts too large for u64 is certainly at least `k`.
            let hidden_sum: u64 = counts
                .iter()
                .zip(&hidden)
                .filter(|(_, h)| **h)
                .try_fold(0_u64, |acc, ((_, n), _)| acc.checked_add(*n))
                .unwrap_or(u64::MAX);
            let any = hidden.iter().any(|h| *h);
            if !any || hidden_sum >= k {
                break;
            }
            // Hide the smallest row still shown and not zero (a zero hides nothing and protects nothing).
            let next = counts
                .iter()
                .zip(&hidden)
                .enumerate()
                .filter(|(_, ((_, n), h))| !**h && *n > 0)
                .min_by_key(|(_, ((_, n), _))| *n)
                .map(|(i, _)| i);
            match next {
                Some(i) => {
                    if let Some(slot) = hidden.get_mut(i) {
                        *slot = true;
                    }
                }
                None => break,
            }
        }
    }
    let rows = counts
        .iter()
        .zip(hidden)
        .map(|((label, n), h)| Row {
            label: label.clone(),
            cell: if h { Cell::Hidden } else { Cell::Shown(*n) },
        })
        .collect();
    // A total too large for u64 is unknown (`None`), not a wrapped or capped number.
    let total = publish_total
        .then(|| {
            counts
                .iter()
                .try_fold(0_u64, |acc, (_, n)| acc.checked_add(*n))
        })
        .flatten()
        .filter(|n| !(1..k).contains(n));
    (rows, total)
}

/// A population, as the conditions that define it: for each field, the values it may take. A field that is
/// not named is unrestricted. `{clinic: {a, b}}` is everyone seen at clinic a or b.
pub type Filter = std::collections::BTreeMap<String, std::collections::BTreeSet<String>>;

/// A table one caller already received: what was counted, over whom, and the **true** total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    /// What was counted (for example `attendances`).
    pub measure: String,
    /// The population.
    pub filter: Filter,
    /// The true total, before any suppression.
    pub total: u64,
}

/// Whether population `outer` contains population `inner`: every condition `outer` puts on a field, `inner`
/// puts a condition on the same field that is at least as tight.
#[must_use]
pub fn contains(outer: &Filter, inner: &Filter) -> bool {
    outer
        .iter()
        .all(|(field, allowed)| inner.get(field).is_some_and(|v| v.is_subset(allowed)))
}

/// Whether answering a new table would, by subtraction from an earlier one, reveal the count of fewer than `k`
/// people. Check nested or identical filters in both directions because the underlying counts may have
/// changed between reports. A difference of 1 to `k-1` is small. Returns the index in `past` of
/// the first table that makes it so. Only **nested** populations on one measure are seen: overlapping ones, a
/// different measure that is a function of this one, and queries by two colluding callers are not.
#[must_use]
pub fn would_difference(
    past: &[Past],
    measure: &str,
    filter: &Filter,
    total: u64,
    k: u64,
) -> Option<usize> {
    let k = k.max(MIN_K);
    past.iter().position(|p| {
        p.measure == measure
            && (contains(&p.filter, filter) || contains(filter, &p.filter))
            && (1..k).contains(&p.total.abs_diff(total))
    })
}

/// How many tables one caller may ask for in a window. The caller is whatever the service identifies
/// (the token `sub`); the window and the count are the caller's own state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    /// Tables allowed per window.
    pub limit: u32,
    /// Length of a window, in seconds.
    pub window: i64,
    /// When the current window began, seconds since 1970-01-01 UTC.
    pub started: i64,
    /// Tables asked for in the current window.
    pub used: u32,
}

/// Whether a table may be produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allowance {
    /// Go ahead; this many remain after it.
    Allowed {
        /// Tables left in this window after this one.
        left: u32,
    },
    /// The budget is spent; try again at this time (seconds since 1970-01-01 UTC).
    Refused {
        /// When the window ends.
        retry_at: i64,
    },
}

impl Budget {
    /// A new budget, starting at `now`.
    #[must_use]
    pub fn new(limit: u32, window: i64, now: i64) -> Self {
        Budget {
            limit,
            window,
            started: now,
            used: 0,
        }
    }

    /// Ask for one table at `now`. A refused request is not counted, and a new window starts when the old
    /// one has ended.
    ///
    /// A nonpositive window or an end that does not fit gives `None` without consuming a table or
    /// advancing the window (RCA-P-3).
    pub fn ask(&mut self, now: i64) -> Option<Allowance> {
        if self.window <= 0 {
            return None;
        }
        let mut retry_at = self.started.checked_add(self.window)?;
        if now >= retry_at {
            // Validate the new window before consuming any of its allowance.
            retry_at = now.checked_add(self.window)?;
            self.started = now;
            self.used = 0;
        }
        if self.used >= self.limit {
            return Some(Allowance::Refused { retry_at });
        }
        self.used = self.used.checked_add(1)?;
        Some(Allowance::Allowed {
            left: self.limit.checked_sub(self.used)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(counts: &[u64]) -> Vec<(String, u64)> {
        counts
            .iter()
            .enumerate()
            .map(|(i, n)| (format!("g{i}"), *n))
            .collect()
    }

    fn shown(rows: &[Row]) -> Vec<Option<u64>> {
        rows.iter()
            .map(|r| match r.cell {
                Cell::Shown(n) => Some(n),
                Cell::Hidden => None,
            })
            .collect()
    }

    #[test]
    fn a_count_under_k_is_hidden_and_k_itself_is_shown() {
        let (rows, _) = suppress(&table(&[4, 5, 6]), 5, false);
        assert_eq!(shown(&rows), vec![None, Some(5), Some(6)]);
    }

    #[test]
    fn a_zero_is_shown() {
        let (rows, _) = suppress(&table(&[0, 9]), 5, false);
        assert_eq!(shown(&rows), vec![Some(0), Some(9)]);
    }

    #[test]
    fn k_below_the_minimum_is_raised() {
        let (rows, _) = suppress(&table(&[3, 8]), 1, false);
        assert_eq!(shown(&rows), vec![None, Some(8)]);
    }

    #[test]
    fn with_no_total_published_nothing_beyond_the_small_cells_is_hidden() {
        let (rows, total) = suppress(&table(&[2, 40, 50]), 5, false);
        assert_eq!(shown(&rows), vec![None, Some(40), Some(50)]);
        assert_eq!(total, None);
    }

    #[test]
    fn one_hidden_cell_with_a_published_total_hides_the_smallest_other_cell() {
        let (rows, total) = suppress(&table(&[2, 40, 50]), 5, true);
        assert_eq!(shown(&rows), vec![None, None, Some(50)]);
        assert_eq!(total, Some(92));
    }

    #[test]
    fn the_hidden_sum_is_at_least_k_so_neither_hidden_cell_is_recoverable() {
        let counts = table(&[1, 2, 7, 90]);
        let (rows, _) = suppress(&counts, 5, true);
        let hidden_sum: u64 = counts
            .iter()
            .zip(&rows)
            .filter(|(_, r)| r.cell == Cell::Hidden)
            .map(|((_, n), _)| *n)
            .try_fold(0_u64, u64::checked_add)
            .unwrap();
        assert!(hidden_sum >= 5, "{rows:?}");
        // 1 and 2 are small; together 3 < 5, so 7 is hidden as well.
        assert_eq!(shown(&rows), vec![None, None, None, Some(90)]);
    }

    #[test]
    fn two_small_cells_that_already_sum_to_k_need_no_third() {
        let (rows, _) = suppress(&table(&[2, 3, 40]), 5, true);
        assert_eq!(shown(&rows), vec![None, None, Some(40)]);
    }

    #[test]
    fn a_table_with_nothing_left_to_hide_stops() {
        let (rows, total) = suppress(&table(&[1, 0, 0]), 5, true);
        assert_eq!(shown(&rows), vec![None, Some(0), Some(0)]);
        assert_eq!(total, None, "the total would disclose the only hidden cell");
    }

    #[test]
    fn a_requested_total_obeys_the_same_threshold_as_a_cell() {
        for k in [1, MIN_K, 11] {
            for a in 0..=12 {
                for b in 0..=12 {
                    let (_, total) = suppress(&table(&[a, b]), k, true);
                    let sum = a + b;
                    let safe = sum == 0 || sum >= k.max(MIN_K);
                    assert_eq!(total, safe.then_some(sum), "k={k}, cells={a},{b}");
                }
            }
        }
        assert_eq!(suppress(&table(&[1]), MIN_K, true).1, None);
        assert_eq!(suppress(&[], MIN_K, true).1, Some(0));
    }

    #[test]
    fn a_hidden_sum_can_reach_or_exceed_the_limit_without_inventing_a_total() {
        let k = u64::MAX;
        let (rows, total) = suppress(&table(&[k - 1, 1]), k, true);
        assert_eq!(shown(&rows), [None, None]);
        assert_eq!(total, Some(k));
        let (rows, total) = suppress(&table(&[k - 1, 2]), k, true);
        assert_eq!(shown(&rows), [None, None]);
        assert_eq!(total, None, "first unrepresentable total");
        let (rows, total) = suppress(&table(&[k - 1, 2, k]), k, true);
        assert_eq!(shown(&rows), [None, None, Some(k)], "ARITH-3");
        assert_eq!(total, None);
    }

    #[test]
    fn invalid_windows_and_overflow_at_renewal_leave_the_budget_unchanged() {
        for window in [i64::MIN, -1, 0, 1, 60] {
            let mut b = Budget::new(2, window, 0);
            b.used = 1;
            let before = b.clone();
            let now = if window <= 0 { 0 } else { i64::MAX };
            assert_eq!(b.ask(now), None, "window {window}");
            assert_eq!(b, before);
        }
        let mut b = Budget::new(u32::MAX, 1, 0);
        assert_eq!(
            b.ask(i64::MAX - 1),
            Some(Allowance::Allowed { left: u32::MAX - 1 })
        );
        b.used = u32::MAX - 1;
        assert_eq!(b.ask(i64::MAX - 1), Some(Allowance::Allowed { left: 0 }));
        assert_eq!(
            b.ask(i64::MAX - 1),
            Some(Allowance::Refused { retry_at: i64::MAX })
        );
    }

    #[test]
    fn a_budget_allows_its_limit_then_refuses_until_the_window_ends() {
        let mut b = Budget::new(2, 60, 1_000);
        assert_eq!(b.ask(1_000), Some(Allowance::Allowed { left: 1 }));
        assert_eq!(b.ask(1_010), Some(Allowance::Allowed { left: 0 }));
        assert_eq!(b.ask(1_020), Some(Allowance::Refused { retry_at: 1_060 }));
        assert_eq!(
            b.ask(1_059),
            Some(Allowance::Refused { retry_at: 1_060 }),
            "a refusal is not counted and does not move the window"
        );
        assert_eq!(
            b.ask(1_060),
            Some(Allowance::Allowed { left: 1 }),
            "a new window"
        );
    }

    fn filter(parts: &[(&str, &[&str])]) -> Filter {
        parts
            .iter()
            .map(|(f, vs)| {
                (
                    (*f).to_string(),
                    vs.iter().map(ToString::to_string).collect(),
                )
            })
            .collect()
    }

    fn past(measure: &str, f: Filter, total: u64) -> Past {
        Past {
            measure: measure.into(),
            filter: f,
            total,
        }
    }

    #[test]
    fn dropping_one_clinic_that_holds_three_people_is_refused() {
        let all = filter(&[("clinic", &["a", "b", "c"])]);
        let less = filter(&[("clinic", &["a", "b"])]);
        let history = vec![past("attendances", all, 100)];
        // 100 - 97 = 3 people at clinic c would be revealed.
        assert_eq!(
            would_difference(&history, "attendances", &less, 97, 5),
            Some(0)
        );
    }

    #[test]
    fn a_ring_of_k_or_more_people_or_none_is_allowed() {
        let all = filter(&[("clinic", &["a", "b", "c"])]);
        let less = filter(&[("clinic", &["a", "b"])]);
        let history = vec![past("attendances", all, 100)];
        assert_eq!(
            would_difference(&history, "attendances", &less, 95, 5),
            None
        );
        assert_eq!(
            would_difference(&history, "attendances", &less, 100, 5),
            None
        );
    }

    #[test]
    fn the_ring_boundaries_are_one_person_and_k_minus_one() {
        let all = filter(&[("clinic", &["a", "b", "c"])]);
        let less = filter(&[("clinic", &["a", "b"])]);
        let history = vec![past("attendances", all, 100)];
        assert_eq!(
            would_difference(&history, "attendances", &less, 99, 5),
            Some(0),
            "one person"
        );
        assert_eq!(
            would_difference(&history, "attendances", &less, 96, 5),
            Some(0),
            "k - 1 people"
        );
        assert_eq!(
            would_difference(&history, "attendances", &less, 95, 5),
            None,
            "k people"
        );
    }

    #[test]
    fn a_refresh_can_add_or_remove_a_small_group() {
        let all = Filter::new();
        let clinic = filter(&[("clinic", &["a"])]);
        for old in [0, 12, u64::MAX - 5] {
            let history = vec![
                past("other", all.clone(), old),
                past("visits", all.clone(), old),
            ];
            for new in [old + 1, old + 4] {
                for population in [&all, &clinic] {
                    assert_eq!(
                        would_difference(&history, "visits", population, new, 5),
                        Some(1)
                    );
                    let reverse = vec![past("visits", population.clone(), new)];
                    assert_eq!(would_difference(&reverse, "visits", &all, old, 5), Some(0));
                }
            }
            assert_eq!(would_difference(&history, "visits", &all, old + 5, 5), None);
        }
    }

    #[test]
    fn it_works_in_either_order() {
        let all = filter(&[("clinic", &["a", "b", "c"])]);
        let less = filter(&[("clinic", &["a", "b"])]);
        let history = vec![past("attendances", less, 97)];
        assert_eq!(
            would_difference(&history, "attendances", &all, 100, 5),
            Some(0)
        );
    }

    #[test]
    fn a_different_measure_or_a_non_nested_population_is_not_seen() {
        let a = filter(&[("clinic", &["a", "b"])]);
        let b = filter(&[("clinic", &["b", "c"])]);
        let history = vec![past("attendances", a.clone(), 100)];
        assert_eq!(would_difference(&history, "admissions", &a, 98, 5), None);
        assert_eq!(would_difference(&history, "attendances", &b, 98, 5), None);
    }

    #[test]
    fn an_unrestricted_field_is_wider_than_any_restriction() {
        let everyone = Filter::new();
        let one_clinic = filter(&[("clinic", &["a"])]);
        assert!(contains(&everyone, &one_clinic));
        assert!(!contains(&one_clinic, &everyone));
        let history = vec![past("attendances", everyone, 100)];
        assert_eq!(
            would_difference(&history, "attendances", &one_clinic, 98, 5),
            Some(0),
            "all but 2 people at one clinic"
        );
    }

    #[test]
    fn k_below_the_minimum_is_raised_here_too() {
        let all = filter(&[("clinic", &["a", "b"])]);
        let less = filter(&[("clinic", &["a"])]);
        let history = vec![past("attendances", all, 100)];
        assert_eq!(
            would_difference(&history, "attendances", &less, 96, 1),
            Some(0)
        );
    }

    #[test]
    fn a_budget_whose_time_does_not_fit_gives_no_answer_not_a_wrapped_one() {
        let mut b = Budget::new(1, 60, i64::MAX - 10);
        assert_eq!(b.ask(0), None, "started plus window overflows");
        let mut ok = Budget::new(1, 60, 0);
        assert_eq!(ok.ask(5), Some(Allowance::Allowed { left: 0 }));
    }

    #[test]
    fn a_budget_of_zero_always_refuses() {
        let mut b = Budget::new(0, 60, 0);
        assert!(matches!(b.ask(0), Some(Allowance::Refused { .. })));
        assert!(matches!(b.ask(10_000), Some(Allowance::Refused { .. })));
    }
}

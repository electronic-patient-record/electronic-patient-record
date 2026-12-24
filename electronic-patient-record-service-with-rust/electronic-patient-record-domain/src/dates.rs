//! Calendar days as people write them: a birth date of a year, a month or a day.

/// Whether `d` is a plausible birth date written `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, from the year 1800.
pub fn valid_birth_date(d: &str) -> bool {
    let parts: Vec<&str> = d.split('-').collect();
    let num = |s: &str, len: usize| {
        (s.len() == len && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [y] => num(y, 4).is_some_and(|y| y >= 1800),
        [y, m] => {
            num(y, 4).is_some_and(|y| y >= 1800) && num(m, 2).is_some_and(|m| (1..=12).contains(&m))
        }
        [y, m, day] => {
            let (Some(y), Some(m), Some(day)) = (num(y, 4), num(m, 2), num(day, 2)) else {
                return false;
            };
            let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
            let max = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 => {
                    if leap {
                        29_u32
                    } else {
                        28_u32
                    }
                }
                _ => return false,
            };
            y >= 1800 && (1..=max).contains(&day)
        }
        _ => false,
    }
}

/// The birth dates in a record that `typed` may be: itself, every more exact one in it (a year's months and days), and,
/// with `or_less_exact`, those that hold only its month or its year. One that is no birth date is itself alone.
///
/// A list and not a pattern, so that a database finds them by equality, with the index it has: a year is 379 at most.
#[must_use]
pub fn birth_dates_that_fit(typed: &str, or_less_exact: bool) -> Vec<String> {
    let mut fit = vec![typed.to_string()];
    if !valid_birth_date(typed) {
        return fit;
    }
    if or_less_exact {
        fit.extend(
            typed
                .match_indices('-')
                .filter_map(|(at, _)| typed.get(..at))
                .map(str::to_string),
        );
    }
    let months: Vec<String> = match typed.len() {
        4 => (1..=12_u8).map(|m| format!("{typed}-{m:02}")).collect(),
        7 => vec![typed.to_string()],
        _ => Vec::new(),
    };
    for month in months {
        let days = (1..=31_u8).map(|d| format!("{month}-{d:02}"));
        fit.extend(days.filter(|day| valid_birth_date(day)));
        if month != typed {
            fit.push(month);
        }
    }
    fit
}

/// How two partial dates (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`, each already checked by [`valid_birth_date`]) are ordered,
/// or `None` when that is not established: `2020` and `2020-05` may be either way round. A caller must not read `None`
/// as equal, or as in order.
#[must_use]
pub fn partial_order(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    // Every part is zero-padded to a fixed width, so the first byte that differs decides.
    for (x, y) in a.bytes().zip(b.bytes()) {
        if x != y {
            return Some(x.cmp(&y));
        }
    }
    (a.len() == b.len()).then_some(std::cmp::Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_dates_are_ordered_only_where_that_is_established() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        assert_eq!(partial_order("2019", "2020"), Some(Less));
        assert_eq!(partial_order("2020-05", "2019-12-31"), Some(Greater));
        assert_eq!(partial_order("2020-05-17", "2020-05-17"), Some(Equal));
        assert_eq!(partial_order("2020", "2020"), Some(Equal));
        for (a, b) in [("2020", "2020-05"), ("2020-05-17", "2020-05")] {
            assert_eq!(partial_order(a, b), None, "{a} {b}");
            assert_eq!(partial_order(b, a), None, "{b} {a}");
        }
    }

    #[test]
    fn a_birth_date_fits_the_more_exact_ones_in_it_and_the_less_exact_it_is_in() {
        let year = birth_dates_that_fit("1980", true);
        assert_eq!(
            year.len(),
            1 + 12 + 366,
            "a leap year, its months and itself"
        );
        assert_eq!(birth_dates_that_fit("1981", true).len(), 1 + 12 + 365);
        for there in ["1980", "1980-01", "1980-12", "1980-02-29", "1980-12-31"] {
            assert!(year.iter().any(|d| d == there), "{there}");
        }
        assert!(
            year.iter()
                .all(|d| valid_birth_date(d) && d.starts_with("1980"))
        );
        let mut sorted = year.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), year.len(), "none is there twice");

        let month = birth_dates_that_fit("1981-02", true);
        assert_eq!(month.len(), 1 + 1 + 28);
        assert!(month.iter().any(|d| d == "1981"));
        assert!(!month.iter().any(|d| d == "1981-03-01"));
        assert_eq!(birth_dates_that_fit("1981-02", false).len(), 1 + 28);

        assert_eq!(
            birth_dates_that_fit("1980-03-14", true),
            ["1980-03-14", "1980", "1980-03"]
        );
        assert_eq!(birth_dates_that_fit("1980-03-14", false), ["1980-03-14"]);
        assert_eq!(birth_dates_that_fit("14/03/1980", true), ["14/03/1980"]);
    }

    #[test]
    fn a_year_a_month_or_a_real_day_from_1800() {
        for good in ["1984", "1984-02", "1984-02-29", "2000-02-29", "1800-01-01"] {
            assert!(valid_birth_date(good), "{good}");
        }
        for bad in [
            "1799",
            "1900-02-29",
            "1984-13",
            "1984-2",
            "84",
            "1984-02-30",
            "1984-02-29-1",
            "",
        ] {
            assert!(!valid_birth_date(bad), "{bad}");
        }
    }
}

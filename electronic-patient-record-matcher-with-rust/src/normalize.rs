//! Text folding. NFKC and lowercase; `fold_name` keeps diacritics; `transliterate` is applied only as a second comparison.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Fold a name part: NFKC, lowercase, letters and the combining marks that follow a letter
/// (hyphen and apostrophe become a space and are collapsed). A mark is part of its letter, so a
/// virama or vowel sign does not split an Indic name; a mark with no letter before it is dropped.
pub fn fold_name(s: &str) -> String {
    let mut folded = String::with_capacity(s.len());
    let mut after_letter = false;
    for c in s.nfkc().flat_map(char::to_lowercase) {
        // The mark test comes first: some marks are also alphabetic (Devanagari vowel sign AA,
        // U+093E), and a mark alone must never pass as a letter (CQ-60).
        if is_combining_mark(c) {
            if after_letter {
                folded.push(c);
            }
        } else if c.is_alphabetic() {
            folded.push(c);
            after_letter = true;
        } else {
            folded.push(' ');
            after_letter = false;
        }
    }
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a folded name part is a placeholder that stands for "no name known": `unknown`, `unidentified`,
/// `anonymous`, or `unk` (digits fold away, so `UNK-001` is `unk`). It says nothing about who the person
/// is, so the matcher treats it as absent. The list is short and English only, and `doe` is not on it
/// (it is a real surname).
pub fn is_placeholder_name(folded: &str) -> bool {
    let mut parts = folded.split_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    std::iter::once(first).chain(parts).all(|word| {
        matches!(
            word,
            "unknown" | "unidentified" | "anonymous" | "unk" | "unkn"
        )
    })
}

/// A name part the matcher can use: it folds to something, and is not a placeholder.
pub fn is_usable_name(raw: &str) -> bool {
    let folded = fold_name(raw);
    !folded.is_empty() && !is_placeholder_name(&folded)
}

/// Transliterate a folded name to plain Latin letters for comparison only: `ä ö ü` become `ae oe ue`,
/// `ß` becomes `ss`, and a Latin letter with precomposed or standalone combining marks (`é`, `ñ`,
/// Turkish `İ`, Yoruba `Ọ̀`) becomes its base letter. A Latin letter that Unicode does not decompose becomes what
/// it is written as where the letter is missing: `ı` `i`, `đ` and `ð` `d`, `ł` `l`, `ħ` `h`, `ø` `o`, `æ` `ae`, `œ` `oe`,
/// `þ` `th`. Characters of other scripts, and their combining marks, are left alone.
pub fn transliterate(folded: &str) -> String {
    let mut out = String::with_capacity(folded.len());
    let mut last_was_latin = false;
    for c in folded.chars() {
        if last_was_latin && is_combining_mark(c) {
            continue;
        }
        match c {
            'ä' => {
                out.push_str("ae");
                last_was_latin = true;
            }
            'ö' => {
                out.push_str("oe");
                last_was_latin = true;
            }
            'ü' => {
                out.push_str("ue");
                last_was_latin = true;
            }
            'ß' => {
                out.push_str("ss");
                last_was_latin = true;
            }
            'ı' | 'đ' | 'ð' | 'ł' | 'ħ' | 'ø' | 'æ' | 'œ' | 'þ' => {
                out.push_str(match c {
                    'ı' => "i",
                    'đ' | 'ð' => "d",
                    'ł' => "l",
                    'ħ' => "h",
                    'ø' => "o",
                    'æ' => "ae",
                    'œ' => "oe",
                    _ => "th",
                });
                last_was_latin = true;
            }
            _ => {
                let mut d = std::iter::once(c).nfd();
                match (d.next(), c.is_ascii()) {
                    (Some(base), false) if base.is_ascii_alphabetic() => {
                        out.push(base);
                        last_was_latin = true;
                    }
                    _ => {
                        out.push(c);
                        last_was_latin = c.is_ascii_alphabetic();
                    }
                }
            }
        }
    }
    out
}

/// Fold a postcode: alphanumerics only, lowercase.
pub fn fold_postcode(s: &str) -> String {
    s.nfkc()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Fold a phone number to its digits. Email is lowercased and trimmed.
pub fn fold_telecom(system: &str, value: &str) -> String {
    if system.eq_ignore_ascii_case("email") {
        value.trim().to_lowercase()
    } else {
        value.chars().filter(char::is_ascii_digit).collect()
    }
}

/// The fewest digits a phone number can have and still count as evidence of identity.
pub const MIN_PHONE_DIGITS: usize = 7;

/// Drop an explicit parenthesised trunk `(0)` written right after an international country code
/// (`+33 (0)6 12 34 56 78`, `0049 (0)30 123456`). Bare leading zeros (such as Italian geographic
/// `+39 06 12345678`) are left intact unless the country code matches `default_code`.
fn strip_parenthesised_trunk_zero(value: &str) -> std::borrow::Cow<'_, str> {
    let trimmed = value.trim_start();
    let after_prefix = if let Some(r) = trimmed.strip_prefix('+') {
        r
    } else if let Some(r) = trimmed.strip_prefix("00") {
        r
    } else {
        return std::borrow::Cow::Borrowed(value);
    };
    let cc_len = after_prefix
        .bytes()
        .take(3)
        .take_while(u8::is_ascii_digit)
        .count();
    if cc_len == 0 {
        return std::borrow::Cow::Borrowed(value);
    }
    let Some(after_cc) = after_prefix.get(cc_len..) else {
        return std::borrow::Cow::Borrowed(value);
    };
    let sep_len = after_cc
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'-'))
        .count();
    let Some(rest) = after_cc.get(sep_len..) else {
        return std::borrow::Cow::Borrowed(value);
    };
    if let Some(tail) = rest.strip_prefix("(0)") {
        // `rest` is a suffix of `value` (only the start was trimmed), so what precedes it is the prefix.
        let Some(prefix) = value.strip_suffix(rest) else {
            return std::borrow::Cow::Borrowed(value);
        };
        let mut out = String::with_capacity(value.len());
        out.push_str(prefix);
        out.push_str(tail);
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(value)
    }
}

/// Normalise a phone number towards E.164 digits (no `+`), or `""` when it is too short to be evidence.
///
/// `+44 7700 900123`, `0044 7700 900123` and `07700 900123` (with `default_code` 44) all give
/// `447700900123`; an explicit parenthesised trunk `(0)` after any international country code
/// (`+44 (0)7700 900123`, `+33 (0)6 12 34 56 78`), and a bare `0` after `default_code`, are dropped.
/// A number with no `+`, no `00` and no leading `0` is kept as written, because its country is unknown.
pub fn normalize_phone(value: &str, default_code: u16) -> String {
    let cleaned = strip_parenthesised_trunk_zero(value);
    let digits: String = cleaned.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < MIN_PHONE_DIGITS {
        return String::new();
    }
    let code = default_code.to_string();
    let international = cleaned.trim_start().starts_with('+');
    let full = if international {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_string()
    } else if let Some(rest) = digits.strip_prefix('0') {
        format!("{code}{rest}")
    } else {
        return digits;
    };
    let full = match full
        .strip_prefix(code.as_str())
        .and_then(|rest| rest.strip_prefix('0'))
    {
        Some(rest) => format!("{code}{rest}"),
        None => full,
    };
    if full.len() >= MIN_PHONE_DIGITS {
        full
    } else {
        String::new()
    }
}

/// A parsed, possibly partial, ISO 8601 date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialDate {
    /// The year.
    pub year: u16,
    /// The month, or `None` when only the year was given.
    pub month: Option<u8>,
    /// The day, or `None` when the date has no day.
    pub day: Option<u8>,
}

/// Parse `YYYY`, `YYYY-MM` or `YYYY-MM-DD`. Impossible months or days, or non-ISO sign/length forms, give `None`.
pub fn parse_date(s: &str) -> Option<PartialDate> {
    let mut parts = s.trim().split('-');
    let year_s = parts.next()?;
    if year_s.len() != 4 || !year_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: u16 = year_s.parse().ok().filter(|y| (1000..=9999).contains(y))?;
    let month = match parts.next() {
        None => None,
        Some(m) => {
            if m.len() != 2 || !m.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some(m.parse::<u8>().ok().filter(|m| (1..=12).contains(m))?)
        }
    };
    let day = match parts.next() {
        None => None,
        Some(d) => {
            if d.len() != 2 || !d.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some(d.parse::<u8>().ok().filter(|d| (1..=31).contains(d))?)
        }
    };
    if parts.next().is_some() || (month.is_none() && day.is_some()) {
        return None;
    }
    if let (Some(m), Some(d)) = (month, day)
        && d > days_in_month(year, m)
    {
        return None;
    }
    Some(PartialDate { year, month, day })
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    }
}

/// American Soundex of a folded name, one code per word joined by a space, or `None` when a word has
/// no Latin letters to code (another script) so no claim is made about it. Applied after `transliterate`,
/// so `Müller` codes as `Mueller`. A coarse sound signal, never a similarity (CQ-19).
pub fn soundex(folded: &str) -> Option<String> {
    let code = |c: char| match c {
        'b' | 'f' | 'p' | 'v' => Some('1'),
        'c' | 'g' | 'j' | 'k' | 'q' | 's' | 'x' | 'z' => Some('2'),
        'd' | 't' => Some('3'),
        'l' => Some('4'),
        'm' | 'n' => Some('5'),
        'r' => Some('6'),
        _ => None,
    };
    let words: Vec<String> = transliterate(folded)
        .split(' ')
        .map(|w| {
            let letters: Vec<char> = w.chars().collect();
            let first = *letters.first()?;
            if !letters.iter().all(char::is_ascii_lowercase) {
                return None;
            }
            let mut out = String::from(first.to_ascii_uppercase());
            let mut last = code(first);
            for &c in &letters[1..] {
                let d = code(c);
                if let Some(digit) = d
                    && d != last
                {
                    out.push(digit);
                }
                // `h` and `w` do not separate two letters with the same code; a vowel does.
                if c != 'h' && c != 'w' {
                    last = d;
                }
                if out.len() == 4 {
                    break;
                }
            }
            while out.len() < 4 {
                out.push('0');
            }
            Some(out)
        })
        .collect::<Option<_>>()?;
    (!words.is_empty()).then(|| words.join(" "))
}

/// Groups of English given names that people use for one another. A name matches another in its group, and
/// nothing outside it: `alex` is in the groups of both `alexander` and `alexandra`, which are not in one group
/// and so never match each other. A short, cautious list, not a dictionary (CQ-19).
const NICKNAME_GROUPS: &[&[&str]] = &[
    &["william", "will", "bill", "billy", "willy", "liam"],
    &["robert", "rob", "bob", "bobby", "robbie", "bert"],
    &["richard", "rick", "dick", "rich", "richie"],
    &["james", "jim", "jimmy", "jamie"],
    &["john", "jack", "johnny", "jon"],
    &["thomas", "tom", "tommy"],
    &["edward", "ed", "eddie", "ted", "teddy", "ned"],
    &["margaret", "maggie", "meg", "peggy", "marge", "greta"],
    &[
        "elizabeth",
        "liz",
        "lizzie",
        "beth",
        "betty",
        "eliza",
        "libby",
        "betsy",
    ],
    &[
        "katherine",
        "catherine",
        "kate",
        "katie",
        "kathy",
        "cathy",
        "kitty",
        "kat",
    ],
    &["susan", "sue", "susie", "suzy"],
    &["jennifer", "jenny", "jen"],
    &["alexander", "alex", "sandy", "xander"],
    &["alexandra", "alex", "sandra", "sandy", "lexi"],
    &["christopher", "chris", "kit"],
    &["christine", "christina", "chris", "chrissie", "tina"],
    &["michael", "mike", "mick", "mickey"],
    &["anthony", "tony"],
    &["stephen", "steven", "steve"],
    &["patrick", "pat", "paddy"],
    &["patricia", "pat", "trish", "tricia"],
    &["daniel", "dan", "danny"],
    &["samuel", "sam", "sammy"],
    &["benjamin", "ben", "benny"],
    &["nicholas", "nick", "nicky"],
    &["matthew", "matt"],
    &["andrew", "andy", "drew"],
    &["joseph", "joe", "joey"],
    &["charles", "charlie", "chuck", "chas"],
    &["frederick", "fred", "freddie"],
    &["henry", "harry", "hal"],
    &["david", "dave", "davey"],
    &["deborah", "debra", "debbie", "deb"],
    &["rebecca", "becky", "becca"],
    &["victoria", "vicky", "vicki", "tori"],
    &["abigail", "abby", "gail"],
    &["jessica", "jess", "jessie"],
    &["mohammed", "mohammad", "muhammad", "mohamed", "mohd"],
];

/// Whether two folded given names are in one nickname group (and are not the same word).
pub fn are_nicknames(a: &str, b: &str) -> bool {
    a != b
        && NICKNAME_GROUPS
            .iter()
            .any(|g| g.contains(&a) && g.contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Pins from the 2026-11-17 mutation run (docs/maintainability/mutation-testing.md).
    #[test]
    fn umlauts_become_two_letters_and_other_scripts_keep_their_marks() {
        assert_eq!(transliterate("jäger"), "jaeger");
        assert_eq!(transliterate("böhm"), "boehm");
        // Letters with no mark that Unicode can take off (AD-29).
        for (written, plain) in [
            ("yıldız", "yildiz"),
            ("đặng", "dang"),
            ("łukasz", "lukasz"),
            ("møller", "moller"),
            ("sigurðsson", "sigurdsson"),
            ("þór", "thor"),
            ("æbelø", "aebelo"),
            ("cœur", "coeur"),
            ("ħal", "hal"),
        ] {
            assert_eq!(transliterate(written), plain);
        }
        // Greek alpha with tonos decomposes to a Greek alpha, not a Latin letter: it is left alone.
        assert_eq!(transliterate("ά"), "ά");
    }

    #[test]
    fn a_date_with_a_fourth_part_is_not_a_date() {
        assert_eq!(parse_date("2026-01-02-03"), None);
    }

    #[test]
    fn l_codes_as_4_in_soundex() {
        assert_eq!(soundex("hall"), soundex("hal"));
        assert_ne!(soundex("hall"), soundex("ha"));
    }

    #[test]
    fn edge_cases_in_placeholders_phones_and_dates() {
        assert!(!is_placeholder_name(""));
        assert_eq!(fold_telecom("phone", "07700-900123"), "07700900123");
        assert_eq!(normalize_phone("+ abc 1234567", 44), "1234567");
        assert_eq!(normalize_phone("0012345", 44), "");
        assert_eq!(parse_date("1980-3-14"), None);
        assert_eq!(parse_date("1980-03-4"), None);
    }
}

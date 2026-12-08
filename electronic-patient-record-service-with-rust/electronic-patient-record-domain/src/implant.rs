//! An implantable device in a patient (OM-8, `spec/openemr/index.md`): what it is, its UDI where known, where it is, when
//! it went in and came out, its MRI safety as recorded, and where all that is known from.
//!
//! An implant matters most to someone who did not put it in: the radiographer before a scan, the surgeon before
//! diathermy, the doctor after a death. So the MRI status is recorded as it was found (an implant card, the
//! manufacturer's labelling, a radiology check), never inferred; "not known" is a value, and the list says which implants
//! still in place are MR unsafe or not known. A list with nothing in it says "none recorded", never "none".

use serde::{Deserialize, Serialize};

/// The longest words of any field.
pub const WORDS_LIMIT: usize = 500;

/// The longest UDI accepted, as printed (a GS1, HIBCC or ICCBBA carrier).
pub const UDI_LIMIT: usize = 200;

/// MRI safety, as recorded (the ASTM F2503 terms).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MriSafety {
    /// MR Safe: no known hazard in any MR environment.
    Safe,
    /// MR Conditional: safe under the conditions in `mri_conditions`.
    Conditional,
    /// MR Unsafe.
    Unsafe,
    /// Nobody has found out.
    NotKnown,
}

impl MriSafety {
    /// Every value (the stored words are checked against the database, PR-3).
    pub const ALL: [MriSafety; 4] = [
        MriSafety::Safe,
        MriSafety::Conditional,
        MriSafety::Unsafe,
        MriSafety::NotKnown,
    ];

    /// The stored word, as serde writes it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            MriSafety::Safe => "safe",
            MriSafety::Conditional => "conditional",
            MriSafety::Unsafe => "unsafe",
            MriSafety::NotKnown => "not-known",
        }
    }
}

/// One implant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implant {
    /// What it is, in words (kind, maker, model).
    pub device: String,
    /// The UDI as printed, where known.
    #[serde(default)]
    pub udi: Option<String>,
    /// Where it is in the body.
    pub site: String,
    /// The day it went in (`YYYY-MM-DD`); `None` with `implanted_on_not_known_because`.
    #[serde(default)]
    pub implanted_on: Option<String>,
    /// Why the day it went in is not known: given exactly when `implanted_on` is not.
    #[serde(default)]
    pub implanted_on_not_known_because: Option<String>,
    /// The day it came out (`YYYY-MM-DD`), once it has.
    #[serde(default)]
    pub removed_on: Option<String>,
    /// MRI safety, as recorded.
    pub mri: MriSafety,
    /// The conditions for a scan: given exactly when `mri` is `conditional`.
    #[serde(default)]
    pub mri_conditions: Option<String>,
    /// Where this is known from (an operation note, the implant card, the patient's word).
    pub source: String,
}

impl Implant {
    /// Whether it is still in place.
    #[must_use]
    pub fn in_place(&self) -> bool {
        self.removed_on.is_none()
    }
}

fn words(out: &mut Vec<String>, what: &str, value: &str, limit: usize) {
    if value.trim().is_empty() {
        out.push(format!("{what} must not be blank"));
    } else if value.chars().count() > limit {
        out.push(format!("{what} must be up to {limit} characters"));
    }
}

fn day(
    out: &mut Vec<String>,
    what: &str,
    value: &str,
    today: jiff::civil::Date,
) -> Option<jiff::civil::Date> {
    match crate::clock::parse_day(value) {
        None => {
            out.push(format!("{what} must be a YYYY-MM-DD day"));
            None
        }
        Some(d) if d > today => {
            out.push(format!("{what} must not be in the future"));
            None
        }
        Some(d) => Some(d),
    }
}

/// What is wrong with an implant, as sentences; empty when nothing is. `today` is the site's day.
#[must_use]
pub fn validate(i: &Implant, today: jiff::civil::Date) -> Vec<String> {
    let mut out = Vec::new();
    words(&mut out, "device", &i.device, WORDS_LIMIT);
    words(&mut out, "site", &i.site, WORDS_LIMIT);
    words(&mut out, "source", &i.source, WORDS_LIMIT);
    if let Some(udi) = &i.udi {
        words(&mut out, "udi", udi, UDI_LIMIT);
    }
    let went_in = match (&i.implanted_on, &i.implanted_on_not_known_because) {
        (Some(d), None) => day(&mut out, "implanted_on", d, today),
        (None, Some(why)) => {
            words(&mut out, "implanted_on_not_known_because", why, WORDS_LIMIT);
            None
        }
        (Some(_), Some(_)) => {
            out.push("implanted_on_not_known_because is only for an unknown implanted_on".into());
            None
        }
        (None, None) => {
            out.push("implanted_on, or why it is not known, is required".into());
            None
        }
    };
    if let Some(out_on) = &i.removed_on
        && let (Some(o), Some(w)) = (day(&mut out, "removed_on", out_on, today), went_in)
        && o < w
    {
        out.push("removed_on must not be before implanted_on".into());
    }
    match (i.mri, &i.mri_conditions) {
        (MriSafety::Conditional, None) => {
            out.push("mri_conditions are required when mri is conditional".into());
        }
        (MriSafety::Conditional, Some(c)) => words(&mut out, "mri_conditions", c, WORDS_LIMIT),
        (_, Some(_)) => out.push("mri_conditions are only for mri conditional".into()),
        (_, None) => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> jiff::civil::Date {
        crate::clock::parse_day("2026-12-08").unwrap()
    }

    fn pacemaker() -> Implant {
        Implant {
            device: "dual-chamber pacemaker".into(),
            udi: Some("(01)00643169001763(17)280101(10)ABC123".into()),
            site: "left chest, subcutaneous".into(),
            implanted_on: Some("2024-03-14".into()),
            implanted_on_not_known_because: None,
            removed_on: None,
            mri: MriSafety::Conditional,
            mri_conditions: Some("1.5 T only, device in MRI mode, cardiology present".into()),
            source: "operation note and implant card".into(),
        }
    }

    #[test]
    fn a_whole_implant_is_valid_and_in_place() {
        assert!(validate(&pacemaker(), today()).is_empty());
        assert!(pacemaker().in_place());
    }

    #[test]
    fn a_conditional_status_needs_its_conditions_and_no_other_status_takes_any() {
        let bare = Implant {
            mri_conditions: None,
            ..pacemaker()
        };
        assert!(validate(&bare, today())[0].contains("required when mri is conditional"));
        let unsafe_with = Implant {
            mri: MriSafety::Unsafe,
            ..pacemaker()
        };
        assert!(validate(&unsafe_with, today())[0].contains("only for mri conditional"));
        let not_known = Implant {
            mri: MriSafety::NotKnown,
            mri_conditions: None,
            ..pacemaker()
        };
        assert!(validate(&not_known, today()).is_empty());
    }

    #[test]
    fn the_day_in_is_given_or_why_not_and_the_day_out_is_not_before_it() {
        let neither = Implant {
            implanted_on: None,
            ..pacemaker()
        };
        assert!(validate(&neither, today())[0].contains("is required"));
        let told = Implant {
            implanted_on: None,
            implanted_on_not_known_because: Some("fitted abroad; no paperwork".into()),
            ..pacemaker()
        };
        assert!(validate(&told, today()).is_empty());
        let backwards = Implant {
            removed_on: Some("2023-01-01".into()),
            ..pacemaker()
        };
        assert!(validate(&backwards, today())[0].contains("before implanted_on"));
        let out = Implant {
            removed_on: Some("2026-01-01".into()),
            ..pacemaker()
        };
        assert!(validate(&out, today()).is_empty());
        assert!(!out.in_place());
    }

    #[test]
    fn words_are_given_days_are_real_and_none_are_ahead() {
        let bad = Implant {
            device: " ".into(),
            udi: Some("x".repeat(UDI_LIMIT + 1)),
            implanted_on: Some("2027-01-01".into()),
            removed_on: Some("soon".into()),
            ..pacemaker()
        };
        assert_eq!(
            validate(&bad, today()).len(),
            4,
            "{:?}",
            validate(&bad, today())
        );
    }

    #[test]
    fn stored_words_are_serdes() {
        for m in MriSafety::ALL {
            assert_eq!(
                serde_json::to_value(m).unwrap(),
                serde_json::Value::String(m.as_str().into())
            );
        }
    }
}

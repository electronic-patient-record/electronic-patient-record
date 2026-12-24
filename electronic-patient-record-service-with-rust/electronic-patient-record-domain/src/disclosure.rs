//! A disclosure of a patient's information to a body outside the organisation (OM-4, `spec/openemr/index.md`; DR-9's
//! compelled disclosures, `spec/patient-refusal-of-disclosure-of-records`): what went, to whom, why, on what basis,
//! whether the law compelled it, who decided, and whether the patient was told or why not.
//!
//! A patient has a right to know who received their information (UK GDPR Art. 15(1)(c); HIPAA's accounting of
//! disclosures, 45 CFR 164.528). Some disclosures may lawfully be kept from them for a time (a crime under
//! investigation, a risk to another person): such a one is recorded with why the patient was not told and a day to
//! review that, and the patient does not see it until they are told. Nothing here decides whether to disclose.

use serde::{Deserialize, Serialize};

/// The longest words of any field.
pub const WORDS_LIMIT: usize = 500;

/// The basis for the disclosure, as a closed list; the words are in `why`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Basis {
    /// The patient agreed.
    Consent,
    /// A law requires it (a statute, a regulation, a notifiable disease).
    Law,
    /// A court or tribunal ordered it.
    CourtOrder,
    /// To protect the life of the patient or another person.
    VitalInterests,
    /// In the public interest, where no other basis applies (serious crime, safeguarding).
    PublicInterest,
}

impl Basis {
    /// Every basis (the stored words are checked against the database, PR-3).
    pub const ALL: [Basis; 5] = [
        Basis::Consent,
        Basis::Law,
        Basis::CourtOrder,
        Basis::VitalInterests,
        Basis::PublicInterest,
    ];

    /// The stored word, as serde writes it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Basis::Consent => "consent",
            Basis::Law => "law",
            Basis::CourtOrder => "court-order",
            Basis::VitalInterests => "vital-interests",
            Basis::PublicInterest => "public-interest",
        }
    }
}

/// Whether the patient was told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Told {
    /// They were told, at `told_at`.
    Yes,
    /// It was decided not to tell them, for `not_told_because`, to be looked at again on `review_on`.
    No,
    /// They have not been told yet, for `not_told_because`, by `review_on`.
    NotYet,
}

impl Told {
    /// Every value (the stored words are checked against the database, PR-3).
    pub const ALL: [Told; 3] = [Told::Yes, Told::No, Told::NotYet];

    /// The stored word, as serde writes it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Told::Yes => "yes",
            Told::No => "no",
            Told::NotYet => "not-yet",
        }
    }
}

/// One disclosure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disclosure {
    /// What was disclosed, in words.
    pub what: String,
    /// The body outside the organisation that received it.
    pub to: String,
    /// Why, in words.
    pub why: String,
    /// The basis.
    pub basis: Basis,
    /// Whether the law compelled it (a court order, a statutory duty), rather than the organisation choosing to.
    pub compelled: bool,
    /// Who decided to disclose, by name and role.
    pub decided_by: String,
    /// When it was disclosed (RFC 3339).
    pub disclosed_at: String,
    /// Whether the patient was told.
    pub told: Told,
    /// When they were told (RFC 3339): given exactly when `told` is `yes`.
    #[serde(default)]
    pub told_at: Option<String>,
    /// Why they were not told: given exactly when `told` is `no` or `not-yet`.
    #[serde(default)]
    pub not_told_because: Option<String>,
    /// The day to look at not telling again (`YYYY-MM-DD`): given exactly when `told` is `no` or `not-yet`.
    #[serde(default)]
    pub review_on: Option<String>,
}

impl Disclosure {
    /// Whether the patient may see it: only once they were told.
    #[must_use]
    pub fn patient_sees(&self) -> bool {
        self.told == Told::Yes
    }
}

fn words(out: &mut Vec<String>, what: &str, value: &str) {
    if value.trim().is_empty() {
        out.push(format!("{what} must not be blank"));
    } else if value.chars().count() > WORDS_LIMIT {
        out.push(format!("{what} must be up to {WORDS_LIMIT} characters"));
    }
}

fn instant(out: &mut Vec<String>, what: &str, value: &str, now: jiff::Timestamp) {
    match crate::clock::parse_rfc3339(value) {
        None => out.push(format!("{what} must be an RFC 3339 time")),
        Some(at) if crate::clock::in_future(at, now) => {
            out.push(format!("{what} must not be in the future"))
        }
        Some(_) => {}
    }
}

/// What is wrong with a disclosure, as sentences; empty when nothing is.
#[must_use]
pub fn validate(d: &Disclosure, now: jiff::Timestamp) -> Vec<String> {
    let mut out = Vec::new();
    words(&mut out, "what", &d.what);
    words(&mut out, "to", &d.to);
    words(&mut out, "why", &d.why);
    words(&mut out, "decided_by", &d.decided_by);
    instant(&mut out, "disclosed_at", &d.disclosed_at, now);
    match d.told {
        Told::Yes => {
            match d.told_at.as_deref() {
                None => out.push("told_at is required when told is yes".into()),
                Some(at) => instant(&mut out, "told_at", at, now),
            }
            if d.not_told_because.is_some() || d.review_on.is_some() {
                out.push("not_told_because and review_on are only for told no or not-yet".into());
            }
        }
        Told::No | Told::NotYet => {
            if d.told_at.is_some() {
                out.push("told_at is only for told yes".into());
            }
            match d.not_told_because.as_deref() {
                None => out.push("not_told_because is required unless told is yes".into()),
                Some(w) => words(&mut out, "not_told_because", w),
            }
            match d.review_on.as_deref() {
                None => out.push("review_on is required unless told is yes".into()),
                Some(day) if crate::clock::parse_day(day).is_none() => {
                    out.push("review_on must be a YYYY-MM-DD day".into());
                }
                Some(_) => {}
            }
        }
    }
    out
}

/// The disclosure once the patient was told at `told_at`: why they were not, and the review day, go; nothing else
/// changes. `None` when they were already told.
#[must_use]
pub fn told_now(d: &Disclosure, told_at: &str) -> Option<Disclosure> {
    (d.told != Told::Yes).then(|| Disclosure {
        told: Told::Yes,
        told_at: Some(told_at.to_string()),
        not_told_because: None,
        review_on: None,
        ..d.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> jiff::Timestamp {
        crate::clock::parse_rfc3339("2026-12-08T12:00:00Z").unwrap()
    }

    fn told() -> Disclosure {
        Disclosure {
            what: "the discharge summary of March 2026".into(),
            to: "the coroner's office".into(),
            why: "an inquest".into(),
            basis: Basis::CourtOrder,
            compelled: true,
            decided_by: "Dr F, Caldicott guardian".into(),
            disclosed_at: "2026-12-01T09:00:00Z".into(),
            told: Told::Yes,
            told_at: Some("2026-12-02T09:00:00Z".into()),
            not_told_because: None,
            review_on: None,
        }
    }

    fn withheld() -> Disclosure {
        Disclosure {
            told: Told::No,
            told_at: None,
            not_told_because: Some("telling would prejudice a police investigation".into()),
            review_on: Some("2027-03-01".into()),
            ..told()
        }
    }

    #[test]
    fn a_told_disclosure_and_a_withheld_one_are_whole() {
        assert!(validate(&told(), now()).is_empty());
        assert!(validate(&withheld(), now()).is_empty());
        assert!(told().patient_sees());
        assert!(!withheld().patient_sees());
    }

    #[test]
    fn telling_and_not_telling_each_need_their_own_fields_and_only_those() {
        let no_time = Disclosure {
            told_at: None,
            ..told()
        };
        assert!(validate(&no_time, now())[0].contains("told_at is required"));
        let both = Disclosure {
            review_on: Some("2027-01-01".into()),
            ..told()
        };
        assert!(validate(&both, now())[0].contains("only for told no"));
        let unexplained = Disclosure {
            not_told_because: None,
            review_on: None,
            ..withheld()
        };
        assert_eq!(validate(&unexplained, now()).len(), 2);
        let not_yet = Disclosure {
            told: Told::NotYet,
            review_on: Some("soon".into()),
            ..withheld()
        };
        assert!(validate(&not_yet, now())[0].contains("YYYY-MM-DD"));
    }

    #[test]
    fn words_must_be_given_and_times_real_and_not_ahead() {
        let bad = Disclosure {
            what: " ".into(),
            to: "x".repeat(WORDS_LIMIT + 1),
            disclosed_at: "2026-12-09T00:00:00Z".into(),
            told_at: Some("yesterday".into()),
            ..told()
        };
        let ps = validate(&bad, now());
        assert_eq!(ps.len(), 4, "{ps:?}");
    }

    #[test]
    fn telling_later_keeps_the_disclosure_and_drops_why_not() {
        let t = told_now(&withheld(), "2027-03-02T10:00:00Z").unwrap();
        assert_eq!(t.told, Told::Yes);
        assert_eq!(t.told_at.as_deref(), Some("2027-03-02T10:00:00Z"));
        assert_eq!(t.not_told_because, None);
        assert_eq!(t.review_on, None);
        assert_eq!(t.what, withheld().what);
        assert!(told_now(&told(), "2027-03-02T10:00:00Z").is_none());
    }

    #[test]
    fn stored_words_are_serdes() {
        for b in Basis::ALL {
            assert_eq!(
                serde_json::to_value(b).unwrap(),
                serde_json::Value::String(b.as_str().into())
            );
        }
        for t in Told::ALL {
            assert_eq!(
                serde_json::to_value(t).unwrap(),
                serde_json::Value::String(t.as_str().into())
            );
        }
    }

    #[test]
    fn words_of_exactly_the_limit_are_taken() {
        let longest = Disclosure {
            what: "é".repeat(WORDS_LIMIT),
            ..told()
        };
        assert!(validate(&longest, now()).is_empty());
    }
}

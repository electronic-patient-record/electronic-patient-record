//! Where a rule comes from (OM-1, `spec/openemr/index.md`): the source attributes every decision-support rule carries,
//! after the idea of ONC's (b)(11) decision support interventions, taken without the law.
//!
//! A rule that cannot say who wrote it, on what evidence, for whom, with what known limits, and whether it predicts,
//! cannot be governed by a Clinical Safety Officer. So every attribute is required: a file that leaves one out, or
//! leaves one empty, does not load. **`not-known` is a value and is shown as one**; an empty field is not. Who reviewed
//! the rule and when is its approval (`approved_by`, `approved_on`), kept on the rule, not here.

use serde::{Deserialize, Serialize};

/// The word for an attribute nobody can give yet. Shown as written, never as an empty field.
pub const NOT_KNOWN: &str = "not-known";

/// Whether a rule predicts (a model or a score that estimates a risk), or applies a stated condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Predictive {
    /// It estimates something not yet observed.
    Yes,
    /// It applies a stated condition to what was recorded.
    No,
    /// Nobody has said.
    NotKnown,
}

/// Where one version of one rule comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceAttributes {
    /// Who wrote the rule's logic: a person, a team, a body.
    pub author: String,
    /// What it rests on: a guideline, a paper, a local decision; or `not-known`.
    pub evidence: String,
    /// The day of that evidence, `YYYY-MM-DD`; or `not-known`.
    pub evidence_on: String,
    /// The patients and the setting it is meant for.
    pub population: String,
    /// What it is known not to do or not to see; or `not-known`.
    pub limits: String,
    /// Whether it predicts.
    pub predictive: Predictive,
}

impl SourceAttributes {
    /// What is wrong with these attributes, as a sentence, if anything.
    ///
    /// # Errors
    ///
    /// An attribute that is empty or only spaces, or an `evidence_on` that is neither a `YYYY-MM-DD` day nor
    /// [`NOT_KNOWN`].
    pub fn check(&self) -> Result<(), String> {
        let fields = [
            ("author", &self.author),
            ("evidence", &self.evidence),
            ("evidence_on", &self.evidence_on),
            ("population", &self.population),
            ("limits", &self.limits),
        ];
        let empty: Vec<&str> = fields
            .iter()
            .filter(|(_, v)| v.trim().is_empty())
            .map(|(k, _)| *k)
            .collect();
        if !empty.is_empty() {
            return Err(format!(
                "source attributes {} are empty; write {NOT_KNOWN} when nobody can say",
                empty.join(", ")
            ));
        }
        let on = self.evidence_on.trim();
        if on != NOT_KNOWN && crate::clock::parse_day(on).is_none() {
            return Err(format!(
                "source attribute evidence_on `{on}` is neither a YYYY-MM-DD day nor {NOT_KNOWN}"
            ));
        }
        Ok(())
    }

    /// The attributes that are [`NOT_KNOWN`], for a reader who must see what is missing.
    #[must_use]
    pub fn not_known(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = [
            ("author", &self.author),
            ("evidence", &self.evidence),
            ("evidence_on", &self.evidence_on),
            ("population", &self.population),
            ("limits", &self.limits),
        ]
        .into_iter()
        .filter(|(_, v)| v.trim() == NOT_KNOWN)
        .map(|(k, _)| k)
        .collect();
        if self.predictive == Predictive::NotKnown {
            out.push("predictive");
        }
        out
    }
}

/// The source attributes of one rule version with its approval, as an answer gives them: what a reader who asks "why"
/// needs in one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleSource {
    /// Where it comes from.
    #[serde(flatten)]
    pub attributes: SourceAttributes,
    /// Who approved that version; `None` for a draft.
    pub approved_by: Option<String>,
    /// The day it was approved, `YYYY-MM-DD`; `None` for a draft.
    pub approved_on: Option<String>,
}

impl RuleSource {
    /// From a rule's own fields, whose approver and day are empty for a draft.
    #[must_use]
    pub fn of(attributes: &SourceAttributes, approved_by: &str, approved_on: &str) -> RuleSource {
        let said = |v: &str| Some(v.trim().to_string()).filter(|v| !v.is_empty());
        RuleSource {
            attributes: attributes.clone(),
            approved_by: said(approved_by),
            approved_on: said(approved_on),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> SourceAttributes {
        SourceAttributes {
            author: "A team".into(),
            evidence: "A guideline".into(),
            evidence_on: "2026-01-31".into(),
            population: "Adults on a ward".into(),
            limits: "Not for children".into(),
            predictive: Predictive::No,
        }
    }

    #[test]
    fn every_attribute_given_is_accepted() {
        assert_eq!(full().check(), Ok(()));
        assert!(full().not_known().is_empty());
    }

    #[test]
    fn a_draft_has_no_approver_rather_than_an_empty_one() {
        let draft = serde_json::to_value(RuleSource::of(&full(), "", " ")).unwrap();
        assert_eq!(draft["author"], "A team", "the attributes are not nested");
        assert!(draft["approved_by"].is_null() && draft["approved_on"].is_null());
        let approved = RuleSource::of(&full(), "Dr A", "2026-01-31");
        assert_eq!(approved.approved_by.as_deref(), Some("Dr A"));
        assert_eq!(approved.approved_on.as_deref(), Some("2026-01-31"));
    }

    #[test]
    fn not_known_is_a_value_and_is_listed() {
        let a = SourceAttributes {
            evidence: NOT_KNOWN.into(),
            evidence_on: NOT_KNOWN.into(),
            predictive: Predictive::NotKnown,
            ..full()
        };
        assert_eq!(a.check(), Ok(()));
        assert_eq!(a.not_known(), vec!["evidence", "evidence_on", "predictive"]);
    }

    #[test]
    fn an_empty_attribute_is_refused_by_name() {
        let a = SourceAttributes {
            author: " ".into(),
            limits: String::new(),
            ..full()
        };
        let e = a.check().unwrap_err();
        assert!(e.contains("author, limits"), "{e}");
    }

    #[test]
    fn evidence_on_is_a_day_or_not_known() {
        let a = SourceAttributes {
            evidence_on: "last year".into(),
            ..full()
        };
        assert!(a.check().unwrap_err().contains("last year"));
    }

    #[test]
    fn a_missing_attribute_does_not_read() {
        let text = r#"author = "A"
evidence = "B"
evidence_on = "not-known"
population = "C"
predictive = "no"
"#;
        assert!(toml::from_str::<SourceAttributes>(text).is_err());
    }
}

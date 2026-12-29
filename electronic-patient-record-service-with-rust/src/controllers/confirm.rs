//! Whether the person in front of a member of staff is a patient they treat, without showing whose record it is (DR-20,
//! H-107, H-108).
//!
//! A patient who refuses that their identity is shown is found by no search, and staff may still write in their record
//! (OQ-DR14). The writer has to be sure of the patient without being shown who it is, so the patient says who they are: the
//! writer sends the family name, the given name, the birth date and a number, and the answer is `match` with the
//! record's id, or `no_match`.
//!
//! - All four must agree, on exactly one record. Nothing is scored and nothing is likely. A record merged into another
//!   leads to the one that survives.
//! - `match` is said only to somebody who treats that patient now. No clinical entry can be written without a care
//!   relationship, so nobody loses a write by it, and somebody who guesses learns nothing.
//! - `no_match` is one answer for every other case, and never says which part differed.
//! - Both are audited: a match on the patient's record, where the patient sees it; the other with no patient and none of
//!   what was sent.
//!
//! The answer is the same whether or not the patient refuses: a caller who may see the patient finds them by a search too.

use super::common::{Access, audit_resource, purpose_of, time_now};
use crate::{
    api_error::ApiError,
    audit::Action,
    auth::{self, Agent},
    clock, links, patients_store as store,
    policy::{self, Purpose, Subject},
    pool::Pool as _,
    relationships,
};
use axa::prelude::*;
use axum::{
    Extension, Json,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use electronic_patient_record_matcher::{
    Identifier, Patient,
    normalize::{fold_name, transliterate},
};
use serde::Deserialize;
use std::collections::BTreeSet;

/// Who the patient says they are.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    /// The family name.
    pub family: String,
    /// The given name the patient goes by: any one of those recorded, several that stand together, or all of them.
    pub given: String,
    /// The birth date, `YYYY-MM-DD`.
    pub birth_date: String,
    /// The number, as `system|value`.
    pub identifier: String,
}

/// Why there was no match. For the audit trail only: the caller is never told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unmatched {
    /// Nobody holds the number.
    Nobody,
    /// Somebody does, and the name or the birth date is another.
    Differs,
    /// The number is on too many records to check them all.
    TooManyHolders,
    /// More than one record agrees.
    Several,
    /// One record agrees, and the caller does not treat that patient now.
    NotTreating,
}

impl Unmatched {
    /// The word in the audit row.
    fn code(self) -> &'static str {
        match self {
            Unmatched::Nobody => "nobody",
            Unmatched::Differs => "differs",
            Unmatched::TooManyHolders => "too_many_holders",
            Unmatched::Several => "several",
            Unmatched::NotTreating => "not_treating",
        }
    }
}

/// Whether two spellings are one name: without regard to case or to how a letter with an accent is written (`Zoë` and
/// `Zoe`, `Müller` and `Mueller`). A name with no letters is no name.
fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (fold_name(a), fold_name(b));
    !a.is_empty() && (a == b || transliterate(&a) == transliterate(&b))
}

/// Extend a Knuth-Morris-Pratt match by one word. On mismatch reuse the longest
/// proper prefix that is also a suffix of the words already matched.
fn extend_match(words: &[&str], fallback: &[usize], mut matched: usize, word: &str) -> usize {
    while matched > 0 && words.get(matched) != Some(&word) {
        matched = fallback.get(matched).copied().unwrap_or(0);
    }
    if words.get(matched) == Some(&word) {
        // A word at this index exists, so the new length fits.
        matched.checked_add(1).unwrap_or(0)
    } else {
        0
    }
}

/// Consecutive given names, with both ends on entry boundaries. Fold and
/// transliterate once per entry. Even overlapping matches share prior work.
fn says_given(given: &[String], said: &str) -> bool {
    let said = transliterate(&fold_name(said));
    let words: Vec<_> = said.split_whitespace().collect();
    if words.is_empty() {
        return false;
    }
    let mut fallback = vec![0, 0];
    let mut prefix = 0;
    for word in words.iter().skip(1) {
        prefix = extend_match(&words, &fallback, prefix, word);
        fallback.push(prefix);
    }

    let mut matched = 0;
    let mut boundaries = vec![true];
    for entry in given {
        let name = transliterate(&fold_name(entry));
        let mut tokens = name.split_whitespace().peekable();
        while let Some(word) = tokens.next() {
            matched = extend_match(&words, &fallback, matched, word);
            let end = tokens.peek().is_none();
            if matched == words.len() {
                let start = boundaries.len().checked_sub(matched);
                if end && start.and_then(|i| boundaries.get(i)) == Some(&true) {
                    return true;
                }
                matched = fallback.get(matched).copied().unwrap_or(0);
            }
            boundaries.push(end);
        }
    }
    false
}

/// Whether `patient` has the birth date and one name with both the family and the given name. A given name may be any one of
/// those recorded, since many people go by a middle name (MN-3), or several that stand together, or all of them.
fn agrees(patient: &Patient, said: &Said) -> bool {
    patient.birth_date.as_deref() == Some(said.birth_date.trim())
        && patient.names.iter().any(|name| {
            name.family
                .as_deref()
                .is_some_and(|f| same_name(f, &said.family))
                && says_given(&name.given, &said.given)
        })
}

/// The one record in `agreeing`, or why there is none. `held` is whether anybody holds the number.
fn the_one(agreeing: BTreeSet<String>, held: bool) -> Result<String, Unmatched> {
    let mut ids = agreeing.into_iter();
    match (ids.next(), ids.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(Unmatched::Several),
        (None, _) if held => Err(Unmatched::Differs),
        (None, _) => Err(Unmatched::Nobody),
    }
}

/// `POST /api/patients/confirm`: whether what the patient says is one record that the caller treats. See the module.
///
/// # Errors
///
/// 400 for a part that is missing or cannot be read, 403 for a purpose other than treatment (said before anything is
/// looked up, as is a role that records nothing), 500 for a failed look or audit write.
async fn confirm_service(
    ctx: &AppContext,
    agent: &Agent,
    subject: &Subject,
    headers: &HeaderMap,
    said: &Said,
) -> Result<Option<String>, ApiError> {
    let pool = ctx.pool();
    let purpose = purpose_of(headers)?;
    if auth::authentication_enforced() && purpose != Purpose::Treatment {
        let detail = serde_json::json!({ "operation": "Patient/$confirm", "denied": "purpose" });
        audit_resource(&pool, agent, access(4, purpose, None), detail).await?;
        return Err(ApiError::forbidden());
    }
    let number = said
        .identifier
        .split_once('|')
        .map(|(system, value)| (system.trim(), value.trim()))
        .filter(|(system, value)| !system.is_empty() && !value.is_empty())
        .map(|(system, value)| Identifier {
            system: system.to_string(),
            value: value.to_string(),
        });
    let (Some(number), false, false, true) = (
        number,
        said.family.trim().is_empty(),
        said.given.trim().is_empty(),
        clock::parse_day(said.birth_date.trim()).is_some(),
    ) else {
        return Err(ApiError::bad_request(
            "give the family name, the given name, the birth date as YYYY-MM-DD and a number as system|value",
        ));
    };
    let held = store::decision_holders(&pool, &[&number], store::HolderGroup::All)
        .await
        .map_err(|e| ApiError::from(&e))?;
    let candidate = match held {
        store::Holders::TooMany => Err(Unmatched::TooManyHolders),
        store::Holders::Complete(held) => {
            // A record merged into another stands for the one that survives, where the entries go.
            let ids: Vec<_> = held
                .iter()
                .filter(|s| agrees(&s.patient, said))
                .map(|s| s.id.clone())
                .collect();
            let mut conn = pool.acquire().await.map_err(|_| ApiError::internal())?;
            let mut destinations = links::merged_into_many(&mut conn, &ids)
                .await
                .map_err(|e| ApiError::from(&e))?;
            let agreeing = ids
                .into_iter()
                .map(|id| destinations.remove(&id).unwrap_or(id))
                .collect();
            the_one(agreeing, !held.is_empty())
        }
    };
    let found = match candidate {
        Ok(one) if treats(&pool, agent, subject, purpose, &one).await? => Ok(one),
        Ok(_) => Err(Unmatched::NotTreating),
        Err(why) => Err(why),
    };
    let detail = match &found {
        Ok(_) => serde_json::json!({ "operation": "Patient/$confirm", "result": "match" }),
        Err(why) => {
            serde_json::json!({ "operation": "Patient/$confirm", "result": "no_match", "why": why.code() })
        }
    };
    let patient = found.as_deref().ok();
    audit_resource(&pool, agent, access(0, purpose, patient), detail).await?;
    Ok(found.ok())
}

/// The access of the audit row.
fn access(outcome: i16, purpose: Purpose, patient_id: Option<&str>) -> Access<'_> {
    Access {
        action: Action::Execute,
        outcome,
        purpose,
        resource: "Patient",
        patient_id,
    }
}

/// Whether the caller may record a clinical entry for this patient now: the decision that the entry itself gets.
async fn treats(
    db: &sqlx::PgPool,
    agent: &Agent,
    subject: &Subject,
    purpose: Purpose,
    patient: &str,
) -> Result<bool, ApiError> {
    if !auth::authentication_enforced() {
        return Ok(true);
    }
    let relationship = relationships::lookup(db, patient, &agent.0, time_now(), None, purpose)
        .await
        .map_err(|e| ApiError::from(&e))?;
    Ok(relationship.treating()
        && policy::evaluate(&policy::Request {
            subject: subject.clone(),
            resource: policy::Resource::Observation,
            action: policy::Action::Create,
            labels: std::collections::BTreeSet::new(),
            relationship,
            purpose,
            consent: policy::Consent::NotRecorded,
            break_glass: None,
            now: time_now(),
        })
        .allowed())
}

/// The route's answer: `{"result": "match", "id": …}` or `{"result": "no_match"}`. A match has the site's time zone too, which a
/// form needs to read a typed time in and which otherwise comes with the patient, whom the caller may not read.
pub(super) async fn confirm(
    State(ctx): State<AppContext>,
    Extension(agent): Extension<Agent>,
    Extension(subject): Extension<Subject>,
    headers: HeaderMap,
    Json(said): Json<Said>,
) -> Response {
    match confirm_service(&ctx, &agent, &subject, &headers, &said).await {
        Ok(Some(id)) => Json(serde_json::json!({
            "result": "match",
            "id": id,
            "site_time_zone": crate::site::time_zone(),
            "site_time_zone_set": crate::site::time_zone_set(),
        }))
        .into_response(),
        Ok(None) => Json(serde_json::json!({ "result": "no_match" })).into_response(),
        Err(e) => e.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use electronic_patient_record_matcher::HumanName;

    #[test]
    fn repeated_prefixes_and_overlapping_whole_names() {
        // An earlier occurrence cuts through an entry. The overlapping one is a whole name.
        assert!(says_given(
            &["Jo Jo".into(), "Jo".into(), "Jo".into()],
            "Jo Jo"
        ));
        assert!(says_given(
            &["A B".into(), "A".into(), "B A".into()],
            "A B A"
        ));
        assert!(!says_given(&["Mary Ann".into(), "Lee".into()], "Ann Lee"));
        assert!(!says_given(&["---".into()], "---"));
        for n in [4096, 8192, 16384] {
            let mut given = vec!["Zoë".to_string(); n];
            let wanted = format!("{}Lou", "Zoe ".repeat(n / 2));
            let start = std::time::Instant::now();
            assert!(!says_given(&given, &wanted));
            eprintln!("{n} repeated entries, absent suffix: {:?}", start.elapsed());
            given.push("Lou".into());
            assert!(says_given(&given, &wanted));
        }
    }

    fn said(family: &str, given: &str, born: &str) -> Said {
        Said {
            family: family.into(),
            given: given.into(),
            birth_date: born.into(),
            identifier: "s|1".into(),
        }
    }

    #[test]
    fn every_part_must_agree() {
        let patient = Patient {
            names: vec![HumanName {
                family: Some("Müller".into()),
                given: vec!["Zoë".into(), "Ann".into()],
            }],
            birth_date: Some("1980-03-14".into()),
            ..Default::default()
        };
        for (family, given, born, expected) in [
            ("Müller", "Zoë", "1980-03-14", true),
            ("MUELLER", "zoe", "1980-03-14", true),
            ("Müller", "Zoë Ann", "1980-03-14", true),
            // Known by the middle name (MN-3).
            ("Müller", "Ann", "1980-03-14", true),
            ("Müller", "ann", "1980-03-15", false),
            ("Miller", "Ann", "1980-03-14", false),
            ("Miller", "Zoë", "1980-03-14", false),
            ("Müller", "Zoë", "1980-03-15", false),
            ("Müller", "Z", "1980-03-14", false),
            ("Müller", "Ann Zoë", "1980-03-14", false),
            ("Müller", "Zoë Olive", "1980-03-14", false),
            ("Müller", "Olive", "1980-03-14", false),
            ("-", "Zoë", "1980-03-14", false),
            ("Müller", "-", "1980-03-14", false),
        ] {
            assert_eq!(
                agrees(&patient, &said(family, given, born)),
                expected,
                "{family} {given} {born}"
            );
        }
        assert!(!agrees(&Patient::default(), &said("-", "-", "")));
        // Several that stand together, as somebody who goes by both middle names says them; and one entry with a space.
        let three = Patient {
            names: vec![HumanName {
                family: Some("Smith".into()),
                given: vec!["Louise".into(), "Mary Anne".into(), "Jo".into()],
            }],
            birth_date: Some("1980-03-14".into()),
            ..Default::default()
        };
        for (given, expected) in [
            ("Mary Anne", true),
            ("Mary Anne Jo", true),
            ("Louise Mary Anne", true),
            ("Louise Jo", false),
            ("Anne Jo", false),
            ("Louise Mary", false),
            ("Mary-Anne", true),
            ("Mary", false),
        ] {
            let told = said("Smith", given, "1980-03-14");
            assert_eq!(agrees(&three, &told), expected, "{given}");
        }
    }

    #[test]
    fn exactly_one_record_is_a_match() {
        let ids = |ids: &[&str]| {
            ids.iter()
                .map(|i| (*i).to_string())
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(the_one(ids(&["a"]), true), Ok("a".to_string()));
        assert_eq!(the_one(ids(&["a", "b"]), true), Err(Unmatched::Several));
        assert_eq!(the_one(ids(&[]), true), Err(Unmatched::Differs));
        assert_eq!(the_one(ids(&[]), false), Err(Unmatched::Nobody));
    }
}

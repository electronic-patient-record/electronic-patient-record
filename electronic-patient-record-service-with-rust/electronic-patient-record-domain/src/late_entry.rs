//! Late entry (CA-9): care or a finding recorded after it happened.
//!
//! The record keeps `recorded_at`, when an entry was written, and never changes it. After a downtime, or when an
//! emergency left no time to write, the care happened earlier. A late entry says **when it happened** and **why it is
//! late**, beside `recorded_at`, so neither time stands in for the other and a reader can tell an entry made on the
//! day from one copied from paper (`operations/downtime/README.md`, hazard H-102).
//!
//! Rules: `occurred_at` is an RFC 3339 instant with an offset, from 1900, and not after the time of writing (a few
//! minutes of clock skew allowed, as for an observation's `effective_at`). It is stored in UTC. `source` is one of
//! two words; there is no free-text source, so a reader never has to interpret one.

use crate::clock;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

pub use crate::clock::FUTURE_SKEW_MINUTES;

/// Why an entry is recorded after the care happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LateSource {
    /// Written on paper during a downtime, and entered once the record was back.
    Downtime,
    /// Recorded later for another reason, such as an emergency that left no time to write.
    Retrospective,
}

impl LateSource {
    /// The wire word.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Downtime => "downtime",
            Self::Retrospective => "retrospective",
        }
    }
}

/// When the care happened, for an entry written later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LateEntry {
    /// When it happened: RFC 3339 with an offset; stored in UTC.
    pub occurred_at: String,
    /// Why it is recorded late.
    pub source: LateSource,
}

/// The FHIR extension that codes a late entry. A placeholder base: not yet published or registered.
pub const LATE_ENTRY_URL: &str =
    "https://electronic-patient-record.example/fhir/StructureDefinition/late-entry";

impl LateEntry {
    /// The sentence for a reader of an export, in English, as an amendment notice is.
    #[must_use]
    pub fn describe(&self) -> String {
        let why = match self.source {
            LateSource::Downtime => "written on paper during a downtime and entered later",
            LateSource::Retrospective => "entered later",
        };
        format!(
            "This happened at {} and was {why}. The recorded date is when it was entered.",
            self.occurred_at
        )
    }

    /// The late entry as a FHIR extension on the resource: when it happened, and why it was entered later. FHIR has no
    /// element for it: `recordedDate` is the time of writing, and an onset is when the condition began.
    #[must_use]
    pub fn fhir_extension(&self) -> serde_json::Value {
        serde_json::json!({
            "url": LATE_ENTRY_URL,
            "extension": [
                { "url": "occurredAt", "valueDateTime": self.occurred_at },
                { "url": "source", "valueCode": self.source.as_str() },
            ],
        })
    }
}

/// The entry with `occurred_at` in UTC, or the sentence that says what is wrong with it. `now` is the time of
/// writing.
///
/// # Errors
///
/// A sentence naming `occurred_at` when it is not an RFC 3339 instant, is before 1900, or is more than
/// [`FUTURE_SKEW_MINUTES`] after `now`.
pub fn normalize(entry: &LateEntry, now: Timestamp) -> Result<LateEntry, String> {
    let at = clock::parse_rfc3339(&entry.occurred_at).ok_or_else(|| {
        "late_entry.occurred_at must be an RFC 3339 time with an offset, such as 2026-12-13T09:30:00Z".to_string()
    })?;
    if clock::utc_date(at).year() < 1900 {
        return Err("late_entry.occurred_at is before 1900".into());
    }
    if clock::in_future(at, now) {
        return Err(format!(
            "late_entry.occurred_at is after the time of writing (by more than {FUTURE_SKEW_MINUTES} minutes): \
             a late entry records something that already happened"
        ));
    }
    Ok(LateEntry {
        occurred_at: clock::rfc3339_micros(at),
        source: entry.source,
    })
}

/// How a kind of record says when its care happened, apart from when it was typed (CA-9). One row per [`Resource`],
/// in an exhaustive `match`: a new kind of record does not compile until someone decides.
///
/// [`Resource`]: crate::policy::Resource
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenItHappened {
    /// It takes a [`LateEntry`] beside `recorded_at`.
    LateEntry,
    /// It has its own clinical time, named here, which the writer gives.
    OwnField(&'static str),
    /// It is written by staff about care and has neither yet. None is, since 2026-12-18 (CA-9); it is for a new kind.
    NotYet,
    /// The policy names it, but no record of this kind is stored yet: there is nothing to date. It becomes
    /// [`WhenItHappened::NotYet`] or better when its store is built.
    NoStore,
    /// Not an account of care: an access, a queue, a list or a setting, whose time is the time of writing.
    NotCare,
}

/// See [`WhenItHappened`].
#[must_use]
pub fn when_it_happened(r: crate::policy::Resource) -> WhenItHappened {
    use crate::policy::Resource as R;
    use WhenItHappened::{LateEntry, NoStore, NotCare, OwnField};
    match r {
        R::AllergyIntolerance
        | R::TreatmentRefusal
        | R::Adjustment
        | R::QuestionnaireResponse
        | R::RelativeHistory
        | R::Speakers
        | R::WatchList
        | R::Referral => LateEntry,
        R::Condition => OwnField("onset, abated"),
        R::Observation => OwnField("effective_at"),
        R::CompatibilityTyping => OwnField("collected_at"),
        R::Implant => OwnField("implanted_on, removed_on"),
        R::DeathAssertion => OwnField("occurred"),
        R::DeclinedRefusal => OwnField("told_at"),
        R::Disclosure => OwnField("disclosed_at"),
        R::Amendment => OwnField("received_at"),
        R::DiagnosticReport => OwnField("issued"),
        R::DecisionAbility | R::AskingNow => OwnField("at"),
        R::Encounter | R::MedicationRequest | R::Document => NoStore,
        R::PatientIdentity
        | R::DrillRecord
        | R::DisclosureReviews
        | R::DeathReports
        | R::OverdueReviews
        | R::Consent
        | R::AuditLog
        | R::CareRelationship
        | R::PatientLink
        | R::FeedQueue
        | R::BreakGlass
        | R::Hazard
        | R::ReferralQueue
        | R::ReferralWorklist
        | R::OwnWatchList
        | R::Tasks
        | R::ApiToken
        | R::Aggregates => NotCare,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_still_open_in_ca9_is_this_list_and_shrinks_only_on_purpose() {
        use crate::policy::Resource;
        let open: Vec<&str> = Resource::ALL
            .into_iter()
            .filter(|r| when_it_happened(*r) == WhenItHappened::NotYet)
            .map(Resource::name)
            .collect();
        // Moving one out of this list is CA-9's progress: change the list, the task and the spec together.
        assert!(open.is_empty(), "{open:?}");
        // Named by the policy with no store behind them (no table, no route uses them): checked 2026-12-14.
        let unbuilt: Vec<&str> = Resource::ALL
            .into_iter()
            .filter(|r| when_it_happened(*r) == WhenItHappened::NoStore)
            .map(Resource::name)
            .collect();
        assert_eq!(unbuilt, ["Encounter", "MedicationRequest", "Document"]);
        // A record of care is never "not care".
        for r in Resource::ALL {
            if r.clinical() {
                assert_ne!(when_it_happened(r), WhenItHappened::NotCare, "{}", r.name());
            }
        }
    }

    fn now() -> Timestamp {
        "2026-12-14T10:00:00Z".parse().unwrap()
    }

    fn entry(at: &str) -> LateEntry {
        LateEntry {
            occurred_at: at.into(),
            source: LateSource::Downtime,
        }
    }

    #[test]
    fn an_earlier_time_is_kept_in_utc() {
        let got = normalize(&entry("2026-12-13T22:15:00+01:00"), now()).unwrap();
        assert_eq!(got.occurred_at, "2026-12-13T21:15:00.000000Z");
        assert_eq!(got.source, LateSource::Downtime);
    }

    #[test]
    fn a_time_after_writing_is_refused_beyond_the_skew() {
        assert!(normalize(&entry("2026-12-14T10:04:00Z"), now()).is_ok());
        let e = normalize(&entry("2026-12-14T10:06:00Z"), now()).unwrap_err();
        assert!(e.contains("after the time of writing"), "{e}");
    }

    #[test]
    fn a_time_with_no_offset_a_date_alone_or_before_1900_is_refused() {
        for bad in [
            "2026-12-13T09:30:00",
            "2026-12-13",
            "13/12/2026 09:30",
            "",
            "1899-12-31T23:00:00Z",
        ] {
            assert!(normalize(&entry(bad), now()).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_wire_shape_is_two_words_and_no_other_field() {
        let e: LateEntry = serde_json::from_str(
            r#"{"occurred_at":"2026-12-13T09:30:00Z","source":"retrospective"}"#,
        )
        .unwrap();
        assert_eq!(e.source, LateSource::Retrospective);
        assert_eq!(e.source.as_str(), "retrospective");
        assert!(
            serde_json::from_str::<LateEntry>(
                r#"{"occurred_at":"2026-12-13T09:30:00Z","source":"memory"}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<LateEntry>(
                r#"{"occurred_at":"2026-12-13T09:30:00Z","source":"downtime","note":"x"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn the_first_moment_of_1900_is_taken() {
        assert!(normalize(&entry("1900-01-01T00:00:00Z"), now()).is_ok());
    }

    #[test]
    fn a_reader_of_an_export_is_told_when_it_happened_and_why_it_is_late() {
        let downtime = entry("2026-12-13T09:30:00Z");
        assert_eq!(
            downtime.describe(),
            "This happened at 2026-12-13T09:30:00Z and was written on paper during a downtime and entered later. \
             The recorded date is when it was entered."
        );
        let later = LateEntry {
            source: LateSource::Retrospective,
            ..downtime.clone()
        };
        assert_eq!(
            later.describe(),
            "This happened at 2026-12-13T09:30:00Z and was entered later. The recorded date is when it was entered."
        );
        assert_eq!(
            downtime.fhir_extension(),
            serde_json::json!({
                "url": LATE_ENTRY_URL,
                "extension": [
                    { "url": "occurredAt", "valueDateTime": "2026-12-13T09:30:00Z" },
                    { "url": "source", "valueCode": "downtime" },
                ],
            })
        );
    }
}

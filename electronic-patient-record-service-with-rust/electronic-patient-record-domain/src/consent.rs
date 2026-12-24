//! The patient's consent, as data and as a decision (task SE-2).
//!
//! A consent record is a FHIR-shaped list of provisions. Each provision permits or denies a
//! disclosure to some actors (roles), for some purposes of use, of some kinds of record, carrying
//! some security labels, during some period. An empty list means "any". [`decide`] reduces the
//! active consents of one patient to the [`policy::Consent`] value the policy engine takes.
//!
//! The rules, none of which the patient or a clinician can loosen by how a provision is written:
//!
//! - **Deny beats permit.** One matching deny gives [`policy::Consent::Deny`] whatever else
//!   matches. A deny with a label list matches a record carrying *any* listed label; with none it
//!   matches every record.
//! - **A permit must cover every label on the record.** A permit with no labels covers only a
//!   record with none, so a general permit never unmasks substance-use content (42 CFR Part 2).
//! - **Only active consents count.** `inactive` (withdrawn, expired) and `entered-in-error` are
//!   ignored. A provision or consent outside its period is ignored.
//! - **Unreadable means deny.** A stored provision that no longer parses is treated as a deny of
//!   everything, so corrupt data can only withhold disclosure, never grant it.
//! - **Roles.** An actor list names roles. A subject holding several roles is refused when a deny
//!   names any one of them, which can over-refuse (a nurse-only deny also stops a nurse who is
//!   also a pharmacist) but never over-discloses.
//!
//! Not here: who may read or write consent (the policy table), storing it (`consents_store`), the
//! national data opt-out service itself (see [`Kind::NationalDataOptOut`]) and any bulk export.

// RCA-ENF-3: this module is converted, so the arithmetic lints are denied here; the rest of the crate follows.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::default_numeric_fallback,
    clippy::integer_division,
    clippy::modulo_arithmetic,
    clippy::as_conversions,
    clippy::string_slice
)]

use crate::policy::{self, Label, Purpose, Resource, Role};
use crate::site;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most provisions one consent may carry.
pub const MAX_PROVISIONS: usize = 50;

/// Whether a provision permits or denies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// The disclosure is permitted.
    Permit,
    /// The disclosure is refused.
    Deny,
}

/// The state of a consent record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// In force.
    Active,
    /// Withdrawn or expired. Kept for the history; ignored by [`decide`].
    Inactive,
    /// Recorded by mistake. Ignored by [`decide`].
    EnteredInError,
}

impl Status {
    /// Every status (the stored words are checked against the database `CHECK`, PR-3).
    pub const ALL: [Status; 3] = [Status::Active, Status::Inactive, Status::EnteredInError];

    /// The text stored in the `status` column.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Inactive => "inactive",
            Status::EnteredInError => "entered-in-error",
        }
    }
}

/// What kind of consent this is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The record's own provisions apply.
    #[default]
    General,
    /// The patient's choice to opt out of secondary use. The server supplies the provision (deny
    /// for the `research` purpose); a record of this kind carries none of its own.
    ///
    /// This records the choice **held by this service only**. The national data opt-out is a
    /// national service checked against the national health number; no such check is built.
    NationalDataOptOut,
}

/// What a refusal says about an emergency (DR-2). **Nothing decides on it yet**: break-the-glass never lifts a refusal
/// (OQ-PI8), whatever this says. A record from before it was asked reads as [`InEmergency::NotSaid`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InEmergency {
    /// The patient said it holds in an emergency too.
    Holds,
    /// The patient said it does not hold in an emergency.
    DoesNotHold,
    /// It was not said, or not asked.
    #[default]
    NotSaid,
}

/// Whether a refusal was made in private (DR-2): a person beside the patient may be the one it is against. A record from
/// before it was asked reads as [`InPrivate::NotSaid`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InPrivate {
    /// It was.
    Yes,
    /// It was not.
    No,
    /// It was not said, or not asked.
    #[default]
    NotSaid,
}

/// Whether the patient was told, when they refused, that the refusal closes looking and that staff who treat them can still
/// write (DR-13, OQ-DR14). Decides nothing. A record from before it was asked reads as [`WritingExplained::NotSaid`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WritingExplained {
    /// They were told.
    Yes,
    /// They were not, and so have still to be.
    No,
    /// It was not said.
    #[default]
    NotSaid,
}

/// A date range, both ends optional and inclusive, as `YYYY-MM-DD`: days in the time zone that the person who recorded
/// them gave (AD-9, decided by the maintainer 2026-12-23).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    /// First day covered.
    #[serde(default)]
    pub start: Option<String>,
    /// Last day covered.
    #[serde(default)]
    pub end: Option<String>,
    /// The IANA name of the zone whose days they are, such as `Pacific/Auckland`. Given by the person who records the
    /// dates and never filled in for them: [`period_problems`] refuses dates in force without it. `None` with dates is a
    /// record from before it was asked, whose days are UTC's, as they were when it was recorded.
    #[serde(default)]
    pub time_zone: Option<String>,
}

impl Period {
    /// Whether it has a first or a last day. One with neither covers every moment, whatever its zone.
    #[must_use]
    pub fn dated(&self) -> bool {
        self.start.is_some() || self.end.is_some()
    }

    /// The name of the zone its days are in.
    #[must_use]
    pub fn zone_name(&self) -> &str {
        self.time_zone.as_deref().unwrap_or(site::DEFAULT_ZONE)
    }

    /// The Unix second at which its first day starts: `Some(None)` when it has no first day, `None` when the day or the
    /// zone cannot be read. Where the clocks skip midnight, the day starts at its first moment.
    #[must_use]
    pub fn starts_at(&self) -> Option<Option<i64>> {
        let Some(start) = &self.start else {
            return Some(None);
        };
        let first = day(start)?
            .to_zoned_datetime(site::named(self.zone_name())?)
            .ok()?;
        Some(Some(first.timestamp().as_second()))
    }
}

/// One permit or deny. An empty list means "any".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provision {
    /// Permit or deny.
    pub effect: Effect,
    /// Roles it applies to ([`Role::as_str`] values).
    #[serde(default)]
    pub actors: Vec<String>,
    /// Purposes of use it applies to ([`Purpose::code`] values).
    #[serde(default)]
    pub purposes: Vec<String>,
    /// Kinds of record it applies to ([`Resource::name`] values).
    #[serde(default)]
    pub resources: Vec<String>,
    /// Security labels it applies to ([`Label::code`] values).
    #[serde(default)]
    pub labels: Vec<String>,
    /// When it applies.
    #[serde(default)]
    pub period: Option<Period>,
}

/// A consent record: the body of one version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsentRecord {
    /// General, or the national data opt-out.
    #[serde(default)]
    pub kind: Kind,
    /// In force, withdrawn, or entered in error.
    pub status: Status,
    /// The provisions. Required for a general consent; none for an opt-out.
    #[serde(default)]
    pub provisions: Vec<Provision>,
    /// When the consent as a whole applies.
    #[serde(default)]
    pub period: Option<Period>,
    /// For a refusal: whether it holds in an emergency (DR-2). Decides nothing yet.
    #[serde(default)]
    pub in_emergency: InEmergency,
    /// For a refusal: whether it was made in private (DR-2). Decides nothing.
    #[serde(default)]
    pub in_private: InPrivate,
    /// For a refusal: whether the patient was told that staff can still write (DR-13). Decides nothing.
    #[serde(default)]
    pub writing_explained: WritingExplained,
}

/// The day a real `YYYY-MM-DD` date names, else `None`.
#[must_use]
pub fn day(date: &str) -> Option<jiff::civil::Date> {
    crate::dates::valid_birth_date(date)
        .then(|| date.parse().ok())
        .flatten()
}

/// Whether `now` (unix seconds) lies in the period: whether the day it is in the period's own zone is one of its days.
/// Days are compared, and not moments, so a day of 23 or 25 hours is the whole of that day. `None` if a date or the zone
/// cannot be read.
#[must_use]
pub fn in_period(period: Option<&Period>, now: i64) -> Option<bool> {
    let Some(p) = period.filter(|p| p.dated()) else {
        return Some(true);
    };
    let now = jiff::Timestamp::from_second(now).ok()?;
    let today = site::day_in(&site::named(p.zone_name())?, now);
    if let Some(start) = &p.start
        && today < day(start)?
    {
        return Some(false);
    }
    if let Some(end) = &p.end
        && today > day(end)?
    {
        return Some(false);
    }
    Some(true)
}

/// Every problem with the period of a record, or of its provision `provision`. `in_force` is whether the record is: dates
/// in force need the zone the person recording them means (AD-9). One that is not in force needs none, so that a record
/// from before the zone was asked can still be withdrawn or ended as it stands.
#[must_use]
pub fn period_problems(period: &Period, provision: Option<usize>, in_force: bool) -> Vec<String> {
    let mut problems = Vec::new();
    // Each sentence is written out whole for a record's own period: `messages.rs` translates it by its English.
    let mut say = |sentence: &str| {
        problems.push(match provision {
            None => sentence.to_string(),
            Some(n) => sentence.replacen("period", &format!("provision {n}"), 1),
        });
    };
    let read = |d: &Option<String>| d.as_deref().map(|d| (d.to_string(), day(d)));
    let (start, end) = (read(&period.start), read(&period.end));
    for (d, parsed) in start.iter().chain(end.iter()) {
        if parsed.is_none() {
            say(&format!("period: {d:?} is not a real YYYY-MM-DD date"));
        }
    }
    if let (Some((_, Some(a))), Some((_, Some(b)))) = (start, end)
        && a > b
    {
        say("period: the start is after the end");
    }
    match &period.time_zone {
        Some(name) if site::named(name).is_none() => say(&format!(
            "period: {name:?} is not an IANA time zone name (for example Europe/London)"
        )),
        None if in_force && period.dated() => {
            say(
                "period: say which time zone its days are in (time_zone, for example Europe/London)",
            );
        }
        _ => {}
    }
    problems
}

/// Every problem with a change of `before` into `record`, or none if it may be stored: those of [`validate`], except that a
/// change which only says whether the patient was told ([`WritingExplained`]) is not held to rules that came after the
/// record did. A refusal recorded with dates before the zone was asked can so be marked as explained, as it stands (RV-15).
#[must_use]
pub fn validate_change(record: &ConsentRecord, before: &ConsentRecord) -> Vec<String> {
    let only_told = ConsentRecord {
        writing_explained: before.writing_explained,
        ..record.clone()
    } == *before;
    if only_told {
        told_problem(record).into_iter().collect()
    } else {
        validate(record)
    }
}

/// Saying whether the patient was told is about a refusal.
fn told_problem(record: &ConsentRecord) -> Option<String> {
    (record.writing_explained != WritingExplained::NotSaid && refusals(record).is_none())
        .then(|| "writing_explained is for a consent that refuses something".to_string())
}

/// Every problem with a record, or none if it may be stored.
#[must_use]
pub fn validate(record: &ConsentRecord) -> Vec<String> {
    let mut problems = Vec::new();
    match record.kind {
        Kind::General if record.provisions.is_empty() => {
            problems.push("a consent needs at least one provision".to_string());
        }
        Kind::NationalDataOptOut if !record.provisions.is_empty() => {
            problems.push(
                "a national data opt-out carries no provisions of its own: the server supplies it"
                    .to_string(),
            );
        }
        _ => {}
    }
    // The two DR-2 answers are about a refusal: a record that refuses nothing says neither.
    if (record.in_emergency != InEmergency::NotSaid || record.in_private != InPrivate::NotSaid)
        && refusals(record).is_none()
    {
        problems.push(
            "in_emergency and in_private are for a consent that refuses something".to_string(),
        );
    }
    problems.extend(told_problem(record));
    if record.provisions.len() > MAX_PROVISIONS {
        problems.push(format!("at most {MAX_PROVISIONS} provisions"));
    }
    let in_force = record.status == Status::Active;
    if let Some(p) = &record.period {
        problems.extend(period_problems(p, None, in_force));
    }
    for (p, number) in record.provisions.iter().zip(1_usize..) {
        let at = format!("provision {number}");
        let unknown = |what: &str, values: &[String], known: &dyn Fn(&str) -> bool| {
            values
                .iter()
                .filter(|v| !known(v))
                .map(|v| format!("{at}: unknown {what} {v:?}"))
                .collect::<Vec<_>>()
        };
        problems.extend(unknown("actor", &p.actors, &|v| Role::parse(v).is_some()));
        problems.extend(unknown("purpose", &p.purposes, &|v| {
            Purpose::parse(v).is_some()
        }));
        problems.extend(unknown("resource", &p.resources, &|v| {
            Resource::parse(v).is_some()
        }));
        problems.extend(unknown("label", &p.labels, &|v| Label::parse(v).is_some()));
        if let Some(period) = &p.period {
            problems.extend(period_problems(period, Some(number), in_force));
        }
    }
    problems
}

/// The provisions that apply: the record's own, or the opt-out's fixed deny for research.
fn effective(record: &ConsentRecord) -> Vec<Provision> {
    match record.kind {
        Kind::General => record.provisions.clone(),
        Kind::NationalDataOptOut => vec![Provision {
            effect: Effect::Deny,
            actors: vec![],
            purposes: vec![Purpose::Research.code().to_string()],
            resources: vec![],
            labels: vec![],
            period: None,
        }],
    }
}

/// What a disclosure is, for matching against provisions.
#[derive(Debug, Clone)]
pub struct Context {
    /// The subject's roles.
    pub roles: BTreeSet<Role>,
    /// The declared purpose of use.
    pub purpose: Purpose,
    /// The kind of record.
    pub resource: Resource,
    /// The record's security labels.
    pub labels: BTreeSet<Label>,
    /// Now, in unix seconds.
    pub now: i64,
}

/// The reduced consent, and which consent records decided it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// What to give the policy engine.
    pub consent: policy::Consent,
    /// Ids of the consent records whose provisions produced a deny or a permit. Empty when
    /// nothing was recorded. Ids only: provisions are not copied into audit rows.
    pub decided_by: Vec<String>,
    /// The other patient records, merged into this one, whose consents are among `decided_by`
    /// (WL-2): a refusal made on a record that was later merged away still stands, and the audit
    /// says where it came from. Empty from [`decide`], which does not know the patients; the
    /// caller that looked the consents up fills it.
    pub from_merged: Vec<String>,
}

/// What of a consent follows the person when the record it is on is merged into another: its refusals, and no permission
/// (OQ-AG14, decided 2026-11-25). A person's refusal does not lapse because two records were joined; a permission is asked
/// for again on the record that stands, where it can be withdrawn. `None` when it refuses nothing.
#[must_use]
pub fn refusals(record: &ConsentRecord) -> Option<ConsentRecord> {
    let kept = ConsentRecord {
        provisions: record
            .provisions
            .iter()
            .filter(|p| p.effect == Effect::Deny)
            .cloned()
            .collect(),
        ..record.clone()
    };
    // An opt-out carries no provisions of its own, and is a refusal.
    effective(&kept)
        .iter()
        .any(|p| p.effect == Effect::Deny)
        .then_some(kept)
}

/// Whether two records say the same thing, whatever their status: withdrawing one would leave the other in force. The
/// order of the provisions, and of the words in a list, does not matter, nor does a word said twice.
#[must_use]
pub fn same(a: &ConsentRecord, b: &ConsentRecord) -> bool {
    fn words(all: &[String]) -> BTreeSet<&str> {
        all.iter().map(String::as_str).collect()
    }
    fn days(p: Option<&Period>) -> Option<(Option<&str>, Option<&str>, &str)> {
        p.filter(|p| p.dated())
            .map(|p| (p.start.as_deref(), p.end.as_deref(), p.zone_name()))
    }
    let says = |r: &'_ ConsentRecord| -> BTreeSet<String> {
        r.provisions
            .iter()
            .map(|p| {
                format!(
                    "{:?}",
                    (
                        p.effect,
                        words(&p.actors),
                        words(&p.purposes),
                        words(&p.resources),
                        words(&p.labels),
                        days(p.period.as_ref()),
                    )
                )
            })
            .collect()
    };
    a.kind == b.kind && days(a.period.as_ref()) == days(b.period.as_ref()) && says(a) == says(b)
}

/// Whether one provision matches the disclosure. `None` when the provision does not parse.
fn matches(p: &Provision, ctx: &Context) -> Option<bool> {
    if !in_period(p.period.as_ref(), ctx.now)? {
        return Some(false);
    }
    let actors = p
        .actors
        .iter()
        .map(|a| Role::parse(a))
        .collect::<Option<Vec<_>>>()?;
    let purposes = p
        .purposes
        .iter()
        .map(|a| Purpose::parse(a))
        .collect::<Option<Vec<_>>>()?;
    let resources = p
        .resources
        .iter()
        .map(|a| Resource::parse(a))
        .collect::<Option<Vec<_>>>()?;
    let labels = p
        .labels
        .iter()
        .map(|a| Label::parse(a))
        .collect::<Option<BTreeSet<_>>>()?;
    let actor_ok = actors.is_empty() || actors.iter().any(|a| ctx.roles.contains(a));
    let purpose_ok = purposes.is_empty() || purposes.contains(&ctx.purpose);
    let resource_ok = resources.is_empty() || resources.contains(&ctx.resource);
    let label_ok = match p.effect {
        // A deny reaches a record carrying any listed label, or every record if none is listed.
        Effect::Deny => labels.is_empty() || ctx.labels.iter().any(|l| labels.contains(l)),
        // A permit must name every label the record carries.
        Effect::Permit => ctx.labels.is_subset(&labels),
    };
    Some(actor_ok && purpose_ok && resource_ok && label_ok)
}

/// Reduce a patient's consent records to one value for this disclosure.
///
/// `records` are `(id, record)` pairs: the *current* version of each consent of the patient.
#[must_use]
pub fn decide<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a ConsentRecord)>,
    ctx: &Context,
) -> Verdict {
    let mut denied_by = Vec::new();
    let mut permitted_by = Vec::new();
    for (id, record) in records {
        if record.status != Status::Active {
            continue;
        }
        // A whole-record period that does not parse, or has not begun or has ended.
        match in_period(record.period.as_ref(), ctx.now) {
            Some(true) => {}
            Some(false) => continue,
            None => {
                denied_by.push(id.to_string());
                continue;
            }
        }
        for p in effective(record) {
            match matches(&p, ctx) {
                Some(false) => {}
                Some(true) if p.effect == Effect::Deny => denied_by.push(id.to_string()),
                Some(true) => permitted_by.push(id.to_string()),
                // Unreadable: withhold.
                None => denied_by.push(id.to_string()),
            }
        }
    }
    let (consent, mut decided_by) = if !denied_by.is_empty() {
        (policy::Consent::Deny, denied_by)
    } else if !permitted_by.is_empty() {
        (policy::Consent::Permit, permitted_by)
    } else {
        (policy::Consent::NotRecorded, Vec::new())
    };
    decided_by.sort();
    decided_by.dedup();
    Verdict {
        consent,
        decided_by,
        from_merged: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_790_000_000; // 2026-09-21

    fn ctx() -> Context {
        Context {
            roles: BTreeSet::from([Role::Clinician]),
            purpose: Purpose::Treatment,
            resource: Resource::PatientIdentity,
            labels: BTreeSet::new(),
            now: NOW,
        }
    }

    fn provision(effect: Effect) -> Provision {
        Provision {
            effect,
            actors: vec![],
            purposes: vec![],
            resources: vec![],
            labels: vec![],
            period: None,
        }
    }

    fn record(provisions: Vec<Provision>) -> ConsentRecord {
        ConsentRecord {
            kind: Kind::General,
            status: Status::Active,
            provisions,
            period: None,
            in_emergency: InEmergency::NotSaid,
            in_private: InPrivate::NotSaid,
            writing_explained: WritingExplained::NotSaid,
        }
    }

    #[test]
    fn a_refusal_says_whether_it_holds_in_an_emergency_and_an_old_one_reads_as_not_said() {
        // A body stored before DR-2 has neither field.
        let old: ConsentRecord = serde_json::from_value(serde_json::json!({
            "status": "active", "provisions": [{ "effect": "deny" }]
        }))
        .unwrap();
        assert_eq!(old.in_emergency, InEmergency::NotSaid);
        assert_eq!(old.in_private, InPrivate::NotSaid);
        let said = serde_json::to_value(&old).unwrap();
        assert_eq!(said["in_emergency"], "not-said");
        assert_eq!(said["in_private"], "not-said");

        let deny = Provision {
            effect: Effect::Deny,
            actors: vec![],
            purposes: vec![],
            resources: vec![],
            labels: vec![],
            period: None,
        };
        let refusal = ConsentRecord {
            in_emergency: InEmergency::Holds,
            in_private: InPrivate::Yes,
            writing_explained: WritingExplained::NotSaid,
            ..record(vec![deny.clone()])
        };
        assert!(validate(&refusal).is_empty());
        // Two that differ only in these are the same refusal: one recorded twice.
        assert!(same(&refusal, &record(vec![deny.clone()])));
        // A merge carries them with the refusal.
        assert_eq!(refusals(&refusal).unwrap().in_emergency, InEmergency::Holds);
        // A permit refuses nothing, so it says neither.
        let permit = ConsentRecord {
            in_emergency: InEmergency::DoesNotHold,
            ..record(vec![Provision {
                effect: Effect::Permit,
                ..deny
            }])
        };
        assert_eq!(validate(&permit).len(), 1);
        // Nothing decides on it: the verdict is the same either way.
        let mut ctx = ctx();
        ctx.purpose = Purpose::Emergency;
        assert_eq!(
            verdict(std::slice::from_ref(&refusal), &ctx),
            verdict(
                &[record(vec![Provision {
                    effect: Effect::Deny,
                    actors: vec![],
                    purposes: vec![],
                    resources: vec![],
                    labels: vec![],
                    period: None
                }])],
                &ctx
            )
        );
    }

    fn verdict(records: &[ConsentRecord], ctx: &Context) -> policy::Consent {
        let ids: Vec<String> = (0..records.len()).map(|i| format!("c{i}")).collect();
        decide(ids.iter().map(String::as_str).zip(records), ctx).consent
    }

    #[test]
    fn only_refusals_follow_a_merge() {
        let mixed = record(vec![
            provision(Effect::Permit),
            provision(Effect::Deny),
            provision(Effect::Permit),
        ]);
        let kept = refusals(&mixed).unwrap();
        assert_eq!(kept.provisions, [provision(Effect::Deny)]);
        assert_eq!((kept.kind, kept.status), (mixed.kind, mixed.status));
        assert_eq!(verdict(&[kept], &ctx()), policy::Consent::Deny);
        assert_eq!(refusals(&record(vec![provision(Effect::Permit)])), None);
        let opt_out = ConsentRecord {
            kind: Kind::NationalDataOptOut,
            ..record(vec![])
        };
        assert_eq!(refusals(&opt_out), Some(opt_out.clone()));
        // A refusal that cannot be read still withholds.
        let unreadable = record(vec![Provision {
            actors: vec!["no-such-role".into()],
            ..provision(Effect::Deny)
        }]);
        assert_eq!(
            verdict(&[refusals(&unreadable).unwrap()], &ctx()),
            policy::Consent::Deny
        );
    }

    #[test]
    fn the_same_consent_is_the_same_however_it_is_written() {
        let listed = |actors: &[&str]| Provision {
            actors: actors.iter().map(|a| (*a).to_string()).collect(),
            ..provision(Effect::Permit)
        };
        let a = record(vec![
            listed(&["nurse", "clinician"]),
            provision(Effect::Deny),
        ]);
        let b = record(vec![
            provision(Effect::Deny),
            listed(&["clinician", "nurse", "nurse"]),
        ]);
        assert!(same(&a, &b));
        let withdrawn = ConsentRecord {
            status: Status::Inactive,
            ..b.clone()
        };
        assert!(same(&a, &withdrawn), "the status is not what it says");
        // An empty period is no period.
        let dated = |period| ConsentRecord {
            period,
            ..a.clone()
        };
        assert!(same(&a, &dated(Some(Period::default()))));
        for other in [
            dated(Some(Period {
                start: None,
                end: Some("2026-12-01".into()),
                time_zone: None,
            })),
            record(vec![listed(&["nurse"]), provision(Effect::Deny)]),
            record(vec![listed(&["nurse", "clinician"])]),
            ConsentRecord {
                kind: Kind::NationalDataOptOut,
                ..a.clone()
            },
        ] {
            assert!(!same(&a, &other), "{other:?}");
        }
        // A list moved from one field to another is another provision.
        let purposes = Provision {
            purposes: vec!["nurse".into()],
            ..provision(Effect::Permit)
        };
        assert!(!same(
            &record(vec![listed(&["nurse"])]),
            &record(vec![purposes])
        ));
    }

    /// 00:00 UTC on a day, in unix seconds.
    fn utc(day: &str) -> i64 {
        let period = Period {
            start: Some(day.into()),
            ..Period::default()
        };
        period.starts_at().unwrap().unwrap()
    }

    /// A moment, in unix seconds.
    fn moment(at: &str) -> i64 {
        at.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    fn days_in(zone: Option<&str>, start: Option<&str>, end: Option<&str>) -> Period {
        Period {
            start: start.map(String::from),
            end: end.map(String::from),
            time_zone: zone.map(String::from),
        }
    }

    /// AD-9: in Auckland a refusal that starts today is in force from midnight there, not from 13:00.
    #[test]
    fn a_day_is_the_day_in_the_zone_the_person_recording_it_gave() {
        let day = Some("2026-12-23");
        let refusal = days_in(Some("Pacific/Auckland"), day, day);
        for (at, within) in [
            ("2026-12-22T10:59:59Z", false),
            ("2026-12-22T11:00:00Z", true),
            ("2026-12-23T10:59:59Z", true),
            ("2026-12-23T11:00:00Z", false),
        ] {
            assert_eq!(in_period(Some(&refusal), moment(at)), Some(within), "{at}");
        }
        // The same days elsewhere are other moments; and recorded before a zone was asked for, they are UTC's.
        let start = |zone| days_in(zone, day, None).starts_at().unwrap().unwrap();
        assert_eq!(
            start(Some("America/New_York")),
            moment("2026-12-23T05:00:00Z")
        );
        assert_eq!(start(None), moment("2026-12-23T00:00:00Z"));
        assert_eq!(days_in(None, day, None).zone_name(), "UTC");
        assert_eq!(
            days_in(Some("Pacific/Auckland"), None, day).starts_at(),
            Some(None)
        );
    }

    #[test]
    fn a_day_of_23_or_25_hours_is_the_whole_of_that_day() {
        for (zone, day, first, last) in [
            (
                "Europe/London",
                "2026-03-29",
                "2026-03-29T00:00:00Z",
                "2026-03-29T22:59:59Z",
            ),
            (
                "Europe/London",
                "2026-10-25",
                "2026-10-24T23:00:00Z",
                "2026-10-25T23:59:59Z",
            ),
            // Midnight itself is skipped: the day starts at 01:00.
            (
                "Africa/Cairo",
                "2026-04-24",
                "2026-04-23T22:00:00Z",
                "2026-04-24T20:59:59Z",
            ),
        ] {
            let p = days_in(Some(zone), Some(day), Some(day));
            assert_eq!(p.starts_at(), Some(Some(moment(first))), "{zone} {day}");
            for (at, within) in [
                (moment(first) - 1, false),
                (moment(first), true),
                (moment(last), true),
                (moment(last) + 1, false),
            ] {
                assert_eq!(in_period(Some(&p), at), Some(within), "{zone} {day} {at}");
            }
        }
    }

    #[test]
    fn dates_in_force_need_a_zone_and_nobody_fills_it_in() {
        let with = |status, period| ConsentRecord {
            status,
            period: Some(period),
            ..record(vec![provision(Effect::Deny)])
        };
        let day = Some("2026-12-23");
        for (start, end) in [(day, None), (None, day), (day, day)] {
            let problems = validate(&with(Status::Active, days_in(None, start, end)));
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].contains("which time zone"), "{problems:?}");
            // One recorded before it was asked can still be withdrawn as it stands.
            for over in [Status::Inactive, Status::EnteredInError] {
                assert!(validate(&with(over, days_in(None, start, end))).is_empty());
            }
        }
        assert!(
            validate(&with(
                Status::Active,
                days_in(Some("Pacific/Auckland"), day, None)
            ))
            .is_empty()
        );
        assert!(validate(&with(Status::Active, Period::default())).is_empty());
        // That the patient was told can be added to one from before (RV-15), and nothing else changed with it.
        let old = with(Status::Active, days_in(None, day, None));
        let mut told = old.clone();
        told.writing_explained = WritingExplained::Yes;
        assert!(validate_change(&told, &old).is_empty());
        told.provisions[0].actors = vec!["nurse".into()];
        assert_eq!(validate_change(&told, &old).len(), 1);
        let permit = record(vec![provision(Effect::Permit)]);
        let mut said = permit.clone();
        said.writing_explained = WritingExplained::Yes;
        assert_eq!(validate_change(&said, &permit).len(), 1);
        // The provision's own dates are held to it too.
        let mut p = provision(Effect::Deny);
        p.period = Some(days_in(None, day, None));
        assert!(validate(&record(vec![p]))[0].starts_with("provision 1: say which"));
        for bad in ["", "NZDT", "+13:00", "pacific/auckland", "Mars/Olympus"] {
            let period = days_in(Some(bad), day, None);
            assert_eq!(
                in_period(Some(&period), NOW),
                None,
                "{bad}: unreadable, so it withholds"
            );
            assert_eq!(period.starts_at(), None);
            let problems = validate(&with(Status::Active, period));
            assert!(
                problems.len() == 1 && problems[0].contains("not an IANA"),
                "{problems:?}"
            );
        }
    }

    #[test]
    fn the_same_days_in_another_zone_are_another_consent() {
        let dated = |zone| ConsentRecord {
            period: Some(days_in(zone, Some("2026-12-23"), None)),
            ..record(vec![provision(Effect::Deny)])
        };
        assert!(!same(
            &dated(Some("Pacific/Auckland")),
            &dated(Some("Europe/London"))
        ));
        assert!(same(&dated(None), &dated(Some("UTC"))));
        // With no days, a zone says nothing.
        let undated = ConsentRecord {
            period: Some(days_in(Some("Europe/London"), None, None)),
            ..record(vec![provision(Effect::Deny)])
        };
        assert!(same(&undated, &record(vec![provision(Effect::Deny)])));
    }

    #[test]
    fn dates_convert_to_unix_seconds() {
        assert_eq!(utc("1970-01-01"), 0);
        assert_eq!(utc("1970-01-02"), 86_400);
        assert_eq!(utc("2000-03-01"), 951_868_800);
        assert_eq!(utc("2024-02-29"), 1_709_164_800);
        assert_eq!(utc("1969-12-31"), -86_400);
        // The limits of the calendar the record accepts: the last day is a day, though its end is no moment.
        let last = days_in(Some("Europe/London"), None, Some("9999-12-31"));
        assert!(day("9999-12-31").is_some());
        assert_eq!(in_period(Some(&last), NOW), Some(true));
        for bad in [
            "2023-02-29",
            "2026-13-01",
            "2026-1-1",
            "2026-05",
            "2026",
            "x",
            "",
        ] {
            assert_eq!(day(bad), None, "{bad}");
        }
    }

    #[test]
    fn nothing_recorded_means_not_recorded() {
        assert_eq!(verdict(&[], &ctx()), policy::Consent::NotRecorded);
        // A provision that does not match is nothing either.
        let mut p = provision(Effect::Deny);
        p.purposes = vec!["research".into()];
        assert_eq!(
            verdict(&[record(vec![p])], &ctx()),
            policy::Consent::NotRecorded
        );
    }

    #[test]
    fn a_deny_with_no_conditions_refuses_everyone() {
        let r = record(vec![provision(Effect::Deny)]);
        assert_eq!(verdict(&[r], &ctx()), policy::Consent::Deny);
    }

    #[test]
    fn a_deny_is_scoped_by_actor_purpose_and_resource() {
        let mut p = provision(Effect::Deny);
        p.actors = vec!["nurse".into()];
        p.purposes = vec!["treatment".into()];
        p.resources = vec!["PatientIdentity".into()];
        let r = vec![record(vec![p])];
        // A clinician is not the named actor.
        assert_eq!(verdict(&r, &ctx()), policy::Consent::NotRecorded);
        let mut nurse = ctx();
        nurse.roles = BTreeSet::from([Role::Nurse]);
        assert_eq!(verdict(&r, &nurse), policy::Consent::Deny);
        nurse.purpose = Purpose::Operations;
        assert_eq!(verdict(&r, &nurse), policy::Consent::NotRecorded);
        nurse.purpose = Purpose::Treatment;
        nurse.resource = Resource::Condition;
        assert_eq!(verdict(&r, &nurse), policy::Consent::NotRecorded);
    }

    #[test]
    fn a_deny_for_one_role_also_stops_a_subject_who_holds_it_among_others() {
        let mut p = provision(Effect::Deny);
        p.actors = vec!["nurse".into()];
        let mut both = ctx();
        both.roles = BTreeSet::from([Role::Nurse, Role::Pharmacist]);
        assert_eq!(verdict(&[record(vec![p])], &both), policy::Consent::Deny);
    }

    #[test]
    fn deny_beats_permit_in_any_order_and_across_records() {
        let permit = record(vec![provision(Effect::Permit)]);
        let deny = record(vec![provision(Effect::Deny)]);
        assert_eq!(
            verdict(&[permit.clone(), deny.clone()], &ctx()),
            policy::Consent::Deny
        );
        assert_eq!(
            verdict(&[deny, permit.clone()], &ctx()),
            policy::Consent::Deny
        );
        assert_eq!(verdict(&[permit], &ctx()), policy::Consent::Permit);
    }

    #[test]
    fn a_general_permit_does_not_cover_a_labelled_record_but_a_named_one_does() {
        let mut sud = ctx();
        sud.labels = BTreeSet::from([Label::SubstanceUse]);
        let general = record(vec![provision(Effect::Permit)]);
        assert_eq!(verdict(&[general], &sud), policy::Consent::NotRecorded);

        let mut named = provision(Effect::Permit);
        named.labels = vec!["SUD".into()];
        let named = record(vec![named]);
        assert_eq!(
            verdict(std::slice::from_ref(&named), &sud),
            policy::Consent::Permit
        );
        // Named for SUD, but the record also carries HIV: not covered.
        sud.labels.insert(Label::Hiv);
        assert_eq!(
            verdict(std::slice::from_ref(&named), &sud),
            policy::Consent::NotRecorded
        );
        // A permit that names labels still covers an unlabelled record.
        assert_eq!(verdict(&[named], &ctx()), policy::Consent::Permit);
    }

    #[test]
    fn a_labelled_deny_reaches_a_record_with_any_of_those_labels() {
        let mut d = provision(Effect::Deny);
        d.labels = vec!["HIV".into(), "PSY".into()];
        let r = vec![record(vec![d])];
        assert_eq!(verdict(&r, &ctx()), policy::Consent::NotRecorded);
        let mut c = ctx();
        c.labels = BTreeSet::from([Label::Psychiatry, Label::SubstanceAbuse]);
        assert_eq!(verdict(&r, &c), policy::Consent::Deny);
        c.labels = BTreeSet::from([Label::SubstanceAbuse]);
        assert_eq!(verdict(&r, &c), policy::Consent::NotRecorded);
    }

    #[test]
    fn only_active_records_count() {
        for status in [Status::Inactive, Status::EnteredInError] {
            let mut r = record(vec![provision(Effect::Deny)]);
            r.status = status;
            assert_eq!(
                verdict(&[r], &ctx()),
                policy::Consent::NotRecorded,
                "{status:?}"
            );
        }
    }

    #[test]
    fn periods_are_inclusive_of_both_days() {
        let mut p = provision(Effect::Deny);
        p.period = Some(Period {
            start: Some("2026-09-21".into()),
            end: Some("2026-09-22".into()),
            time_zone: None,
        });
        let r = vec![record(vec![p])];
        let at = |now| Context { now, ..ctx() };
        assert_eq!(
            verdict(&r, &at(utc("2026-09-21") - 1)),
            policy::Consent::NotRecorded
        );
        assert_eq!(verdict(&r, &at(utc("2026-09-21"))), policy::Consent::Deny);
        assert_eq!(
            verdict(&r, &at(utc("2026-09-22") + 86_399)),
            policy::Consent::Deny
        );
        assert_eq!(
            verdict(&r, &at(utc("2026-09-23"))),
            policy::Consent::NotRecorded
        );

        // The same bounds on the whole record.
        let mut whole = record(vec![provision(Effect::Deny)]);
        whole.period = Some(Period {
            start: None,
            end: Some("2026-09-20".into()),
            time_zone: None,
        });
        assert_eq!(
            verdict(&[whole], &at(utc("2026-09-21"))),
            policy::Consent::NotRecorded
        );
    }

    #[test]
    fn something_unreadable_withholds() {
        let mut p = provision(Effect::Permit);
        p.actors = vec!["wizard".into()];
        assert_eq!(verdict(&[record(vec![p])], &ctx()), policy::Consent::Deny);
        let mut p = provision(Effect::Permit);
        p.period = Some(Period {
            start: Some("not-a-date".into()),
            end: None,
            time_zone: None,
        });
        assert_eq!(verdict(&[record(vec![p])], &ctx()), policy::Consent::Deny);
        let mut whole = record(vec![provision(Effect::Permit)]);
        whole.period = Some(Period {
            start: None,
            end: Some("2026-02-30".into()),
            time_zone: None,
        });
        assert_eq!(verdict(&[whole], &ctx()), policy::Consent::Deny);
    }

    #[test]
    fn the_opt_out_refuses_research_and_nothing_else() {
        let optout = ConsentRecord {
            kind: Kind::NationalDataOptOut,
            status: Status::Active,
            provisions: vec![],
            period: None,
            in_emergency: InEmergency::NotSaid,
            in_private: InPrivate::NotSaid,
            writing_explained: WritingExplained::NotSaid,
        };
        let mut research = ctx();
        research.purpose = Purpose::Research;
        assert_eq!(
            verdict(std::slice::from_ref(&optout), &research),
            policy::Consent::Deny
        );
        assert_eq!(
            verdict(std::slice::from_ref(&optout), &ctx()),
            policy::Consent::NotRecorded
        );
        // Withdrawn, it no longer refuses.
        let mut withdrawn = optout;
        withdrawn.status = Status::Inactive;
        assert_eq!(
            verdict(&[withdrawn], &research),
            policy::Consent::NotRecorded
        );
    }

    #[test]
    fn the_verdict_names_the_deciding_records_once_each() {
        let deny = record(vec![provision(Effect::Deny), provision(Effect::Deny)]);
        let permit = record(vec![provision(Effect::Permit)]);
        let v = decide([("b", &deny), ("a", &permit)], &ctx());
        assert_eq!(v.consent, policy::Consent::Deny);
        assert_eq!(v.decided_by, vec!["b".to_string()]);
        let v = decide([("a", &permit)], &ctx());
        assert_eq!(v.decided_by, vec!["a".to_string()]);
        assert!(decide([], &ctx()).decided_by.is_empty());
    }

    #[test]
    fn validation_reports_every_problem() {
        assert!(validate(&record(vec![provision(Effect::Deny)])).is_empty());
        assert_eq!(
            validate(&record(vec![])),
            ["a consent needs at least one provision"]
        );

        let mut bad = provision(Effect::Permit);
        bad.actors = vec!["wizard".into()];
        bad.purposes = vec!["fun".into()];
        bad.resources = vec!["Spleen".into()];
        bad.labels = vec!["XYZ".into()];
        bad.period = Some(Period {
            start: Some("2026-10-02".into()),
            end: Some("2026-10-01".into()),
            time_zone: Some("Europe/London".into()),
        });
        let problems = validate(&record(vec![bad]));
        assert_eq!(problems.len(), 5, "{problems:?}");

        let mut dated = record(vec![provision(Effect::Deny)]);
        dated.period = Some(Period {
            start: Some("2026-02-30".into()),
            end: None,
            time_zone: Some("Europe/London".into()),
        });
        assert_eq!(validate(&dated).len(), 1);

        let many = record(vec![provision(Effect::Deny); MAX_PROVISIONS + 1]);
        assert_eq!(validate(&many).len(), 1);
        // The limit itself is allowed, and so is a period of one day.
        assert!(validate(&record(vec![provision(Effect::Deny); MAX_PROVISIONS])).is_empty());
        let one_day = ConsentRecord {
            period: Some(Period {
                start: Some("2026-01-01".into()),
                end: Some("2026-01-01".into()),
                time_zone: Some("Europe/London".into()),
            }),
            ..record(vec![provision(Effect::Deny)])
        };
        assert!(validate(&one_day).is_empty());
    }

    #[test]
    fn an_opt_out_must_not_bring_its_own_provisions() {
        let mut r = record(vec![]);
        r.kind = Kind::NationalDataOptOut;
        assert!(validate(&r).is_empty());
        r.provisions = vec![provision(Effect::Permit)];
        assert_eq!(validate(&r).len(), 1);
    }

    #[test]
    fn the_json_shape_round_trips_and_defaults_are_empty() {
        let r: ConsentRecord = serde_json::from_str(
            r#"{"status":"active","provisions":[{"effect":"deny","purposes":["research"]}]}"#,
        )
        .unwrap();
        assert_eq!(r.kind, Kind::General);
        assert_eq!(r.provisions[0].actors, Vec::<String>::new());
        let back: ConsentRecord =
            serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        assert!(
            serde_json::from_str::<ConsentRecord>(
                r#"{"status":"active","provisions":[{"effect":"maybe"}]}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<ConsentRecord>(r#"{"status":"paused"}"#).is_err());
        assert_eq!(
            serde_json::to_value(Status::EnteredInError).unwrap(),
            "entered-in-error"
        );
        assert_eq!(Status::EnteredInError.as_str(), "entered-in-error");
    }

    /// The engine, given this module's verdict: a deny stops a clinician; a general permit does
    /// not unmask substance-use content, a named one does.
    #[test]
    fn the_verdict_drives_the_policy_engine() {
        let request = |consent, labels: &[Label]| policy::Request {
            subject: policy::Subject {
                roles: BTreeSet::from([Role::Clinician]),
                ..policy::Subject::default()
            },
            resource: Resource::Condition,
            action: policy::Action::Read,
            labels: labels.iter().copied().collect(),
            relationship: policy::Relationship::CareTeam,
            purpose: Purpose::Treatment,
            consent,
            break_glass: None,
            now: NOW,
        };
        let c = Context {
            resource: Resource::Condition,
            ..ctx()
        };
        let deny = record(vec![provision(Effect::Deny)]);
        let v = verdict(&[deny], &c);
        assert!(matches!(
            policy::evaluate(&request(v, &[])),
            policy::Decision::Deny {
                reason: policy::DenyReason::ConsentDenied,
                ..
            }
        ));

        let mut sud_ctx = c.clone();
        sud_ctx.labels = BTreeSet::from([Label::SubstanceUse]);
        let masked = |d: policy::Decision| match d {
            policy::Decision::Allow(o) => o.iter().any(
                |o| matches!(o, policy::Obligation::Mask(l) if l.contains(&Label::SubstanceUse)),
            ),
            policy::Decision::Deny { .. } => panic!("expected an allow"),
        };
        let general = verdict(&[record(vec![provision(Effect::Permit)])], &sud_ctx);
        assert!(masked(policy::evaluate(&request(
            general,
            &[Label::SubstanceUse]
        ))));
        let mut named = provision(Effect::Permit);
        named.labels = vec!["SUD".into()];
        let named = verdict(&[record(vec![named])], &sud_ctx);
        assert!(!masked(policy::evaluate(&request(
            named,
            &[Label::SubstanceUse]
        ))));
        assert_eq!(Status::Active.as_str(), "active");
        assert_eq!(Status::Inactive.as_str(), "inactive");
    }
}

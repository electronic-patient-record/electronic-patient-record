//! Applying an HL7 v2 ADT message to the patient record (task OR-3): the part of the MLLP listener
//! that decides what a message *does*.
//!
//! `interop::hl7_adt` reads the message into an identity record; this module matches it to a
//! patient, applies it, audits it and answers. The rules lean toward doing nothing and saying why,
//! because the feed has no human watching it:
//!
//! - The sender is not trusted to name itself: the audit agent is configured, and the peer address
//!   is recorded. The integrator role's permission to create and update identity is checked through
//!   the policy engine like any other caller's.
//! - A message is matched on every identifier it carries (the sender's own numbers, `urn:hl7v2:…`, and
//!   a valid national health number). One patient holding any of them is an update; none is a new patient; more than
//!   one, whichever number finds which and in whatever order they are sent, is refused (AC-1).
//! - A new patient that the matcher thinks may already exist is **refused**, not created: a duplicate
//!   made by a machine at 3 a.m. is worse than a message that waits.
//! - An update never blanks a field the message does not carry, and it never changes a birth date or
//!   an national health number: those corrections are made by a person, in the UI, with a reason.
//! - A death on a message (BV-2) is a report: it is stored as an assertion from this feed, it holds
//!   contact at once, and the message is answered `AA`. It never touches the identity record, and only
//!   a person can confirm or withdraw it. A repeat of what the feed already said adds nothing, because
//!   a source that sets PID-29 sends it on every later message. A repeat of a report a person withdrew
//!   as an error is refused, so that neither the error nor a real death passes unseen. A message about
//!   nobody on record is refused rather than creating a patient in order to report them dead.
//! - The change and its audit row are one transaction; the audit row holds the event, the control id
//!   and what happened, never the message.
//!
//! - A refusal kept in the work queue (`feed_queue`) is answered `AR` by default (IH-1): a person will deal with it, so
//!   the sender should not send it again. `AE` is kept for what a resend can fix (the database unavailable, the
//!   refusal not stored). A resend of a message already waiting adds no row and gets the same answer.
//!   `EPR_MLLP_KEPT_ANSWER=AE` answers kept refusals `AE` instead, for a sender that needs it (OQ-IH1).
//!
//! Not built: `A40` merges, `PV1`, `ORU`/`SIU`. (TLS is the listener's: [`crate::mllp`].)

use crate::audit::{self, Action, Event};
use crate::controllers::patients::likely_duplicates;
use crate::death::{self, Actor, Assertion, Occurred, Source, Status};
use crate::death_store;
use crate::feed_queue;
use crate::interop::hl7_adt::{self, Inbound, Rejection};
use crate::patients_store::{self as store, StoreError};
use crate::policy::{self, Consent, Purpose, Relationship, Resource, Role, Subject};
use electronic_patient_record_matcher::{
    AdministrativeSex, HumanName, Identifier, MatchConfig, NATIONAL_NUMBER_SYSTEM, Patient,
};
use sqlx::PgPool;

/// Who the feed is, for the audit trail and the policy check. The sender's own claim (MSH-3, MSH-4)
/// is never used for either.
#[derive(Debug, Clone)]
pub struct FeedIdentity {
    /// The audit agent, e.g. `mllp:adt-feed`.
    pub agent: String,
    /// The peer's address, recorded on every row.
    pub peer: Option<String>,
    /// The name the sender's TLS client certificate was checked for (`EPR_MLLP_TLS_CLIENT_NAMES`), recorded on every
    /// audit row as `peer_certificate`; `None` without TLS client names.
    pub peer_certificate: Option<String>,
    /// How a refusal kept in the work queue is answered.
    pub kept_answer: KeptAnswer,
    /// The processing id (MSH-11) this deployment takes, `P`, `T` or `D`; any other is refused and kept (IH-2). `None`
    /// takes any, as before.
    pub processing_id: Option<char>,
    /// What this feed's sender may send (IH-6); empty lists take anything.
    pub rules: SenderRules,
}

impl FeedIdentity {
    /// An audit row's detail with `peer_certificate` added when the sender's certificate was checked for a name.
    fn detail(&self, mut detail: serde_json::Value) -> serde_json::Value {
        if let (Some(name), Some(map)) = (&self.peer_certificate, detail.as_object_mut()) {
            map.insert("peer_certificate".into(), name.clone().into());
        }
        detail
    }
}

/// What a feed's sender may send (IH-6), from the listener's settings. An empty list takes anything, as before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SenderRules {
    /// Sending applications, each `APP` (MSH-3) or `APP^FACILITY` (MSH-3 and MSH-4), first components only.
    pub applications: Vec<String>,
    /// HL7 versions (MSH-12), such as `2.5` or `2.5.1`.
    pub versions: Vec<String>,
    /// Trigger events (MSH-9.2), a subset of [`hl7_adt::HANDLED_EVENTS`].
    pub events: Vec<String>,
}

/// Why a message from an application this feed does not take is refused (IH-6). Like every reason, it quotes nothing.
pub const WRONG_APPLICATION: &str = "MSH-3 and MSH-4 (sending application and facility) are not ones this feed takes: a person must check where this message came from";
/// Why a message of another HL7 version is refused (IH-6).
pub const WRONG_VERSION: &str = "MSH-12 (HL7 version) is not one this feed takes";
/// Why a trigger event this feed does not take is refused (IH-6).
pub const WRONG_EVENT: &str = "this trigger event is not one this feed takes";

/// Field `n` of the MSH segment (MSH-1 is the separator), first component only, read without a full parse.
fn msh_first_component(text: &str, n: usize) -> Option<String> {
    let msh = text.split(['\r', '\n']).find(|l| l.starts_with("MSH"))?;
    let sep = msh.chars().nth(3)?;
    let component = msh.chars().nth(4).unwrap_or('^');
    let field = msh.split(sep).nth(n.checked_sub(1)?)?;
    Some(
        field
            .split(component)
            .next()
            .unwrap_or("") // `split` always yields a first piece
            .to_string(),
    )
}

impl SenderRules {
    /// The first rule `text` breaks, if any.
    fn broken_by(&self, text: &str) -> Option<&'static str> {
        // A field the message lacks is empty here, and an empty field agrees with no rule.
        let app = msh_first_component(text, 3);
        let app = app.as_deref().unwrap_or("");
        let facility = msh_first_component(text, 4);
        let facility = facility.as_deref().unwrap_or("");
        if !self.applications.is_empty()
            && !self.applications.iter().any(|a| match a.split_once('^') {
                Some((x, f)) => x == app && f == facility,
                None => *a == app,
            })
        {
            return Some(WRONG_APPLICATION);
        }
        let version = msh_first_component(text, 12);
        let version = version.as_deref().unwrap_or("");
        if !self.versions.is_empty() && !self.versions.iter().any(|v| v == version) {
            return Some(WRONG_VERSION);
        }
        if !self.events.is_empty() {
            let msh9 = text
                .split(['\r', '\n'])
                .find(|l| l.starts_with("MSH"))
                .and_then(|m| m.chars().nth(3).and_then(|sep| m.split(sep).nth(8)))
                .unwrap_or("");
            let event = msh9.split('^').nth(1).unwrap_or("");
            if !self.events.iter().any(|e| e == event) {
                return Some(WRONG_EVENT);
            }
        }
        None
    }
}

/// Why a message for another kind of deployment is refused (IH-2): a test message is never applied to a live record, nor
/// a live one to a test system.
pub const WRONG_PROCESSING_ID: &str = "MSH-11 (processing id) is not the one this deployment takes: a person must check where this message was meant to go";

/// MSH-11's first character, read without a full parse, as [`message_ids`] reads MSH-9 and MSH-10.
fn processing_id_of(text: &str) -> Option<char> {
    let msh = text.split(['\r', '\n']).find(|l| l.starts_with("MSH"))?;
    let sep = msh.chars().nth(3)?;
    msh.split(sep).nth(10)?.chars().next()
}

/// How a refusal that was kept in the work queue is answered (IH-1, `EPR_MLLP_KEPT_ANSWER`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeptAnswer {
    /// `AR`: kept for a person, do not send it again (the default).
    #[default]
    Reject,
    /// `AE`: for a sender that must be told `AE` for a refused message.
    Error,
}

/// The words `MSA-3` starts with when a refusal was kept for a person.
pub const KEPT_NOTE: &str = "kept for review by a person; do not resend";

/// The fingerprint domain for a sender's control id ([`control_digest`]).
pub const CONTROL_ID_DOMAIN: &str = "feed-control-id";

/// A sender's control id (MSH-10) as it is kept anywhere but the stored message text: a keyed fingerprint of the
/// agent and the id (IH-3). Some senders build MSH-10 from a patient's number, so the plain value goes in no audit
/// row, queue column, version reason or log line. The same sender and id give the same fingerprint, so a resend still
/// matches. An id that could not be read (`?`) stays `?`.
#[must_use]
pub fn control_digest(agent: &str, control_id: &str) -> String {
    if control_id == "?" {
        return control_id.to_string();
    }
    audit::chain().fingerprint(CONTROL_ID_DOMAIN, &format!("{agent}\0{control_id}"))
}

/// What a message did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// A new patient was created.
    Created {
        /// Its id.
        id: String,
    },
    /// An existing patient was changed (a new version).
    Updated {
        /// Its id.
        id: String,
        /// The new version.
        version: i32,
    },
    /// The message matched a patient and held nothing new.
    Unchanged {
        /// Its id.
        id: String,
    },
}

/// Why a message was not applied. Always acknowledged `AE` (the sender fixes it or a person does),
/// except [`Refusal::Unsupported`], which is `AR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The message type is not handled, or the text is not HL7.
    Unsupported(String),
    /// The message is unacceptable or conflicts with the record; the reasons.
    Conflict(Vec<String>),
    /// A transient failure; the sender should retry.
    Temporary(String),
}

/// The identifier systems that carry a sender's own numbers.
fn is_local(i: &Identifier) -> bool {
    i.system.starts_with("urn:hl7v2:")
}

/// Combine what the record holds with what a message carries, for an update. Returns `Ok(None)` when
/// the message adds nothing, so no version is written for a repeat.
///
/// Fields the message lacks are kept. Names: the message's first name corrects the record's first (`corrected_name`),
/// and its other names are added unless one on record already says as much. A different birth date or national health
/// number is a conflict, and so is a name that may be another person's (`may_be_somebody_else`).
/// No identifier is taken away: see CQ-47.
///
/// # Errors
///
/// The reasons the message cannot be applied.
pub fn merge_update(
    existing: &Patient,
    incoming: &Patient,
) -> Result<Option<Patient>, Vec<String>> {
    let mut conflicts = Vec::new();
    if let (Some(a), Some(b)) = (&existing.birth_date, &incoming.birth_date)
        && a != b
    {
        conflicts.push(
            "the birth date differs from the record: a person must correct it, with a reason"
                .to_string(),
        );
    }
    // Every number on both sides, not the first of each (CQ-47). A message may only repeat what the
    // record holds, or give a record with none a single number.
    let national = |p: &Patient| -> std::collections::BTreeSet<String> {
        p.identifiers
            .iter()
            .filter(|i| i.system == NATIONAL_NUMBER_SYSTEM)
            .map(compared)
            .collect()
    };
    let (held, sent) = (national(existing), national(incoming));
    if !sent.is_subset(&held) && (!held.is_empty() || sent.len() > 1) {
        conflicts.push(
            "the national health number differs from the record: a person must correct it, with a reason"
                .to_string(),
        );
    }
    let first = match (existing.names.first(), incoming.names.first()) {
        (Some(held), Some(sent)) => {
            let name = corrected_name(held, sent);
            if name.is_none() {
                conflicts.push(NAME_IN_PART.to_string());
            }
            name
        }
        _ => None,
    };
    if conflicts.is_empty() && may_be_somebody_else(existing, incoming, first.as_ref()) {
        conflicts.push(ANOTHER_PERSON.to_string());
    }
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    let mut out = existing.clone();
    if out.birth_date.is_none() {
        out.birth_date.clone_from(&incoming.birth_date);
    }
    // "Unknown" (PID-8 of `U`, `A` or `N`) says that the sender has no answer: it never takes one away (AD-6).
    if incoming.sex.is_some()
        && (incoming.sex != Some(AdministrativeSex::Unknown) || out.sex.is_none())
    {
        out.sex = incoming.sex;
    }
    for (n, name) in incoming.names.iter().enumerate() {
        if let (0, Some(have), Some(name)) = (n, out.names.first_mut(), &first) {
            have.clone_from(name);
        } else if !out.names.iter().any(|held| says_as_much(held, name)) {
            out.names.push(name.clone());
        }
    }
    // A sender's number is corrected only where there is one on each side to pair; otherwise it is
    // added beside what is there, so that nothing is lost (CQ-47). A national number is never replaced.
    for id in &incoming.identifiers {
        let same_system = |i: &&Identifier| i.system == id.system;
        if out
            .identifiers
            .iter()
            .filter(same_system)
            .any(|i| compared(i) == compared(id))
        {
            continue;
        }
        let one_each = id.system != NATIONAL_NUMBER_SYSTEM
            && incoming.identifiers.iter().filter(same_system).count() == 1
            && existing.identifiers.iter().filter(same_system).count() == 1;
        match out
            .identifiers
            .iter_mut()
            .find(|i| one_each && i.system == id.system)
        {
            Some(have) => have.value.clone_from(&id.value),
            None => out.identifiers.push(id.clone()),
        }
    }
    for a in &incoming.addresses {
        if !out.addresses.contains(a) {
            out.addresses.push(a.clone());
        }
    }
    for t in &incoming.telecom {
        if !out.telecom.contains(t) {
            out.telecom.push(t.clone());
        }
    }
    Ok((out != *existing).then_some(out))
}

const NAME_IN_PART: &str = "the message changes part of the name and leaves the rest out: a person must correct it, with a reason";
const NAME_CLEARED: &str =
    "the message takes away part of the name: a person must correct it, with a reason";

/// Two name parts written alike but for case and the space around them.
fn same_part(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Whether `held` starts with every given name in `sent`, in order.
fn given_start_alike(held: &HumanName, sent: &HumanName) -> bool {
    sent.given.len() <= held.given.len()
        && held
            .given
            .iter()
            .zip(&sent.given)
            .all(|(h, s)| same_part(h, s))
}

/// The words of the given names, in order, without regard to case: a sender may put several names in one part.
fn given_words(name: &HumanName) -> Vec<String> {
    name.given
        .iter()
        .flat_map(|g| g.split_whitespace())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `sent` gives fewer given names than `held` has, each of them one of those, and not simply the first ones: the
/// middle name of somebody who goes by it (MN-5).
fn leaves_an_earlier_name_out(held: &HumanName, sent: &HumanName) -> bool {
    let (mut left, words) = (given_words(held), given_words(sent));
    !given_start_alike(held, sent)
        && words.len() < left.len()
        && words.iter().all(|word| {
            let at = left.iter().position(|h| h == word);
            at.map(|i| left.remove(i)).is_some()
        })
}

/// Why a message whose name may be another person's is refused (RV-46). Like every reason, it quotes nothing.
const ANOTHER_PERSON: &str = "the name differs from the record and nothing else in the message shows that it is the \
     same person: a person must correct it, with a reason";

/// Whether `written`, the name the message would put first on the record, may be another person's (RV-46, H-021):
/// its family name or its first given name differs from every name on record by more than spelling, and either the message has no birth date, or the given name differs and so does the
/// family name, the record has no birth date, or the sexes contradict each other. A family name changed on marriage,
/// with the birth date, is not doubted; nor is a given name changed where the birth date agrees and the sex does not
/// contradict it, which is how one twin's message on the other's number still gets in.
fn may_be_somebody_else(
    existing: &Patient,
    incoming: &Patient,
    written: Option<&HumanName>,
) -> bool {
    let Some(name) = written else {
        return false;
    };
    // The family name and the first given name: a middle name put right beside an agreeing first name is not another
    // person's.
    let mut name = name.clone();
    name.given = name
        .given
        .iter()
        .flat_map(|g| g.split_whitespace())
        .take(1)
        .map(str::to_string)
        .collect();
    let sent = Patient {
        names: vec![name],
        ..incoming.clone()
    };
    let result = crate::packs::engine().compare(existing, &sent);
    let differs = |field: &str, minimum: f64| {
        result
            .fields
            .iter()
            .any(|f| f.field == field && f.similarity.is_some_and(|s| s < minimum))
    };
    let minimums = MatchConfig::default();
    let given = differs("given_name", minimums.min_given_for_auto);
    let family = differs("family_name", minimums.min_family_for_auto);
    let contradicting_sex = matches!(
        (existing.sex, incoming.sex),
        (
            Some(AdministrativeSex::Male),
            Some(AdministrativeSex::Female)
        ) | (
            Some(AdministrativeSex::Female),
            Some(AdministrativeSex::Male)
        )
    );
    ((given || family) && incoming.birth_date.is_none())
        || (given && (family || existing.birth_date.is_none() || contradicting_sex))
}

/// Whether `held` already says all that `sent` does: each part sent is there, and only parts left out differ.
fn says_as_much(held: &HumanName, sent: &HumanName) -> bool {
    let family = sent
        .family
        .as_ref()
        .is_none_or(|s| held.family.as_ref().is_some_and(|h| same_part(h, s)));
    family && given_start_alike(held, sent)
}

/// A Latin middle initial, with an optional full stop, can repeat the start of a
/// recorded word. A single character in another script may be a complete name.
fn middle_initial(held: &str, sent: &str) -> bool {
    use electronic_patient_record_matcher::normalize::transliterate;
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

    // Decompose first so Ö and O with a combining diaeresis both yield O.
    // Whole-name transliteration would expand the precomposed letter to "oe".
    let mut letters = sent.strip_suffix('.').unwrap_or(sent).nfd();
    let (Some(letter), Some(first)) = (letters.next(), held.nfd().next()) else {
        return false;
    };
    if !letters.all(is_combining_mark) {
        return false;
    }
    let latin = |c: char| transliterate(&c.to_lowercase().to_string());
    let initial = latin(letter);
    !initial.is_empty()
        && initial.bytes().all(|b| b.is_ascii_alphabetic())
        && initial == latin(first)
}

/// PID-5.3 may group several middle names in one component. Compare those
/// words in order, leaving the first given name (possibly compound) alone.
/// Keep the recorded grouping if the sender has only abbreviated the name.
fn restore_middle_names(held: &HumanName, sent: &HumanName) -> Option<HumanName> {
    if held.given.len() < 2 || sent.given.len() < 2 {
        return None;
    }
    let mut recorded = held
        .given
        .iter()
        .skip(1)
        .flat_map(|part| part.split_whitespace());
    let mut abbreviated = false;
    let mut same_prefix = true;
    let mut given: Vec<_> = sent.given.first().cloned().into_iter().collect();
    for part in sent.given.iter().skip(1) {
        let mut words = Vec::new();
        for word in part.split_whitespace() {
            if let Some(full) = recorded.next() {
                if middle_initial(full, word) && full != word {
                    abbreviated = true;
                    words.push(full);
                    continue;
                }
                same_prefix &= same_part(full, word);
            } else {
                same_prefix = false;
            }
            words.push(word);
        }
        given.push(words.join(" "));
    }
    if !abbreviated {
        return None;
    }
    if same_prefix
        && held
            .given
            .first()
            .zip(sent.given.first())
            .is_some_and(|(h, s)| same_part(h, s))
    {
        given.clone_from(&held.given);
    }
    Some(HumanName {
        family: sent.family.clone(),
        given,
    })
}

/// The record's name as the message corrects it (AC-5, H-021). A part the message leaves out is kept when the rest says
/// it is the same name: a family name alone keeps the given names, a first given name alone keeps the middle one, and a middle
/// name alone keeps the first (MN-5).
/// `None` when a part is changed and another left out: whether the one on record still holds is for a person. So no given
/// name is lost from the record because a message does not mention it.
fn corrected_name(held: &HumanName, sent: &HumanName) -> Option<HumanName> {
    let restored = restore_middle_names(held, sent);
    let sent = restored.as_ref().unwrap_or(sent);
    let family_kept = match (&held.family, &sent.family) {
        (Some(h), Some(s)) => same_part(h, s),
        (_, None) => true,
        (None, Some(_)) => false,
    };
    if sent.given.is_empty() && !held.given.is_empty() && !family_kept {
        return None;
    }
    let given_kept = given_start_alike(held, sent);
    if family_kept && leaves_an_earlier_name_out(held, sent) {
        return Some(HumanName {
            family: sent.family.clone().or_else(|| held.family.clone()),
            given: held.given.clone(),
        });
    }
    if !given_kept && given_words(sent).len() < given_words(held).len() {
        return None;
    }
    if sent.family.is_none() && held.family.is_some() && !given_kept {
        return None;
    }
    let mut given = sent.given.clone();
    if given_kept {
        given.extend(held.given.iter().skip(sent.given.len()).cloned());
    }
    Some(HumanName {
        family: sent.family.clone().or_else(|| held.family.clone()),
        given,
    })
}

/// Whether the record's first name has a part the message does not, for a message that sent `""` for one.
fn holds_more_of_the_name(existing: &Patient, incoming: &Patient) -> bool {
    let Some(held) = existing.names.first() else {
        return false;
    };
    let Some(sent) = incoming.names.first() else {
        return true;
    };
    (held.family.is_some() && sent.family.is_none()) || held.given.len() > sent.given.len()
}

/// An identifier's value as two of them are compared: a national number is the same number with or
/// without spaces and hyphens; a sender's own number is compared as written.
fn compared(i: &Identifier) -> String {
    if i.system == NATIONAL_NUMBER_SYSTEM {
        i.value
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect()
    } else {
        i.value.clone()
    }
}

/// The subject the feed acts as: the integrator role only, so it can do exactly what the policy table gives that role.
fn feed_subject() -> Subject {
    Subject {
        roles: std::collections::BTreeSet::from([Role::Integrator]),
        ..Subject::default()
    }
}

/// Whether the policy engine lets the feed's role do `action` to `resource`.
fn permitted(resource: Resource, action: policy::Action) -> bool {
    policy::evaluate(&policy::Request {
        subject: feed_subject(),
        resource,
        action,
        labels: std::collections::BTreeSet::new(),
        relationship: Relationship::None,
        purpose: Purpose::Operations,
        consent: Consent::NotRecorded,
        break_glass: None,
        now: 0,
    })
    .allowed()
}

/// A store failure as a refusal the sender should retry (`Temporary`); the real error is logged and never sent.
fn temporary(e: &StoreError) -> Refusal {
    tracing::error!(error = %e, "an ADT message could not be applied");
    Refusal::Temporary("temporary failure, please retry".into())
}

/// Why an update older than one already applied is refused (IH-5). Time-free, like every reason: it reaches `MSA-3`.
pub const OUT_OF_ORDER: &str = "this update is older than one this feed has already applied for this patient: a person must check which is right";

/// How far after this service's clock a message's time may be, in minutes: fourteen hours, the furthest that a clock on
/// the wall is ahead of UTC, because a time with no offset is read as UTC, and five minutes for a clock that is fast.
const MESSAGE_TIME_AHEAD_MINUTES: i32 = 845;

/// Whether a message's time can be used to order it (AD-10). One further ahead than [`MESSAGE_TIME_AHEAD_MINUTES`] is a
/// mistake, and keeping it would refuse every right one for this patient until that day came.
fn usable_time(at: jiff::Timestamp, now: jiff::Timestamp) -> bool {
    now.checked_add(jiff::SignedDuration::from_mins(i64::from(
        MESSAGE_TIME_AHEAD_MINUTES,
    )))
    .is_ok_and(|limit| at <= limit)
}

/// Whether this feed has applied a message for `patient_id` that is newer than `at`, read under a transaction-scoped
/// lock on the feed and patient, so two connections cannot both pass. A time that was not usable when it was kept
/// ([`usable_time`]; kept before 2026-12-23) is passed over.
async fn newer_applied(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    agent: &str,
    patient_id: &str,
    at: jiff::Timestamp,
) -> Result<bool, Refusal> {
    let db_err = |e: sqlx::Error| temporary(&StoreError::Db(e.to_string()));
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('feed-order:' || $1 || ':' || $2, 0))",
    )
    .bind(agent)
    .bind(patient_id)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    let newer: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM feed_message_times
                         WHERE agent = $1 AND patient_id = $2::uuid AND message_time > $3
                           AND message_time <= recorded_at + make_interval(mins => $4))",
    )
    .bind(agent)
    .bind(patient_id)
    .bind(crate::pg_time::PgTimestamp(at))
    .bind(MESSAGE_TIME_AHEAD_MINUTES)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(newer)
}

/// Record the time of a message the feed applied, in the same transaction as the change (IH-5).
async fn record_time(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    agent: &str,
    patient_id: &str,
    at: jiff::Timestamp,
    control_id: &str,
) -> Result<(), Refusal> {
    sqlx::query(
        "INSERT INTO feed_message_times (agent, patient_id, message_time, control_id) VALUES ($1, $2::uuid, $3, $4)",
    )
    .bind(agent)
    .bind(patient_id)
    .bind(crate::pg_time::PgTimestamp(at))
    .bind(control_id)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| temporary(&StoreError::Db(e.to_string())))
}

/// Why a message with the number of a record that was merged away is refused (AD-7).
pub const MERGED_AWAY: &str = "a number on this message belongs to a record that was merged into another: a person must apply it to the surviving record, or undo the merge";

/// Find the one patient a message is about, by **every** identifier it carries. Numbers held by more than one patient,
/// in whatever order they are sent, are a person's to sort out: an update would give one patient another's number (AC-1).
/// So is the number of a record merged away, unless the message also names the record that it was merged into: it is
/// never taken for nobody's, which would register the person again (AD-7).
///
/// The numbers of the records merged into it come with the record found: they stay where they are ([`without`]).
async fn find(
    db: impl Into<crate::pool::Db<'_>>,
    patient: &Patient,
) -> Result<Option<(store::Stored, Vec<Identifier>)>, Refusal> {
    // The sender's own numbers and a national number.
    let carried: Vec<&Identifier> = patient
        .identifiers
        .iter()
        .filter(|i| is_local(i) || i.system == NATIONAL_NUMBER_SYSTEM)
        .collect();
    let mut conn = db
        .into()
        .acquire()
        .await
        .map_err(|e| temporary(&StoreError::Db(e.to_string())))?;
    let too_many = || {
        Refusal::Conflict(vec![
            "too many records carry the identifiers on this message: a person must sort this out"
                .into(),
        ])
    };
    let store::Holders::Complete(mut found) =
        store::decision_holders(&mut *conn, &carried, store::HolderGroup::Live)
            .await
            .map_err(|e| temporary(&e))?
    else {
        return Err(too_many());
    };
    if found.len() > 1 {
        return Err(Refusal::Conflict(vec![format!(
            "{} patients carry the identifiers on this message: a person must sort this out",
            found.len()
        )]));
    }
    let store::Holders::Complete(merged) =
        store::decision_holders(&mut *conn, &carried, store::HolderGroup::Merged)
            .await
            .map_err(|e| temporary(&e))?
    else {
        return Err(too_many());
    };
    let ids: Vec<_> = merged.iter().map(|s| s.id.clone()).collect();
    let destinations = crate::links::merged_into_many(&mut conn, &ids)
        .await
        .map_err(|e| temporary(&e))?;
    let named = found.first().map(|s| &s.id);
    let mut merged_in = Vec::new();
    for away in merged {
        if named.is_none() || destinations.get(&away.id) != named {
            return Err(Refusal::Conflict(vec![MERGED_AWAY.into()]));
        }
        merged_in.extend(away.patient.identifiers);
    }
    Ok(found.pop().map(|s| (s, merged_in)))
}

/// `incoming` without the sender's own numbers for records merged into the one it is about. Such a number leads to the
/// surviving record already. Taken for a correction it would replace that record's own number, by which nobody would then
/// be found; added, it would be held by two patients if the merge is undone (RV-11).
fn without(incoming: &Patient, merged_in: &[Identifier]) -> Patient {
    let mut out = incoming.clone();
    out.identifiers.retain(|i| {
        i.system == NATIONAL_NUMBER_SYSTEM
            || !merged_in
                .iter()
                .any(|m| m.system == i.system && compared(m) == compared(i))
    });
    out
}

/// What a message will do, decided before the transaction starts.
enum Plan {
    Nothing {
        id: String,
        /// The version it was compared with.
        version: i32,
    },
    Update {
        id: String,
        version: i32,
        next: Patient,
        /// Whether it changes the identifiers the patient holds.
        renumbers: bool,
    },
    Create,
}

/// Both give a date, the same one, or neither does.
fn same_date(a: &Occurred, b: &Occurred) -> bool {
    match (a, b) {
        (Occurred::Known { at: x }, Occurred::Known { at: y }) => x == y,
        (Occurred::NotKnown { .. }, Occurred::NotKnown { .. }) => true,
        _ => false,
    }
}

/// The report a message's death should store: `None` when this feed has already said the same thing
/// and it stands. A date that cannot be stored becomes a date not known, because the report still holds
/// contact.
///
/// # Errors
///
/// A [`Refusal`] when a person withdrew this same report as an error, or the store failed.
async fn death_report(
    db: impl Into<crate::pool::Db<'_>>,
    patient_id: &str,
    occurred: &Occurred,
    reason: &str,
    who: &FeedIdentity,
) -> Result<Option<Assertion>, Refusal> {
    if !permitted(Resource::DeathAssertion, policy::Action::Create) {
        return Err(Refusal::Conflict(vec![
            "the feed's role may not do this".into(),
        ]));
    }
    let feed = Actor::Feed(who.agent.clone());
    let now = jiff::Timestamp::now();
    let today = crate::site::today();
    let report = |occurred: Occurred| {
        death::report(
            Source::OtherSystem,
            feed.clone(),
            occurred,
            reason,
            now,
            today,
        )
    };
    let assertion = report(occurred.clone())
        .or_else(|why| {
            report(Occurred::NotKnown {
                reason: match why {
                    death::Refusal::DateInFuture => hl7_adt::FUTURE_DEATH_DATE,
                    _ => hl7_adt::UNREADABLE_DEATH_DATE,
                }
                .into(),
            })
        })
        .map_err(|_| Refusal::Temporary("temporary failure, please retry".into()))?;
    let earlier: Vec<_> = death_store::list(db, patient_id)
        .await
        .map_err(|e| temporary(&e))?
        .into_iter()
        .map(|s| s.assertion)
        .filter(|a| a.reported_by == feed && same_date(&a.occurred, &assertion.occurred))
        .collect();
    if earlier.iter().any(|a| a.status != Status::WithdrawnInError) {
        return Ok(None);
    }
    if earlier.is_empty() {
        Ok(Some(assertion))
    } else {
        Err(Refusal::Conflict(vec![
            "this message repeats a report of death that a person withdrew as an error: a person must look at it".into(),
        ]))
    }
}

/// Apply a read message and record any death it reports. A message that cannot be applied says that
/// its death was not recorded, so that a person reading the queue knows.
///
/// # Errors
///
/// A [`Refusal`]; nothing was written (a refusal is audited separately by the caller).
pub async fn apply(db: &PgPool, inbound: &Inbound, who: &FeedIdentity) -> Result<Applied, Refusal> {
    apply_in(db, inbound, who, Mode::Apply).await
}

/// Whether a message's changes are kept (IH-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The feed: the change and its audit rows commit together.
    Apply,
    /// A dry run: everything runs in the transaction, which is then rolled back.
    DryRun,
}

async fn apply_in(
    db: &PgPool,
    inbound: &Inbound,
    who: &FeedIdentity,
    mode: Mode,
) -> Result<Applied, Refusal> {
    let mut result = apply_message(db, inbound, who, mode).await;
    if inbound.death.is_some()
        && let Err(Refusal::Conflict(reasons)) = &mut result
    {
        reasons.push(hl7_adt::DEATH_NOT_APPLIED.to_string());
    }
    result
}

/// Apply a read message: create, update or leave alone, and store a report of death if it holds a
/// new one. Everything and its audit rows commit together.
async fn apply_message(
    db: &PgPool,
    inbound: &Inbound,
    who: &FeedIdentity,
    mode: Mode,
) -> Result<Applied, Refusal> {
    let message_time = inbound
        .message_time
        .filter(|at| usable_time(*at, jiff::Timestamp::now()));
    let existing = find(db, &inbound.patient).await?;
    let action = if existing.is_some() {
        policy::Action::Update
    } else {
        policy::Action::Create
    };
    if !permitted(Resource::PatientIdentity, action) {
        return Err(Refusal::Conflict(vec![
            "the feed's role may not do this".into(),
        ]));
    }
    // Everything that reads through the pool is done before the transaction starts: the
    // transaction holds a connection, and asking the pool for a second one while holding it waits
    // forever on a pool of one (the development default).
    let given_name_left_out = existing.as_ref().is_some_and(|(current, _)| {
        let first = |p: &Patient| p.names.first().cloned();
        first(&current.patient)
            .zip(first(&inbound.patient))
            .is_some_and(|(held, sent)| leaves_an_earlier_name_out(&held, &sent))
    });
    let plan = match existing {
        Some((current, merged_in)) => {
            if inbound.name_part_cleared
                && holds_more_of_the_name(&current.patient, &inbound.patient)
            {
                return Err(Refusal::Conflict(vec![NAME_CLEARED.into()]));
            }
            let incoming = without(&inbound.patient, &merged_in);
            match merge_update(&current.patient, &incoming).map_err(Refusal::Conflict)? {
                None => Plan::Nothing {
                    id: current.id,
                    version: current.version,
                },
                Some(next) => {
                    let problems = store::validate(&next);
                    if !problems.is_empty() {
                        return Err(Refusal::Conflict(problems));
                    }
                    Plan::Update {
                        id: current.id,
                        version: current.version,
                        renumbers: current.patient.identifiers != next.identifiers,
                        next,
                    }
                }
            }
        }
        // A new patient the matcher thinks may already exist waits for a person; that check runs in
        // the transaction, under the registration lock.
        None => Plan::Create,
    };
    let reason = format!("HL7 ADT {} {}", inbound.event, inbound.control_id);
    // A death is a report about somebody on record: a message about nobody waits for a person.
    if inbound.death.is_some() && matches!(plan, Plan::Create) {
        return Err(Refusal::Conflict(vec![
            "no patient on record matches this message".into(),
        ]));
    }
    let mut tx = db
        .begin()
        .await
        .map_err(|e| temporary(&StoreError::Db(e.to_string())))?;
    // Nothing is written on an answer that has gone stale (AC-1): the identifiers are looked up again here, and a
    // message that registers or changes a number first takes the registration lock, which every registration and every
    // change of identifiers takes (CQ-7), so no other can give one of these numbers to somebody else meanwhile. Taken
    // before the lock below, the merge lock and the audit lock.
    if matches!(
        plan,
        Plan::Create
            | Plan::Update {
                renumbers: true,
                ..
            }
    ) {
        store::lock_registration(&mut *tx)
            .await
            .map_err(|e| temporary(&e))?;
    }
    let planned = match &plan {
        Plan::Nothing { id, version } | Plan::Update { id, version, .. } => {
            Some((id.clone(), *version))
        }
        Plan::Create => None,
    };
    // A late message never undoes a newer one (IH-5): under a lock per feed and patient, an update older than the
    // newest one this feed applied for the patient waits for a person. A message with nothing to change takes the lock
    // too, and before the record is read again: an older one may be changing the record now, and then this one does
    // have something to change (AD-33).
    let newer = match (&planned, message_time) {
        (Some((id, _)), Some(at)) => newer_applied(&mut tx, &who.agent, id, at).await?,
        _ => false,
    };
    let holder = find(&mut *tx, &inbound.patient)
        .await?
        .map(|(s, _)| (s.id, s.version));
    if holder != planned {
        return Err(Refusal::Temporary(
            "the record changed meanwhile, please retry".into(),
        ));
    }
    if newer && matches!(plan, Plan::Update { .. }) {
        return Err(Refusal::Conflict(vec![OUT_OF_ORDER.to_string()]));
    }
    // Whether the duplicate check saw only the strongest CANDIDATE_LIMIT of more matches (CQ-36).
    let mut candidates_cut = false;
    let (applied, audit_action) = match plan {
        Plan::Nothing { id, .. } => (Applied::Unchanged { id }, Action::Read),
        Plan::Update {
            id, version, next, ..
        } => {
            match store::update(&mut *tx, &id, version, &who.agent, Some(&reason), &next).await {
                Ok(s) => (
                    Applied::Updated {
                        id: s.id,
                        version: s.version,
                    },
                    Action::Update,
                ),
                Err(StoreError::Conflict { .. }) => {
                    return Err(Refusal::Temporary(
                        "the record changed meanwhile, please retry".into(),
                    ));
                }
                // Sending it again cannot help: a person must look (CQ-46). The words name no value.
                Err(StoreError::NotSamePerson { message, .. }) => {
                    return Err(Refusal::Conflict(vec![message]));
                }
                Err(e) => return Err(temporary(&e)),
            }
        }
        Plan::Create => {
            // Under the registration lock (CQ-7, taken above), so another registration of this person, by a
            // person or a second feed connection, cannot pass the same check at the same time.
            let (pool, cut) = store::candidates_ranked(&mut *tx, &inbound.patient)
                .await
                .map_err(|e| temporary(&e))?;
            candidates_cut = cut;
            let likely = likely_duplicates(&inbound.patient, pool);
            if !likely.is_empty() {
                return Err(Refusal::Conflict(vec![format!(
                    "{} existing patient(s) may be the same person: a person must decide whether to link or register",
                    likely.len()
                )]));
            }
            match store::create(&mut *tx, &who.agent, Some(&reason), &inbound.patient).await {
                Ok(s) => (Applied::Created { id: s.id }, Action::Create),
                Err(e) => return Err(temporary(&e)),
            }
        }
    };
    let id = match &applied {
        Applied::Created { id } | Applied::Updated { id, .. } | Applied::Unchanged { id } => {
            id.clone()
        }
    };
    if let Some(occurred) = &inbound.death {
        // Serialise per-patient death checks inside the write transaction so two concurrent MLLP
        // connections carrying the same death message cannot insert duplicate assertions.
        crate::store::one_at_a_time(&mut tx, "death_assertions", &id)
            .await
            .map_err(|e| temporary(&e))?;
        if let Some(assertion) = death_report(&mut *tx, &id, occurred, &reason, who).await? {
            let stored = death_store::report(&mut *tx, &id, &assertion)
                .await
                .map_err(|e| temporary(&e))?;
            let mut row = Event::new(Action::Create, who.agent.clone());
            row.patient_ref = Some(format!("Patient/{id}"));
            row.resource_ref = Some("DeathAssertion".into());
            row.purpose_of_use = Some(Purpose::Operations.code().into());
            row.network_address.clone_from(&who.peer);
            row.detail = Some(who.detail(serde_json::json!({
                "assertion": stored.id,
                "version": stored.version,
                "status": stored.assertion.status.word(),
                "control_id": inbound.control_id,
            })));
            audit::append(&mut *tx, &audit::chain(), &row)
                .await
                .map_err(|e| temporary(&StoreError::Db(e.to_string())))?;
        }
    }
    // The message's time, for the next message's order check (IH-5). A message with no usable time is applied, as
    // before, and its audit row says so.
    if let Some(at) = message_time {
        record_time(&mut tx, &who.agent, &id, at, &inbound.control_id).await?;
    }
    let mut event = Event::new(audit_action, who.agent.clone());
    event.patient_ref = Some(format!("Patient/{id}"));
    event.resource_ref = Some("Patient/hl7".into());
    event.purpose_of_use = Some(Purpose::Operations.code().into());
    event.network_address.clone_from(&who.peer);
    event.detail = Some(who.detail(serde_json::json!({
        "hl7_event": inbound.event,
        "control_id": inbound.control_id,
        "result": match &applied {
            Applied::Created { .. } => "created",
            Applied::Updated { .. } => "updated",
            Applied::Unchanged { .. } => "unchanged",
        },
        "warnings": inbound.warnings.len(),
        "given_name_left_out": given_name_left_out,
        "candidates_cut": candidates_cut,
        "message_time_known": message_time.is_some(),
    })));
    audit::append(&mut *tx, &audit::chain(), &event)
        .await
        .map_err(|e| temporary(&StoreError::Db(e.to_string())))?;
    match mode {
        Mode::Apply => tx.commit().await,
        // A dry run keeps nothing: the change, the death report, the message time and the audit rows all go (IH-11).
        Mode::DryRun => tx.rollback().await,
    }
    .map_err(|e| temporary(&StoreError::Db(e.to_string())))?;
    Ok(applied)
}

/// What a message would do, from [`dry_run`] (IH-11).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DryRun {
    /// `created`, `updated`, `unchanged`, `refused` (it would be kept for a person), `retry` (a temporary failure:
    /// the feed would answer `AE`) or `not-hl7`.
    pub would: &'static str,
    /// Why, when refused; never a message value.
    pub reasons: Vec<String>,
    /// How many warnings the reader had (their words are not shown: they name fields of the message).
    pub warnings: usize,
    /// The acknowledgement the feed would send, or `None` for text with no sender to answer.
    pub acknowledgement: Option<String>,
}

/// Run a message through the feed's real path, with `who`'s rules, and keep nothing (IH-11): the reading, the rules,
/// matching, the duplicate check, the order check and the writes all run, in a transaction that is rolled back. A
/// refusal is not stored in the work queue, nothing is counted, and the only trace is the caller's audit row.
pub async fn dry_run(db: &PgPool, text: &str, who: &FeedIdentity) -> DryRun {
    let read = hl7_adt::patient_from_adt(text).map(|mut inbound| {
        inbound.control_id = control_digest(&who.agent, &inbound.control_id);
        inbound
    });
    let not_for_here = if who
        .processing_id
        .is_some_and(|want| processing_id_of(text) != Some(want))
    {
        Some(WRONG_PROCESSING_ID)
    } else {
        who.rules.broken_by(text)
    };
    let warnings = read.as_ref().map_or(0, |i| i.warnings.len());
    let (would, reasons, outcome): (&'static str, Vec<String>, Result<Inbound, Rejection>) =
        match &read {
            Err(Rejection::NotHl7(m)) => (
                "not-hl7",
                vec![m.clone()],
                Err(Rejection::NotHl7(m.clone())),
            ),
            Err(r) => {
                let reasons = match r {
                    Rejection::Unsupported(m) => vec![m.clone()],
                    Rejection::Invalid(m) | Rejection::Kept(m) => m.clone(),
                    Rejection::NotHl7(_) => Vec::new(),
                };
                ("refused", reasons, Err(answer_for(r.clone(), true, who)))
            }
            Ok(_) if not_for_here.is_some() => {
                let why = not_for_here.unwrap_or(WRONG_PROCESSING_ID).to_string();
                (
                    "refused",
                    vec![why.clone()],
                    Err(answer_for(Rejection::Unsupported(why), true, who)),
                )
            }
            Ok(inbound) => match apply_in(db, inbound, who, Mode::DryRun).await {
                Ok(Applied::Created { .. }) => ("created", Vec::new(), Ok(inbound.clone())),
                Ok(Applied::Updated { .. }) => ("updated", Vec::new(), Ok(inbound.clone())),
                Ok(Applied::Unchanged { .. }) => ("unchanged", Vec::new(), Ok(inbound.clone())),
                Err(Refusal::Temporary(m)) => {
                    ("retry", vec![m.clone()], Err(Rejection::Invalid(vec![m])))
                }
                Err(Refusal::Unsupported(m)) => (
                    "refused",
                    vec![m.clone()],
                    Err(answer_for(Rejection::Unsupported(m), true, who)),
                ),
                Err(Refusal::Conflict(m)) => (
                    "refused",
                    m.clone(),
                    Err(answer_for(Rejection::Invalid(m), true, who)),
                ),
            },
        };
    DryRun {
        would,
        reasons,
        warnings,
        acknowledgement: hl7_adt::acknowledgement(text, &outcome, "DRYRUN", "00000000000000"),
    }
}

/// The identity of the feed the service listens for, kept in the runtime when the listener starts; a dry run uses it, so it applies
/// the same rules (IH-11).
/// Record the listening feed's identity (no peer) in `runtime`. Set once.
pub fn set_configured(runtime: &crate::runtime::Runtime, who: FeedIdentity) {
    let _ = runtime.feed_identity.set(who);
}

/// The listening feed's identity in `runtime`, if the listener is on.
#[must_use]
pub fn configured(runtime: &crate::runtime::Runtime) -> Option<FeedIdentity> {
    runtime.feed_identity.get().cloned()
}

/// The listening feed's identity in the running request's runtime ([`configured`]).
#[must_use]
pub fn configured_now() -> Option<FeedIdentity> {
    configured(&crate::runtime::Runtime::current())
}

/// The trigger event (MSH-9.2) and control id (MSH-10) of a message, cleaned for the audit row, even
/// when the message was refused before it was fully read. `"?"` where there is nothing usable.
fn message_ids(text: &str) -> (String, String) {
    let clean = |s: &str| {
        let s: String = s.chars().filter(|c| !c.is_control()).take(64).collect();
        if s.is_empty() { "?".to_string() } else { s }
    };
    let Some(msh) = text.split('\r').find(|l| l.starts_with("MSH")) else {
        return ("?".into(), "?".into());
    };
    let Some(sep) = msh.chars().nth(3) else {
        return ("?".into(), "?".into());
    };
    let fields: Vec<&str> = msh.split(sep).collect();
    let event = fields
        .get(8)
        .and_then(|t| t.split('^').nth(1))
        .map_or_else(|| "?".to_string(), clean);
    let control = fields.get(9).map_or_else(|| "?".to_string(), |c| clean(c));
    (event, control)
}

/// Write the audit row for a message that was refused (nothing else was written), and keep the message in the work
/// queue unless the failure was temporary. Returns whether the message is in the queue (stored now, or already
/// waiting from an earlier send). Failure is logged.
async fn audit_refusal(
    db: &PgPool,
    who: &FeedIdentity,
    event: &str,
    control_id: &str,
    why: &Refusal,
    text: &str,
) -> bool {
    let mut row = Event::new(Action::Execute, who.agent.clone());
    row.outcome = 4;
    row.resource_ref = Some("Patient/hl7".into());
    row.purpose_of_use = Some(Purpose::Operations.code().into());
    row.network_address.clone_from(&who.peer);
    row.detail = Some(who.detail(serde_json::json!({
        "hl7_event": event,
        "control_id": control_id,
        "refused": match why {
            Refusal::Unsupported(_) => "unsupported",
            Refusal::Conflict(_) => "conflict",
            Refusal::Temporary(_) => "temporary",
        },
    })));
    if let Err(e) = audit::append(db, &audit::chain(), &row).await {
        tracing::error!(error = %e, "an ADT refusal could not be audited");
    }
    // Keep the message for a person (the work queue). A transient failure is not queued: the
    // sender retries and nothing is wrong with the message. A failure here is logged; the
    // acknowledgement still says the message was refused.
    let (kind, reasons) = match why {
        Refusal::Unsupported(m) => (feed_queue::Kind::Unsupported, vec![m.clone()]),
        Refusal::Conflict(m) => (feed_queue::Kind::Conflict, m.clone()),
        Refusal::Temporary(_) => return false,
    };
    match feed_queue::record(
        db,
        feed_queue::New {
            agent: &who.agent,
            peer: who.peer.as_deref(),
            event,
            control_id,
            kind,
            reasons: &reasons,
            message: text,
        },
    )
    .await
    {
        Ok(_) => true,
        Err(e) => {
            tracing::error!(error = %e, "a refused ADT message could not be queued");
            false
        }
    }
}

/// The answer to a refusal: a kept one is `AR` (or `AE` by setting) with [`KEPT_NOTE`] first; one that was not kept
/// stays as the reader said (`AE`, so the sender tries again, or `AR` for a type not handled).
fn answer_for(rejection: Rejection, kept: bool, who: &FeedIdentity) -> Rejection {
    if !kept {
        return rejection;
    }
    // A type not handled is `AR` whatever the setting: no resend can change it.
    let (reasons, always_reject) = match rejection {
        Rejection::Unsupported(m) => (vec![m], true),
        Rejection::Invalid(m) | Rejection::Kept(m) => (m, false),
        other @ Rejection::NotHl7(_) => return other,
    };
    let note = std::iter::once(KEPT_NOTE.to_string())
        .chain(reasons)
        .collect::<Vec<_>>();
    if always_reject || who.kept_answer == KeptAnswer::Reject {
        Rejection::Kept(note)
    } else {
        Rejection::Invalid(note)
    }
}

/// Why a message whose bytes are not UTF-8 is refused (AD-11).
pub const NOT_UTF8: &str =
    "the message is not UTF-8, the only character set this feed reads: the sender must correct it";

/// The whole path for one frame as it came off the wire. A message that could never be read or stored, because its
/// bytes are not UTF-8 or it holds a NUL, is kept for a person and answered like any other refusal, so that a sender
/// that waits its turn does not send it for ever (AD-11). It is kept as near to what was sent as text can be: the
/// replacement character for what is not UTF-8, and `␀` for a NUL. `None` as for [`process`].
pub async fn process_bytes(
    db: &PgPool,
    payload: &[u8],
    who: &FeedIdentity,
    ack_id: &str,
    timestamp: &str,
) -> Option<String> {
    let (text, why) = match std::str::from_utf8(payload) {
        Ok(text) if !text.contains('\0') => {
            return process(db, text, who, ack_id, timestamp).await;
        }
        Ok(text) => (text.replace('\0', "␀"), hl7_adt::HOLDS_NUL),
        Err(_) => (
            String::from_utf8_lossy(payload).replace('\0', "␀"),
            NOT_UTF8,
        ),
    };
    if !text.starts_with("MSH") {
        return None;
    }
    let mut reasons = vec![why.to_string()];
    // Asked of the fields alone: the message may be one that would be refused for another reason too (RV-10).
    if hl7_adt::says_a_death(&text) {
        reasons.push(hl7_adt::DEATH_NOT_APPLIED.to_string());
    }
    let (event, control_id) = message_ids(&text);
    let control_id = control_digest(&who.agent, &control_id);
    let refusal = Refusal::Conflict(reasons.clone());
    let kept = audit_refusal(db, who, &event, &control_id, &refusal, &text).await;
    let outcome = Err(answer_for(Rejection::Invalid(reasons), kept, who));
    let ack = hl7_adt::acknowledgement(&text, &outcome, ack_id, timestamp);
    count(who, &text, ack.as_deref());
    ack
}

/// The whole path for one message text: read, apply, audit, and build the acknowledgement. Returns
/// `None` when the text is not HL7 at all (nothing to answer). `ack_id` and `timestamp` are the
/// acknowledgement's own control id and `YYYYMMDDHHMMSS` time.
pub async fn process(
    db: &PgPool,
    text: &str,
    who: &FeedIdentity,
    ack_id: &str,
    timestamp: &str,
) -> Option<String> {
    // The control id is kept only as a fingerprint from here on (IH-3); the acknowledgement still echoes the sender's
    // own MSH-10, read from the text.
    let read = hl7_adt::patient_from_adt(text).map(|mut inbound| {
        inbound.control_id = control_digest(&who.agent, &inbound.control_id);
        inbound
    });
    let not_for_here = if who
        .processing_id
        .is_some_and(|want| processing_id_of(text) != Some(want))
    {
        Some(WRONG_PROCESSING_ID)
    } else {
        who.rules.broken_by(text)
    };
    let outcome: Result<Inbound, Rejection> = match &read {
        Ok(inbound) if not_for_here.is_some() => {
            let why = not_for_here.unwrap_or(WRONG_PROCESSING_ID).to_string();
            let refusal = Refusal::Unsupported(why.clone());
            let kept =
                audit_refusal(db, who, &inbound.event, &inbound.control_id, &refusal, text).await;
            Err(answer_for(Rejection::Unsupported(why), kept, who))
        }
        Ok(inbound) => match apply(db, inbound, who).await {
            Ok(applied) => {
                tracing::info!(event = %inbound.event, control_id = %inbound.control_id, ?applied, "ADT message applied");
                Ok(inbound.clone())
            }
            Err(refusal) => {
                let kept =
                    audit_refusal(db, who, &inbound.event, &inbound.control_id, &refusal, text)
                        .await;
                let rejection = match refusal {
                    Refusal::Unsupported(m) => Rejection::Unsupported(m),
                    Refusal::Conflict(m) => Rejection::Invalid(m),
                    Refusal::Temporary(m) => Rejection::Invalid(vec![m]),
                };
                Err(answer_for(rejection, kept, who))
            }
        },
        Err(rejection) => {
            if !matches!(rejection, Rejection::NotHl7(_)) {
                let why = match rejection {
                    Rejection::Unsupported(m) => Refusal::Unsupported(m.clone()),
                    Rejection::Invalid(m) | Rejection::Kept(m) => Refusal::Conflict(m.clone()),
                    Rejection::NotHl7(m) => Refusal::Conflict(vec![m.clone()]),
                };
                let (event, control_id) = message_ids(text);
                let control_id = control_digest(&who.agent, &control_id);
                let kept = audit_refusal(db, who, &event, &control_id, &why, text).await;
                let ack = hl7_adt::acknowledgement(
                    text,
                    &Err(answer_for(rejection.clone(), kept, who)),
                    ack_id,
                    timestamp,
                );
                count(who, text, ack.as_deref());
                return ack;
            }
            Err(rejection.clone())
        }
    };
    let ack = hl7_adt::acknowledgement(text, &outcome, ack_id, timestamp);
    count(who, text, ack.as_deref());
    ack
}

/// Count a message by its feed, its event and the answer it got (IH-9).
fn count(who: &FeedIdentity, text: &str, ack: Option<&str>) {
    let (event, _) = message_ids(text);
    let answer = ack
        .and_then(|a| a.split('\r').find(|l| l.starts_with("MSA|")))
        .and_then(|msa| msa.split('|').nth(1))
        .unwrap_or("none");
    crate::metrics::feed_message(&who.agent, &event, hl7_adt::HANDLED_EVENTS, answer);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_that_is_cut_short_reads_as_nothing_not_as_a_guess() {
        // MSH-11 is the 11th field; here the segment ends first, or has no separator at all.
        assert_eq!(processing_id_of(""), None);
        assert_eq!(processing_id_of("MSH"), None);
        assert_eq!(processing_id_of("PID|1"), None);
        assert_eq!(processing_id_of("MSH|^~\\&|a|b|c|d|e|f|g|h"), None);
        assert_eq!(processing_id_of("MSH|^~\\&|a|b|c|d|e|f|g|h||"), None);
        assert_eq!(processing_id_of("MSH|^~\\&|a|b|c|d|e|f|g|h|P|"), Some('P'));
        // A field number of 0 names no field, and one past the end names none either.
        assert_eq!(msh_first_component("MSH|^~\\&|a", 0), None);
        assert_eq!(msh_first_component("MSH", 3), None);
        assert_eq!(msh_first_component("MSH|^~\\&|a", 99), None);
        assert_eq!(
            msh_first_component("MSH|^~\\&|a^b", 3).as_deref(),
            Some("a")
        );
    }

    fn feed(kept_answer: KeptAnswer) -> FeedIdentity {
        FeedIdentity {
            agent: "mllp:test".into(),
            peer: None,
            peer_certificate: None,
            kept_answer,
            processing_id: None,
            rules: SenderRules::default(),
        }
    }

    #[test]
    fn sender_rules_take_only_what_is_listed_and_an_empty_list_takes_anything() {
        // IH-6. The sample is from REG at CLINIC, HL7 2.5, an A08.
        assert_eq!(SenderRules::default().broken_by(SAMPLE), None);
        let rules = |a: &[&str], v: &[&str], e: &[&str]| SenderRules {
            applications: a.iter().map(|x| (*x).to_string()).collect(),
            versions: v.iter().map(|x| (*x).to_string()).collect(),
            events: e.iter().map(|x| (*x).to_string()).collect(),
        };
        assert_eq!(rules(&["REG"], &["2.5"], &["A08"]).broken_by(SAMPLE), None);
        assert_eq!(rules(&["REG^CLINIC"], &[], &[]).broken_by(SAMPLE), None);
        assert_eq!(
            rules(&["REG^ELSEWHERE"], &[], &[]).broken_by(SAMPLE),
            Some(WRONG_APPLICATION)
        );
        assert_eq!(
            rules(&["OTHER"], &[], &[]).broken_by(SAMPLE),
            Some(WRONG_APPLICATION)
        );
        assert_eq!(
            rules(&[], &["2.5.1"], &[]).broken_by(SAMPLE),
            Some(WRONG_VERSION)
        );
        assert_eq!(
            rules(&[], &[], &["A28", "A31"]).broken_by(SAMPLE),
            Some(WRONG_EVENT)
        );
        // A component after the first does not matter: `REG^1.2.3^ISO` is still REG.
        let with_oid = SAMPLE.replace("MSH|^~\\&|REG|", "MSH|^~\\&|REG^1.2.3^ISO|");
        assert_eq!(rules(&["REG"], &[], &[]).broken_by(&with_oid), None);
        for reason in [WRONG_APPLICATION, WRONG_VERSION, WRONG_EVENT] {
            assert!(
                !reason.contains("REG") && !reason.contains("2.5"),
                "{reason}"
            );
        }
    }

    #[test]
    fn a_control_id_is_kept_as_a_fingerprint_bound_to_its_sender() {
        // IH-3: never the plain value; the same sender and id match; another sender's same id does not; `?` stays.
        let a = control_digest("mllp:one", "20261117-9434765919");
        assert_eq!(a, control_digest("mllp:one", "20261117-9434765919"));
        assert!(!a.contains("9434765919"), "{a}");
        assert_ne!(a, control_digest("mllp:two", "20261117-9434765919"));
        assert_eq!(control_digest("mllp:one", "?"), "?");
    }

    #[test]
    fn a_kept_refusal_is_ar_with_the_note_first_and_one_not_kept_is_unchanged() {
        // IH-1. Kept: AR by default, the note first, then the reasons.
        let invalid = Rejection::Invalid(vec!["a different birth date".into()]);
        assert_eq!(
            answer_for(invalid.clone(), true, &feed(KeptAnswer::Reject)),
            Rejection::Kept(vec![KEPT_NOTE.into(), "a different birth date".into()])
        );
        // AE by setting, with the same words.
        assert_eq!(
            answer_for(invalid.clone(), true, &feed(KeptAnswer::Error)),
            Rejection::Invalid(vec![KEPT_NOTE.into(), "a different birth date".into()])
        );
        // A type not handled stays AR whatever the setting.
        let unsupported = Rejection::Unsupported("ORU^R01 is not handled".into());
        assert!(matches!(
            answer_for(unsupported.clone(), true, &feed(KeptAnswer::Error)),
            Rejection::Kept(_)
        ));
        // Not kept (the database unavailable, the queue write failed): as the reader said, so AE invites a resend.
        assert_eq!(
            answer_for(invalid.clone(), false, &feed(KeptAnswer::Reject)),
            invalid
        );
        assert_eq!(
            answer_for(unsupported.clone(), false, &feed(KeptAnswer::Reject)),
            unsupported
        );
    }
    use electronic_patient_record_matcher::Telecom;

    #[test]
    fn a_time_too_far_ahead_is_not_used_to_order_messages() {
        let now: jiff::Timestamp = "2026-12-23T09:00:00Z".parse().unwrap();
        let usable = |at: &str| usable_time(at.parse().unwrap(), now);
        assert!(usable("1999-01-01T00:00:00Z"));
        // The clock on the wall in Kiritimati, sent with no offset and so read as UTC, five minutes fast.
        assert!(usable("2026-12-23T23:05:00Z"));
        assert!(!usable("2026-12-23T23:05:01Z"));
        assert!(!usable("2062-01-01T00:00:00Z"));
    }

    #[test]
    fn an_unknown_sex_never_replaces_a_recorded_one() {
        let with = |sex| Patient { sex, ..person() };
        for held in [
            AdministrativeSex::Female,
            AdministrativeSex::Male,
            AdministrativeSex::Other,
        ] {
            let unknown = with(Some(AdministrativeSex::Unknown));
            assert_eq!(
                merge_update(&with(Some(held)), &unknown),
                Ok(None),
                "{held:?}"
            );
        }
        // Where none is recorded, "unknown" is kept as what the sender said; a known one replaces it.
        for held in [None, Some(AdministrativeSex::Unknown)] {
            let next = merge_update(&with(held), &with(Some(AdministrativeSex::Male)));
            assert_eq!(
                next.unwrap().unwrap().sex,
                Some(AdministrativeSex::Male),
                "{held:?}"
            );
        }
        let next = merge_update(&with(None), &with(Some(AdministrativeSex::Unknown)));
        assert_eq!(next.unwrap().unwrap().sex, Some(AdministrativeSex::Unknown));
    }

    fn person() -> Patient {
        Patient {
            death_date: None,
            temporary_identity: false,
            id: Some("x".into()),
            names: vec![
                HumanName {
                    family: Some("Smith".into()),
                    given: vec!["Ann".into()],
                },
                HumanName {
                    family: Some("Jones".into()),
                    given: vec![],
                },
            ],
            birth_date: Some("1980-03-14".into()),
            sex: Some(AdministrativeSex::Female),
            identifiers: vec![
                Identifier {
                    system: NATIONAL_NUMBER_SYSTEM.into(),
                    value: "9434765919".into(),
                },
                Identifier {
                    system: "urn:hl7v2:LOCAL".into(),
                    value: "M-1".into(),
                },
            ],
            addresses: vec![],
            telecom: vec![Telecom {
                system: "phone".into(),
                value: "01632 960001".into(),
            }],
        }
    }

    #[test]
    fn a_message_never_ends_a_temporary_identity() {
        let existing = Patient {
            temporary_identity: true,
            ..person()
        };
        let incoming = Patient {
            names: vec![HumanName {
                family: Some("Smyth".into()),
                given: vec!["Ann".into()],
            }],
            ..person()
        };
        let next = merge_update(&existing, &incoming).unwrap().unwrap();
        assert!(next.temporary_identity);
    }

    #[test]
    fn a_repeat_of_what_is_held_changes_nothing() {
        let p = person();
        assert_eq!(merge_update(&p, &p).unwrap(), None);
    }

    #[test]
    fn fields_the_message_lacks_are_kept_and_new_ones_added() {
        let existing = person();
        let incoming = Patient {
            names: vec![HumanName {
                family: Some("Smyth".into()),
                given: vec!["Ann".into()],
            }],
            telecom: vec![Telecom {
                system: "email".into(),
                value: "ann@example.org".into(),
            }],
            identifiers: vec![Identifier {
                system: "urn:hl7v2:OTHER".into(),
                value: "77".into(),
            }],
            ..Patient::default()
        };
        let out = merge_update(&existing, &incoming).unwrap().unwrap();
        assert_eq!(
            out.names[0].family.as_deref(),
            Some("Smyth"),
            "the first name is corrected"
        );
        assert_eq!(
            out.names[1].family.as_deref(),
            Some("Jones"),
            "the other names stay"
        );
        assert_eq!(out.birth_date, existing.birth_date);
        assert_eq!(out.sex, existing.sex);
        assert_eq!(out.telecom.len(), 2, "the phone stays, the email is added");
        assert_eq!(out.identifiers.len(), 3);
        assert_eq!(out.id, existing.id);
    }

    /// MN-6, H-021: a Latin middle initial leaves the full name in place.
    #[test]
    fn a_middle_initial_keeps_the_recorded_name() {
        let patient = |given: &[&str]| Patient {
            names: vec![HumanName {
                family: Some("Smith".into()),
                given: given.iter().map(|s| (*s).into()).collect(),
            }],
            ..Patient::default()
        };
        let held = patient(&["James", "Robert"]);
        for (full, initial) in [
            ("Robert", "R"),
            ("Robert", "r."),
            ("Özlem", "O"),
            ("O\u{308}zlem", "Ö."),
            ("Oliver", "O\u{308}"),
            ("Oliver", "Ö"),
            ("Ümit", "u"),
            ("Änne", "A"),
            ("Łukasz", "L"),
        ] {
            assert_eq!(
                merge_update(&patient(&["James", full]), &patient(&["James", initial])).unwrap(),
                None,
                "{full} abbreviated to {initial}"
            );
        }
        let mut update = patient(&["James", "R"]);
        update.telecom.push(Telecom {
            system: "phone".into(),
            value: "01632 960001".into(),
        });
        let out = merge_update(&held, &update).unwrap().unwrap();
        assert_eq!(out.names, held.names);
        assert_eq!(out.telecom, update.telecom);
        assert_eq!(merge_update(&out, &update).unwrap(), None);

        // PID-5.3 can hold more than one word. Keep the original grouping and spelling.
        for held in [
            patient(&["James", "Robert Émile"]),
            patient(&["James", "Robert", "Émile"]),
        ] {
            for sent in ["R E", "Robert É.", "R"] {
                assert_eq!(
                    merge_update(&held, &patient(&["James", sent])).unwrap(),
                    None,
                    "{sent}"
                );
            }
        }
        let corrected = patient(&["James", "R Alan"]);
        let out = merge_update(&held, &corrected).unwrap().unwrap();
        assert_eq!(out.names, patient(&["James", "Robert Alan"]).names);
        assert_eq!(merge_update(&out, &corrected).unwrap(), None);
        // A whole name in another script and a full correction are still applied.
        for (old, new) in [
            ("伟明", "伟"),
            ("Robert", "Robin"),
            ("R", "Robert"),
            ("Özlem", "Oe"),
            ("Özlem", "A"),
        ] {
            let sent = patient(&["James", new]);
            let out = merge_update(&patient(&["James", old]), &sent)
                .unwrap()
                .unwrap();
            assert_eq!(out.names, sent.names);
        }
    }

    /// MN-5, H-021: a message never takes a given name off a record by itself.
    #[test]
    fn a_message_with_some_of_the_given_names_takes_none_away() {
        let named = |family: Option<&str>, given: &[&str]| HumanName {
            family: family.map(Into::into),
            given: given.iter().map(|g| (*g).into()).collect(),
        };
        let smith = Some("Smith");
        let held = named(smith, &["James", "Robert", "Lee"]);
        // Some of the names on record, in any order: every one is kept. Another way of writing the family name is taken.
        for sent in [
            named(smith, &["Robert"]),
            named(smith, &["lee "]),
            named(smith, &["Robert", "Lee"]),
            named(smith, &["Robert Lee"]),
            named(smith, &["Lee", "James"]),
            named(None, &["Robert"]),
            named(smith, &["James"]),
            named(smith, &[]),
        ] {
            let kept = corrected_name(&held, &sent);
            assert_eq!(kept.as_ref(), Some(&held), "{sent:?}");
        }
        // A name changed and one left out, or another family name with only some of the given ones that are not the
        // first: for a person.
        for sent in [
            named(smith, &["Bob"]),
            named(smith, &["James", "Bob"]),
            named(smith, &["Robert", "Robert"]),
            named(Some("Jones"), &["Robert"]),
        ] {
            assert_eq!(corrected_name(&held, &sent), None, "{sent:?}");
        }
        // As many names as there are on record is the name said in full: corrected, or put in another order.
        for sent in [
            named(smith, &["Annie", "Rose", "May"]),
            named(smith, &["Robert", "James", "Lee"]),
            named(Some("Jones"), &["Robert", "James", "Lee"]),
        ] {
            assert_eq!(corrected_name(&held, &sent).as_ref(), Some(&sent));
        }
        // The rest of such a message is applied.
        let existing = Patient {
            names: vec![held.clone()],
            ..Patient::default()
        };
        let incoming = Patient {
            names: vec![named(smith, &["Robert"])],
            telecom: vec![Telecom {
                system: "phone".into(),
                value: "01632 960001".into(),
            }],
            ..Patient::default()
        };
        let out = merge_update(&existing, &incoming).unwrap().unwrap();
        assert_eq!(out.names, [held]);
        assert_eq!(out.telecom, incoming.telecom);
    }

    #[test]
    fn an_identifier_of_a_known_system_takes_the_new_value() {
        let incoming = Patient {
            identifiers: vec![Identifier {
                system: "urn:hl7v2:LOCAL".into(),
                value: "M-2".into(),
            }],
            ..Patient::default()
        };
        let out = merge_update(&person(), &incoming).unwrap().unwrap();
        let local: Vec<_> = out
            .identifiers
            .iter()
            .filter(|i| i.system == "urn:hl7v2:LOCAL")
            .collect();
        assert_eq!(local.len(), 1);
        assert_eq!(local[0].value, "M-2");
    }

    /// RV-46, H-021: the record is Ann Smith, female, born 1980-03-14. A message under her number that names somebody
    /// else, with nothing in it to show it is still her, is for a person.
    #[test]
    fn a_disagreeing_person_is_for_a_person_to_decide() {
        let named =
            |family: &str, given: &str, born: Option<&str>, sex: AdministrativeSex| Patient {
                names: vec![HumanName {
                    family: Some(family.into()),
                    given: vec![given.into()],
                }],
                birth_date: born.map(Into::into),
                sex: Some(sex),
                ..Patient::default()
            };
        use AdministrativeSex::{Female, Male};
        let born = Some("1980-03-14");
        let held = named("Smith", "Ann", born, Female);
        for (what, sent) in [
            (
                "other names, no birth date",
                named("Okafor", "Chidi", None, Male),
            ),
            (
                "another family name, no birth date",
                named("Okafor", "Ann", None, Female),
            ),
            (
                "another given name, no birth date",
                named("Smith", "Peter", None, Female),
            ),
            (
                "another given name and sex",
                named("Smith", "Peter", born, Male),
            ),
            (
                "both names, the same birth date",
                named("Okafor", "Chidi", born, Female),
            ),
            (
                "a first name beside an agreeing middle one",
                named("Smith", "Peter Ann", None, Female),
            ),
        ] {
            let e = merge_update(&held, &sent).expect_err(what);
            assert!(e[0].contains("same person"), "{what}: {e:?}");
        }
        // A spelling put right, a name taken on marriage and a given name changed by somebody the birth date and sex
        // still describe are applied as before, and a message with the same names needs no birth date.
        for (what, sent) in [
            ("spelling", named("Smith", "Anne", born, Female)),
            ("marriage", named("Okafor", "Ann", born, Female)),
            ("given name", named("Smith", "Zoe", born, Female)),
            (
                "same names, no birth date",
                named("Smith", "Ann", None, Male),
            ),
        ] {
            assert!(merge_update(&held, &sent).is_ok(), "{what}");
        }
        // With no birth date on the record, another given name has nothing to show it is the same person.
        let undated = named("Smith", "Ann", None, Female);
        assert!(merge_update(&undated, &named("Smith", "Peter", born, Female)).is_err());
    }

    #[test]
    fn a_different_birth_date_or_national_number_is_never_applied() {
        let dob = Patient {
            birth_date: Some("1981-03-14".into()),
            ..Patient::default()
        };
        let e = merge_update(&person(), &dob).unwrap_err();
        assert!(e[0].contains("birth date"), "{e:?}");
        let with_number = Patient {
            identifiers: vec![Identifier {
                system: NATIONAL_NUMBER_SYSTEM.into(),
                value: "4010232137".into(),
            }],
            ..Patient::default()
        };
        let e = merge_update(&person(), &with_number).unwrap_err();
        assert!(e[0].contains("national health number"), "{e:?}");
        // Both at once: both are reported.
        let both = Patient {
            birth_date: Some("1999-01-01".into()),
            ..with_number
        };
        assert_eq!(merge_update(&person(), &both).unwrap_err().len(), 2);
    }

    /// CQ-47: a message never takes away an identifier the record holds without a person.
    #[test]
    fn a_second_identifier_of_a_system_never_overwrites_the_first() {
        let id = |system: &str, value: &str| Identifier {
            system: system.into(),
            value: value.into(),
        };
        let national = |value| id(NATIONAL_NUMBER_SYSTEM, value);
        let with = |identifiers| Patient {
            identifiers,
            ..Patient::default()
        };
        let existing = Patient {
            identifiers: vec![national("9434765919")],
            ..person()
        };
        // The record's number and another: whichever comes first, a person decides.
        for sent in [["9434765919", "4010232137"], ["4010232137", "9434765919"]] {
            let e = merge_update(&existing, &with(sent.map(national).to_vec())).unwrap_err();
            assert!(e[0].contains("national health number"), "{e:?}");
        }
        // Two different numbers for a record with none: neither is chosen.
        let none = person_without_identifiers();
        let both = with(vec![national("9434765919"), national("4010232137")]);
        assert!(merge_update(&none, &both).is_err());
        // The same number written another way changes nothing.
        let spaced = merge_update(&existing, &with(vec![national("943 476 5919")])).unwrap();
        assert_eq!(spaced.map(|p| p.identifiers), None);
        // Several local numbers on either side: none is replaced, new ones are added.
        let held = Patient {
            identifiers: vec![id("urn:hl7v2:LOCAL", "A"), id("urn:hl7v2:LOCAL", "B")],
            ..person()
        };
        let out = merge_update(&held, &with(vec![id("urn:hl7v2:LOCAL", "C")]))
            .unwrap()
            .unwrap();
        assert_eq!(out.identifiers.len(), 3);
        assert_eq!(out.identifiers[..2], held.identifiers);
        let one = Patient {
            identifiers: vec![id("urn:hl7v2:LOCAL", "A")],
            ..person()
        };
        let two = with(vec![id("urn:hl7v2:LOCAL", "B"), id("urn:hl7v2:LOCAL", "C")]);
        let out = merge_update(&one, &two).unwrap().unwrap();
        assert_eq!(out.identifiers.len(), 3);
        assert_eq!(out.identifiers[0], one.identifiers[0]);
    }

    fn person_without_identifiers() -> Patient {
        Patient {
            identifiers: Vec::new(),
            ..person()
        }
    }

    #[test]
    fn a_missing_birth_date_on_the_record_is_filled_in_but_not_changed_later() {
        let existing = Patient {
            birth_date: None,
            ..person()
        };
        let incoming = Patient {
            birth_date: Some("1980-03-14".into()),
            ..Patient::default()
        };
        assert_eq!(
            merge_update(&existing, &incoming)
                .unwrap()
                .unwrap()
                .birth_date
                .as_deref(),
            Some("1980-03-14")
        );
    }

    #[test]
    fn the_feeds_role_may_create_and_update_identity_but_nothing_else_is_asked_of_it() {
        let identity = Resource::PatientIdentity;
        assert!(permitted(identity, policy::Action::Create));
        assert!(permitted(identity, policy::Action::Update));
        assert!(!permitted(identity, policy::Action::Read));
        assert!(!permitted(identity, policy::Action::Export));
        // A feed can report a death and do nothing else with one.
        let death = Resource::DeathAssertion;
        assert!(permitted(death, policy::Action::Create));
        for action in [
            policy::Action::Read,
            policy::Action::Search,
            policy::Action::Update,
        ] {
            assert!(!permitted(death, action));
        }
    }

    #[test]
    fn the_event_and_control_id_are_pulled_from_msh_and_cleaned() {
        let m = "MSH|^~\\&|A|B|C|D|20261021||ADT^A28^ADT_A05|MSG 7|P|2.5\rPID|1";
        assert_eq!(message_ids(m), ("A28".into(), "MSG 7".into()));
        assert_eq!(message_ids("hello"), ("?".into(), "?".into()));
        assert_eq!(message_ids("MSH"), ("?".into(), "?".into()));
        let long = format!("MSH|^~\\&|A|B|C|D|T||ADT^A01|{}|P", "x".repeat(200));
        assert_eq!(message_ids(&long).1.len(), 64);
        let ctl = "MSH|^~\\&|A|B|C|D|T||ADT^A01|a\u{7}b|P";
        assert_eq!(message_ids(ctl).1, "ab");
    }

    /// A small deterministic generator, so a failure can be replayed.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }
        fn below(&mut self, n: usize) -> usize {
            usize::try_from(self.next()).unwrap_or(0) % n.max(1)
        }
    }

    const SAMPLE: &str = "MSH|^~\\&|REG|CLINIC|EPR|HOSP|20261021090000||ADT^A08^ADT_A05|C1|P|2.5\rEVN|A08|20261021090000\rPID|1||M-1^^^LOCAL~9434765919^^^NHS^NH||Smith^Ann^Q||19800314|F|||1 High St^^Leeds^^LS1 4AB||01632960001\r";

    /// Whatever the bytes, reading a message, finding its ids and answering it must not panic, and
    /// an acknowledgement, when there is one, must itself be readable.
    fn exercise(bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let read = hl7_adt::patient_from_adt(&text);
        let _ = message_ids(&text);
        if let Some(ack) = hl7_adt::acknowledgement(&text, &read, "ACK1", "20261021090000") {
            assert!(ack.starts_with("MSH"), "{ack:?}");
        }
    }

    /// The sample with field `n` of the first `seg` segment (`MSH` counted as HL7 counts it) set to `value`.
    fn with_field(seg: &str, n: usize, value: &str) -> String {
        SAMPLE
            .split('\r')
            .map(|line| {
                if !line.starts_with(seg) {
                    return line.to_string();
                }
                let mut f: Vec<String> = line.split('|').map(str::to_string).collect();
                // MSH-1 is the separator itself, so MSH-n is at index n-1; other segments' field n is at index n.
                let at = if seg == "MSH" { n - 1 } else { n };
                while f.len() <= at {
                    f.push(String::new());
                }
                f[at] = value.to_string();
                f.join("|")
            })
            .collect::<Vec<_>>()
            .join("\r")
    }

    const MARKER: &str = "QzMarkerQz";

    /// Every text the reader and the feed's answer produce for `text`, other than the stored message itself.
    fn said(text: &str) -> Vec<String> {
        let read = hl7_adt::patient_from_adt(text);
        let mut out = Vec::new();
        match &read {
            Ok(i) => out.extend(i.warnings.iter().cloned()),
            Err(Rejection::Unsupported(m) | Rejection::NotHl7(m)) => out.push(m.clone()),
            Err(Rejection::Invalid(m) | Rejection::Kept(m)) => out.extend(m.iter().cloned()),
        }
        let who = FeedIdentity {
            agent: "mllp:test".into(),
            peer: None,
            peer_certificate: None,
            kept_answer: KeptAnswer::Reject,
            processing_id: None,
            rules: SenderRules::default(),
        };
        for kept in [false, true] {
            let answer = read.clone().map_err(|r| answer_for(r, kept, &who));
            if let Some(ack) = hl7_adt::acknowledgement(text, &answer, "ACK1", "20261021090000") {
                // The acknowledgement's MSH copies the sender's own MSH-3 to MSH-6 and MSA-2 echoes MSH-10, which the
                // marker never goes in; everything else must not carry it.
                out.extend(
                    ack.split('\r')
                        .filter(|l| l.starts_with("MSA"))
                        .map(str::to_string),
                );
            }
        }
        let (event, _) = message_ids(text);
        out.push(event);
        out
    }

    #[test]
    fn no_message_value_appears_in_a_reason_a_warning_or_an_acknowledgement() {
        // IH-4: the marker in every PID field (as a whole value, and in each of five components and a repetition),
        // in MSH-7, MSH-8 and EVN; never in what the feed says about the message. The structural fields (MSH-3 to
        // 6, MSH-9 to 12) are left out: the acknowledgement and the audit row carry them on purpose.
        let mut cases: Vec<(String, String)> = Vec::new();
        for n in 1..=30 {
            for value in [
                MARKER.to_string(),
                format!("{MARKER}^{MARKER}^{MARKER}^{MARKER}^{MARKER}"),
                format!("x~{MARKER}"),
            ] {
                cases.push((format!("PID-{n} = {value}"), with_field("PID", n, &value)));
            }
        }
        for n in [7, 8] {
            cases.push((format!("MSH-{n}"), with_field("MSH", n, MARKER)));
        }
        for n in 1..=6 {
            cases.push((format!("EVN-{n}"), with_field("EVN", n, MARKER)));
        }
        // And text that does not read as HL7 at all, where the reader's own error is the reason kept.
        for text in [
            MARKER.to_string(),
            format!("MSH{MARKER}"),
            format!("MSH|^~\\&|{MARKER}"),
            format!("{MARKER}\rPID|1||{MARKER}"),
            format!("MSH|^~\\&|A|B|C|D|T||ADT^A28|C9|P|2.5\rPID|1||{MARKER}\u{0}{MARKER}"),
        ] {
            cases.push((format!("unreadable {text:?}"), text));
        }
        let mut leaks = Vec::new();
        for (what, text) in &cases {
            for line in said(text) {
                if line.contains(MARKER) {
                    leaks.push(format!("{what}: {line}"));
                }
            }
        }
        assert!(
            leaks.is_empty(),
            "a message value leaked:\n{}",
            leaks.join("\n")
        );
    }

    #[test]
    fn the_sample_is_readable_so_the_fuzzing_starts_from_something_real() {
        assert!(hl7_adt::patient_from_adt(SAMPLE).is_ok());
    }

    #[test]
    fn a_message_cut_anywhere_or_with_any_one_byte_removed_never_panics() {
        let bytes = SAMPLE.as_bytes();
        for n in 0..=bytes.len() {
            exercise(&bytes[..n]);
            exercise(&bytes[n..]);
            let mut without = bytes.to_vec();
            if n < without.len() {
                without.remove(n);
                exercise(&without);
            }
        }
    }

    #[test]
    fn random_damage_never_panics() {
        let mut rng = Lcg(0x00EC_0DE5);
        let specials: &[u8] = b"|^~\\&\r\n\x0b\x1c\0 ";
        for _ in 0..3_000 {
            let mut m = SAMPLE.as_bytes().to_vec();
            for _ in 0..=rng.below(6) {
                let at = rng.below(m.len() + 1);
                match rng.below(5) {
                    0 if at < m.len() => {
                        m.remove(at);
                    }
                    1 => m.insert(at, specials[rng.below(specials.len())]),
                    2 => m.insert(at, u8::try_from(rng.below(256)).unwrap_or(0)),
                    3 if at < m.len() => m[at] = specials[rng.below(specials.len())],
                    _ => {
                        let end = (at + rng.below(40)).min(m.len());
                        let chunk = m[at..end].to_vec();
                        let to = rng.below(m.len() + 1);
                        for (i, b) in chunk.into_iter().enumerate() {
                            m.insert((to + i).min(m.len()), b);
                        }
                    }
                }
            }
            exercise(&m);
        }
    }

    #[test]
    fn arbitrary_bytes_and_huge_fields_never_panic() {
        let mut rng = Lcg(7);
        for _ in 0..500 {
            let len = rng.below(400);
            let bytes: Vec<u8> = (0..len)
                .map(|_| u8::try_from(rng.below(256)).unwrap_or(0))
                .collect();
            exercise(&bytes);
        }
        let long = "A".repeat(200_000);
        exercise(
            format!("MSH|^~\\&|{long}|X|||||ADT^A08|{long}|P|2.5\rPID|1||{long}\r").as_bytes(),
        );
        exercise(format!("MSH|^~\\&{}\r", "|".repeat(50_000)).as_bytes());
    }

    #[test]
    fn random_frames_are_either_a_frame_an_error_or_more_to_read() {
        use crate::mllp::take_frame;
        let mut rng = Lcg(99);
        for _ in 0..2_000 {
            let len = rng.below(64);
            let mut buf: Vec<u8> = (0..len)
                .map(|_| match rng.below(4) {
                    0 => crate::mllp::VT,
                    1 => crate::mllp::FS,
                    2 => crate::mllp::CR,
                    _ => u8::try_from(rng.below(256)).unwrap_or(0),
                })
                .collect();
            let before = buf.len();
            if let Ok(Some(payload)) = take_frame(&mut buf, 32) {
                assert!(payload.len() <= 32);
                assert!(buf.len() < before, "a frame consumes its bytes");
            }
        }
    }
}

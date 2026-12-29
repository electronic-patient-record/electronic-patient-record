//! The policy engine (SE-1): who may do what to which kind of record, and under which
//! conditions. Pure and deterministic: no I/O, no clock (the caller passes `now`), no panics.
//!
//! Two layers, one engine:
//!
//! 1. **The route gate** ([`gate`]): may this subject *ever* perform this action on this kind of
//!    resource? It runs in middleware for every route, so a route without a policy entry is
//!    refused (see the service's `routes` module). It is coarse role-based access control (RBAC).
//! 2. **The record decision** ([`evaluate`]): may this subject perform this action on *this*
//!    record, given the relationship to the patient, the record's security labels, the purpose of
//!    use, the patient's consent and any break-the-glass grant? It is attribute-based (ABAC) and
//!    is called by a handler once it has loaded the record (`controllers/common.rs` and `adt_feed.rs`
//!    call it today); the tests exercise it too.
//!
//! Rules that hold for every input (and are property-tested across the whole matrix):
//!
//! * Deny by default. A role the engine does not know grants nothing.
//! * There is no delete action: the clinical record is append-only. Withdrawing an entry is
//!   [`Action::MarkEnteredInError`].
//! * Every allow carries [`Obligation::Audit`].
//! * Break-the-glass lifts a missing care relationship and every security label (OQ-PI2, decided 2026-11-25), only for
//!   reads and not an export, only for a treating role, and is always flagged for review. It never overrides a consent
//!   refusal (OQ-PI8).
//! * Without it a subject sees a labelled record unmasked only if its role is on that label's list; otherwise
//!   the decision is an allow with [`Obligation::Mask`] naming the labels to hide.
//!
//! **The permission table, the label lists and the purpose rules below are a first draft by an
//! engineer, not clinical governance.** They are unvalidated guesses that need review by a
//! clinical safety officer and a privacy officer before any real use (tasks AS-1, SE-3, SE-4).

use std::collections::{BTreeMap, BTreeSet};

/// A role a subject can hold, read from the token's `role` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// Doctor or other independent prescriber.
    Clinician,
    /// Nurse or midwife.
    Nurse,
    /// Pharmacist.
    Pharmacist,
    /// Allied health professional (physio, OT, dietitian and so on).
    AlliedHealth,
    /// Front desk: registers and finds patients, sees no clinical content.
    Receptionist,
    /// Clinical administrator: registration, consent records, corrections.
    ClinicalAdmin,
    /// The patient, about their own record.
    Patient,
    /// A proxy (parent, carer) acting for a patient.
    Proxy,
    /// Reads the audit trail; no clinical content.
    Auditor,
    /// A system integration (service account).
    Integrator,
    /// The Clinical Safety Officer: keeps the hazard register and is the only role that can retire a hazard
    /// (`hazard.rs`). Sees no clinical content.
    ClinicalSafetyOfficer,
    /// The clinician on duty, who is accountable for each report of a death that waits for a person
    /// (OQ-BV4). Held alongside `clinician` for a shift; on its own it gives only the death work, so
    /// that the person accountable can always act. Nothing here knows the rota.
    OnDutyClinician,
    /// The Medical Devices Safety Officer: reads the hazard register and raises a hazard. Sees no clinical content, and cannot
    /// record a control or retire a hazard.
    MedicalDevicesSafetyOfficer,
    /// The Medication Safety Officer: reads the hazard register and raises a hazard. Sees no clinical content, and cannot
    /// record a control or retire a hazard.
    MedicationSafetyOfficer,
    /// The Patient Safety Officer: reads the hazard register and raises a hazard. Sees no clinical content, and cannot
    /// record a control or retire a hazard.
    PatientSafetyOfficer,
    /// The Medical Incident Officer: reads the hazard register and raises a hazard. Sees no clinical content, and cannot
    /// record a control or retire a hazard.
    MedicalIncidentOfficer,
    /// Gives vaccinations (WL-7): reads only the subset its view in `electronic-patient-record-domain/src/role_views.toml` names.
    Vaccinator,
    /// Reports on the whole application for auditing, statutory returns, government compliance and a jurisdiction's
    /// legal requirements (AR-1): reads anonymous aggregates only, with small numbers suppressed
    /// (`aggregates.rs`). Never a record, a patient, an identifier or a row of the audit trail.
    AggregateReporter,
}

impl Role {
    /// Every role, in a fixed order.
    pub const ALL: [Role; 18] = [
        Role::Clinician,
        Role::Nurse,
        Role::Pharmacist,
        Role::AlliedHealth,
        Role::Receptionist,
        Role::ClinicalAdmin,
        Role::Patient,
        Role::Proxy,
        Role::Auditor,
        Role::Integrator,
        Role::ClinicalSafetyOfficer,
        Role::OnDutyClinician,
        Role::MedicalDevicesSafetyOfficer,
        Role::MedicationSafetyOfficer,
        Role::PatientSafetyOfficer,
        Role::MedicalIncidentOfficer,
        Role::Vaccinator,
        Role::AggregateReporter,
    ];

    /// The token value for this role (`role=clinician`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Clinician => "clinician",
            Role::Nurse => "nurse",
            Role::Pharmacist => "pharmacist",
            Role::AlliedHealth => "allied-health",
            Role::Receptionist => "receptionist",
            Role::ClinicalAdmin => "clinical-admin",
            Role::Patient => "patient",
            Role::Proxy => "proxy",
            Role::Auditor => "auditor",
            Role::Integrator => "integrator",
            Role::ClinicalSafetyOfficer => "clinical-safety-officer",
            Role::OnDutyClinician => "on-duty-clinician",
            Role::MedicalDevicesSafetyOfficer => "medical-devices-safety-officer",
            Role::MedicationSafetyOfficer => "medication-safety-officer",
            Role::PatientSafetyOfficer => "patient-safety-officer",
            Role::MedicalIncidentOfficer => "medical-incident-officer",
            Role::Vaccinator => "vaccinator",
            Role::AggregateReporter => "aggregate-reporter",
        }
    }

    /// Parse a token value. Unknown values are not roles.
    #[must_use]
    pub fn parse(value: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == value)
    }

    /// Whether the role is one of the safety officers beside the Clinical Safety Officer (first draft, unreviewed).
    #[must_use]
    pub fn safety_officer(self) -> bool {
        matches!(
            self,
            Role::MedicalDevicesSafetyOfficer
                | Role::MedicationSafetyOfficer
                | Role::PatientSafetyOfficer
                | Role::MedicalIncidentOfficer
        )
    }

    /// Whether the role's permissions come only from a view in `electronic-patient-record-domain/src/role_views.toml` (WL-7).
    #[must_use]
    pub fn viewed(self) -> bool {
        matches!(self, Role::Vaccinator)
    }

    /// Whether the role treats patients (and so may use break-the-glass).
    #[must_use]
    pub fn treats(self) -> bool {
        matches!(
            self,
            Role::Clinician | Role::Nurse | Role::Pharmacist | Role::AlliedHealth
        )
    }
}

/// A kind of resource. FHIR names where there is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Resource {
    /// Demographics and identifiers (FHIR `Patient`), and matching them.
    PatientIdentity,
    /// Registering a drill or test record (EC-10, H-033): a made-up patient, whose mark can never be taken off. Asked
    /// beside [`Resource::PatientIdentity`], which governs the record itself once it exists.
    DrillRecord,
    /// FHIR `Encounter`.
    Encounter,
    /// FHIR `Condition`.
    Condition,
    /// What is recorded about conditions in the patient's relatives (EH-3, `entries_store.rs`); FHIR `FamilyMemberHistory`. Separate from `Condition`, because an entry is about a
    /// relative: it is never read as the patient's own problem, and fewer roles read it.
    RelativeHistory,
    /// What laboratories reported that bears on giving or receiving blood, a kidney or marrow (DM-1, `entries_store.rs`).
    /// Separate from `DiagnosticReport`, because an HLA type can show that two people are not related as they believe.
    CompatibilityTyping,
    /// A refusal of treatment, as recorded (RF-5, `treatment_refusals_store.rs`). Not `Consent`, which is a refusal of
    /// disclosure (RF-2). Clinical: it says what a person will not accept, and it is read by those who treat.
    TreatmentRefusal,
    /// Judgements of whether a person can make one decision, now (RF-8, `decision_ability_store.rs`). Clinical, and not
    /// a verdict: each is one person's judgement about one decision at one time.
    DecisionAbility,
    /// Records of asking a person now, and of leaving against advice (RF-10, `asking_now_store.rs`). Clinical: what was
    /// offered, explained, refused and accepted.
    AskingNow,
    /// A refusal of disclosure that the organisation declined (DR-10, `declined_refusals_store.rs`). Not clinical, as
    /// `Consent` is not: who declined it, why, and how the patient was told.
    DeclinedRefusal,
    /// A disclosure to a body outside the organisation (OM-4, DR-9, `disclosures_store.rs`). Not clinical, as `Consent` is
    /// not: what went, to whom, on what basis, and whether the patient was told.
    Disclosure,
    /// The list across patients of disclosures the patient was not told of whose day to look again has come (OM-4):
    /// pointers and days, never what went or why.
    DisclosureReviews,
    /// An implantable device (OM-8, `implants_store.rs`). Clinical: what is in the body, and whether it may be scanned.
    Implant,
    /// Who speaks for a person who cannot, for a decision (RF-9, `speakers_store.rs`). Clinical: whose word counts in care.
    Speakers,
    /// FHIR `Observation`.
    Observation,
    /// A laboratory or imaging result and its sign-off (`results_store.rs`, OR-4 first slice, WL-1).
    /// Separate from `Observation` because a patient and a proxy do not read results until release
    /// rules exist.
    DiagnosticReport,
    /// A completed assessment under a versioned form (`assessments_store.rs`, WL-3); FHIR
    /// `QuestionnaireResponse`.
    QuestionnaireResponse,
    /// FHIR `MedicationRequest`.
    MedicationRequest,
    /// A patient's request to amend a record, and the decision on it (`amendments_store.rs`).
    Amendment,
    /// A reasonable adjustment or communication need (`adjustments_store.rs`). Not clinical in the sense
    /// below: reception must know before the person arrives, and no care relationship applies.
    Adjustment,
    /// A report that a patient has died, and the steps on it (`death_store.rs`). Not clinical in the
    /// sense below: reception must see it before ringing a family, and no care relationship applies.
    DeathAssertion,
    /// The list of reports of a death that wait for a person (OQ-BV4). Ids and times only: the reasons
    /// stay with [`Resource::DeathAssertion`].
    DeathReports,
    /// The list across patients of needs whose date to check has passed (PX-2): pointers, no clinical fact.
    OverdueReviews,
    /// FHIR `AllergyIntolerance`.
    AllergyIntolerance,
    /// FHIR `DocumentReference` / `Composition` (notes).
    Document,
    /// FHIR `Consent`.
    Consent,
    /// FHIR `AuditEvent`: the access log.
    AuditLog,
    /// Who is on a patient's care team, and who is the patient or their proxy (`relationships.rs`).
    CareRelationship,
    /// A merge of two patient records, and its reversal (`links.rs`).
    PatientLink,
    /// HL7 messages the feed refused, waiting for a person (`feed_queue.rs`). They hold patient
    /// data but belong to no patient on record, so no care relationship applies.
    FeedQueue,
    /// Emergency access to a record without a care relationship, and the review of it
    /// (`break_glass.rs`).
    BreakGlass,
    /// The hazard register (`hazard_store.rs`): hazards, their controls and the evidence that one was
    /// removed. It holds no patient data and belongs to no patient.
    Hazard,
    /// Inbound referral messages and the queue of those that did not match (`referral_unmatched.rs`). They
    /// hold patient data but belong to no patient until matched, so no care relationship applies.
    ReferralQueue,
    /// A referral from one team to another, and the loop that closes it (`referrals_store.rs`).
    Referral,
    /// The referrer's own list of referrals that wait for them (`referral_worklist.rs`). Ids and states only,
    /// and only referrals the caller sent, so no care relationship applies; the referral itself opens through
    /// [`Resource::Referral`].
    ReferralWorklist,
    /// A clinician's watch list entries on one patient, with their reasons (WL-6,
    /// `watch_list_store.rs`). Clinical: the reason is why a clinician is concerned.
    WatchList,
    /// One's own watch list across patients (WL-6): pointers only (patient, since, until), no reason,
    /// like the referral worklist. Each entry is read through the patient's route.
    OwnWatchList,
    /// Tasks that rules made for a team (TL-3, `tasks_store.rs`): a team's list across patients, closing a task, and
    /// the dry run of the rules. Pointers only (patient, the rule's own title, due day, the source's kind and id),
    /// like the referral worklist; the record opens through the patient's routes. The route keeps each team's list to
    /// those who hold the team's role.
    Tasks,
    /// Integration tokens (TL-1, `api_tokens_store.rs`): issuing, listing, describing and revoking them. Holds no
    /// patient data; the token itself is never kept.
    ApiToken,
    /// Anonymous aggregates across the whole application (AR-1, `aggregates.rs`): counts with small numbers
    /// suppressed, never a row about a person. Not clinical: no patient is named or reachable through it.
    Aggregates,
}

impl Resource {
    /// Every resource kind, in a fixed order.
    pub const ALL: [Resource; 40] = [
        Resource::PatientIdentity,
        Resource::DrillRecord,
        Resource::Encounter,
        Resource::Condition,
        Resource::RelativeHistory,
        Resource::CompatibilityTyping,
        Resource::TreatmentRefusal,
        Resource::DecisionAbility,
        Resource::AskingNow,
        Resource::DeclinedRefusal,
        Resource::Disclosure,
        Resource::DisclosureReviews,
        Resource::Implant,
        Resource::Speakers,
        Resource::Observation,
        Resource::DiagnosticReport,
        Resource::QuestionnaireResponse,
        Resource::MedicationRequest,
        Resource::Amendment,
        Resource::Adjustment,
        Resource::DeathAssertion,
        Resource::DeathReports,
        Resource::OverdueReviews,
        Resource::AllergyIntolerance,
        Resource::Document,
        Resource::Consent,
        Resource::AuditLog,
        Resource::CareRelationship,
        Resource::PatientLink,
        Resource::FeedQueue,
        Resource::BreakGlass,
        Resource::Hazard,
        Resource::Referral,
        Resource::ReferralQueue,
        Resource::ReferralWorklist,
        Resource::WatchList,
        Resource::OwnWatchList,
        Resource::Tasks,
        Resource::ApiToken,
        Resource::Aggregates,
    ];

    /// A stable name for audit rows and route tables.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Resource::PatientIdentity => "PatientIdentity",
            Resource::DrillRecord => "DrillRecord",
            Resource::Encounter => "Encounter",
            Resource::Condition => "Condition",
            Resource::RelativeHistory => "RelativeHistory",
            Resource::CompatibilityTyping => "CompatibilityTyping",
            Resource::TreatmentRefusal => "TreatmentRefusal",
            Resource::DecisionAbility => "DecisionAbility",
            Resource::AskingNow => "AskingNow",
            Resource::DeclinedRefusal => "DeclinedRefusal",
            Resource::Disclosure => "Disclosure",
            Resource::DisclosureReviews => "DisclosureReviews",
            Resource::Implant => "Implant",
            Resource::Speakers => "Speakers",
            Resource::Observation => "Observation",
            Resource::DiagnosticReport => "DiagnosticReport",
            Resource::QuestionnaireResponse => "QuestionnaireResponse",
            Resource::MedicationRequest => "MedicationRequest",
            Resource::Amendment => "Amendment",
            Resource::Adjustment => "Adjustment",
            Resource::DeathAssertion => "DeathAssertion",
            Resource::DeathReports => "DeathReports",
            Resource::OverdueReviews => "OverdueReviews",
            Resource::AllergyIntolerance => "AllergyIntolerance",
            Resource::Document => "Document",
            Resource::Consent => "Consent",
            Resource::AuditLog => "AuditLog",
            Resource::CareRelationship => "CareRelationship",
            Resource::PatientLink => "PatientLink",
            Resource::FeedQueue => "FeedQueue",
            Resource::BreakGlass => "BreakGlass",
            Resource::Hazard => "Hazard",
            Resource::Referral => "Referral",
            Resource::ReferralQueue => "ReferralQueue",
            Resource::ReferralWorklist => "ReferralWorklist",
            Resource::WatchList => "WatchList",
            Resource::OwnWatchList => "OwnWatchList",
            Resource::Tasks => "Tasks",
            Resource::ApiToken => "ApiToken",
            Resource::Aggregates => "Aggregates",
        }
    }

    /// Parse a name as [`Resource::name`] writes it. Unknown names are not resources.
    #[must_use]
    pub fn parse(name: &str) -> Option<Resource> {
        Resource::ALL.into_iter().find(|r| r.name() == name)
    }

    /// Whether the resource holds clinical content: reading it needs a care relationship.
    #[must_use]
    pub fn clinical(self) -> bool {
        !matches!(
            self,
            Resource::PatientIdentity
                | Resource::DrillRecord
                | Resource::Adjustment
                | Resource::DeathAssertion
                | Resource::DeathReports
                | Resource::OverdueReviews
                | Resource::Consent
                | Resource::DeclinedRefusal
                | Resource::Disclosure
                | Resource::DisclosureReviews
                | Resource::AuditLog
                | Resource::CareRelationship
                | Resource::PatientLink
                | Resource::FeedQueue
                | Resource::BreakGlass
                | Resource::Hazard
                | Resource::ReferralQueue
                | Resource::ReferralWorklist
                | Resource::OwnWatchList
                | Resource::Tasks
                | Resource::ApiToken
                | Resource::Aggregates
        )
    }
}

/// What is being done. There is deliberately no `Delete`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// Read one record.
    Read,
    /// Search or list.
    Search,
    /// Add a new record or version.
    Create,
    /// Change a record (which appends a new version).
    Update,
    /// Withdraw an entry as wrongly recorded; the original stays visible to those allowed to see it.
    MarkEnteredInError,
    /// Bulk export.
    Export,
}

impl Action {
    /// Every action, in a fixed order.
    pub const ALL: [Action; 6] = [
        Action::Read,
        Action::Search,
        Action::Create,
        Action::Update,
        Action::MarkEnteredInError,
        Action::Export,
    ];

    /// A stable name for audit rows.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Action::Read => "read",
            Action::Search => "search",
            Action::Create => "create",
            Action::Update => "update",
            Action::MarkEnteredInError => "entered-in-error",
            Action::Export => "export",
        }
    }

    /// Whether the action only discloses (as opposed to changing the record).
    #[must_use]
    pub fn reads(self) -> bool {
        matches!(self, Action::Read | Action::Search | Action::Export)
    }
}

/// A FHIR confidentiality or sensitivity label on a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Label {
    /// `R`: restricted.
    Restricted,
    /// `V`: very restricted.
    VeryRestricted,
    /// `PSY`: psychiatry.
    Psychiatry,
    /// `HIV`.
    Hiv,
    /// `SUD`: substance use disorder (42 CFR Part 2).
    SubstanceUse,
    /// `ETH`: substance abuse, HL7's older code beside `SUD` (PI-1, H-045). Not ethnicity.
    SubstanceAbuse,
}

impl Label {
    /// Every label, in a fixed order.
    pub const ALL: [Label; 6] = [
        Label::Restricted,
        Label::VeryRestricted,
        Label::Psychiatry,
        Label::Hiv,
        Label::SubstanceUse,
        Label::SubstanceAbuse,
    ];

    /// The FHIR code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Label::Restricted => "R",
            Label::VeryRestricted => "V",
            Label::Psychiatry => "PSY",
            Label::Hiv => "HIV",
            Label::SubstanceUse => "SUD",
            Label::SubstanceAbuse => "ETH",
        }
    }

    /// Parse a FHIR code as [`Label::code`] writes it. Unknown codes are not labels.
    #[must_use]
    pub fn parse(code: &str) -> Option<Label> {
        Label::ALL.into_iter().find(|l| l.code() == code)
    }

    /// Roles that see a record with this label unmasked, before the patient's consent is applied.
    fn unmasked_for(self) -> &'static [Role] {
        use Role::{AlliedHealth, Clinician, Nurse, Patient, Pharmacist};
        match self {
            Label::Restricted => &[Clinician, Nurse, Pharmacist, AlliedHealth, Patient],
            Label::VeryRestricted => &[Clinician, Patient],
            Label::Psychiatry => &[Clinician, Nurse, AlliedHealth, Patient],
            Label::Hiv => &[Clinician, Nurse, Pharmacist, Patient],
            Label::SubstanceUse => &[Clinician, Patient],
            Label::SubstanceAbuse => &[Clinician, Patient],
        }
    }
}

/// How the subject relates to the patient the record belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Relationship {
    /// No established relationship.
    None,
    /// On the patient's care team.
    CareTeam,
    /// Involved in an active encounter with the patient.
    ActiveEncounter,
    /// The subject is the patient.
    SelfPatient,
    /// The subject is a registered proxy for the patient.
    Proxy,
}

impl Relationship {
    /// Whether this counts as a legitimate treating relationship.
    #[must_use]
    pub fn treating(self) -> bool {
        matches!(self, Relationship::CareTeam | Relationship::ActiveEncounter)
    }
}

/// Why the data is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    /// Direct care.
    Treatment,
    /// An emergency.
    Emergency,
    /// Running the service (registration, scheduling, corrections).
    Operations,
    /// Billing or claims.
    Payment,
    /// Research or other secondary use.
    Research,
    /// The patient or proxy looking at their own record.
    PatientAccess,
    /// Reviewing the audit trail.
    Audit,
    /// Anonymous aggregate reporting across the application: audits of the service as a whole, statutory and
    /// government returns, a jurisdiction's legal requirements (AR-1). Never about one person.
    Reporting,
}

impl Purpose {
    /// Parse a purpose-of-use code as sent in `X-Purpose-Of-Use`.
    #[must_use]
    pub fn parse(code: &str) -> Option<Purpose> {
        Some(match code {
            "treatment" => Purpose::Treatment,
            "emergency" => Purpose::Emergency,
            "operations" => Purpose::Operations,
            "payment" => Purpose::Payment,
            "research" => Purpose::Research,
            "patient-access" => Purpose::PatientAccess,
            "audit" => Purpose::Audit,
            "reporting" => Purpose::Reporting,
            _ => return None,
        })
    }

    /// The code, as recorded in the audit trail.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Purpose::Treatment => "treatment",
            Purpose::Emergency => "emergency",
            Purpose::Operations => "operations",
            Purpose::Payment => "payment",
            Purpose::Research => "research",
            Purpose::PatientAccess => "patient-access",
            Purpose::Audit => "audit",
            Purpose::Reporting => "reporting",
        }
    }
}

/// The patient's recorded consent for this access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Consent {
    /// Nothing recorded: the default rules apply.
    NotRecorded,
    /// The patient permits the disclosure.
    Permit,
    /// The patient refuses it.
    Deny,
}

/// A time-boxed break-the-glass grant (`break_glass.rs` stores them; here it is only checked).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakGlass {
    /// The reason the subject gave. Must not be blank.
    pub reason: String,
    /// Unix seconds at which the grant ends.
    pub expires_at: i64,
}

/// The subject: roles from the token's `role` attribute.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subject {
    /// Roles held. Values the engine does not know were dropped, so they grant nothing.
    pub roles: BTreeSet<Role>,
    /// Organisations the token names, from its `organisation` attribute: short lowercase tokens
    /// only (anything else is dropped, since it ends up in the audit trail and the patient's log).
    /// With Keycloak the attribute comes from the role map, so an organisation is a realm role
    /// that `role-map.json` maps to `{"organisation": ["…"]}`.
    pub organisations: BTreeSet<String>,
    /// The scopes an integration token holds (TL-1): `None` for a person, whose roles alone decide; `Some` for a token,
    /// which may then do only what its roles allow **and** a scope names ([`scope_word`]). An empty set allows nothing.
    pub scopes: Option<BTreeSet<String>>,
}

impl Subject {
    /// Roles from a token's attributes: every value of the `role` attribute that is a known role.
    #[must_use]
    pub fn from_attrs(attrs: &BTreeMap<String, Vec<String>>) -> Subject {
        let roles = attrs
            .get("role")
            .into_iter()
            .flatten()
            .filter_map(|v| Role::parse(v))
            .collect();
        let organisations = attrs
            .get("organisation")
            .into_iter()
            .flatten()
            .filter(|v| {
                !v.is_empty()
                    && v.len() <= 64
                    && v.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            .cloned()
            .collect();
        Subject {
            roles,
            organisations,
            scopes: None,
        }
    }

    /// Whether the subject's scopes, if it has any, name `action` on `resource`. A person (no scopes) always passes.
    #[must_use]
    pub fn scoped(&self, resource: Resource, action: Action) -> bool {
        self.scopes
            .as_ref()
            .is_none_or(|held| held.contains(&scope_word(resource, action)))
    }
}

/// A resource's name as a scope word: `PatientIdentity` is `patient-identity`.
fn kebab(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The scope word for `action` on `resource` (TL-1): `patient-identity:create`.
#[must_use]
pub fn scope_word(resource: Resource, action: Action) -> String {
    format!("{}:{}", kebab(resource.name()), action.name())
}

/// What the caller must do if the decision is an allow.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Obligation {
    /// Write an audit row for the access.
    Audit,
    /// Hide content carrying these labels and show "restricted information exists".
    Mask(BTreeSet<Label>),
    /// The access used break-the-glass for this reason; flag the audit row.
    BreakTheGlass(String),
    /// Tell the privacy officer in real time.
    NotifyPrivacyOfficer,
}

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenyReason {
    /// No role of the subject permits this action on this kind of resource.
    NotPermitted,
    /// The purpose of use does not fit the role.
    PurposeNotAllowed,
    /// There is no care relationship (see `btg_offer`).
    NoRelationship,
    /// The patient refuses this disclosure.
    ConsentDenied,
}

/// The engine's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Allowed, subject to the obligations.
    Allow(Vec<Obligation>),
    /// Refused. `btg_offer` says break-the-glass could lift the refusal.
    Deny {
        /// Why.
        reason: DenyReason,
        /// Whether to offer break-the-glass.
        btg_offer: bool,
    },
}

impl Decision {
    /// Whether this is an allow.
    #[must_use]
    pub fn allowed(&self) -> bool {
        matches!(self, Decision::Allow(_))
    }
}

/// What `role` may do to `resource`, from the role table: for a ceiling built on it, such as the scopes an integration
/// token may hold (TL-1), which can never reach further than the integrator role.
#[must_use]
pub fn permitted_actions(role: Role, resource: Resource) -> &'static [Action] {
    permitted(role, resource)
}

/// What a role may do to a kind of resource. The whole RBAC table.
fn permitted(role: Role, resource: Resource) -> &'static [Action] {
    use Action::{Create, Export, MarkEnteredInError as Eie, Read, Search, Update};
    use Resource::{
        Adjustment as Adjust, AllergyIntolerance as Allergy, Amendment, ApiToken as Tokens,
        AskingNow as Asking, AuditLog, BreakGlass as Glass, CareRelationship as Rel,
        CompatibilityTyping as Typing, Condition, Consent as Cons, DeathAssertion as Death,
        DeathReports as Deaths, DecisionAbility as Ability, DeclinedRefusal as Declined,
        DiagnosticReport as Results, Disclosure as Disclosed, DisclosureReviews as DisclosedDue,
        Document, DrillRecord as Drill, Encounter, FeedQueue as Queue, Hazard, Implant as Implants,
        MedicationRequest as Meds, Observation, OverdueReviews as Overdue,
        OwnWatchList as OwnWatch, PatientIdentity as Identity, PatientLink as Link,
        QuestionnaireResponse as Assess, Referral, ReferralQueue as RefQueue,
        ReferralWorklist as Worklist, RelativeHistory as Relatives, Speakers, Tasks,
        TreatmentRefusal as Refusal, WatchList as Watch,
    };
    match (role, resource) {
        // Clinicians: full clinical work, and register or correct identity.
        (Role::Clinician, Identity) => &[Read, Search, Create, Update],
        (Role::Clinician, Encounter | Condition | Observation | Meds | Allergy | Document) => {
            &[Read, Search, Create, Update, Eie]
        }
        (Role::Clinician, Cons) => &[Read],
        // Relative history (EH-3, unreviewed): those who take a history record it; only a clinician retracts an entry.
        // A pharmacist does not need it, and a patient or proxy reads none until it is decided what may be shown of
        // facts about relatives.
        (Role::Clinician, Relatives) => &[Read, Search, Create, Update, Eie],
        // Compatibility typing (DM-1, unreviewed): a clinician keeps the reports and a nurse reads them. Nobody else: a
        // type can show who is and is not related, and no patient view exists.
        (Role::Clinician, Typing) => &[Read, Search, Create, Update, Eie],
        (Role::Nurse, Typing) => &[Read, Search],
        (Role::Nurse | Role::AlliedHealth, Relatives) => &[Read, Search, Create, Update],
        // Refusals of treatment (RF-5, unreviewed): those who treat record and read them, because a person says "no" to
        // whoever is there; only a clinician marks one entered in error. A pharmacist reads. A patient and a proxy read none
        // until it is decided what they are shown (RF-7), and an administrator has no care relationship.
        (Role::Clinician, Refusal) => &[Read, Search, Create, Update, Eie],
        (Role::Nurse | Role::AlliedHealth, Refusal) => &[Read, Search, Create, Update],
        (Role::Pharmacist, Refusal) => &[Read, Search],
        // Whether a person can decide (RF-8, unreviewed): those who treat record a judgement and read them; only a
        // clinician marks one entered in error; a pharmacist reads. A judgement is never changed, so there is no Update.
        (Role::Clinician, Ability) => &[Read, Search, Create, Eie],
        (Role::Nurse | Role::AlliedHealth, Ability) => &[Read, Search, Create],
        (Role::Pharmacist, Ability) => &[Read, Search],
        // Asking now, and leaving against advice (RF-10, unreviewed): as a judgement of whether a person can decide.
        (Role::Clinician, Asking) => &[Read, Search, Create, Eie],
        (Role::Nurse | Role::AlliedHealth, Asking) => &[Read, Search, Create],
        (Role::Pharmacist, Asking) => &[Read, Search],
        // A declined refusal of disclosure (DR-10, unreviewed): the clinical administrator, who keeps consents, records one
        // and marks one entered in error; the patient reads their own, as they must be told; a clinician reads.
        (Role::ClinicalAdmin, Declined) => &[Read, Search, Create, Eie],
        (Role::Patient | Role::Clinician, Declined) => &[Read, Search],
        // A disclosure outside (OM-4, unreviewed): the clinical administrator records one, records that the patient was
        // told (an `Update`) and marks one entered in error; a clinician records and reads, since a clinician may make
        // one (safeguarding); the patient, and a proxy whose terms list the access log (decided 2026-12-09), read their
        // own, and the route shows them only those the patient was told about. Only the treating team records one not
        // told: the route asks, not this table.
        (Role::ClinicalAdmin, Disclosed) => &[Read, Search, Create, Update, Eie],
        (Role::Clinician, Disclosed) => &[Read, Search, Create],
        (Role::Patient | Role::Proxy, Disclosed) => &[Read, Search],
        // Disclosures to look at again (OM-4): the clinical administrator, who alone records that a patient was told.
        (Role::ClinicalAdmin, DisclosedDue) => &[Search],
        // Who speaks for a person (RF-9, unreviewed): those who treat record and change entries; only a clinician marks one
        // entered in error; a pharmacist reads.
        // Implants (OM-8, unreviewed): those who treat record and change them; only a clinician marks one entered in
        // error; a pharmacist reads; the patient and a proxy read their own.
        (Role::Clinician, Implants) => &[Read, Search, Create, Update, Eie],
        (Role::Nurse | Role::AlliedHealth, Implants) => &[Read, Search, Create, Update],
        (Role::Pharmacist | Role::Patient | Role::Proxy, Implants) => &[Read, Search],
        (Role::Clinician, Speakers) => &[Read, Search, Create, Update, Eie],
        (Role::Nurse | Role::AlliedHealth, Speakers) => &[Read, Search, Create, Update],
        (Role::Pharmacist, Speakers) => &[Read, Search],
        // Results (OR-4 first slice, WL-1, unreviewed): a clinician files, corrects and signs off (a
        // sign-off is an `Update`); a nurse, pharmacist or allied professional reads. No feed files them
        // yet (an integration has no care relationship), and a patient or proxy reads none until release
        // rules exist.
        (Role::Clinician, Results) => &[Read, Search, Create, Update, Eie],
        (Role::Nurse | Role::Pharmacist | Role::AlliedHealth, Results) => &[Read, Search],
        // Assessments under versioned forms (WL-3, unreviewed): those who assess record them; a pharmacist
        // reads. An assessment is never changed, so there is no Update; only a clinician marks one entered in error.
        (Role::Clinician, Assess) => &[Read, Search, Create, Eie],
        (Role::Nurse | Role::AlliedHealth, Assess) => &[Read, Search, Create],
        (Role::Pharmacist, Assess) => &[Read, Search],
        // Amendments: a clinician reads and decides; the patient asks, withdraws and disagrees. Which
        // step belongs to which role is checked by the route.
        (Role::Clinician, Amendment) => &[Read, Search, Update],
        (Role::Patient, Amendment) => &[Read, Search, Create, Update],
        // Reasonable adjustments (PA-6, PX-1, unreviewed): anyone who meets patients reads and records
        // them. A patient reads and corrects their own, because the first step is to ask them; a proxy
        // with the scope reads. Both act only through their own relationship.
        (Role::Patient, Adjust) => &[Read, Search, Create, Update],
        (Role::Proxy, Adjust) => &[Read, Search],
        (
            Role::Clinician
            | Role::Nurse
            | Role::Pharmacist
            | Role::AlliedHealth
            | Role::Receptionist
            | Role::ClinicalAdmin
            | Role::OnDutyClinician,
            Adjust,
        ) => &[Read, Search, Create, Update],
        // Overdue checks across patients (PX-2, decided by the maintainer, not yet reviewed): the on-duty
        // clinician owns the list, and nobody else reads it.
        (Role::OnDutyClinician, Overdue) => &[Search],
        // Death assertions (OQ-BV2, decided by the maintainer, not yet reviewed): any member of staff
        // may report and read the one answer; a clinician or nurse reads the assertions and takes a
        // step; the route keeps withdrawal to a clinician. An integration can only report.
        (Role::Clinician | Role::Nurse | Role::OnDutyClinician, Death) => {
            &[Read, Search, Create, Update]
        }
        (
            Role::Pharmacist | Role::AlliedHealth | Role::Receptionist | Role::ClinicalAdmin,
            Death,
        ) => &[Read, Create],
        (Role::Integrator, Death) => &[Create],
        // The list of reports that wait (OQ-BV4, decided by the maintainer, not yet reviewed): clinicians,
        // nurses and administrators are alerted; the on-duty clinician is accountable.
        (Role::Clinician | Role::Nurse | Role::ClinicalAdmin | Role::OnDutyClinician, Deaths) => {
            &[Search]
        }
        // Referrals: a treating role sends and answers them (which step belongs to the sender and
        // which to the recipient is checked by the route, OQ-PC2); the patient and a proxy only read.
        (Role::Clinician | Role::Nurse | Role::AlliedHealth, Referral) => {
            &[Read, Search, Create, Update]
        }
        (Role::Patient | Role::Proxy, Referral) => &[Read, Search],
        // The referrer's own worklist (assumed, awaiting the maintainer, OQ-PC5): a treating sender lists what
        // came back and says they have seen it. Nobody else has one.
        (Role::Clinician | Role::Nurse | Role::AlliedHealth, Worklist) => &[Search, Update],
        // Watch lists (WL-6, unreviewed): those who treat add a patient with a reason, read who is
        // watching a patient and why, and end their own entries (the route keeps ending to the owner);
        // each lists their own, as pointers.
        (Role::Clinician | Role::Nurse | Role::AlliedHealth, Watch) => {
            &[Read, Search, Create, Update]
        }
        (Role::Clinician | Role::Nurse | Role::AlliedHealth, OwnWatch) => &[Search],
        // Tasks from rules (TL-3, assumed, awaiting the maintainer, OQ-TL3): any member of staff lists and closes
        // the tasks of a team, and the route keeps that to the team whose role they hold. The dry run (Read) shows
        // what rules would make and holds no patient data: a clinician, the on-duty clinician and the Clinical
        // Safety Officer, who would approve a rule, run it.
        (Role::Clinician | Role::OnDutyClinician, Tasks) => &[Read, Search, Update],
        (
            Role::Nurse
            | Role::Pharmacist
            | Role::AlliedHealth
            | Role::Receptionist
            | Role::ClinicalAdmin,
            Tasks,
        ) => &[Search, Update],
        (Role::ClinicalSafetyOfficer, Tasks) => &[Read],
        // Integration tokens (TL-1, assumed, awaiting the maintainer, OQ-TL4): the clinical administrator, who already
        // keeps the feed and the referral queue, issues, lists, describes and revokes them. Nobody else, and a token
        // can never manage tokens.
        (Role::ClinicalAdmin, Tokens) => &[Read, Search, Create, Update],
        // Nurses: record care; cannot withdraw others' entries; read-only on prescriptions.
        (Role::Nurse, Identity) => &[Read, Search],
        (Role::Nurse, Encounter | Condition | Observation | Allergy | Document) => {
            &[Read, Search, Create, Update]
        }
        (Role::Nurse, Meds) => &[Read, Search],
        (Role::Nurse, Cons) => &[Read],
        // Pharmacists: read the clinical picture; act on prescriptions.
        (Role::Pharmacist, Identity) => &[Read, Search],
        (Role::Pharmacist, Meds) => &[Read, Search, Update],
        (Role::Pharmacist, Condition | Observation | Allergy) => &[Read, Search],
        // Allied health: record their own work.
        (Role::AlliedHealth, Identity) => &[Read, Search],
        (Role::AlliedHealth, Encounter | Observation | Condition | Document) => {
            &[Read, Search, Create, Update]
        }
        // Reception: identity only, never clinical content.
        (Role::Receptionist, Identity) => &[Read, Search, Create, Update],
        // Clinical admin: identity and consent records. No clinical content: that would need a care
        // relationship an administrator does not have.
        (Role::ClinicalAdmin, Identity) => &[Read, Search, Create, Update],
        // A drill record: the administrator alone (EC-10, decided by the maintainer 2026-12-25). A real patient made a
        // drill by mistake is found by no ordinary search, and the mark cannot be taken off (H-033).
        (Role::ClinicalAdmin, Drill) => &[Create],
        (Role::ClinicalAdmin, Cons) => &[Read, Search, Create, Update],
        // Only an administrator says who is a patient's team, self or proxy: never the person
        // who would gain access by it.
        (Role::ClinicalAdmin, Rel) => &[Read, Search, Create, Update],
        // Merging two records is an administrator's act; a clinician may see that one happened.
        (Role::ClinicalAdmin, Link) => &[Read, Search, Create, Update],
        (Role::Clinician, Link) => &[Read],
        // Refused feed messages: an administrator reads and closes them. They are patient data, so
        // no one else sees them, and the feed itself can never read its own refusals back.
        (Role::ClinicalAdmin, Queue) => &[Read, Search, Update],
        // Inbound referral messages and their queue (assumed, awaiting the maintainer): an integration sends,
        // the clinical administrator reads and clears. The messages can hold a result or a decision.
        (Role::Integrator, RefQueue) => &[Create],
        (Role::ClinicalAdmin, RefQueue) => &[Read, Search, Update],
        // Break-the-glass: a treating role may open a grant (the engine then lifts only the missing
        // care relationship). Reviewing grants is the auditor's, who also sees the access trail.
        (Role::Clinician | Role::Nurse | Role::Pharmacist | Role::AlliedHealth, Glass) => &[Create],
        (Role::Auditor, Glass) => &[Read, Search, Update],
        // The patient: read their own record and manage their own consent; see who looked.
        (Role::Patient, Identity) => &[Read],
        (Role::Patient, Encounter | Condition | Observation | Meds | Allergy | Document) => {
            &[Read, Search]
        }
        (Role::Patient, Cons) => &[Read, Search, Create, Update],
        (Role::Patient, AuditLog) => &[Read, Search],
        // A proxy: read-only, no consent changes, no access log.
        (Role::Proxy, Identity) => &[Read],
        (Role::Proxy, Encounter | Condition | Observation | Meds | Allergy | Document) => {
            &[Read, Search]
        }
        // The hazard register: the Clinical Safety Officer keeps it; clinicians raise hazards, record
        // controls and reopen; the auditor reads. Which step belongs to which role is checked by the
        // route: only the Clinical Safety Officer retires a hazard (`hazard.rs`).
        (Role::ClinicalSafetyOfficer, Hazard) => &[Read, Search, Create, Update],
        (Role::Clinician, Hazard) => &[Read, Search, Create, Update],
        // The other safety officers (a first draft, not reviewed): they read the register and raise a
        // hazard. A control or a reopening stays with a clinician, and no clinical content reaches them.
        (r, Hazard) if r.safety_officer() => &[Read, Search, Create],
        (Role::Auditor, Hazard) => &[Read, Search],
        // The auditor: the audit trail only.
        (Role::Auditor, AuditLog) => &[Read, Search, Export],
        // The aggregate reporter: anonymous aggregates across the application, and nothing else (AR-1). No other
        // role reads them, so holding this role beside another never mixes a count with a record.
        (Role::AggregateReporter, Resource::Aggregates) => &[Read],
        // Integrations: find patients, and feed identity in (an ADT feed over MLLP or HL7/FHIR
        // push): create and correct demographics. Never read a record back, never any clinical
        // content, no export until consent (SE-2).
        (Role::Integrator, Identity) => &[Search, Create, Update],
        // A role with a view reads and searches what its view names, and nothing else (WL-7). The
        // subset is data: `electronic-patient-record-domain/src/role_views.toml`, read by `role_views.rs`.
        (r, resource) if r.viewed() && crate::role_views::reads(r, resource) => &[Read, Search],
        _ => &[],
    }
}

/// Which purposes of use fit a role.
fn purpose_fits(role: Role, purpose: Purpose) -> bool {
    use Purpose::{Audit, Emergency, Operations, PatientAccess, Treatment};
    match role {
        Role::Clinician
        | Role::Nurse
        | Role::Pharmacist
        | Role::AlliedHealth
        | Role::OnDutyClinician => {
            matches!(purpose, Treatment | Emergency | Operations)
        }
        Role::Receptionist | Role::ClinicalAdmin | Role::Integrator | Role::Vaccinator => {
            matches!(purpose, Operations | Treatment)
        }
        Role::Patient | Role::Proxy => purpose == PatientAccess,
        Role::Auditor => purpose == Audit,
        Role::AggregateReporter => purpose == Purpose::Reporting,
        Role::ClinicalSafetyOfficer
        | Role::MedicalDevicesSafetyOfficer
        | Role::MedicationSafetyOfficer
        | Role::PatientSafetyOfficer
        | Role::MedicalIncidentOfficer => purpose == Operations,
    }
}

/// The route gate: may a subject holding `roles` ever do `action` to `resource`?
#[must_use]
pub fn gate(subject: &Subject, resource: Resource, action: Action) -> bool {
    subject.scoped(resource, action)
        && subject
            .roles
            .iter()
            .any(|r| permitted(*r, resource).contains(&action))
}

/// Everything the record decision looks at.
#[derive(Debug, Clone)]
pub struct Request {
    /// Who.
    pub subject: Subject,
    /// What kind of record.
    pub resource: Resource,
    /// Doing what.
    pub action: Action,
    /// The record's security labels (empty for none).
    pub labels: BTreeSet<Label>,
    /// The subject's relationship to the patient.
    pub relationship: Relationship,
    /// Why.
    pub purpose: Purpose,
    /// The patient's consent for this disclosure.
    pub consent: Consent,
    /// A break-the-glass grant, if the subject holds one.
    pub break_glass: Option<BreakGlass>,
    /// Now, in unix seconds.
    pub now: i64,
}

/// The record decision. See the module notes for the rules.
#[must_use]
pub fn evaluate(request: &Request) -> Decision {
    // A token reaches only what a scope names (TL-1), whatever its roles allow.
    if !request.subject.scoped(request.resource, request.action) {
        return deny(DenyReason::NotPermitted, false);
    }
    let mut best: Option<Decision> = None;
    for role in &request.subject.roles {
        let decision = evaluate_role(*role, request);
        best = Some(match (best, decision) {
            (None, d) => d,
            // An allow beats a deny; among allows, the one hiding least wins.
            (Some(Decision::Allow(a)), Decision::Allow(b)) => {
                Decision::Allow(if masked(&b) < masked(&a) { b } else { a })
            }
            (Some(Decision::Allow(a)), Decision::Deny { .. }) => Decision::Allow(a),
            (Some(Decision::Deny { .. }), d @ Decision::Allow(_)) => d,
            // Among denials, prefer the one that offers break-the-glass.
            (Some(a @ Decision::Deny { .. }), b @ Decision::Deny { .. }) => {
                if matches!(
                    b,
                    Decision::Deny {
                        btg_offer: true,
                        ..
                    }
                ) {
                    b
                } else {
                    a
                }
            }
        });
    }
    best.unwrap_or(Decision::Deny {
        reason: DenyReason::NotPermitted,
        btg_offer: false,
    })
}

/// Sum mask sizes separately so the boundary is testable without allocating the sets.
fn masked_count(mut sizes: impl Iterator<Item = usize>) -> usize {
    // ARITH-2: a count too large for usize hides more than any representable count, so it sorts last.
    sizes
        .try_fold(0_usize, |acc, size| acc.checked_add(size))
        .unwrap_or(usize::MAX)
}

/// How many labels the `Mask` obligations hide, and whether break-the-glass was needed. [`evaluate`] uses it to prefer,
/// among a subject's roles that allow the access, the decision that hides least, and among those one that needs no
/// break-the-glass.
fn masked(obligations: &[Obligation]) -> (usize, bool) {
    let hidden = masked_count(obligations.iter().filter_map(|o| match o {
        Obligation::Mask(labels) => Some(labels.len()),
        _ => None,
    }));
    let glass = obligations
        .iter()
        .any(|o| matches!(o, Obligation::BreakTheGlass(_)));
    (hidden, glass)
}

/// A refusal. `btg_offer` says break-the-glass could lift it.
fn deny(reason: DenyReason, btg_offer: bool) -> Decision {
    Decision::Deny { reason, btg_offer }
}

/// The record decision for one role. In order: the role may do the action to the resource at all; the purpose fits the
/// role; a patient or proxy acts only through their own relationship; a refused consent stops every disclosure to
/// anyone but the patient, and break-the-glass does not lift it; clinical content needs a care relationship, or an
/// unexpired break-the-glass grant with a reason for a treating role reading it; then security labels the role may not
/// see become a `Mask` obligation (substance-use records also need the patient's consent), unless there is such a grant,
/// which shows them. Every allow carries `Audit`, and one that a grant was needed for says so.
fn evaluate_role(role: Role, r: &Request) -> Decision {
    if !permitted(role, r.resource).contains(&r.action) {
        return deny(DenyReason::NotPermitted, false);
    }
    if !purpose_fits(role, r.purpose) {
        return deny(DenyReason::PurposeNotAllowed, false);
    }

    // The patient and proxy roles work only through their own relationship.
    let own = match role {
        Role::Patient => Some(Relationship::SelfPatient),
        Role::Proxy => Some(Relationship::Proxy),
        _ => None,
    };
    if let Some(needed) = own
        && r.relationship != needed
    {
        return deny(DenyReason::NoRelationship, false);
    }

    // A refused consent stops every disclosure to someone other than the patient. Break-the-glass
    // does not lift it. It does not stop a write (decided by the maintainer 2026-12-23): `write_answers.rs` in the service
    // keeps what the writer may not read out of the answer.
    if r.action.reads() && r.consent == Consent::Deny && role != Role::Patient {
        return deny(DenyReason::ConsentDenied, false);
    }

    let mut obligations = vec![Obligation::Audit];

    // What a grant may lift, and a grant that lifts it now.
    let btg_eligible =
        r.resource.clinical() && role.treats() && r.action.reads() && r.action != Action::Export;
    let grant = r.break_glass.as_ref().filter(|grant| {
        btg_eligible && !grant.reason.trim().is_empty() && grant.expires_at > r.now
    });
    let mut glass = false;

    // Clinical content needs a care relationship (or break-the-glass for a treating role).
    if r.resource.clinical() && own.is_none() && !r.relationship.treating() {
        if grant.is_none() {
            return deny(DenyReason::NoRelationship, btg_eligible);
        }
        glass = true;
    }

    // Labels: hide what this role may not see. Substance-use records also need the patient's
    // consent for anyone but the patient (42 CFR Part 2).
    if r.action.reads() {
        let hidden: BTreeSet<Label> = r
            .labels
            .iter()
            .copied()
            .filter(|label| {
                let listed = label.unmasked_for().contains(&role);
                let part2 = matches!(*label, Label::SubstanceUse | Label::SubstanceAbuse)
                    && role != Role::Patient
                    && r.consent != Consent::Permit;
                !listed || part2
            })
            .collect();
        // In an emergency everything is shown, to someone with a relationship as to someone without: a colleague on the
        // team does not see less than a stranger.
        if !hidden.is_empty() && grant.is_some() {
            glass = true;
        } else if !hidden.is_empty() {
            obligations.push(Obligation::Mask(hidden));
        }
    }
    if let Some(grant) = grant.filter(|_| glass) {
        obligations.push(Obligation::BreakTheGlass(grant.reason.trim().to_string()));
        obligations.push(Obligation::NotifyPrivacyOfficer);
    }
    Decision::Allow(obligations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_counts_reach_the_limit_and_rank_overflow_last() {
        let max = usize::MAX;
        assert_eq!(masked_count([max - 2, 1].into_iter()), max - 1);
        assert_eq!(masked_count([max - 1, 1].into_iter()), max);
        assert_eq!(masked_count([max - 1, 2].into_iter()), max, "ARITH-2");
        assert_eq!(masked_count([max, 1, 1].into_iter()), max);
        assert_eq!(masked(&[]), (0, false));
        let mut obligations = vec![
            Obligation::Audit,
            Obligation::Mask([Label::Restricted, Label::Hiv].into()),
            Obligation::NotifyPrivacyOfficer,
            Obligation::Mask([Label::Psychiatry].into()),
        ];
        assert_eq!(masked(&obligations), (3, false));
        obligations.push(Obligation::BreakTheGlass("emergency".into()));
        assert_eq!(masked(&obligations), (3, true));
    }

    #[test]
    fn only_the_clinical_administrator_lists_disclosures_to_look_at_again() {
        for role in Role::ALL {
            assert_eq!(
                gate(
                    &subject(&[role]),
                    Resource::DisclosureReviews,
                    Action::Search
                ),
                role == Role::ClinicalAdmin,
                "{role:?}"
            );
        }
        assert!(!Resource::DisclosureReviews.clinical());
    }

    #[test]
    fn only_the_clinical_administrator_registers_a_drill_record() {
        for role in Role::ALL {
            for action in Action::ALL {
                assert_eq!(
                    gate(&subject(&[role]), Resource::DrillRecord, action),
                    role == Role::ClinicalAdmin && action == Action::Create,
                    "{role:?} {action:?}"
                );
            }
        }
        assert!(!Resource::DrillRecord.clinical());
    }

    #[test]
    fn only_the_on_duty_clinician_reads_overdue_checks_and_can_act_on_them() {
        for role in Role::ALL {
            let on_duty = role == Role::OnDutyClinician;
            assert_eq!(
                gate(&subject(&[role]), Resource::OverdueReviews, Action::Search),
                on_duty,
                "{role:?}"
            );
        }
        let duty = subject(&[Role::OnDutyClinician]);
        for action in [Action::Read, Action::Search, Action::Update] {
            assert!(gate(&duty, Resource::Adjustment, action));
        }
    }

    #[test]
    fn a_safety_officer_reads_and_raises_hazards_and_reaches_nothing_else() {
        let officers: Vec<Role> = Role::ALL
            .into_iter()
            .filter(|r| r.safety_officer())
            .collect();
        assert_eq!(officers.len(), 4);
        for role in officers {
            assert_eq!(Role::parse(role.as_str()), Some(role));
            for resource in Resource::ALL {
                let actions = permitted(role, resource);
                if resource == Resource::Hazard {
                    assert_eq!(actions, &[Action::Read, Action::Search, Action::Create]);
                } else {
                    assert!(actions.is_empty(), "{role:?} on {resource:?}");
                }
            }
            assert!(!role.treats());
            assert!(purpose_fits(role, Purpose::Operations));
            assert!(!purpose_fits(role, Purpose::Treatment));
        }
    }

    fn subject(roles: &[Role]) -> Subject {
        Subject {
            roles: roles.iter().copied().collect(),
            ..Subject::default()
        }
    }

    fn request(role: Role, resource: Resource, action: Action) -> Request {
        Request {
            subject: subject(&[role]),
            resource,
            action,
            labels: BTreeSet::new(),
            relationship: match role {
                Role::Patient => Relationship::SelfPatient,
                Role::Proxy => Relationship::Proxy,
                _ => Relationship::CareTeam,
            },
            purpose: match role {
                Role::Patient | Role::Proxy => Purpose::PatientAccess,
                Role::Auditor => Purpose::Audit,
                Role::AggregateReporter => Purpose::Reporting,
                _ => Purpose::Treatment,
            },
            consent: Consent::NotRecorded,
            break_glass: None,
            now: 1_000,
        }
    }

    #[test]
    fn roles_parse_from_token_attributes_and_unknown_values_grant_nothing() {
        let mut attrs = BTreeMap::new();
        attrs.insert(
            "role".to_string(),
            vec!["clinician".into(), "superuser".into(), "Clinician".into()],
        );
        attrs.insert("access".to_string(), vec!["write".into()]);
        let s = Subject::from_attrs(&attrs);
        assert_eq!(s.roles, BTreeSet::from([Role::Clinician]));
        assert!(Subject::from_attrs(&BTreeMap::new()).roles.is_empty());
        for role in Role::ALL {
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
    }

    /// PI-1, H-045: each code keeps the meaning HL7 gives it, in the FHIR R4 sensitivity and
    /// confidentiality value sets. `ETH` means substance abuse there, whatever it looks like.
    #[test]
    fn label_codes_keep_their_hl7_meanings() {
        for (code, label) in [
            ("R", Label::Restricted),
            ("V", Label::VeryRestricted),
            ("PSY", Label::Psychiatry),
            ("HIV", Label::Hiv),
            ("SUD", Label::SubstanceUse),
            ("ETH", Label::SubstanceAbuse),
        ] {
            assert_eq!(Label::parse(code), Some(label), "{code}");
        }
        assert_eq!(Label::ALL.len(), 6, "a new label needs a row here");
    }

    /// Two HL7 codes for one kind of information must not differ in who sees it, including under
    /// 42 CFR Part 2 explicit-consent masking.
    #[test]
    fn the_two_substance_labels_unmask_for_the_same_roles() {
        assert_eq!(
            Label::SubstanceAbuse.unmasked_for(),
            Label::SubstanceUse.unmasked_for()
        );
        for consent in [Consent::NotRecorded, Consent::Permit, Consent::Deny] {
            for role in [Role::Clinician, Role::Nurse, Role::Patient] {
                let eval = |label| {
                    let mut req = request(role, Resource::AllergyIntolerance, Action::Read);
                    req.relationship = if role == Role::Patient {
                        Relationship::SelfPatient
                    } else {
                        Relationship::CareTeam
                    };
                    req.purpose = if role == Role::Patient {
                        Purpose::PatientAccess
                    } else {
                        Purpose::Treatment
                    };
                    req.consent = consent;
                    req.labels = BTreeSet::from([label]);
                    evaluate(&req)
                };
                let masked_for = |d: &Decision, label: Label| match d {
                    Decision::Allow(obs) => obs.iter().any(|o| match o {
                        Obligation::Mask(set) => set.contains(&label),
                        _ => false,
                    }),
                    Decision::Deny { .. } => false,
                };
                let sud = eval(Label::SubstanceUse);
                let eth = eval(Label::SubstanceAbuse);
                assert_eq!(sud.allowed(), eth.allowed(), "{role:?} {consent:?}");
                assert_eq!(
                    masked_for(&sud, Label::SubstanceUse),
                    masked_for(&eth, Label::SubstanceAbuse),
                    "SUD and ETH must mask identically for {role:?} under {consent:?}"
                );
            }
        }
    }

    #[test]
    fn resources_and_labels_parse_from_what_they_print() {
        for r in Resource::ALL {
            assert_eq!(Resource::parse(r.name()), Some(r));
        }
        for l in Label::ALL {
            assert_eq!(Label::parse(l.code()), Some(l));
        }
        assert_eq!(Resource::parse("patientidentity"), None);
        assert_eq!(Label::parse("sud"), None);
        assert_eq!(Label::parse(""), None);
    }

    #[test]
    fn a_subject_with_no_roles_may_do_nothing() {
        let none = Subject::default();
        for resource in Resource::ALL {
            for action in Action::ALL {
                assert!(!gate(&none, resource, action));
                let mut r = request(Role::Clinician, resource, action);
                r.subject = none.clone();
                assert!(!evaluate(&r).allowed());
            }
        }
    }

    #[test]
    fn the_gate_matches_the_documented_table_for_identity() {
        let can = |role, action| gate(&subject(&[role]), Resource::PatientIdentity, action);
        assert!(can(Role::Receptionist, Action::Create));
        assert!(can(Role::Integrator, Action::Search));
        assert!(can(Role::Integrator, Action::Create));
        assert!(can(Role::Integrator, Action::Update));
        assert!(!can(Role::Integrator, Action::Read));
        assert!(!can(Role::Auditor, Action::Search));
        assert!(!can(Role::Patient, Action::Search));
        assert!(!can(Role::Nurse, Action::Create));
    }

    #[test]
    fn a_receptionist_never_sees_clinical_content() {
        for resource in Resource::ALL.into_iter().filter(|r| r.clinical()) {
            for action in Action::ALL {
                assert!(!gate(&subject(&[Role::Receptionist]), resource, action));
            }
        }
    }

    #[test]
    fn only_the_aggregate_reporter_reads_aggregates_and_it_reads_nothing_else() {
        for role in Role::ALL {
            for action in Action::ALL {
                let can = gate(&subject(&[role]), Resource::Aggregates, action);
                assert_eq!(
                    can,
                    role == Role::AggregateReporter && action == Action::Read,
                    "{role:?} {action:?}"
                );
            }
        }
        for resource in Resource::ALL {
            for action in Action::ALL {
                if resource != Resource::Aggregates {
                    assert!(
                        !gate(&subject(&[Role::AggregateReporter]), resource, action),
                        "{resource:?} {action:?}"
                    );
                }
            }
        }
        // Only the reporting purpose fits it, and it fits no other role.
        for role in Role::ALL {
            assert_eq!(
                purpose_fits(role, Purpose::Reporting),
                role == Role::AggregateReporter,
                "{role:?}"
            );
        }
        assert!(!purpose_fits(Role::AggregateReporter, Purpose::Audit));
        assert!(!purpose_fits(Role::AggregateReporter, Purpose::Treatment));
        assert!(!Resource::Aggregates.clinical());
        assert_eq!(
            Role::parse("aggregate-reporter"),
            Some(Role::AggregateReporter)
        );
        assert_eq!(Purpose::parse("reporting"), Some(Purpose::Reporting));
    }

    #[test]
    fn only_the_auditor_reads_the_audit_log_besides_the_patient() {
        for role in Role::ALL {
            let can = gate(&subject(&[role]), Resource::AuditLog, Action::Read);
            assert_eq!(
                can,
                matches!(role, Role::Auditor | Role::Patient),
                "{role:?}"
            );
        }
        // ...and never writes it: the audit table is written by the service alone.
        for role in Role::ALL {
            for action in [Action::Create, Action::Update, Action::MarkEnteredInError] {
                assert!(
                    !gate(&subject(&[role]), Resource::AuditLog, action),
                    "{role:?}"
                );
            }
        }
    }

    #[test]
    fn a_clinician_on_the_care_team_reads_and_the_access_is_audited() {
        let d = evaluate(&request(Role::Clinician, Resource::Condition, Action::Read));
        assert_eq!(d, Decision::Allow(vec![Obligation::Audit]));
    }

    #[test]
    fn without_a_relationship_a_treating_role_is_refused_with_a_break_glass_offer() {
        let mut r = request(Role::Nurse, Resource::Observation, Action::Read);
        r.relationship = Relationship::None;
        assert_eq!(
            evaluate(&r),
            Decision::Deny {
                reason: DenyReason::NoRelationship,
                btg_offer: true
            }
        );
        // A writer gets no offer: break-the-glass is for reading.
        r.action = Action::Create;
        assert_eq!(
            evaluate(&r),
            Decision::Deny {
                reason: DenyReason::NoRelationship,
                btg_offer: false
            }
        );
    }

    /// What every role may do, as a person can read it: `role,kind,of,may`. What is not there is not allowed.
    fn access_table() -> String {
        let mut out = String::from("role,kind,of,may\n");
        let mut row = |role: Role, kind: &str, of: &str, may: &str| {
            out.push_str(&format!("{},{kind},{of},{may}\n", role.as_str()));
        };
        for role in Role::ALL {
            if role.treats() {
                row(role, "break-glass", "", "yes");
            }
            if role.safety_officer() {
                row(role, "safety-officer", "", "yes");
            }
            if role.viewed() {
                row(role, "views-only", "", "yes");
            }
            for purpose in [
                Purpose::Treatment,
                Purpose::Emergency,
                Purpose::Operations,
                Purpose::Payment,
                Purpose::Research,
                Purpose::PatientAccess,
                Purpose::Audit,
                Purpose::Reporting,
            ] {
                assert_eq!(Purpose::parse(purpose.code()), Some(purpose));
                if purpose_fits(role, purpose) {
                    row(role, "purpose", purpose.code(), "yes");
                }
            }
            for label in Label::ALL {
                if label.unmasked_for().contains(&role) {
                    row(role, "label", label.code(), "unmasked");
                }
            }
            for resource in Resource::ALL {
                let mut may: Vec<&str> = permitted_actions(role, resource)
                    .iter()
                    .map(|a| a.name())
                    .collect();
                may.sort_unstable();
                if !may.is_empty() {
                    let kind = if resource.clinical() {
                        "clinical"
                    } else {
                        "resource"
                    };
                    row(role, kind, resource.name(), &may.join(" "));
                }
            }
        }
        out
    }

    /// Who may do what is in a file that a person can review and a change shows in. To change it on purpose:
    /// `EPR_BLESS=1 cargo test -p electronic-patient-record-domain access_table`, and read the difference.
    #[test]
    fn what_every_role_may_do_is_the_committed_access_table() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/access_table.csv");
        let now = access_table();
        if std::env::var_os("EPR_BLESS").is_some() {
            std::fs::write(path, &now).unwrap();
        }
        let committed = std::fs::read_to_string(path).unwrap();
        for (line, (a, b)) in committed.lines().zip(now.lines()).enumerate() {
            assert_eq!(a, b, "access_table.csv line {}", line + 1);
        }
        assert_eq!(committed.lines().count(), now.lines().count());
    }

    #[test]
    fn break_glass_lifts_only_the_relationship_and_only_while_it_lasts() {
        let mut r = request(Role::Clinician, Resource::Condition, Action::Read);
        r.relationship = Relationship::None;
        r.break_glass = Some(BreakGlass {
            reason: "  collapsed in the waiting room ".into(),
            expires_at: 2_000,
        });
        let Decision::Allow(o) = evaluate(&r) else {
            panic!("should allow");
        };
        assert!(o.contains(&Obligation::BreakTheGlass(
            "collapsed in the waiting room".into()
        )));
        assert!(o.contains(&Obligation::NotifyPrivacyOfficer));
        assert!(o.contains(&Obligation::Audit));

        r.now = 2_000; // the grant ends at expires_at
        assert!(!evaluate(&r).allowed());
        r.now = 1_000;
        r.break_glass.as_mut().unwrap().reason = "   ".into();
        assert!(!evaluate(&r).allowed());
    }

    #[test]
    fn a_refusal_stops_a_read_and_not_a_write() {
        // A refusal closes looking. Whoever gives the care still records it (decided by the maintainer 2026-12-23).
        for action in [Action::Create, Action::Update] {
            let mut r = request(Role::Clinician, Resource::AllergyIntolerance, action);
            r.relationship = Relationship::CareTeam;
            r.consent = Consent::Deny;
            assert!(evaluate(&r).allowed(), "{action:?}");
            r.action = Action::Read;
            assert_eq!(
                evaluate(&r),
                Decision::Deny {
                    reason: DenyReason::ConsentDenied,
                    btg_offer: false
                }
            );
        }
        // It opens nothing: somebody with no part in the care writes nothing, refusal or not.
        let mut stranger = request(
            Role::Clinician,
            Resource::AllergyIntolerance,
            Action::Create,
        );
        stranger.relationship = Relationship::None;
        stranger.consent = Consent::Deny;
        assert!(!evaluate(&stranger).allowed());
    }

    #[test]
    fn break_glass_shows_a_labelled_record_and_does_not_override_a_consent_refusal() {
        let grant = Some(BreakGlass {
            reason: "emergency".into(),
            expires_at: 9_999,
        });
        let mut r = request(Role::Clinician, Resource::Condition, Action::Read);
        r.relationship = Relationship::None;
        r.break_glass = grant.clone();
        r.consent = Consent::Deny;
        assert_eq!(
            evaluate(&r),
            Decision::Deny {
                reason: DenyReason::ConsentDenied,
                btg_offer: false
            }
        );

        // Every label, for someone with no relationship and for someone on the team (OQ-PI2), and it is flagged.
        for relationship in [Relationship::None, Relationship::CareTeam] {
            let mut r = request(Role::Nurse, Resource::Condition, Action::Read);
            r.relationship = relationship;
            r.break_glass = grant.clone();
            r.labels = BTreeSet::from(Label::ALL);
            let Decision::Allow(o) = evaluate(&r) else {
                panic!("should allow");
            };
            assert!(!o.iter().any(|x| matches!(x, Obligation::Mask(_))));
            assert!(o.contains(&Obligation::BreakTheGlass("emergency".into())));
            assert!(o.contains(&Obligation::NotifyPrivacyOfficer));
            // Ended, it lifts nothing.
            r.now = 9_999;
            if let Decision::Allow(o) = evaluate(&r) {
                assert!(o.iter().any(
                    |x| matches!(x, Obligation::Mask(l) if l.contains(&Label::VeryRestricted))
                ));
            }
        }

        // It is not used, or flagged, where nothing is hidden: one of the reader's roles sees the label.
        let mut r = request(Role::Nurse, Resource::Condition, Action::Read);
        r.subject = subject(&[Role::Nurse, Role::Clinician]);
        r.break_glass = grant;
        r.labels = BTreeSet::from([Label::VeryRestricted]);
        assert_eq!(evaluate(&r), Decision::Allow(vec![Obligation::Audit]));
    }

    /// A refusal of disclosure closes looking and never writing, for every role, kind of record and relationship (OQ-DR14).
    #[test]
    fn a_refusal_of_disclosure_changes_no_decision_to_write() {
        let mut writes = 0_u64;
        for role in Role::ALL {
            for resource in Resource::ALL {
                for action in Action::ALL.into_iter().filter(|a| !a.reads()) {
                    for relationship in [
                        Relationship::None,
                        Relationship::CareTeam,
                        Relationship::ActiveEncounter,
                        Relationship::SelfPatient,
                        Relationship::Proxy,
                    ] {
                        let mut r = request(role, resource, action);
                        r.relationship = relationship;
                        r.consent = Consent::NotRecorded;
                        let before = evaluate(&r);
                        r.consent = Consent::Deny;
                        assert_eq!(evaluate(&r), before, "{role:?} {resource:?} {action:?}");
                        writes += u64::from(before.allowed());
                    }
                }
            }
        }
        assert!(writes > 100, "only {writes} writes were allowed at all");
    }

    #[test]
    fn labels_mask_for_roles_not_on_the_list() {
        let mut r = request(Role::Pharmacist, Resource::Condition, Action::Read);
        r.labels = BTreeSet::from([Label::Psychiatry, Label::Hiv]);
        let Decision::Allow(o) = evaluate(&r) else {
            panic!("should allow");
        };
        // A pharmacist may see HIV but not psychiatry.
        assert!(o.contains(&Obligation::Mask(BTreeSet::from([Label::Psychiatry]))));
        // The patient sees their own record unmasked.
        let mut own = request(Role::Patient, Resource::Condition, Action::Read);
        own.labels = BTreeSet::from(Label::ALL);
        assert_eq!(evaluate(&own), Decision::Allow(vec![Obligation::Audit]));
    }

    #[test]
    fn substance_use_records_need_the_patients_consent_for_staff() {
        let mut r = request(Role::Clinician, Resource::Document, Action::Read);
        r.labels = BTreeSet::from([Label::SubstanceUse]);
        let Decision::Allow(o) = evaluate(&r) else {
            panic!("should allow");
        };
        assert!(o.contains(&Obligation::Mask(BTreeSet::from([Label::SubstanceUse]))));
        r.consent = Consent::Permit;
        assert_eq!(evaluate(&r), Decision::Allow(vec![Obligation::Audit]));
    }

    /// Of a reader's roles, the one that hides least decides; among equals, the first.
    #[test]
    fn the_role_that_hides_least_decides() {
        let hidden = |roles: &[Role], labels: &[Label]| {
            let mut r = request(roles[0], Resource::Condition, Action::Read);
            r.subject = subject(roles);
            r.labels = labels.iter().copied().collect();
            let Decision::Allow(o) = evaluate(&r) else {
                panic!("should allow");
            };
            o.into_iter()
                .find_map(|x| match x {
                    Obligation::Mask(l) => Some(l),
                    _ => None,
                })
                .unwrap_or_else(BTreeSet::new)
        };
        let (pharmacist, allied) = (Role::Pharmacist, Role::AlliedHealth);
        assert!(pharmacist < allied, "the order they are asked in");
        // A pharmacist sees HIV and not PSY; allied health sees PSY and not HIV.
        let both = [pharmacist, allied];
        for (label, sees) in [(Label::Psychiatry, allied), (Label::Hiv, pharmacist)] {
            assert!(hidden(&[sees], &[label]).is_empty());
            assert!(hidden(&both, &[label]).is_empty(), "{label:?}");
        }
        let two = [Label::Psychiatry, Label::Hiv];
        assert_eq!(hidden(&both, &two), BTreeSet::from([Label::Psychiatry]));
    }

    #[test]
    fn patient_and_proxy_work_only_through_their_own_relationship() {
        let mut r = request(Role::Patient, Resource::Observation, Action::Read);
        r.relationship = Relationship::CareTeam; // having a care team link is not being the patient
        assert!(!evaluate(&r).allowed());
        r.relationship = Relationship::SelfPatient;
        assert!(evaluate(&r).allowed());

        let mut p = request(Role::Proxy, Resource::Observation, Action::Read);
        p.relationship = Relationship::SelfPatient; // a proxy is not the patient either
        assert!(!evaluate(&p).allowed());
        p.relationship = Relationship::Proxy;
        p.labels = BTreeSet::from([Label::Restricted]);
        let Decision::Allow(o) = evaluate(&p) else {
            panic!("should allow");
        };
        // Conservative default for proxies: restricted content is masked.
        assert!(o.contains(&Obligation::Mask(BTreeSet::from([Label::Restricted]))));
    }

    #[test]
    fn purpose_must_fit_the_role() {
        let mut r = request(Role::Clinician, Resource::Condition, Action::Read);
        r.purpose = Purpose::Research;
        assert_eq!(
            evaluate(&r),
            Decision::Deny {
                reason: DenyReason::PurposeNotAllowed,
                btg_offer: false
            }
        );
        let mut p = request(Role::Patient, Resource::Condition, Action::Read);
        p.purpose = Purpose::Treatment;
        assert!(!evaluate(&p).allowed());
    }

    #[test]
    fn several_roles_combine_to_the_most_permissive_single_role() {
        let mut r = request(Role::Nurse, Resource::Condition, Action::Create);
        r.subject = subject(&[Role::Auditor, Role::Nurse]);
        assert!(evaluate(&r).allowed());
        // Auditor + Nurse together still cannot export clinical content.
        r.action = Action::Export;
        assert!(!evaluate(&r).allowed());
    }

    /// The matrix: every role × resource × action × single label × relationship × consent ×
    /// break-glass, checked against the rules that must hold whatever the table says.
    #[test]
    fn invariants_hold_across_the_whole_matrix() {
        let relationships = [
            Relationship::None,
            Relationship::CareTeam,
            Relationship::ActiveEncounter,
            Relationship::SelfPatient,
            Relationship::Proxy,
        ];
        let consents = [Consent::NotRecorded, Consent::Permit, Consent::Deny];
        let purposes = [
            Purpose::Treatment,
            Purpose::Emergency,
            Purpose::Operations,
            Purpose::Payment,
            Purpose::Research,
            Purpose::PatientAccess,
            Purpose::Audit,
            Purpose::Reporting,
        ];
        let mut grant_slot = Some(BreakGlass {
            reason: "emergency".into(),
            expires_at: 5_000,
        });
        let empty_labels = BTreeSet::new();
        let mut label_sets: Vec<BTreeSet<Label>> = vec![BTreeSet::new()];
        label_sets.extend(Label::ALL.map(|l| BTreeSet::from([l])));
        label_sets.push(BTreeSet::from(Label::ALL));

        let mut cells = 0_u64;
        let mut allows = 0_u64;
        for role in Role::ALL {
            let subj = subject(&[role]);
            let role_non_clinical = matches!(
                role,
                Role::Receptionist
                    | Role::Auditor
                    | Role::AggregateReporter
                    | Role::Integrator
                    | Role::ClinicalSafetyOfficer
                    | Role::MedicalDevicesSafetyOfficer
                    | Role::MedicationSafetyOfficer
                    | Role::PatientSafetyOfficer
                    | Role::MedicalIncidentOfficer
            );
            let role_treats = role.treats();
            for resource in Resource::ALL {
                let clinical = resource.clinical();
                for action in Action::ALL {
                    let reads = action.reads();
                    for labels in &label_sets {
                        let mut r = Request {
                            subject: subj.clone(),
                            resource,
                            action,
                            labels: labels.clone(),
                            relationship: Relationship::None,
                            purpose: Purpose::Treatment,
                            consent: Consent::NotRecorded,
                            break_glass: None,
                            now: 1_000,
                        };
                        for relationship in relationships {
                            r.relationship = relationship;
                            let treating = relationship.treating();
                            for consent in consents {
                                r.consent = consent;
                                let hidden = labels.iter().any(|l| {
                                    !l.unmasked_for().contains(&role)
                                        || (matches!(
                                            *l,
                                            Label::SubstanceUse | Label::SubstanceAbuse
                                        ) && role != Role::Patient
                                            && consent != Consent::Permit)
                                });
                                for purpose in purposes {
                                    r.purpose = purpose;
                                    for has_grant in [false, true] {
                                        if has_grant {
                                            r.break_glass = grant_slot.take();
                                        } else {
                                            r.break_glass = None;
                                        }
                                        cells += 1;
                                        let d = evaluate(&r);
                                        if has_grant {
                                            grant_slot = r.break_glass.take();
                                        }
                                        let Decision::Allow(o) = d else { continue };
                                        allows += 1;
                                        let at = || {
                                            format!(
                                                "{role:?} {resource:?} {action:?} {labels:?} {relationship:?} {consent:?} {purpose:?}"
                                            )
                                        };

                                        // The route gate is never looser than the record decision.
                                        assert!(gate(&r.subject, resource, action), "{}", at());
                                        // Every allow is audited.
                                        assert!(o.contains(&Obligation::Audit), "{}", at());
                                        // A refused consent never discloses to anyone but the patient.
                                        if reads && consent == Consent::Deny {
                                            assert_eq!(role, Role::Patient, "{}", at());
                                        }
                                        // The patient and proxy roles never act through another relationship.
                                        if role == Role::Patient {
                                            assert_eq!(
                                                relationship,
                                                Relationship::SelfPatient,
                                                "{}",
                                                at()
                                            );
                                        }
                                        if role == Role::Proxy {
                                            assert_eq!(
                                                relationship,
                                                Relationship::Proxy,
                                                "{}",
                                                at()
                                            );
                                        }
                                        // Clinical content needs a treating relationship, the patient's own
                                        // relationship, or an unexpired break-glass grant for a read.
                                        if clinical
                                            && !matches!(role, Role::Patient | Role::Proxy)
                                            && !treating
                                        {
                                            assert!(reads && role_treats, "{}", at());
                                            assert!(
                                                o.contains(&Obligation::NotifyPrivacyOfficer),
                                                "{}",
                                                at()
                                            );
                                            assert!(has_grant, "{}", at());
                                        }
                                        // Break-glass is flagged on the audit row whenever it was needed: for
                                        // the relationship, or for a label that would be hidden.
                                        let lifts = has_grant
                                            && clinical
                                            && role_treats
                                            && reads
                                            && action != Action::Export;
                                        assert_eq!(
                                            o.iter()
                                                .any(|x| matches!(x, Obligation::BreakTheGlass(_))),
                                            lifts && (!treating || hidden),
                                            "{}",
                                            at()
                                        );
                                        // Every label the role is not listed for is masked on a read, and
                                        // nothing is masked that the role may see (SUD aside).
                                        assert!(
                                            o.iter()
                                                .filter(|x| matches!(x, Obligation::Mask(_)))
                                                .count()
                                                <= 1,
                                            "{}",
                                            at()
                                        );
                                        let masked = o
                                            .iter()
                                            .find_map(|x| match x {
                                                Obligation::Mask(l) => Some(l),
                                                _ => None,
                                            })
                                            .unwrap_or(&empty_labels);
                                        for label in labels {
                                            let listed = label.unmasked_for().contains(&role);
                                            if reads && !listed {
                                                assert_eq!(
                                                    masked.contains(label),
                                                    !lifts,
                                                    "{}",
                                                    at()
                                                );
                                            }
                                            if !reads {
                                                assert!(masked.is_empty(), "{}", at());
                                            }
                                        }
                                        assert!(masked.is_subset(labels), "{}", at());
                                        // Roles with no clinical permission never see clinical content.
                                        if role_non_clinical {
                                            assert!(!clinical, "{}", at());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // 18 roles × 40 resources × 6 actions × 8 × 5 × 3 × 8 purposes × 2: guard against the loops silently shrinking.
        assert_eq!(cells, 18 * 40 * 6 * 8 * 5 * 3 * 8 * 2);
        // 480 of them are a drill record's (EC-10): one role, one action, 8 label sets × 5 × 3 × 2 purposes × 2.
        assert_eq!(allows, 151_632);
    }

    #[test]
    fn organisations_come_from_the_token_and_only_short_lowercase_tokens_survive() {
        let mut attrs = BTreeMap::new();
        attrs.insert(
            "organisation".to_string(),
            vec![
                "riverside".to_string(),
                "Riverside Clinic".to_string(),
                String::new(),
                "x".repeat(65),
                "a-1".to_string(),
            ],
        );
        let s = Subject::from_attrs(&attrs);
        assert_eq!(
            s.organisations
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            vec!["a-1", "riverside"]
        );
        assert!(
            Subject::from_attrs(&BTreeMap::new())
                .organisations
                .is_empty()
        );
    }

    #[test]
    fn a_token_reaches_only_what_its_roles_allow_and_a_scope_names() {
        let token = |scopes: &[&str]| Subject {
            roles: BTreeSet::from([Role::Integrator]),
            scopes: Some(scopes.iter().map(|s| (*s).to_string()).collect()),
            ..Subject::default()
        };
        let feed = token(&["referral-queue:create"]);
        assert!(gate(&feed, Resource::ReferralQueue, Action::Create));
        assert!(
            !gate(&feed, Resource::PatientIdentity, Action::Create),
            "the role allows it, no scope names it"
        );
        assert!(
            !gate(
                &token(&["audit-log:export"]),
                Resource::AuditLog,
                Action::Export
            ),
            "a scope names it, the role does not allow it"
        );
        let none = token(&[]);
        for resource in Resource::ALL {
            for action in Action::ALL {
                assert!(!gate(&none, resource, action), "{resource:?} {action:?}");
            }
        }
        // A person has no scopes: roles alone decide, as before.
        let person = subject(&[Role::Integrator]);
        assert!(gate(&person, Resource::PatientIdentity, Action::Create));
        // The record decision refuses an unscoped action too.
        let request = |subject: Subject, resource, action| Request {
            subject,
            resource,
            action,
            labels: BTreeSet::new(),
            relationship: Relationship::None,
            purpose: Purpose::Operations,
            consent: Consent::NotRecorded,
            break_glass: None,
            now: 1_000,
        };
        assert!(
            !evaluate(&request(
                feed.clone(),
                Resource::PatientIdentity,
                Action::Create
            ))
            .allowed()
        );
        assert_eq!(
            evaluate(&request(
                feed.clone(),
                Resource::ReferralQueue,
                Action::Create
            ))
            .allowed(),
            evaluate(&request(person, Resource::ReferralQueue, Action::Create)).allowed(),
            "within its scope a token is decided as its role is"
        );
        assert_eq!(
            scope_word(Resource::PatientIdentity, Action::Create),
            "patient-identity:create"
        );
        assert_eq!(
            scope_word(Resource::DeathAssertion, Action::MarkEnteredInError),
            "death-assertion:entered-in-error"
        );
        // Multi-role combining: Deny followed by Allow chooses Allow; Deny(btg=false) followed by
        // Deny(btg=true) keeps the break-the-glass offer.
        let deny_then_allow = subject(&[Role::Receptionist, Role::Clinician]);
        assert!(
            evaluate(&Request {
                subject: deny_then_allow,
                resource: Resource::Observation,
                action: Action::Read,
                labels: BTreeSet::new(),
                relationship: Relationship::CareTeam,
                purpose: Purpose::Treatment,
                consent: Consent::NotRecorded,
                break_glass: None,
                now: 1_000,
            })
            .allowed()
        );
        let deny_then_btg = subject(&[Role::Receptionist, Role::Clinician]);
        assert!(matches!(
            evaluate(&Request {
                subject: deny_then_btg,
                resource: Resource::Observation,
                action: Action::Read,
                labels: BTreeSet::new(),
                relationship: Relationship::None,
                purpose: Purpose::Treatment,
                consent: Consent::NotRecorded,
                break_glass: None,
                now: 1_000,
            }),
            Decision::Deny {
                btg_offer: true,
                ..
            }
        ));
        assert!(
            evaluate(&super::tests::request(
                Role::Auditor,
                Resource::AuditLog,
                Action::Read
            ))
            .allowed()
        );
    }
}

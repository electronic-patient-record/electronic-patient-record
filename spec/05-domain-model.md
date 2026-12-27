## 5. Domain Model

### 5.1 `Patient` (matcher crate): the thin matchable identity record

`id`, `names[] {family, given[]}`, `birth_date` (ISO 8601, possibly partial), `sex` (`male|female|other|unknown`),
`identifiers[] {system, value}`, `addresses[] {postal_code}`, `telecom[] {system, value}`. It is the API identity DTO
(no adapter) and is persisted as JSONB. Specified and not built: `multiple_birth`, whether the person is a twin, a triplet or another
of a multiple birth, how many were born and in what order ([multiple births](patient-identity/multiple-births.md)); and `goes_by` on a name, for somebody known by a middle name or another
([middle names](patient-identity/middle-names.md)). `given` is in order: the first name, then the middle names. Built; see the [matcher spec](../electronic-patient-record-matcher-with-rust/spec/index.md).

A Latin initial alone cannot confirm a given name, even if removing an accent makes the spellings identical. Under a shared verified number this requires review (RV-24). The decision and field types are unchanged.

### 5.2 Clinical resources (planned)

FHIR R4, one resource type per concept: Condition, AllergyIntolerance, MedicationRequest/Statement, Immunization,
Observation, DiagnosticReport, ServiceRequest, Encounter, EpisodeOfCare, Composition/DocumentReference,
Questionnaire(Response), CarePlan, Goal, CareTeam, Task, Appointment/Slot/Schedule, Consent, Provenance, AuditEvent.
Profiled to UK Core and US Core; coded with SNOMED CT, LOINC (UCUM units), RxNorm/dm+d, CVX.

### 5.2.1 The care pathway comes first, not the separate episode

**Decided as the direction 2026-11-04 (the author's instruction; OQ-CP1 to OQ-CP4 hold the open details). Nothing is built.**

A patient's care is organised around **care pathways**: the planned, goal-directed route a patient takes through care for a condition or a need, across
teams, settings, organisations and time. The record, its screens and its safety checks treat the pathway as the unit that matters. An **encounter** (one contact)
and an **episode of care** (a period in which an organisation takes responsibility, kept for tracking, reporting or billing) are things that **happen along or under**
a pathway. They are not what a clinician navigates by, and they are not where responsibility is held or lost.

Why this ordering. Care is lost *between* separate episodes: a referral not answered, a result nobody owns after a transfer, a follow-up that belonged to a closed episode
(hazard H-044 is one such case, built so far for referrals only). A record organised by episode shows what each episode did and says nothing about what is still owed to the
patient. FHIR draws the same line: `EpisodeOfCare` is "a tracking resource, rather than a planning resource", it "usually exists before the CarePlan", and "you don't need a
CarePlan to use an EpisodeOfCare"; the `CarePlan` "describes the intention of how one or more practitioners intend to deliver care" and may be a "multi-disciplinary cross-organizational" plan.
So the pathway is a plan, not an episode, and cannot be modelled by one.

Design rules that follow:

1. **The first view of a patient is their open pathways**, each with its owner (a team, not only a person), its current step, its next step with a date or a stated reason there is none, and anything overdue.
   Encounters appear as dated events on a pathway's timeline. A patient with no pathway sees their encounters as before; a pathway is never required to record care.
2. **Every step is on a pathway or says it is not.** A referral, order, appointment, task or result expected back is a *step* of a pathway; its closed loop (the
   [referral state table](interoperability/closed-loop-referral.md) is the first) is shown on the pathway as an open or closed step. A step with no pathway is allowed, and then it is shown as "not on a pathway", never hidden.
3. **A pathway outlives its episodes.** Discharge, transfer, a new referral or a change of organisation end an episode or an encounter, not the pathway. A pathway ends only by a recorded outcome
   (completed, stopped with a reason, or handed over to a named owner). A pathway with no owner is a safety condition to be listed, not a state to be tolerated.
4. **Episodes are derived or administrative.** An `EpisodeOfCare` may be created for reporting, billing or a provider's own tracking, and may span or sit inside several pathways.
   No clinical rule depends on an episode existing.
5. **Mapping (FHIR R4, to be confirmed against the profiles in use):** the patient's pathway is a `CarePlan` (its `partOf` nests a step-plan inside a parent plan; `activity.reference` points at
   `ServiceRequest`, `Task` and `Appointment`); a reusable pathway template is a `PlanDefinition` applied to the patient (`instantiatesCanonical`); `Encounter` is linked to the pathway through the request that caused it,
   and optionally to an `EpisodeOfCare`. How exactly an `Encounter` points back to its `CarePlan` is not settled here (OQ-CP2).
6. **Templates are content, and content is a pack.** The service does not ship clinical pathways. A pathway template comes from a deployment's pack under the [equity rule](02-scope.md), with its own review status; a pathway
   built from a template says which template and which version.
7. **Not claimed.** There is no pathway engine, no guideline authoring and no automatic instantiation. Nothing here has had clinical review. A hazard row for pathways (for example a pathway that looks
   "on track" while a step was missed, or a template applied to the wrong patient) is added with the first code, in the same commit (AGENTS.md), not now.

Related: how a pathway is designed and changed by clinicians is in [pathway design](pathway-design.md); how acute, community and mental-health settings and specialty views sit on the same record is in [care settings](care-settings.md).

### 5.3 Versioning and provenance

Every change writes a new `resource_version` row (never an update in place) with `meta.versionId`, author, time, reason
and a Provenance naming the agent (human, device or AI). The current version is a materialised view. `_history` and
"as seen at time T" fall out. Signed notes accept only addenda.

#### 5.3.1 How a value got here (DX-8)

A reader must be able to tell a thing seen from a thing told, and a thing told from a thing copied. So every clinical version
answers four questions. Three are asked of the writer, and **none is ever filled in for them**: an answer that was not given is
`null` with a reason, and a page shows that it is not known.

| Question | Field | Rule |
|---|---|---|
| Who typed it, and when | `author`, `recorded_at` | Set by the service, never by the writer, never changed |
| When it happened | The record's own clinical time, or `late_entry.occurred_at` (CA-9) | Never copied from `recorded_at`. Not after it, beyond a few minutes of clock difference |
| Who said or saw it | `reported_by` | The kind of person: the patient, a relative, a clinician, a device, another organisation. A name only where the record already holds one. The author's own finding is said as such and never assumed |
| What it was copied from | `transcribed_from` | The kind of source (paper, a letter, another system, speech) and a reference to it where one is held. "Not copied" is an answer. Silence is not |

1. **A new kind of clinical record has all four before its table is made.** The second is already held to this:
   `late_entry::when_it_happened` has a row for every kind and a new one does not compile without it. The other two join that
   table when the first record takes them.
2. **The words for the source are a short closed list**, with an answer for "another". Free text beside it is optional.
3. **A correction keeps the first answer.** The new version says who corrected it. Who said the thing is changed only when that
   was the mistake.
4. **A copied value looks copied** wherever it is shown, printed or sent, and FHIR carries it as a `Provenance` with the person who
   reported and the person who entered as separate agents.
5. **An import fills these from the source or leaves them `null`** with "not given by the source"
   ([the import run](data-exchange/index.md#the-import-run-dx-1)).
6. **It never lowers a warning.** An allergy a relative reported is shown as strongly as one a clinician saw.

**Where it stands.** The first two are built for every kind that is stored. The third is built in part and under other names: who
spoke for a refusal of treatment (`said_by`), where an implant is known from (`source`), who reported a death (`reported_by`). It is
not recorded for allergies, problems, vital signs or results. The fourth is not built anywhere. The records that exist are not
changed by this rule until each is taken up as a task of its own. Encounters, medicines and documents are not stored yet, and must
follow it from the start. Whether a copied entry needs a different signature is open (OQ-MS1).

#### 5.3.2 Text a machine wrote (VC-10)

**A rule for before the first such feature. None exists here.** It covers any words a model writes about a patient: an ambient
scribe's note, a summary, a drafted letter, a suggested code. Text filled in by a fixed template from stored fields is not covered.

1. **It is a state of its own, `machine-draft`,** and not a draft a person is writing. It names the product, the model and its
   version, when it ran, and what it was given. `author` is the machine and is never the clinician whose session it ran in.
2. **A draft is not in the record.** No search, summary, printout, export, FHIR answer, rule or other model reads it. It is shown
   only to the person asked to review it, marked in words and not by colour alone.
3. **Each statement points to its source:** the part of the recording or transcript, or the stored entry and version. One with no
   source says "no source found", and it must be changed, removed or confirmed by the person, one at a time.
4. **A person signs, statement by statement where it matters.** Allergies, medicines and doses, refusals, the side of the body,
   and anything said to be absent ("no chest pain") are each confirmed. One button for the whole note does not cover them.
5. **Signing makes the person answerable and does not hide the machine.** The signed version keeps both: written by the machine,
   reviewed and signed by a named person, with what they changed. FHIR carries two `Provenance` agents, and the reader sees it.
6. **What was left out is the harder fault.** The reviewer sees the source beside the draft, and nothing says that a draft is
   complete.
7. **An unreviewed draft expires,** on a time that the site sets, to a list a person reads. It is never signed by waiting.
8. **It does not feed itself.** Signed machine text that is given to a model later is marked as such, so that a mistake does not
   come back as its own evidence.
9. **The patient is told,** and may refuse the recording without losing the care. A recording and its transcript have their own
   purpose and time to keep.
10. **It can be switched off** for one clinic or everywhere, and the record stays readable.

**Before any build:** a hazard row for invented, missing and misattributed statements and for signing without reading; an answer
on whether the product is a medical device (OQ-6's neighbour); and a privacy assessment. Sending a patient's words to a model run
by someone else is a disclosure, and is decided as one. DO-6 is the task that would build the boundary.

### 5.4 Partition

Thin matchable `Patient` identity vs the high-volume clinical resources; only identity takes part in matching.

### 5.5 Persistence outline

See [10 Persistence](10-persistence.md).

### 5.6 Sensitivity

FHIR security labels (`R`, `V`, `PSY`, `HIV`, `SUD`, `ETH`) mask content; a masked response says restricted
information exists and contains none of it.

### 5.7 UI types

The UI mirrors `Patient` and `MatchResult` in `src/routes/patients/+page.svelte`; change both together.

### 5.8 Shared invariants

The eight invariants in [`index.md`](index.md#shared-invariants-summary-58-is-canonical): append-only; every access
audited; no disclosure without lawful basis; coded where it matters; absent is not zero; UTC; references not copies;
hazard log before shipping.

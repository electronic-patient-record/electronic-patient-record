# Clinical care pathway design and redesign by clinicians

**A direction from the author's instruction of 2026-11-04 (plan.md §27). Nothing here is built.** The care pathway is the organising unit of the record ([5.2.1](05-domain-model.md)). The people who know how a pathway should run are clinicians, so they, and not developers, must be able to design a pathway and to change it when it does not work.

## What a pathway template is

A reusable definition of a route through care: **steps** (a referral, a test, an appointment, a review), **decisions** (if the result is above a threshold, go here), **waits** and **timers** (expect an answer in N days), **owners** (a team per step), and **the loop-back** (what happens when a step is not answered; compare the [referral](interoperability/closed-loop-referral.md) timeouts). Applied to a patient it becomes that patient's `CarePlan` with its requests and tasks.
In FHIR the template is a `PlanDefinition`. HL7's Clinical Practice Guidelines guide layers process models (pathway, strategy, recommendation) onto BPMN, CMMN and DMN and publishes a "pathway definition" profile of `PlanDefinition`, with mappings from BPMN control-flow patterns; a bidirectional BPMN to `PlanDefinition` transformation has been published. Research notes that `PlanDefinition` is not readily understandable by clinicians and business analysts.
**No clinician-authored pathway design tool built on these standards was found.** That is a gap worth filling and a risk: the editor must speak in clinical words and hide the standard.

## Requirements (proposed)

1. **A constrained visual editor in clinical language**: steps, decisions, waits, owners; no scripting. It stores a `PlanDefinition` and shows the clinician only what they author. A small, fixed vocabulary of step types, not free-form BPMN.
2. **Templates are versioned and immutable once published.** A change makes a new version; a patient keeps the version they were started on; moving a patient to a newer version is an explicit, audited act with the diff shown, never silent.
3. **Draft, review, publish.** A named author, at least one named reviewer who is not the author, a named approver, each with a date; the review status is part of the template and is shown to the clinician using it. The project never claims a template is clinically reviewed ([translation review](../governance/translation-review.md) is the model). A change to a high-risk pathway adds or updates a hazard row first.
4. **Try it before it is live.** A simulation runs the draft against synthetic patients and shows which steps open, who owns each, and where it would wait or stall, so a loop with no owner or a step with no timer is found before a patient meets it.
5. **Redesign from evidence.** The pathway's own record shows where patients wait (time in each step), which loops are open, and which steps are skipped or overridden; a redesign starts from those counts. Aggregate analysis may use [privacy-preserving methods](privacy-analytics.md).
6. **Every pathway change is audited**: who changed what, when, from which version, reviewed by whom.
7. **No automatic clinical decisions.** A template proposes steps and reminds; the clinician decides. Decision rules that read patient data are the clinical-decision-support problem of FR-6.5 and carry its safeguards (alert fatigue, override capture).

## Three step types for a contact outside the record (SG-1)

A referral loop closes only if the recipient answers. A charity with no EPR and a service that takes self-referrals never will, so a referral to them stays open for ever, or a person believes someone is being supported when no one rang ([survivor grief](survivor-grief/index.md#referral-to-services-outside-the-health-service)). The vocabulary of step types therefore holds three, and a step says plainly what it will not tell you. A first draft: no clinician or bereavement service has reviewed these words.

| Step | Records | Closes | Says on the step |
|---|---|---|---|
| **Information given** | What was offered, to whom and on what date | At once | "This does not tell you it was read or helped." |
| **Signposted** | The named service the person was told about, and that the choice is theirs | At once | "This does not tell you the person made contact. The outcome will not be known." |
| **Referred** | The service that received it, and the person's consent | When the service answers, as a referral does today | "This does not tell you the person was seen until the service answers." |

- **Referred needs a recipient that takes referrals, and the person's consent.** No consent, no referral. A service that takes only self-referrals can be signposted to and not referred to, and the [directory](survivor-grief/index.md#referral-to-services-outside-the-health-service) says which it is.
- **The first two make no timer and no loop-back,** so no alarm appears on a worklist that nobody can clear. An unanswered step is not a stalled pathway, and the simulation in requirement 4 does not report it as one.
- **The words stay with the step**: on the patient's pathway, in a letter and in a handover, so that "signposted" is never read as "being supported".
- **A later question to the person** is optional, needs their agreement to be contacted, and is a step of its own.
- **None of these is safety cover.** A person in crisis needs a clinical route, and a template must not offer these three in its place.
- **None starts by itself.** A template proposes; a person offers (requirement 7, and [do not build](survivor-grief/index.md#do-not-build)).

Applies beyond grief, for example to a care home or a voluntary service. Nothing is built: this waits for the template model (`XP-12`).

## A budget for generated work (VC-7)

Every item a machine puts on a list costs the person who reads it. A study of 934 physicians found that about 47% of their
weekly in-basket messages were made by the system, and that more of them went with more burnout
([Epic](epic/index.md), from a news report of the study). So a rule, a pathway step or a timer that makes work for a person
must state six things before it is approved, and one that cannot is not switched on:

| It names | Why |
|---|---|
| **The reader**: the team whose list it appears on | An item on nobody's list is not a safeguard |
| **The owner of the rule**: a named person, not the reader, who answers for whether it is worth its cost | A rule with no owner is never withdrawn |
| **What the reader is to do**, in one line | "For information" is not work and does not go on a work list |
| **How it ends**: what closes it, and whether it closes itself when the thing is done elsewhere | Otherwise the list only grows |
| **How many are expected** each day for each reader, estimated on past or synthetic data before it goes live | The dry run of the task rules can give the number |
| **When it is reviewed**: a date, and the counts looked at then (made, done, cancelled, still open) | An item that most people cancel is noise |

- **The budget is for the reader and not for the rule.** A new rule is weighed against everything that reader already
  gets. Who sets the figure is for each site; none is suggested here.
- **The same event makes one item for one reader**, however many rules it meets.
- **Being over budget never removes an item.** It brings the review forward. Hiding or ranking work because there is too
  much of it is not allowed here (NFR-12).
- **An item about possible harm is not exempt** from naming its reader and owner. It matters there most.

**Today:** a task names a team, which is a role (TL-3), so it has a reader. The service does not ask for an owner of the
rule, an expected number or a review date, and nothing counts what one reader gets in a day.

## Discharge from a team is not the end (VC-12)

**A rule and a design, 2026-12-19; nothing is built.** It applies [5.2.1](05-domain-model.md) rule 3 to the moment when it is most
easily lost: one team finishes and closes its work.

1. **Closing a team's work closes that team's work and nothing else.** The pathway, the other teams' steps and every unanswered
   referral, result or follow-up stay open. No code path may close them as a side effect.
2. **The team is shown what is still open before it closes:** its own open steps, and the steps it asked others for. Each of its
   own is done, stopped with a reason, or handed to a named team that has accepted it. Until that team accepts, the first one
   still owns it.
3. **The last team to leave cannot leave silently.** If no other team is on the pathway, a person says which it is: the pathway
   has ended, with an outcome, or it is handed over. Otherwise it is listed as a pathway with no owner.
4. **"Discharged" always names the team.** "Discharged from the diabetes clinic, 3 May" and never "Discharged" alone, which a
   reader can take for the whole person.

**The signal: "Open to another team".** A banner item that says which other teams have open work with this person, so that nobody
decides to discharge, or not to call, believing that they are the only one.

| Question | Answer |
|---|---|
| What makes it | An open pathway, or an open step, owned by a team that is not the viewer's. A past visit or a care relationship alone does not |
| What it says | The team, since when, and how to reach them. Not the reason, the diagnosis or the plan |
| When the team's name itself says something private (a sexual health or substance use team) | It is hidden or shown by the same [label rules](access-control/masking.md) as the record it comes from. The signal is never a way round a label, and what a viewer may be told about something withheld is decided there |
| When the patient refused disclosure | It is closed with the rest of the record (VC-6) |
| When it cannot be worked out | "Could not check whether other teams are involved", and never nothing |
| When none is known | "No other team is recorded here." It does not say that there is none: a team using another system is not seen |

- **It is not matched by guess.** A team in another organisation shows only through a record a person has linked. A possible match
  is a question for whoever links records, and never a banner item.
- **It asks nothing of the reader**, so it is not a task and has no count.

**Today:** no pathway or team caseload is stored, so neither the rule nor the signal has anything to work on. A referral is the
nearest thing: it stays open whoever discharges the patient.

## Follow-up as a step (SW-5)

**A design, 2026-12-19; nothing is built, and no one with lived experience or who does this work has read it.** A follow-up after a
discharge is owed to a person by a team. The days after leaving a ward are a time of higher risk of suicide
([sources](suicide-watch/index.md#after-discharge)), but the step is the same for a wound check or a new medicine.

| Part | Rule |
|---|---|
| **Made** | Before the person leaves, by the team discharging them. A discharge with no follow-up step says so, with a reason |
| **Owner** | A named team that has accepted it. Until then the discharging team owns it, also after the bed is empty |
| **Due** | A time from a pack or typed by the clinician, counted from when the person left and not from when it was recorded. The core ships none. An emergency department's discharge can have one too |
| **What was agreed** | How the person wants to be reached, what may be said to whoever answers, and who else they agree may be rung. Read by the person making contact |
| **An attempt** | Who tried, when, how, and what happened. A letter sent, a message left and a call not answered are attempts. **An attempt never closes the step** |
| **Contact made** | Closes it only with what happened, in words, and what comes next: nothing more, another step, or someone to act now. There is no tick alone |
| **Not reached** | After the number of attempts or the time the site sets, it loops back to a named person, who decides and writes what to do. It never closes itself |
| **Moved away** | It stays with the sender until the new team accepts, as for a [transfer of care](interoperability/closed-loop-referral.md#every-sent-item-not-only-a-referral-vc-1) |

- **Met and helped are two things.** A count of follow-ups made in time is reported beside what came of them, and says how many had
  no contact. The target is never shown to the clinician as the reason to ring.
- **No score orders the list.** It is by when each is due, with no risk level (SW-1, NFR-12). The reason is not shown on a list
  that others can see (SW-6).
- **Not reached is not "did not attend"**, and it is not said to be the person's doing (H-071). It is also not evidence that the
  person is safe.
- **Before a call, the record is asked whether the person has died,** so that a family is not rung about an appointment.
- **What stood in the way goes with it:** housing, money or being alone, where the person agrees, because the follow-up team
  needs it most.
- **It is not a crisis service.** The step says what the person was told to do if they need help sooner.

It reuses the referral's parts: a stated status, a person's reason for each end, timeouts that reach a worklist, and new rows in
place of edits. It differs in one way: a referral closes when the recipient answers, and this closes only when the person has been
spoken to or someone has decided what to do instead. IW-4 is the store for it.

## Order of work

Template model and versioning (`XP-12`) after the pathway basics (CA-2) and OQ-CP3; the editor (`XP-13`) after that; pathway analytics (`XP-14`) started earlier because it reads data that exists: the time referrals spend in each step, those still open and those completed with no appointment ([report](../operations/reports/README.md), 2026-12-19).

## Not done, not verified

No tool was built or evaluated. The three step types are the project's reasoning from the survivor grief research, not taken from a guideline, and no one who would use them has seen them. The HL7 layering is from the guide's documentation pages and a few papers read by search result, not in full. Whether clinicians find a constrained editor usable is untested and needs summative testing with clinicians (NFR-10).

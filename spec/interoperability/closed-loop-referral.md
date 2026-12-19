# Closed-loop referral: a draft state model

**Draft, proposed 2026-11-02.** The table below is written as a pure function in `electronic-patient-record-domain/src/referral.rs` (PC-1) with tests; the referral store, its routes and the referrer's worklist use it. It sharpens task CA-3 (referrals with closed loop) and PA-14 (outcomes beyond accept and reject) from one outside source, read in part: the *Care Coordination and 360 Referrals* proof-of-concept FHIR guide ([home](https://kevinmayfield.github.io/PatientCareCoordination/en/index.html), v0.1.0, "Draft as of 2026-11-02", one author, no licence stated). That guide says it is "not an authoritative source" and "must not be used for implementation or clinical purposes", and it marks several of its own rules "To confirm". Its authority is IHE's 360X profile, which I have **not** read. See [`plan.md` §24](../../plan.md). Copy nothing from it without finding its licence.

**Where a referral sits (2026-11-04).** A referral is one **step on a care pathway** ([domain model 5.2.1](../05-domain-model.md)), not a record on its own: the loop below says whether that step is open or closed, and the pathway says who owns the patient's route and what comes next. Today a referral stands alone (no pathway is built), so an unanswered referral is caught by the referrer's worklist and the timeouts (H-044) rather than by the pathway.

## The loop

A clinician (the **referrer**) sends a request; a service (the **recipient**) accepts or declines, may book, may report in between, and ends with an outcome that tells the referrer what happened. The loop is closed only when the referrer receives a decline or an outcome. The EPR owns the clinical request and the loop; referral administration stays with a PAS ([`../02-scope.md`](../02-scope.md), PA-1).

## Proposed states

| State | Entered by | Left by |
|---|---|---|
| `requested` | the referrer sends the request | accept, decline, `information-requested`, `redirected`, a cancel request |
| `accepted` | the recipient accepts | `appointment-booked`, `interim-report`, `completed`, `declined`, `deferred`, a cancel request |
| `declined` | the recipient declines, **at any time, including after acceptance** | (end) |
| `appointment-booked` | the recipient books | `no-show`, `interim-report`, `completed` |
| `no-show` | the recipient records a missed appointment | `appointment-booked` (rebooked), `declined` |
| `interim-report` | the recipient sends a note while care continues; **repeatable** | `interim-report`, `completed` |
| `completed` | the recipient sends the outcome | (end) |
| `cancel-requested` | the referrer asks to cancel | `cancelled` (the recipient confirms), `completed` (the recipient reports an outcome instead) |
| `cancelled` | the recipient confirms | (end) |
| `information-requested` *(provisional)* | the recipient needs more | `requested` when it is supplied |
| `deferred` *(provisional)* | the recipient puts it on hold | `accepted`, a cancel request |
| `redirected` *(provisional)* | the recipient sends it elsewhere | (end; a **new** referral with a **new** id replaces it) |

The three provisional states are marked "To confirm" in the source, as is who raises the replacement referral. Treat them as proposals.

## Rules (each from the source, to be checked against 360X)

1. **One referral id, set by the referrer, never changed.** Every later message and every report carries it. A local second id (England's UBRN is one) is a pack's identifier system, not core ([`../02-scope.md`](../02-scope.md) equity rule).
2. **A cancellation is a request.** The recipient may not honour it and may report an outcome instead. The referrer's screen must say "cancellation requested" and never "cancelled" before confirmation (H-106). One that nobody confirms goes on the sender's worklist after the same period as a referral nobody answers, in the words "Cancellation requested, not yet confirmed", and leaves it only when the recipient confirms or reports an outcome (PC-4).
3. **A decline can arrive after acceptance.** The referrer's worklist must show it.
4. **Status is explicit.** The source faults a national standard for inferring status from combinations of resource statuses; store one status and refuse a transition the table above does not list.
5. **An outcome that names no referral is not filed silently.** The source's most common gap is a letter that does not say which referral it answers. It goes to a queue of unmatched outcomes for a person, like a refused feed message.
6. **Do not copy a flag's detail into a referral.** A safeguarding flag points to a plan its owner holds ([`flags`](#patient-flags-an-idea-not-a-design)); the referral says that a flag exists and who to ask.
7. **Time is not in the source.** It has no timeout, retry, acknowledgement or escalation rule. Ours, from CA-3: no response after N days, accepted with no outcome after M days, and an appointment date passed with no outcome, each show on the referrer's worklist (PC-3). A referral made on paper and typed later has waited since it was made (CA-9).
8. **A merge hides no referral (CQ-76, 2026-12-18; ours, not the source's).** A referral made on a record that is now merged into another is on the surviving chart: in its list, with its history, its next step, its suspicion, and as the referral a new one replaces. It stays on the record it was made on and names it (the screen marks it as on a merged record), and every step and every version of its suspicion is written there too, so undoing the merge puts each referral back where it was. A replacement made from the surviving chart is a new referral and belongs to that chart. From any other chart the referral's id is a miss.

## FHIR mapping the source proposes

`ServiceRequest` for the request (the referral id is `identifier`; the form is `supportingInfo`); `Task` for the state (`basedOn` the request; `businessStatus` for states FHIR's `Task.status` lacks; `on-hold` for `deferred`); `Appointment` (`basedOn` the referral); `Composition` for an interim note and for the outcome (the outcome as a HL7 Europe Hospital Discharge Report document). The source gives **no table from our states to `Task.status`**; that is ours to write and to test.

## The outcome as a Hospital Discharge Report (PC-9)

**A design note, 2026-12-19. Nothing here is built.** CA-1's discharge summary and CA-3's outcome take the shape of HL7 Europe's *Hospital
Discharge Report* 1.0.0, a trial-use FHIR R4 guide dated 2026-10-16 ([scope](https://hl7.eu/fhir/hdr/scope.html),
[Composition](https://hl7.eu/fhir/hdr/StructureDefinition-composition-eu-hdr.html)), published as CC0. It is built for the discharge reports that the
European Health Data Space regulation lists in Article 14.

**What the guide asks of the document.** One `Composition` with a status, a date, a title, one patient, **one encounter** and at least one author, who is the
person responsible for what it says and not necessarily the one who typed it.

**What we take from it:**

1. The names of its sections: alerts, allergies, why the patient came in, the hospital course, problems, procedures, results that matter, devices, medicines at discharge, and the plan.
2. **An empty section is a fact to be stated.** Every section is optional in the profile, so a report with no allergies section is valid. Ours always has alerts, allergies, medicines and the plan, and each says
   what is recorded, that none are known, or that it was not asked or could not be read. This is our rule, not the guide's.
3. The outcome of a referral carries the referral's id. The guide's scope leaves out how a report is sent, and the pages read have no rule for this, so the loop above stays ours.

**Where it does not fit:**

- **An outpatient letter or an outcome with no stay.** The report needs an encounter, and its type is fixed to a hospital discharge. An outcome from a clinic, a community service or a therapist must not be sent as a hospital discharge.
  It keeps the same sections under its own document type, which is **not chosen** (OQ-PC6).
- **Emergency and mental-health discharge.** The 360 Referrals guide says that these do not fit yet. The discharge guide's scope, background and Composition pages say nothing of either.
- **A patient who refused disclosure, or part of it.** A report is a copy that leaves: the [refusal](../patient-refusal-of-disclosure-of-records/index.md) is checked when it is made, and it says if something was left out only where saying so does not itself disclose.

**Not read:** the guide's logical models, obligations and design pages, and the last part of the Composition page, so who attests or keeps the document is not settled here. No clinician has read this note.

## Outcomes and the unmatched queue (PC-2, hazard H-044)

An outcome, decline or interim note names the referral it answers by the referral id. On arrival there are four cases, each audited:

| Case | What happens |
|---|---|
| The id matches a live referral and the event is allowed in its state | The referral moves (`next` in `electronic-patient-record-domain/src/referral.rs`) and the referrer's worklist shows it. |
| The id matches a referral but the event is not allowed (an outcome after `cancelled`, a decline after `completed`) | Refused by the state table; the message goes to the queue with the reason, and the referrer is told. It is never dropped. |
| The id matches no referral | The message goes to the queue. It is **not** matched by patient and date. |
| The message carries no id | The same queue, marked "no referral id", because this is the source's most common real gap. |

The **queue** is a list a person must clear, in the shape of the feed-refusal queue: each entry keeps the message as received, why it did not match, who cleared it, how (matched by hand to a named referral, or dismissed with a reason) and when. A clearance is a new row, never an edit. A count shows on the referrer's worklist and to the owning team, so an unmatched outcome has a place where someone looks. A hand match is a separate, audited act by a person with a role, and it records both ids; it does not change the sender's message.

**Built so far (2026-11-03): the store only** (`referral_unmatched.rs`, migration 23): the four cases above, the append-only entry and clearance, a hand match that records both ids. No route, policy row, audit row, screen or worklist count exists, so no inbound message can reach it yet, and the team that owns the queue is still undecided. Not designed here: who owns the queue when the sender is another organisation (OQ-PC2's neighbour), how long an uncleared entry may wait (PC-3), and the table for the referral itself (CA-3). A referral id mistyped as another real one cannot be caught by software.

## Every sent item, not only a referral (VC-1)

**A design, proposed 2026-12-19. Nothing here is built.** A discharge summary, a clinic letter or a transfer of care that never
arrives looks, to the person who sent it, like one that did. The same loop applies to anything clinical that leaves here.

**Four facts, never one.** "Sent" is not "received", and "received" is not "read" or "acted on". The screen says only the last one
that is known, with its time, and never a later one it has assumed.

| Fact | Who says it | What it does not say |
|---|---|---|
| **Waiting to go** | This service: the item is stored and no send has worked | That anyone outside has it |
| **Delivered** | The receiving system's acknowledgement | That a person has seen it |
| **Accepted** | A named person or team there takes the action or the patient | That the action is done |
| **Done, or declined** | The same team, with an outcome or a reason | |

Which facts an item needs depends on what it asks for:

| Item | Closed by | Until then |
|---|---|---|
| **For information** (a copy of a letter) | Delivered | The sender's list shows it if it fails or waits too long |
| **Asks for an action** (a discharge summary asking a practice to repeat a blood test) | Each action accepted or declined, one by one (IW-4) | The action stays with the sending team |
| **Transfer of care** | Accepted by the receiving team (IW-2) | The sending team stays responsible, and both screens say so |
| **Referral** | A decline or an outcome, as above | As above |

Rules:

1. **A non-delivery is an item on a list that a named team reads**, and not a line in a log. It says what did not arrive, for whom,
   where it was going, why if that is known, and since when. It obeys the [budget for generated work](../pathway-design.md#a-budget-for-generated-work-vc-7).
2. **Silence is a non-delivery.** No acknowledgement within the time the site sets puts it on the list. No time is suggested here.
   An item waiting because something holds it (a report of death, say) is listed as held, with the reason, and not as failed.
3. **An item with nowhere to go is listed at once.** No address, no known practice or a recipient that takes no messages is a
   non-delivery from the first moment (VC-2).
4. **A person ends it, in one of three ways:** sent again; sent another way (by telephone or on paper, with who took it and when);
   or not needed, with a reason. Each is a new row and nothing is deleted. Sending again keeps the item's id, so that a recipient
   can tell a repeat from a second item.
5. **A correction follows the original.** If a sent item is later corrected or entered in error, each place it went to is owed the
   correction, and that is a sent item of its own.
6. **A refusal is not a failure.** An item not sent because the patient refused disclosure is not put on the list as undelivered,
   where someone might send it by hand. It is recorded as refused, for those who may see that.
7. **The patient's copy is not proof.** That the patient was given a letter does not close the loop with the practice.

**What exists.** Referrals have the loop, the timeouts and the unmatched queue. The outbox keeps events, attempts and refusals; it
sends no discharge summary, letter or transfer, because none can be written here yet (EM-8). Nothing lists a failed delivery to a
clinician. **Not decided:** which team reads the list when the author has left or the ward has closed, and how long is too long
(OQ-PC2's neighbours). A hazard row is added with the first code.

## Patient flags: an idea, not a design

The source proposes a `Flag` that **points to** a plan someone else owns (child protection, looked-after status, a risk, a reasonable adjustment) instead of copying it, says who to contact, is not a `Condition`, and notifies the owner when it is read. R4's `Flag` cannot reference a `CarePlan` without an extension, and which extension is "To confirm". Task PC-7 holds the questions; PA-6 already covers reasonable adjustments.

## Not covered by the source, and so by nobody

Authorisation, consent, break-the-glass and tamper-evident audit of a referral; who may cancel or redirect; what happens when the recipient is unreachable. This repository's policy engine, consent and audit trail answer the first three; the rest are open questions OQ-PC2 and the timeouts above.

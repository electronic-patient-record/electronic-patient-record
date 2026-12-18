# Problem list (EH-1)

**Built 2026-11-24. A screen since 2026-12-18** (below). FHIR `Condition` since 2026-12-18, out only (below). No clinician review. NOT FOR CLINICAL USE. The idea's source is [openEHR and `openehr-rust`](../lessons/openehr-rust/index.md); the rules below are the author's and no clinician or Clinical Safety Officer has read them. Hazard H-066. Part of RC-5.

## Rules

1. **A problem is a condition, diagnosis or complaint on the patient's running list.** It belongs to the patient, not to a visit: it has no encounter, and a field it does not know is refused.
2. **The title is in words** (up to 200 characters). A code may sit beside it; a SNOMED CT code has its shape and check digit checked and is not looked up.
3. **Certainty is required and never assumed**: `unconfirmed`, `provisional`, `differential`, `confirmed`, `refuted`. It is apart from whether the problem is current, so a suspected diagnosis is never shown as a confirmed one for want of a field. A refuted problem is kept and cannot be active or in remission.
4. **Status**: `active`, `remission`, `inactive`, `resolved`, `entered-in-error`. Entered in error is final, needs its own permission, and cannot be the first version.
5. **Dates are as precise as they are known** (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`). One in the future is refused. An end before the start is refused only when that is certain: 2020 against 2020-05 is accepted. An active problem has no end.
6. **A problem may name its cause** (`due_to`), another standing problem of the same patient. Never itself, directly or through others. A problem that others name cannot be marked entered in error until they no longer do. One writer at a time holds the list while these are checked. This is for one condition with effects in several organs (CF-4), and it says nothing about genetics.
7. **Every change is a new version with a reason.** A whole record is sent each time, with the version it was made from.
8. **The summary groups problems by their recorded cause** (`causes`, 2026-11-25, CF-4): each top cause with every problem that comes from it, directly or through others; `cause_not_on_list`, whose cause does not stand on this list, as after an unmerge; and `cause_refuted`, whose own cause is refuted. Nothing is worked out from a title or a code, and a problem in no group has no recorded link, which is not the same as no link. A refuted cause is said and not refused: the effect may be real whatever its cause.
9. **An empty list is `not-recorded`, never none.** There is no "no known problems" statement (OQ-EH2). The summary keeps confirmed and unconfirmed active problems apart.
10. **There is no note field.** A note has its own author, time and signature (CN-1).
11. **A patient and a proxy read none yet** (OQ-EH1), as for a suspicion: a list can hold a diagnosis the patient has not been told.
12. **The audit row** holds ids, versions, statuses and counts, never a title, a code or a reason.

## Routes

`GET` and `POST /api/patients/{id}/problems`, `PUT …/{problem_id}` `{record, expected_version, reason}`, `GET …/{problem_id}/versions`, and `GET …/as-at?time=` ([as at a time](../as-at/index.md)). Policy resource `Condition`: a clinician reads, records, changes and retracts; a nurse or allied professional reads, records and changes; a pharmacist reads.

## The screen (EH-15, 2026-12-18)

A section on the patient page (`ProblemListSection.svelte`, `lib/problem-list.ts` in the UI). It is read when the page opens and again when emergency access opens or ends.

1. **Every line starts with the certainty**, then the title: "Provisional (a working diagnosis): asthma". An entry recorded by mistake starts with "Entered in error" instead, so that it never opens with "Confirmed", and its certainty follows.
2. **Five headings:** current and confirmed; current and not confirmed; no longer current; ruled out; entered in error. A heading with nothing under it is left out. A problem in remission is under a current heading and says "in remission" (assumed; for a clinician to confirm).
3. **The recorded cause is said on the line.** One that was ruled out says so, and so does one that is not on the list this reader is given. A problem with no recorded cause says nothing.
4. **An empty list says "None recorded here"** under a note that this does not mean there are no problems. A refused, failed or garbled answer is said and never reads as empty. Withheld entries are counted where the service counts them.
5. **Recording asks for the title, the certainty and the status, and fills in none of them.** A problem that was ruled out is not offered a current status.
6. **A change needs a reason** and names the version that was read. What the form does not show (a code) is sent back as it was. A severity (mild, moderate or severe) and a body site in words are optional, neither has a default, and a change can take either away. The title of a coded entry cannot be changed here, so that the words and the code stay together.
7. **Each entry has a history**, read only when it is opened: every version, oldest first, in the words of the list, with who wrote it, when and why. A cause named in an old version is shown with the title it has today.
8. **The patient summary shows the current problems** (`ProblemsGlance.svelte`), with those not confirmed apart. It counts the ones no longer current and those ruled out, so that a short list never looks like the whole one, and leaves out entries made in error. A care-setting layout may move or hide it (assumed; for the Clinical Safety Officer to confirm). Hidden, it is named among what the summary does not show.

## In FHIR (EH-15, 2026-12-18)

`GET /fhir/R4/Condition?patient=` and `/fhir/R5/Condition?patient=` give the list as FHIR `Condition`, read-only. They use the same service function as the JSON list, so the same role, care relationship, purpose, consent, withholding and audit row. A patient and a proxy are refused, as there.

1. **The certainty always goes out**, as `verificationStatus`, whose words are the same five. The status is `clinicalStatus`. The two are never folded together.
2. **A problem that was ruled out goes out as `refuted`**, with a note that says so in words. A receiver that ignores `verificationStatus` would still show its title. FHIR marks that element as one that may not be ignored, and nobody has checked what any receiver does (assumed acceptable; for the Clinical Safety Officer to confirm).
3. **A problem entered in error is left out.** A receiver that took it before asks for `verification-status=entered-in-error` and is told its id, its version and that it is withdrawn, never its title. R4 forbids a `clinicalStatus` there and R5 requires one, so R5 says `unknown`.
4. **A recorded code is withheld** and a note says so, as for an allergy (AG-3).
5. **The recorded cause** is the HL7 extension `condition-dueTo`, only where the cause is on the list this reader is given. Otherwise a note says that a cause is recorded and not shown. A note also says when the cause was ruled out.
6. **An empty list, and one that may not be whole, each carry a warning.** Neither is a statement that there are none.
7. **One problem by its id** (`/fhir/R4/Condition/{id}` and R5) is what the search of its record gives, with the same checks, withholding and audit row. After a merge it is on the surviving record, so a reader needs a care relationship there. One entered in error answers that it is withdrawn, without being asked for. One that is withheld answers 404, as an id that is not there does, **so a 404 is not a statement that the problem does not exist**. An id that is on a record the reader may not see answers 403, so a guessed id can be told from one that is not there; ids are random.
8. What was not stated (severity, body site, days) is left out. `meta.lastUpdated` is when this version was written. `recordedDate` is not given, because the service does not say when a problem was first recorded in the list.

## How it differs from its neighbours

- A **suspicion** (RS-1) is what a referrer suspects on one referral, with a pathway and an outcome. It is not put on this list, and an outcome of "confirmed" does not add a problem: a clinician does (OQ-EH3).
- An **observation** is a measurement; an **allergy** has its own list and banner.
- A **health concern** (what worries the patient or the team, not a diagnosis; US Core's `health-concern` category of `Condition`) has no place yet: it would be coded as a disease or lost. Proposed as its own category in OM-3 ([OpenEMR comparison](../openemr/index.md)).

## Not done

- On the screen: entering a code; the groups by cause. Labels are [on the screen](../access-control/masking.md). The list as at a time has [a page of its own](../as-at/index.md). Writing a `Condition` through FHIR. A lookup of codes; ordering by importance; duplicates of one condition are not found; amendment requests (RC-4) cannot name a problem.
- **After an unmerge a cause may be on the other record**: the list says so (rule 8), the screen shows it on the line and nobody is told (OQ-GC2).
- A title is free text and can hold anything, including another person's name.

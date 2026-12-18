# Reads as at a time (EH-2)

**Built 2026-11-24** in the service, for allergies (with their statement and banner), the problem list and relative history, **and for refusals of treatment since 2026-12-18**, on the screen too. **A screen since 2026-12-18** (below), unreviewed. NOT FOR CLINICAL USE. Hazard H-068. The idea's source is openEHR's `version_at_time` ([lessons](../lessons/openehr-rust/index.md)).

## What it answers

*What did the record say at this time?* For example, what the allergy list showed when a medicine was given. The append-only versions already held the answer and no route could ask for it. It is **not** the record as it stands, and not today's record with the later lines left out.

## Rules

1. `GET …/as-at?time=` with an RFC 3339 time and an offset or `Z`. Missing, unreadable or in the future is a 400. There is no default: now would pass for an answer about the past.
2. Each entry is the latest version written at or before the time. One first written later is not there. One marked entered in error later **is** there, as it was, with `changed_since: true`.
3. **Merges are those that stood then** (`links::linked_ids_at`), so a merge made later is not followed and one reversed since is.
4. **Access is decided as it stands today**: role, relationship, purpose, consent. Someone who may not see the list now may not see it as at a time.
5. The answer carries `as_at` and `read_at`, and the audit row holds the time asked for.
6. **It says what it is** (AG-7): `basis` is `reconstruction-of-stored-versions`, and `left_out` lists what could have changed what was seen: amendment notices, the access rules and the identity at the time, what a screen showed, and whether a write in progress had finished. It never says what a clinician saw or knew.

## Refusals of treatment (EH-15, 2026-12-18)

`GET /api/patients/{id}/treatment-refusals/as-at?time=` answers whether a refusal was on the record when a treatment was given. The rules above hold. Each refusal says when its version was written, whether the record has changed since, and whether it was on a record merged into this one **then**. The summary is worked out from the list as it was: `none-recorded` is what had been stored by then, never that nothing was refused. It does not say that a refusal was valid, that anyone had seen it, or that it applied. **On the screen** each is in a line: its state, what is refused in the record's words, when it applies, whether it holds if life is at risk, why it is doubted, and that it may be another person's. The rest of the record (its form, who said it, who heard a withdrawal) is on neither this page nor its history. An answer with a state the page does not know is not shown, and is never read as none.

## Implants (EH-15, 2026-12-18)

`GET /api/patients/{id}/implants/as-at?time=` answers what the record said about a device when a scan was done. The rules above hold, and each entry says what a refusal's does. The summary is worked out from the list as it was: an implant taken out since is in place there if the record said so then. It decides nothing about a scan, and `none-recorded` is not none. The patient may read their own, as they may read the list. **On the screen** each is in a line: the device, where, since when, its MRI status as recorded, and whether it was taken out or entered in error. Each line carries its own MRI status; the record page's note that some in place are MR Unsafe or not known is not repeated.

## Reasonable adjustments (EH-15, 2026-12-18)

`GET /api/patients/{id}/adjustments/as-at?time=` answers what the record said a person needed on the day of a visit. The rules above hold, and whoever may read the list may read it as at a time. One ended since is there as it was. `overdue` is whether the date to check it had passed **then**, on the site's day. The words for a code are today's, from the catalogue. An empty list is what had been stored by then, never that the person needed nothing, and it does not say that a need was met. **On the screen** each is in a line: the need with its note, when that version was written, the date to check it or that the check was overdue then, or when it ended. Why it was recorded stays in its history.

## Observations (EH-15, 2026-12-18)

`GET /api/patients/{id}/observations/as-at?time=` answers which readings were on the record when a decision was made. The rules above hold, and the access decision is the list's. **The time is when a reading was written down, not when it was taken:** one taken before the time and written down after it is not there, because the record did not say it yet. Each reading has both times. One corrected or marked in error since is there as it was. The flag is worked out now, by today's rule, from the value and the range of then. An empty list is what had been stored by then, never that nothing was measured. **On the screen**, as "Vital signs", each is in a line: what, the value or why there is none, where it sits, when it was taken, when it was written down (and how late), and whether it was entered in error. Every reading is listed, newest first, with no trend.

## Results (EH-15, 2026-12-18)

`GET /api/patients/{id}/results/as-at?time=` answers which results were on the record, and whether they had been signed off **by then**. The rules above hold, and the access decision is the list's. **The time is when a version was filed, not when it was issued.** The sign-off state and the latest sign-off are worked out from the sign-offs made by then, so one signed later reads as unsigned; `changed_since` is about the result and not about its sign-off. The version that was signed is named by its number and not sent. A sign-off says that someone signed, never that nobody else had seen the result. An empty list is what had been stored by then, never that no test was done. **Not on the screen:** the record page shows no results yet either (OR-4).

## Referrals (EH-15, 2026-12-18)

`GET /api/patients/{id}/referrals/as-at?time=` answers which referrals were on the record, and **where each was then**: its state and what had happened last. The rules above hold, and the access decision is the list's. Why an appointment was missed is for the same readers as in the list (the care team and the patient). `changed_since` means that a step has been taken since. There is no `next`: what may follow is decided by the referral as it stands now, and a past answer must not offer a step. **The time is when a step was written down**, so a referral made on paper and typed later is there only from then, and its `late_entry` says when it was made. **A suspicion is not in the answer**, and the answer does not say whether there was one; its versions are read with the referral. An empty list is what had been stored by then, never that the patient had been referred nowhere. **On the screen** each is one line: to whom, how urgent, where it was, when that was written down, why an appointment was missed, and what was asked; above them stands that this does not say whether a referral carried a suspected condition.

## The screen (EH-15, 2026-12-18)

"The record at a past time", its own page (`/patients/[id]/as-at`), linked from the patient page. Wording unreviewed, and machine-written outside English.

1. **A warning is always there:** this is not the record as it is now, it does not say what anyone was shown or knew, and nobody is to be treated from it. The patient banner is today's, and the warning says so.
2. **Every list is headed with its time**, in a dashed frame, and is never headed with its name alone. An entry with a later version says that the record no longer says it.
3. The time is typed in the site's zone (H-087). There is no default, and nothing is read before one is given.
4. An answer that does not say its time, or whether an entry has changed since, is not shown.
5. An empty list says that nothing had been stored by then, which is not "none". Withheld entries are counted.
6. What the answer leaves out is listed in words, held to the service's list by a test.
7. Conditions in relatives are read only when asked for, as on the patient page (H-067).
8. **It is not printed.** Paper has the warning alone. The service has no name for a print of this page, so one could not be logged truthfully.

## Limits

- **It is what was stored, not what was on a screen.** What a reader saw depends on the screen, a cache and the second (EH-10).
- The time of a problem or relative history version is the clock when the row was written, and it can be seen only after its transaction commits, a moment later, so an answer for that moment has a version nobody could read (`tests/entries_store.rs` holds this). The time of an allergy, adjustment, observation, result or referral version, and of a sign-off, is when its transaction **began** (`now()`), so a write in progress at the time asked may be included.
- **Two clocks (HO-3).** A version's time is the database server's clock; "in the future" is judged by the service's
  clock. Where the two differ (separate hosts, or a container's virtual machine after sleep) a time just written can
  be refused as in the future for as long as the difference, or a time asked "now" can fall before a write just made.
  Nothing measures the difference; a deployer keeps both hosts on one time source. The store's tests ask the database
  for "now" for this reason (`db_now` in `tests/entries_store.rs`).
- Consent, relationships and the patient's identity are not given as at the time. A patient who exists now is enough; whether they were registered then is not asked.
- Amendment notices are not part of the answer.
- Assessments, suspicions, consents and the rest have no such read (EH-15).

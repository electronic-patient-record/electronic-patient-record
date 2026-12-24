# Task rules

Status: the rules and the store built 2026-11-17 (TL-3, TL-4, TL-14); no route, screen or event hook yet, so nothing
makes a task in a running service. From [`../lessons/tellescope/index.md`](../lessons/tellescope/index.md). Hazard
H-059.

## What a rule is

A rule, held as versioned data (`electronic-patient-record-domain/src/task_rules.toml`, read and checked by
`task_rules.rs`), says: when **an event** happens to a patient's record (a result filed or signed off, an observation
out of range or entered in error, a referral stepped or closed) and **its conditions** hold (each a fact of the event,
one of some values), **a team** (a role) gets **a task**, due after **working days** on the site calendar, with
**reminders** some working days before, and **the events that cancel it** while open.

**A rule creates a task and nothing else.** It never messages a patient and never changes the record. The file has no
place for another action; an unknown key stops it loading.

**Approval.** A rule with no approver and day is a draft: the dry run shows what it would make, and nothing is made.
Every rule built in is a draft until it is decided who approves one (OQ-TL1).

**Where it comes from (OM-1).** Every rule version carries `[rule.source]`: its **author**, the **evidence** it rests on
and the evidence's day (`evidence_on`, `YYYY-MM-DD`), the **population** it is for, its known **limits**, and whether it
is **predictive** (`yes`, `no`, `not-known`). The idea is ONC's (b)(11) source attributes, taken without the law
([OpenEMR](../openemr/index.md)). Every attribute is required and none may be empty: `not-known` is written, and shown as
written. Who reviewed it, and when, is its approval. The dry run shows each planned task's source, and each task on a team's list has `rule_source`: the same attributes and the approval (null for a draft) of the rule version that made it, as the rules now running give them. It is null when they do not hold that version: another version's source is never given as this one's. A site that changes a version's attributes without a new version number changes what older tasks say.

**Checks when the file is read:** versions of a rule run 1, 2, 3 ... with none missing; approver and day both or
neither; a condition only on a fact its event carries, with values; due in 0 to 60 working days; at most five distinct
reminders within the due period; never cancelled by its own event; no two rules the same event, conditions and task
(TL-14); source attributes all given, `evidence_on` a day or `not-known` (OM-1).

## Where the rules come from

The built-in catalogue (`task_rules.toml` in the domain crate), every rule of which is a draft; or, when
`EPR_TASK_RULES_FILE` names one, the site's own file, in the same shape, which **replaces** the catalogue. Either is read
once at start-up and checked the same way (above), and every team must be a role word (OQ-TL3). A file that cannot be
read, is over 1 MB, does not check, or names a team that is no role stops the service, naming the setting and the file.
The start logs how many rules run, how many are approved, and from where. The dry run uses the same rules. A site file's
`approved_by` is the site's own word: who may approve is still OQ-TL1. Changing the file takes a restart.

## Working days

The event's day is the site's calendar day it fell on (`site::day_in`). Saturday, Sunday and the site's holidays are not
working days. Due in 0 working days is that day, or the next working day if it is not one. A reminder N working days
before the due day is never set before the event's day.

**The site's holidays** are `EPR_SITE_HOLIDAYS`: calendar days `YYYY-MM-DD`, separated by commas or spaces, at most 200;
unset or blank is none (weekends are still not working days). Checked once at start-up with the time zone
(`site::init`): a value that is not a calendar day, such as `25/12/2026` or `2026-02-30`, stops the service, because a
due day counted through a forgotten holiday is a day early and nobody would know why. The built-in rules are checked
then too, so a rules file that does not load stops the service rather than the first result filed.

## Events raised

| Event | Raised by | Facts | Source |
|---|---|---|---|
| `result-filed` | `results_store::create`, a result filed at version 1 that is not entered in error | `test` (the name as reported); `abnormal`, `true` for an abnormal or critical flag, `false` for a normal one, and absent with no flag (silence is not normal) | `result`, the result's id |
| `result-filed`, again | `results_store::update`, an amended or corrected version flagged abnormal where the last was not (a second abnormal version raises nothing) | as filed, from the new version | `result` |
| `result-signed-off` | `results_store::sign_off`, a new sign-off only (signing again raises nothing) | as filed, from the version signed; `after_sign_off`, whether an earlier version had been signed | `result` |
| `result-entered-in-error` | `results_store::update`, the version that marks it entered in error | `abnormal`, `critical` and `test` as they were before, so the tasks the result made can be cancelled; `after_sign_off`, whether it had been signed off, so that a rule can ask someone to look at what was done because of it (EC-3) | `result` |
| `observation-out-of-range` | `observations_store::create`, an observation outside its reference or critical range; `update`, a version out of range when the last was not (a second save of the same abnormal value raises nothing) | `code` (LOINC); `flag` (`critical-low`, `low`, `high`, `critical-high`) | `observation`, its id |
| `observation-entered-in-error` | `observations_store::update`, the version that marks it entered in error | `code` and `flag` as they were before, so the tasks the value made can be cancelled | `observation` |
| `referral-stepped` | `referrals_store::request` (a step into `requested`) and `advance`, every step that does not end the referral | `state` (the state reached); `priority` (`routine`, `urgent`, `asap`, `stat`) | `referral`, its id |
| `referral-closed` | `referrals_store::advance`, a step into an end state (`declined`, `completed`, `cancelled`, `redirected`) | `state` | `referral` |
| `treatment-refusal-doubted` | `treatment_refusals_store::create` and `update`, a refusal that comes to be doubted (recorded doubted, or changed into doubt; a doubted one changed and still doubted raises nothing) (RF-7) | `kind`; `withdrawal_heard` (`true` when a withdrawal was heard, else `false`); never what is refused | `treatment-refusal`, its id |
| `treatment-refusal-resolved` | `treatment_refusals_store::update`, a doubted refusal that stands again, is withdrawn or is entered in error | `kind`; `state` (the state reached) | `treatment-refusal` |

Raising an event (`tasks_store::raise`) first cancels the source's open tasks that the event cancels, then makes what
the approved rules call for, so a new event replaces what an older one asked and never cancels a task it has just made.
Both run on the write's own connection; the results routes pass their transaction, which also holds the audit row.

## The store

`task_versions` (append-only, migration 40): version 1 as a rule made it (`open`), version 2 `done` or `cancelled`
with the reason and who: a person, or `event:<word>`. `task_current` is the latest of each.

- **All or nothing (TL-14).** Tasks are made and cancelled inside the transaction of the write that raised the event,
  each with an audit row (`Task/<id>`, the rule and version, the team, the source's kind, never its content); a rolled
  back write leaves no task.
- **Cancellation.** An event a rule names cancels that rule's open tasks from the same source record only.
- **Closing.** A person closes a task as done or cancelled, with a reason (1 to 500 characters), at the version they
  read; a stale version is a conflict; a closed task cannot be closed again.
- **Reminders (TL-4).** Each reminder is decided once (`task_reminder_decisions`: sent, or skipped with the reason);
  each run of the sender is recorded (`task_reminder_runs`). A reminder whose day fell after the last run and before
  today was missed while nothing ran: its rule says `send-once` (sent once, now) or `skip` (recorded with why). A
  reminder puts the task on its team's list as reminded; nothing goes to a patient. A task cancelled while the sender was
  down is not reminded when it comes back. A referral's timeouts are not reminders: they are worked out each time the
  sender's list is read, so none is stored to go stale and none needs cancelling.
- **At scale (AC-12, measured 2026-12-24).** The database finds the reminders that are due and undecided, 500 at a time, and each
  batch is decided in one write; before, a run read every open task with its text and wrote one decision at a time. On a
  laptop, unoptimised build, 100,000 open tasks: a run with nothing left to decide 0.15 to 0.19 s (5.6 to 8.8 s before), 1,000 due
  0.26 s (7.9 s), 100,000 due 8.4 s (339 s), and at most 28 MB for the test process (241 MB). A failure part way leaves whole batches decided.
- **The sender** (`task_reminders.rs`) runs every `EPR_TASK_REMINDER_MINUTES` (1 to 1440; a bad value stops the
  start). Unset, it is off and the start logs a warning: no reminder is decided, so none shows on a list. Each run takes
  the reminders whose day has come on the site's today, decides each (sent, or skipped with the reason), and records
  the run; one already decided, by another replica or an earlier run, is left. Each batch of decisions is one write, so a
  failure part way leaves the rest for the next run. The log line carries counts only. A team's list shows each task's
  `reminded_on`, the latest day a reminder was sent, or null.

## Routes

| Route | Who | What |
|---|---|---|
| `GET /api/tasks?team=<role>` | staff who hold the team's role | the team's open tasks, due first, up to 200, with `more` |
| `POST /api/tasks/{task_id}/close` | staff who hold the task's team role | `{expected_version, status, reason}`: done or cancelled, with a reason, at the version read |
| `POST /api/tasks/dry-run` | a clinician, the on-duty clinician, the Clinical Safety Officer | `{event, facts, day?}`: what the service's rules would make, drafts marked `approved: false`, each with its rule's `source`; writes nothing |

Policy resource `Tasks`, not clinical: a task is a pointer, and the record opens through the patient's routes. Every
list, close and dry run is audited with ids and counts; a refused list or close is audited too. **Assumed, awaiting the
maintainer (OQ-TL3):** a team is a role, so a task for `clinician` is for whoever holds that role, at any site and on
any care team. The service starts only if every built-in rule's team is a role word.

## Not built

An observation with no value, no range, or a range that
makes no sense has no flag and raises nothing (never read as normal or abnormal); a result amended from abnormal back to normal cancels nothing (no event says so); results from an HL7 feed (none is built);
an alert beyond the list (nobody is paged or messaged when a reminder is sent); who approves a rule (OQ-TL1); teams finer than a role (OQ-TL3); no clinician has reviewed the built-in rules' source attributes (OM-1).

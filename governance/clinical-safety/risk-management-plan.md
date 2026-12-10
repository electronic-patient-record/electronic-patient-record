# Clinical risk management plan (template)

**Status: a DRAFT template, written by an AI coding agent. It is not signed, not reviewed by a clinician, and not a
claim of compliance with DCB0129 or any other standard.** The Clinical Safety Officer (CSO) is named by each deploying
site (OQ-2, decided 2026-12-09: site configurable); the project names none, and until a site's CSO does, nothing in this
folder can be accepted or closed.

## What this plan covers

The software in this repository, service version 0.2.0, which is a scaffold (**not for clinical use**). Today it holds patient
identity, consent, care relationships, an audit trail and a clinician and patient interface, and clinical content: allergies,
vital signs, results and their sign-off, problems, relative history, compatibility typing, assessments, referrals and
suspicions, adjustments and reports of a death. **All of it is for synthetic patients only.** (This said "no clinical
content" until 2026-11-25; the audit of that day found it.) What is built is in [the service's specification](../../electronic-patient-record-service-with-rust/spec/index.md).

## Roles

| Role | Who | Notes |
|---|---|---|
| Clinical Safety Officer | *named by each deploying site (OQ-2): the person given the `clinical-safety-officer` role* | A registered clinician trained in clinical risk management. Owns this plan, accepts or rejects each hazard, signs the safety case report. |
| Maintainer | the repository owner | Keeps the hazard log current in the same change that alters behaviour. |
| Privacy officer | *not named* | Reviews the permission table, purposes and consent rules. |

## Method

1. **Identify.** A hazard is anything that could lead a clinician or patient to be harmed, or a record to be wrongly
   disclosed, changed or lost. Add it to [`hazard-log.csv`](hazard-log.csv) with its cause and effect.
2. **Rate.** Severity 1 (minor) to 5 (catastrophic) and likelihood 1 (very low) to 5 (very high), before the controls are
   counted on; `score = severity x likelihood`. The ratings in the log are **proposed by the author and not validated**.
3. **Control.** Name each control and point at the evidence (a test or a file). Write `path::test_name` in the evidence column to name the test; `scripts/check-hazard-log.py` fails when the file or the function is missing, and `--report` lists the hazards that name no test yet. A control with no evidence is not a control.
4. **Residual.** Say what is left: what the controls do not cover. This column is never empty.
5. **Review.** Only the CSO sets a hazard to `accepted` or `closed`, and records their name in `reviewed_by`.
   `scripts/check-hazard-log.py` refuses either status without a name. On every pull request it also compares the log
   with the base branch and fails a change that sets either status, adds a hazard in either status or changes
   `reviewed_by`, unless the author is in `reviewers.txt` as it is on the base branch (empty until a CSO is named), and
   fails any change that removes a hazard.
6. **Keep current.** A change that could alter what a clinician sees, decides or signs is labelled `clinical-impact` and
   must change the hazard log (`scripts/check-clinical-impact.sh`). When unsure, treat it as clinical.

## Not done

No clinical risk assessment workshop, no external review, no CSO, no safety case report beyond the
[template](safety-case-report-template.md), no link to a clinical advisory group, no post-market surveillance process.

# Retention schedule (DRAFT)

**The periods are not set.** They are the controller's to set from England's health Records Management Code of Practice (or the local equivalent) and its own policy. Nothing here is advice, and **no retention period has been reviewed by anyone**. [`personal-data-inventory.csv`](personal-data-inventory.csv) gives every database column a retention class; `tests/personal_data_inventory.rs` fails when a column is missing from it.

| Class | Covers | Period | Today |
| --- | --- | --- | --- |
| `record` | Patient identity, consent, relationships, links, photos, allergies, observations, amendment requests, referrals and the queue of referral messages that did not match, the sender's acknowledgements of referral replies, the hazard register (each with its `_current` view) | Not set | Kept for ever. The clinical record is append-only: there is no delete path and no migration may add one |
| `audit` | `audit_events`, `break_glass_grants`, `break_glass_reviews` | Not set | Kept for ever by default; `audit_events` is protected by database triggers and a hash chain, is partitioned by month, and can move whole old partitions to the `audit_archive` schema after `EPR_AUDIT_ARCHIVE_AFTER_MONTHS` (12 months by default, OQ-OS7; `never` turns it off; moves, never deletes; the patient log and audit search still list archived rows through `audit_events_all`; H-042, OQ-OS7). `audit_archive_anchors` records each move |
| `feed` | `feed_refusals` and `feed_refusal_resolutions`: HL7 messages the service refused, with the raw message | Not set | Kept for ever. The raw message holds identity and may hold more, so it is the strongest case for a shorter period |
| `transient` | `axa_idempotency` (was `idempotency_keys` until 2026-11-07): the answer to a create that carried an `Idempotency-Key`, kept so a retry gets the same answer (OF-1, hazard H-043) | 24 hours (a setting in the code, not reviewed by anyone) | Removed after 24 hours: reused in place, and swept by an hourly job. It is the only table that deletes, and it holds no record of its own: the record is in the append-only tables. The stored answer can hold patient data while it lasts |

## Draft periods (QA-4): unreviewed

**Every figure in this section is UNREVIEWED.** It is a starting point for a controller, drafted on 2026-12-12 from England's *Records Management Code of Practice: a guide to the management of health and care records* (published August 2021, updated August 2023), Appendix II. The official pages (`transform.england.nhs.uk`, `digital.nhs.uk`) could not be fetched from here, so the Code was read from a copy of the PDF published by a GP practice (`alliedmedicalgroup.co.uk/wp-content/uploads/2025/08/NHSE_Records_Management_CoP_2023_V5.pdf`); check every row against the official [Appendix II](https://digital.nhs.uk/data-and-information/information-governance/guidance/records-management-code-of-practice/appendix-ii/retention-schedule-care-records) before relying on it. The Code is England's. A deployer in the European Union (OQ-NA1) takes its periods from its own member state's law, which this page does not give. A clinician, the Caldicott Guardian (or the equivalent role) and the records manager set the periods, not this project. No figure here is configured anywhere, and nothing is deleted.

What the Code says that applies to every row (pages 47 and 48):

- Its periods are **minimums**. With justification most can be extended, up to 20 years. A serious incident can call for up to 20 years.
- A period starts when the record **stops being operational**: usually discharge, or the patient's death. A few rows (marked `*` in the Code, such as cancer records) start at creation or diagnosis. If the record **comes back into use**, the period starts again from the end of that use.
- A record that several services write into as **one record** is kept for the **longest period of any service that contributed** (the "integrated records" row, page 54). The area "must have a way of identifying the longest retention period applicable to the record". This service is such a record, so the `record` class needs that calculation per patient, which does not exist.

| Class | Draft minimum (UNREVIEWED) | From the Code (page) |
| --- | --- | --- |
| `record`: an adult patient | 8 years after the record stops being operational | Adult health records, including medical illustrations such as images and video, and care plans: 8 years, then review and consider transfer to the Place of Deposit (p. 49) |
| `record`: a child or young person | Until the 25th birthday, or the 26th if the patient was 17 when treatment ended | Children's records: up to the 25th or 26th birthday (p. 50) |
| `record`: maternity | 25 years | Obstetrics, maternity, antenatal and postnatal: 25 years, "as much the child's record as the parent" (p. 55) |
| `record`: mental health | 20 years, or 10 years after death | Mental health records, including psychology, and records made under the Mental Health Act 1983: 20 years or 10 years after death, longer where the case is ongoing or recurrence is likely (p. 55) |
| `record`: cancer | 30 years from diagnosis, or 8 years after death | Cancer and oncology records (`*`, starts at diagnosis) (p. 56) |
| `record`: a patient who has died (general practice) | 10 years after death | GP patient records, deceased patients: 10 years (p. 51) |
| `record`: a referral that was not accepted | 2 years from the date it was refused | Referrals not accepted: 2 years, "an ephemeral record" (p. 64) |
| `record`: photos | As the record the photo belongs to | No row for an identification photo. Medical illustrations follow the record they are part of (p. 49) |
| `audit` | As long as the record it is about, so as long as the longest record above | The electronic patient record system "(along with the audit trails) should be retained for the retention period of the last entry" (p. 51). An electronic health record may need to be readable "for decades (including an audit trail to show lawful access and maintain authenticity)" (p. 30) |
| `feed` | **No row in the Code.** By analogy only: 2 years after the refusal is resolved, if what it carried has reached the record | Nearest rows: transactional messages, which need not be kept "once it is clear that the purpose of the message has been fulfilled" (p. 111), and referrals not accepted, 2 years (p. 64). The raw message holds identity: keep it short |
| `transient` | 24 hours, as today | Not a record in the Code's sense: a stored answer kept so a retry gets the same answer; the record itself is in the append-only tables |

What the Code says about systems that cannot delete (pages 38 and 39, and the "Electronic Patient Record Systems" row on page 51), which is this service's case:

- Where a system can destroy records, the Code is followed for digital records as for paper, with a **log of what was destroyed** ("a metadata stub").
- Where it cannot, records at the end of their period "should be made inaccessible to system users upon decommissioning", and "all reasonable efforts must be made to remove the record from normal daily use. It should be marked in such a way that anyone accessing the record can recognise it as a dormant or archived record. All activity in electronic systems must be auditable."
- Nothing may be destroyed while it is subject to an access request or legal proceedings, or wanted by a public inquiry (pages 38 and 46).

This service has no "dormant" or "archived" marking of a patient record, and no hold for an access request or legal proceedings. Both are recorded as questions below, not built.

## What is not decided

- **Erasure against append-only.** A period that ends in deletion conflicts with the rule that clinical data is never deleted. Which of retention, archive, redaction or a legal exemption applies is for the controller, the Clinical Safety Officer and a privacy lead. No deletion job exists and none should be written before that is decided.
- **Logs.** Operational logs (the service's, a proxy's, the database server's) are not part of the record: see [log retention](log-retention.md).
- **Sessions.** The UI keeps no personal data in the database; its server-side sessions are in the UI's memory. Their lifetime is a UI setting, not part of this schedule.
- **Backups.** Not covered: the runbook (`operations/backup/README.md`) says how to back up, and sets no period for keeping or destroying a backup.
- **A dormant record (QA-4).** The Code's answer for a system that cannot delete is to mark a record whose period has ended as dormant or archived and take it out of daily use. Whether this service should offer that marking, who sets it, and what a clinician sees on such a record is a clinical question (it changes what is shown) and has a hazard to write first.
- **Holds.** No hold stops a record from being treated as past its period while an access request, legal proceedings or an inquiry needs it. With no deletion this costs nothing today; it would need to exist before any disposal does.
- **The longest period per patient.** The Code asks a shared record to be kept for the longest period of any service that contributed. Nothing computes it: the record does not say which services (adult, children's, maternity, mental health, cancer) wrote into it.

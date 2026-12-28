# Data checks

Read-only queries that look for records a fixed defect may already have changed, or that a person must act on. Each says what it looks for, and each
row it returns is for a person to review: the record is append-only, so a correction is a new version with a reason,
made through the application, never a change to a row.

Run one in a read-only session, so a mistake cannot write:

```bash
PGOPTIONS='-c default_transaction_read_only=on' psql "$DATABASE_URL" -v ON_ERROR_STOP=1 \
  -f operations/data-checks/cq-47-lost-national-numbers.sql
```

| Check | Looks for | Test |
| --- | --- | --- |
| [`outbox-stuck.sql`](outbox-stuck.sql) | Outbox events left `failed` for a person after five failed deliveries, oldest first, with what each was for and the last reason; no payload (EprOutboxStuck in the [runbook](../monitoring/runbook.md)) | `outbox_store::depth_counts_owed_and_stuck_events` in the service |
| [`ac-11-shared-identifiers.sql`](ac-11-shared-identifiers.sql) | An identifier held by more than one current patient, with the version that added it to each and whether an HL7 message did: what the feed could leave before 2026-12-18 (AC-1, H-021) | `electronic-patient-record-service-with-rust/tests/data_check_identity_defects.rs` |
| [`ac-11-same-name-and-birth-date.sql`](ac-11-same-name-and-birth-date.sql) | Two current patients with one family name, first given name and birth date: a repeat the duplicate check could hide before 2026-12-18 (AC-2, H-002), or two people | `electronic-patient-record-service-with-rust/tests/data_check_identity_defects.rs` |
| [`ac-11-erased-given-names.sql`](ac-11-erased-given-names.sql) | Given names an HL7 message took off a record before 2026-12-18 (AC-5, H-021), or the first given name of somebody known by a middle one before 2026-12-25 (MN-5), with what the record holds now | `electronic-patient-record-service-with-rust/tests/data_check_identity_defects.rs` |
| [`h-021-words-for-numbers.sql`](h-021-words-for-numbers.sql) | Patients who hold a word such as `UNKNOWN`, zeros only or a sign for a hospital number, with how many family names their versions have had: more than one may be several people whom the HL7 feed wrote over each other before 2026-12-25 (H-021) | `electronic-patient-record-service-with-rust/tests/data_check_identity_defects.rs` |
| [`cq-47-lost-national-numbers.sql`](cq-47-lost-national-numbers.sql) | Versions that lost one of several national health numbers or removed the last one, even if a later edit restored it. The check ignores one-for-one corrections and changes to spacing or order (CQ-47, H-085) | `electronic-patient-record-service-with-rust/tests/data_check_lost_national_numbers.rs` |

**Not built:** running a check on a schedule, or anything that corrects a record.

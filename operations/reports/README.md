# Reports

Read-only queries that count what the record holds and name nobody. They are for a person with leave to read the
database, at the site: nothing here runs on a schedule or is sent anywhere.

Run one in a read-only session, so a mistake cannot write:

```bash
PGOPTIONS='-c default_transaction_read_only=on' psql "$DATABASE_URL" -v ON_ERROR_STOP=1 \
  -f operations/reports/referral-steps.sql
```

| Report | Says | Test |
| --- | --- | --- |
| [`referral-steps.sql`](referral-steps.sql) | For referrals sent in the last 12 months: the time spent in each step by those that left it, how many are still in each and for how long, how they ended, and how many were completed with no appointment booked (XP-14) | `electronic-patient-record-service-with-rust/tests/report_referral_steps.rs` |
| [`identity-measures.sql`](identity-measures.sql) | How many items wait in the referral and feed queues and for how long; merges, unmerges and merges undone in the last 12 months; and, with the reason, what cannot be known (SM-3, [measures](../../spec/clinical-safety/measures.md) M-01 to M-03). **Small numbers are shown**, because one wrong merge matters: it is for those who answer for safety at the site and is not published | `electronic-patient-record-service-with-rust/tests/report_identity_measures.rs` |

## Before anyone reads a figure

- **An empty cell in `value` is not zero.** `no_figure_because` says why. Few merges can mean few duplicates, or that nobody looked.
- **`left-step` alone flatters.** A referral that nobody answered is not in it. Read it with `open-in-step`.
- **Completed with no appointment is not a fault.** Advice by letter is a good answer. It is a question to ask, not a score.
- **It does not compare people or services,** and must not be made to: no author, recipient or patient is in it.
- **A withheld number in `referral-steps.sql` is not zero.** It stands for 1 to 10 patients. The limit and the rounding are an engineer's first draft
  (OQ-AR1). Adding up the other rows can still give a withheld number to within a few, so a privacy officer reads the
  output before it leaves the site.
- **A patient whose records were merged is counted once for each record,** and a referral counts from its first version,
  so one made before the 12 months and still open is not in it.

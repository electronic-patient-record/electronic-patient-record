# Built SQL: what reaches a query's text (ASVS V1)

The service talks to PostgreSQL through `sqlx`. Almost every query is a fixed string, and every value from a request is
**bound** as a parameter (`$1`, `$2`, …), never written into the text. In 141 places, across 31 files, the query text
itself is built with `format!` and handed to `sqlx` wrapped in `AssertSqlSafe`, which says "a person has checked
that this text is safe". This page records that check.

## The review, 2026-12-12

Every value written into a built query's text was listed mechanically (the named and positional arguments of each
`format!`) and each kind was read. They are:

| What is spliced | Where | Why it is safe |
|---|---|---|
| Column lists: `COLUMNS`, `columns()`, `SIGN_COLUMNS`, `columns::<R>()` | Most stores | Constants, or a function that returns a constant |
| Table, view and id names: `R::TABLE`, `R::VIEW`, `R::ID` | `entries_store.rs` | Associated constants of each record kind |
| Fixed clauses: `FROM`, `NOT_MERGED_AWAY`, `DUE`, `OVERDUE`, `by_identifier` and the other patient-search fragments, the watch-list `condition` and `order` | `patients_store.rs`, `watch_list_store.rs`, `disclosures_store.rs`, `adjustments_store.rs` | String literals in the code; their values are bound |
| Time formats: `TS`, `TS_FORMAT` | Several | Constants |
| Limits: `LIST_LIMIT + 1`, `OWN_LIMIT + 1`, `CANDIDATE_LIMIT + 1`, `SEARCH_LIMIT` | Lists | Numeric constants |
| A moment: `time(at)`, `now` | `break_glass.rs` | `now()`, or a `jiff` timestamp the code formats as RFC 3339 (a test clock); never text from a request |
| Hours until a review is due: `hours` | `break_glass.rs` | An integer from `EPR_BREAK_GLASS_REVIEW_HOURS`, checked at start-up |
| Referral wait periods: `waiting(timeouts)` | `referral_worklist.rs` | Priority words checked against the fixed list (routine, urgent, asap, stat) and whole numbers of days, from `EPR_REFERRAL_TIMEOUTS`, checked at start-up |
| Fixed SELECTs: `select(at)`, `select(true)` | `break_glass.rs`, `feed_queue.rs`, `referral_unmatched.rs` | Built from the constants above and a boolean |
| An archived partition's name: `partition` | `audit.rs` | Read from the service's own anchors, and refused unless `plain_name` accepts it |

**Read since 2026-12-12**

On 2026-12-29 the two holder queries in `patients_store.rs` became one. The six remaining calls in that file
include `holding`, whose callers select either `COLUMNS` or the fixed ID projection `patient_id::text AS id`.
`HolderGroup` selects `true`, `NOT_MERGED_AWAY` or its negation. The query binds the identifier keys as
`$1` and the row limit as `$2`, including the extra row used to detect an incomplete group.

2026-12-23, `archived_digest` in `audit.rs` (AD-19): the partition name only, which `plain_name` has accepted; the
id is bound; and the feed's lookup of merged-away numbers in `patients_store.rs` (AD-7): fixed clauses only. 2026-12-18, `holders` in `patients_store.rs` (AC-1): the column list, `NOT_MERGED_AWAY` and `SEARCH_LIMIT`; the
identifiers are bound.

**Finding:** nothing from a request reaches the text of a built query. Two values come from the deployer's settings,
and both are checked against a fixed form before the service starts. Not checked: the queries' behaviour, which their
own tests hold, and `list_with` in `referral_worklist.rs`, which is public and takes any periods; its only callers
pass checked settings or test values.

## Keeping it true

`tests/built_sql_census.rs` counts `AssertSqlSafe(` in every file of the service and its domain crate and compares
the counts with a reviewed list. A new built query fails the test until someone has read it and raised the count.
Breaking one count on purpose made it fail. It counts calls, not what they splice: a reviewer still has to read the new
call, with the [security review checklist](review-checklist.md).

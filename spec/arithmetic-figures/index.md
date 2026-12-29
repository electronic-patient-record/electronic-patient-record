# Arithmetic figures and their declared fallbacks

The declarations that [`../rust-checked-arithmetic/index.md`](../rust-checked-arithmetic/index.md) asks for (RCA-DECL-1, RCA-DECL-4): one row per figure whose arithmetic recovers with a fallback instead of returning `None` or an error. Code cites the ID in a comment at the call (RCA-NONE-3). A figure with no row here has no fallback: its failure is `None` or an error. Task QA-17.

| ID | Figure | Type and unit | Failure | Fallback | Why it is correct |
|---|---|---|---|---|---|
| ARITH-1 | `FixedClock` time (a test double, `electronic-patient-record-domain/src/clock.rs`) | `jiff::Timestamp` | advancing past the representable range | the clock stays where it was | a test clock that cannot move leaves the test to fail on the unchanged time; production code never reads it |
| ARITH-2 | Labels hidden by a decision's `Mask` obligations (`policy.rs`, `masked`) | `usize`, a count | the sum overflows `usize` | `usize::MAX` | the count only ranks decisions, preferring the one that hides least; a count too large to hold hides more than any other |
| ARITH-3 | Sum of hidden small-cell counts (`privacy.rs`, `suppress`) | `u64`, a count of people | the sum overflows `u64` | `u64::MAX` | the loop stops hiding more cells once the hidden sum reaches `k`; a sum too large for `u64` is certainly at least `k` |

## Boundary checks

- ARITH-1 reaches both timestamp limits exactly. One nanosecond farther leaves the clock at the limit. A step back into range still works.
- ARITH-2 adds the sizes of mask sets. Test the count separately with synthetic lengths so the exact maximum and the first overflowing sum can both be reached without allocating large sets. Other obligations add nothing. The break-glass tie-break is independent of the count.
- ARITH-3 exercises a hidden sum of exactly `u64::MAX` and the next integer. Both meet the suppression threshold. Only the representable total can be returned.

## Figures that return unknown, not a fallback

| Figure | Failure | Result |
|---|---|---|
| A given-name comparison (`controllers::confirm::says_given`) | a match length or entry boundary cannot be computed | no match, with no partial comparison reused |
| A task or amendment due time (`clock::add_days`, `Request::due`) | the date is out of the calendar's range | `None`; `overdue` is `None` too, shown as unknown, never as "not overdue" |
| A suspicion pathway's target due day (`pathways::plan`) | the date is out of range | no plan (`None`) |
| An anonymous aggregate (`aggregates_store::counts`, `aggregates::show`) | a negative database count or a rounded value outside `u64` | a store error naming the measure for a negative count, or a null value with a reason for failed rounding |
| A table budget (`privacy::Budget::ask`) | nonpositive window or an end beyond `i64`, including a new window | no allowance (`None`) and no state change |
| The published total of a suppressed table (`privacy::suppress`) | the sum overflows `u64` | no total (`None`) |
| An observation's late-entry and before-birth limits (`observations_store::timing_problems`) | the limit date is out of the calendar's range (invalid data) | a refusal with code `effective_at_out_of_range`; no verdict is guessed either way (RCA-DECL-5) |
| A task's due and reminder days (`task_rules::add_working_days`, `sub_working_days`, `plan`) | the date is past the calendar's end or before its start | no date and no plan (`None`); a day-of-event that cannot plan is a 422 on the dry run and a rolled-back event elsewhere. The reminder is never set before the task's own start (TL-4, declared) |
| Process counters and request duration histograms (`metrics.rs`) | A count or bucket exceeds `u64`, a duration is negative or non-finite, or the running sum is non-finite | Reject the entire observation without creating a series or changing its count, sum or buckets. `Err(Overflow { figure })` makes `/metrics` answer 500 naming the metric until the process restarts. No count wraps or stops at the limit (maintainer decision, 2026-11-22). |

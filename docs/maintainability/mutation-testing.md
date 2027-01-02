# Mutation testing

A mutation run changes the code one small way at a time (a `<` becomes `<=`, a match arm is deleted, a function
returns a constant) and runs the tests against each change. A change the tests do not notice is a **missed** mutant:
behaviour no test pins. Every missed mutant here is killed by a new test, or listed below with the reason it cannot be.

**How to run:** `sh scripts/mutants.sh matcher` or `sh scripts/mutants.sh service` (cargo-mutants, with
cargo-nextest to run the tests, so a test that a mutant makes hang is killed; the examined files
are each crate's `.cargo/mutants.toml`, chosen by hazard weight); `--in-diff main` tests only the lines a branch
changed. Not a CI gate: a full service run takes hours, and a scheduled run was declined (PR-8). Run it before a release
and after changing an examined file.

## Matcher (2026-11-17)

Every file except `main.rs`: 348 mutants, 303 caught, 9 unviable, **36 missed** (48 minutes, four jobs, on a machine
shared with other builds). Pins added the same day (`src/ihi.rs`, `src/normalize.rs`, `tests/fields.rs`) are meant to kill 31; the other 5 are listed below:

| Where | Missed | What the tests lacked | Pin |
|---|---|---|---|
| `ihi.rs` Luhn check | 8 of 9 | The tests derived the check digit with the function under test, so a broken algorithm agreed with itself | Five IHIs whose check digits were worked out outside the code, and every one-digit change of each refused |
| `engine.rs` best given-name pair | 8 | No record with two name lists, so which pair wins, and the tie rule, were never seen | Both orders of a better pair and of a tie between a pair with and without an extra name |
| `engine.rs` extra given name | 3 | No case where every name on the longer side matches | `Ann` against `Ann Ann` (nothing extra) and `Ann Mary` (extra) |
| `engine.rs` swapped names | 1 of 4 | The penalty's value was never read | A swapped pair scores 0.9 on both names |
| `engine.rs` thin evidence | 4 of 5 | The share of evidence was never read | The reported share equals the present weight over the counted weight |
| `engine.rs` config | 2 | Equal thresholds; a config without a calling code | Equal thresholds validate; a config that leaves the code out gets 44 |
| `normalize.rs` | 5 | `ä` and `ö`, a non-Latin letter with a mark, a date with four parts, `l` in Soundex | One assertion each |

**Not killable, with the reason:**

- `ihi.rs`: `x > 9` to `x >= 9`. `x` is a digit doubled, so it is even and never 9: the two are the same function.
- `engine.rs`: the `<` to `<=` at the swap floor (`f < SWAP_FLOOR && g < SWAP_FLOOR`), which differs only for a name
  similarity of exactly 0.85; and the `&&` to `||` there, which differs only when one name matches and the swapped pair
  still matches both ways, which the similarity measure does not produce for real names (three mutants). Listed
  rather than pinned with a contrived pair.
- `engine.rs`: the `<` to `<=` in `present / total < min_evidence_weight`, which differs only when the share equals
  the floor exactly.

Not re-run after the pins: the 31 are expected killed, not confirmed by a second run.

## Task rules (2026-11-17)

`electronic-patient-record-domain/src/task_rules.rs` (TL-3): 100 mutants. After the pins added the same day (event
words, an empty id or title, the inclusive limits, a calendar of 1,500 holidays), every viable mutant is caught but four,
none killable:

- `add_working_days`: `guard < 366` to `<=` (twice). The guard only bounds a calendar with a year of holidays in a row;
  366 and 367 days cannot be told apart by any real calendar.
- `latest_versions`: `>` to `>=`. Versions of one rule are distinct by the time this runs (`parse` refuses a repeat).
- `sub_working_days`: `day > from` to `>=`. The result is clamped to `from` afterwards, so one more step back changes
  nothing.

Confirmed by a second run of the 15 working-day mutants after the last pin.

## The domain crate's other examined files (2026-11-17)

A run with the domain crate's own tests only (no service tests) on the six examined domain files: 348 caught,
91 missed (including the task rules' before their pins), 36 unviable, 5 timed out. About 60 of the misses are deleted
arms of `policy::permitted`, the role table: the domain crate's unit tests do not exercise the whole table, and the
service's route census and HTTP tests, which do, did not run. These are to be judged in the service run, with the
service's tests, before any is called a gap. The rest (consent and death boundaries, hazard and policy word functions,
purpose parsing) are listed in that run's output and not yet judged.

## Service (2026-11-17)

The examined files: consent, policy, permission, death, the hazard and referral rules (now in the domain crate), the
route gate, break-glass, merge and unmerge, the audit chain, the HL7 reader and its redactor: 773 mutants. The unit
tests only (`--lib`): the integration tests need Postgres.

**Not finished.** The first run was interrupted after 159 mutants (40 caught, 43 missed, 28 unviable, 48 timed out on a
machine at a load average near 100); many of its misses are in `audit.rs`, whose behaviour the database tests pin, not
the unit tests. Nothing from it is acted on. A full run, and the judging of each miss, is still to do.

## Who sees what: policy, consent, masking, labelling (2026-11-25, QA-2)

The four files of the domain crate that decide who sees what, with that crate's own tests: **321 mutants, 276 caught, 31
unviable, none timed out, 14 missed.** Tests were written for all 14 the same day, and a second run of the 42 mutants in
those functions caught 40 and found 2 unviable: **none is left.**

| Where | Missed | What the tests lacked |
|---|---|---|
| `policy.rs`, which of a reader's roles decides | 7 | No reader whose second role hides less than the first, and none with two roles that hide as much |
| `masking.rs`, whether the access is flagged | 2 | Every list had two entries shown by break-the-glass, so either one carried the flag |
| `labelling.rs`, a refusal's words and the longest reason | 3 | The words were never read; a reason of exactly the limit |
| `consent.rs`, the limit and a period | 2 | Exactly 50 provisions; a period of one day |

The role table's deleted arms, about 60 misses in the run of 17 November, are all caught now, by `access_table.csv`.

**Not run in that run:** `authz.rs` and `audit.rs` (below), and the rest of the service's examined files. The run
took two hours on a busy machine. The shared compiler cache here stands in for `cc` and for the test runner as well as for
`rustc`, and hung it twice; the run that finished bypassed all three.

## The audit trail and the gate (2026-11-25, QA-2)

`authz.rs` and `audit.rs`, with the unit tests and the audit, gate and role tests on a real Postgres, its database made again
before each mutant: **186 mutants, 138 caught, 28 unviable, none timed out, 20 missed**, all in `audit.rs`. Tests were
written the same day for 19. **A second run was stopped by a reboot: 5 of the 20 are confirmed caught, and the rest
were not run again.**

Worth saying: nothing tested that an export reads one row more than it returns (without it a cut-short export would look
whole), that a chain holding a "create" row verifies, that a check against the very newest row does not call it missing, or
that an archived partition's name is refused before it reaches SQL. Left: `chain`, where the missed fault only drops the
warning that the chain has no key.

## A patient's refusals, who decides, and who is told (2026-12-24, QA-2)

Eleven files of the domain crate that no run had measured, with that crate's own tests: refusals of treatment and of
disclosure, their packs of rules, a declined refusal, a disclosure, asking now, whether a person can decide, who speaks for
them, a proxy's authority, emergency access and late entries. **First run: 409 mutants, 332 caught, 36 unviable, none timed
out, 41 missed.** Tests were written for all 41, and the whole run was made again the same day: **413 mutants, 377 caught, 36
unviable, none missed.**

| Where | Missed | What the tests lacked |
|---|---|---|
| The longest words, in seven files | 7 | A text of exactly the limit: only one longer was tried |
| `disclosure_rules.rs` | 9 | A pack that sets a number or a list; the shape of an id; half of a contradiction; a review without each one of its people |
| `treatment_refusal.rs` | 6 | A withdrawal already heard; a list where all stand or all are doubted |
| `asking_now.rs` | 5 | A signed refusal; four of a pack's nine words, met |
| `decision_ability.rs` | 4 | Judgements read out of the order of time, or at one time; what is not a gap |
| `late_entry.rs` | 4 | The sentence and the FHIR extension that say an entry is late; the first moment of 1900 |
| `who_speaks.rs` | 2 | Who is in each group of the summary: only how many was asked |
| `declined_refusal.rs`, `disclosure.rs`, `proxy.rs`, `refusal_rules.rs` | 4 | A telling yet to come; that the time of telling is kept; the longest term as a number; that the list of rules is not empty |

**One was a fault and not only a gap (RV-19):** two opposite judgements by one person at one time counted by the order of
their random ids. The same question, asked of the screens, found that the summary showed one of two readings taken at one
time. A count of mutants says nothing of whether the rules are the right ones: no clinician or lawyer has read them.

## The audit trail and the gate, again (2026-12-24, QA-2)

The second run of `authz.rs` and `audit.rs` that a reboot stopped in November, made again whole, with the unit tests and the
audit, gate and role tests on a real Postgres: **209 mutants, 168 caught, 34 unviable, none timed out, 7 missed**, all in
`audit.rs`.

| Where | Missed | What became of it |
|---|---|---|
| `append_row`, which writes are marked as made by somebody who could not see the record | 3 | Caught by `tests/refusal_writes.rs`, which the run left out; each was tried by hand |
| `verify_against`, which looks again when rows were archived while it ran | 3 | A gap. The rule is now a function of its own, `stands`, with a test; its mutants are caught |
| `chain`, the warning that the chain has no key | 1 | Left, as in November: only a line in the log is lost |

The 19 tests written in November hold: none of the faults that they were written for was missed.

## Emergency access, merging and the HL7 reader, in part (2026-12-24, QA-2)

`break_glass.rs`, `links.rs`, `interop/hl7_adt.rs` and `interop/redact.rs` hold 239 mutants. With the unit tests and the database
tests about them, **52 were tried before the run was stopped for a release: 43 caught, 5 unviable, none timed out, 4 missed.**
All four now have a test, and each test was seen to fail with its fault put in by hand. The other 187 were not tried in December’s first run. The next section covers all four files again.

| Where | What the tests lacked |
|---|---|
| `links.rs`, `lock` | Two people who merge two records into each other at the same moment |
| `break_glass.rs`, `check_settings` | A wrong limit for the review of emergency access stops the start |
| `hl7_adt.rs`, `message_time` (2) | A time zone of three or five digits; one that ends in 59 minutes |

## Emergency access, merging, HL7 and the remaining domain rules (2026-12-28, QA-2)

The interrupted run was restarted from the full list at `996fdc93c`. The four service files now had 248 candidates.
Permission, death, hazard and referral added 116. Of **364 candidates, 65 failed to compile and 299 ran**.
The initial tests caught 278. Of the 21 that got through, an existing HTTP test caught one, stronger assertions
caught 19 and one produces the same result for every input.

| File | Candidates | Did not compile | Caught initially | Passed initially | Still pass |
|---|---:|---:|---:|---:|---:|
| `break_glass.rs` | 57 | 20 | 34 | 3 | 0 |
| `links.rs` | 82 | 28 | 48 | 6 | 0 |
| `interop/hl7_adt.rs` | 94 | 3 | 83 | 8 | 1 |
| `interop/redact.rs` | 15 | 0 | 14 | 1 | 0 |
| `death.rs` | 38 | 3 | 34 | 1 | 0 |
| `hazard.rs` | 28 | 2 | 24 | 2 | 0 |
| `permission.rs` | 10 | 1 | 9 | 0 | 0 |
| `referral.rs` | 40 | 8 | 32 | 0 | 0 |
| **Total** | **364** | **65** | **278** | **21** | **1** |

### How the tests distinguished the changes

- Emergency access reasons and review notes accept 500 Unicode characters after trimming. Refusing a 501-character
  note leaves the grant unreviewed.
- A conflict report over 501 merged groups returns a cursor at group 500. Exactly 500 remaining groups need no cursor.
  The existing `http_treatment_refusals::separating_a_record_deeper_in_a_chain_asks_about_refusals_recorded_higher_up`
  caught an empty list of merges. It was outside the initial selection.
- The HL7 tests check supported sex codes, warnings for omitted fields, a national number identified by either
  authority or type, the death flag on refused messages and both requirements for retaining a segment id in redacted text.
- A death confirmation keeps the confirming person's reason. A hazard title and evidence list at their respective
  limits are accepted.
- **Equivalent change** in `birth_date`. Replacing the `n >= 8` guard with `true` still returns `None` for five or
  seven digits because the checked month or day slice is absent. Shorter years fail earlier, four and six digits have
  their own arms and longer inputs take the same path.

### Method and limits

`cargo mutants --list --json --workspace` (27.1.0) supplied the edits. A disposable copy compiled the alternative
function bodies together and selected one edit per fresh test process. The two constant edits were selected at
their use sites. Each group passed with no edit active. Missing defaults, unavailable type names and invalid
let-chain expressions counted as compilation failures. This was a local experiment without an independent Cargo
build for each edit.

The first pass used module tests, the HL7 sample tests and, for surviving service changes, selected store,
HTTP and listener tests on disposable PostgreSQL 19 databases. All 102 runnable domain changes were repeated.
The service recheck targeted the misses. A pagination recheck timed out on a reused database. The remaining two
cases both failed at the expected cursor assertion on fresh databases. No timeout counts as a catch.

The review also found that the original reader could hide a patient number after a gap or the twentieth slot,
or ignore a second PID (AC-14, H-021, H-046). A separate check of the changed reader lines found eight candidates.
One needed an unavailable default and all seven runnable changes were caught. These overlap the first list and
are excluded from the table. The release-wide run remains a manual check.

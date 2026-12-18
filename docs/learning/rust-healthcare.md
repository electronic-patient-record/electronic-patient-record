# Rust patterns for clinical software, as this project uses them

A guide for a Rust developer new to health software. Each pattern below is a rule this repository keeps, why it
matters when the data is about a patient, where it is in the code, and what holds it (a lint, a gate, a test). It
is not a style guide: everything here is something a wrong value could hurt someone through. **Not for clinical
use.** This is a scaffold, and nothing here makes it safe; the [path to production](../../governance/production-readiness.md)
says what would.

Read [the FHIR learning path](fhir.md) for the data standard, and [contributing](../../CONTRIBUTING.md) for how a change is made.

## 1. Missing is not zero, and not "no"

**Rule.** A value that was not recorded is `None` with a reason, never `0`, `false`, an empty string or an empty
list that reads as an answer.

**Why.** An empty allergy list shown as "no known allergies" is a statement nobody made. A matcher that scores a
missing birth date as 0 similarity lowers a true match; one that scores it as 1 raises a false one.

**Where.** The matcher's `FieldScore.similarity` is `Option<f64>`, "`None` (never zero) when either record lacks the
field", and the overall score is renormalized over the fields both records carry
([`engine.rs`](../../electronic-patient-record-matcher-with-rust/src/engine.rs)). `AdministrativeSex::Unknown` is "never
read as a specific sex" ([`patient.rs`](../../electronic-patient-record-matcher-with-rust/src/patient.rs)). A partial date
keeps `month` and `day` as `Option` rather than filling in January the 1st (`PartialDate` in
[`normalize.rs`](../../electronic-patient-record-matcher-with-rust/src/normalize.rs)). Over FHIR, an empty list carries
a warning entry ([tutorial 8](../tutorials/08-the-record-as-fhir/index.md), step 4).

**Held by.** The matcher's tests (`tests/main`) and the FHIR controller's tests; the rule is in `AGENTS.md`.

## 2. A check digit is not proof

**Rule.** A value that passes a format check can still be wrong in ways that matter: validate the meaning too.

**Why.** Ten copies of one digit pass the NHS number's modulus-11 check, and systems use them as placeholders. Two
records sharing "0000000000" are not the same person.

**Where.** `is_valid_national_number` refuses a placeholder before it checks the digit
([`national_number.rs`](../../electronic-patient-record-matcher-with-rust/src/national_number.rs)).

**Try it.** Remove `|| is_placeholder_national_number(value)` from that function and run `cargo test` in the
matcher. Three tests fail, among them `repeated_digit_national_numbers_are_not_valid` and
`shared_placeholder_national_number_does_not_decide`. Put it back.

## 3. No panics in the service

**Rule.** No `unwrap`, `expect`, `panic!`, indexing that can go out of bounds, `unreachable!` or `todo!` in
non-test code.

**Why.** A panic in a request handler is a failed request at best; in a feed or a background job it can drop work
silently. A clinical system should refuse with a reason, not stop.

**Where.** `[workspace.lints.clippy]` in the service's
[`Cargo.toml`](../../electronic-patient-record-service-with-rust/Cargo.toml) denies `unwrap_used`, `expect_used`,
`panic`, `indexing_slicing`, `unreachable`, `todo` and `unimplemented`. The code uses `let … else`, `?` and
`.get()` instead. `#![forbid(unsafe_code)]` is at the top of the service's `src/lib.rs`.

**Held by.** `scripts/gates/service-clippy.sh`, in CI and the pre-push hook.

## 4. Arithmetic that cannot overflow or round silently

**Rule.** No unchecked `+`, `-`, `*`, `/` or `%`, and no `as` casts, in library and binary code: use
`checked_*` (and decide what `None` means), `try_from`, and integer types that fit.

**Why.** A dose, an age or a time span that wraps or truncates gives a plausible wrong number, which is worse than an
error.

**Where.** The modulus-11 sum in `is_valid_national_number` is a `try_fold` of `checked_mul` and `checked_add`,
then `checked_rem` and `checked_sub` ([`national_number.rs`](../../electronic-patient-record-matcher-with-rust/src/national_number.rs)).

**Held by.** `scripts/gates/service-clippy-arithmetic.sh` and `scripts/gates/matcher-clippy-arithmetic.sh`, which deny
`arithmetic_side_effects`, the `cast_*` family, `as_conversions`, `float_cmp`, `string_slice` and others. Run them,
not plain `cargo clippy`: plain clippy does not include these.

## 5. Times carry their zone

**Rule.** Store instants in UTC; keep the offset a sender gave; never read a local time as UTC without saying so.

**Why.** "Given at 01:30" on the night the clocks change happens twice, or not at all. A late message that looks newer
than it is can undo a correction ([H-058](../../governance/clinical-safety/hazard-log.csv)).

**Where.** The service uses `jiff` with the time-zone database bundled (`tzdb-bundle-always` in `Cargo.toml`), so
every machine computes the same answer. The HL7 reader's `message_time` honors an offset, reads none as UTC, and
refuses an offset out of range ([`hl7_adt.rs`](../../electronic-patient-record-service-with-rust/src/interop/hl7_adt.rs));
formatting is in the domain crate's [`clock.rs`](../../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/clock.rs).

## 6. Refuse what you do not understand

**Rule.** Parse strictly: an unknown field in a settings file, a FHIR element the record cannot store, or a search
parameter the server does not read is refused, never ignored.

**Why.** A search for women called Smith that quietly ignores `gender` looks filtered and is not. A setting with a
typo that is ignored leaves the default in force while the operator believes otherwise.

**Where.** `#[serde(deny_unknown_fields)]` on settings and pack files (for example
[`packs.rs`](../../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/packs.rs)); `refuse_unknown`
and `patient_from` in the FHIR controller ([`fhir.rs`](../../electronic-patient-record-service-with-rust/src/controllers/fhir.rs)).
`serde_json` is built with `arbitrary_precision` and `float_roundtrip`, so a number in a FHIR resource is not
silently rounded on the way through.

## 7. Patient data does not leak into logs and errors

**Rule.** An error, a log line, a metric label or a reply to another system names a field and a reason, never the
field's value.

**Why.** Logs go to more people and more places than the record, and for longer
([log retention](../../governance/log-retention.md)).

**Where.** `withhold_values` takes every quoted value out of the HL7 library's findings before they go anywhere;
`NOT_HL7` is a fixed text because the parser's own error quotes the input
([`hl7_adt.rs`](../../electronic-patient-record-service-with-rust/src/interop/hl7_adt.rs)). A test sends a distinctive
marker through every field and checks it reaches no log, audit row or metric
(`no_message_value_reaches_an_audit_row_the_queue_a_version_reason_a_metric_or_a_log_line` in `tests/mllp_feed.rs`).

## 8. The record is append-only, and the database says so

**Rule.** Clinical data and the audit trail are never updated in place or deleted; a correction is a new version.

**Why.** A record that can be silently changed cannot be trusted in a complaint, an inquest or a court.

**Where.** Database triggers raise an exception on `UPDATE` or `DELETE` of `audit_events` (the first migration in
[`migrations/`](../../electronic-patient-record-service-with-rust/migrations)), so even a bug or a person with a SQL
prompt cannot. Rust code has no delete path to begin with; the trigger is the second line.

**Held by.** `tests/audit_immutable.rs` (needs Postgres).

## 9. Census tests: a test that counts

**Rule.** When a risky construct is allowed but must be reviewed (SQL built with `format!`, a route without an audit
row, an error text), a test counts every use, and a new one fails until a person has read it and raised the count.

**Why.** Reviews go stale; a count does not.

**Where.** `tests/built_sql_census.rs` lists each file that builds SQL and how many times; `tests/error_census.rs`,
`tests/fhir_census.rs` and `tests/audit_coverage.rs` do the same for their subjects. Never raise a count to get
green without reading the new use: `AGENTS.md` forbids weakening a census test.

## 10. Tests that try to break the code

- **Mutation:** break a rule on purpose and check a test fails, as in pattern 2. The service has a `cargo-mutants` configuration
  (`.cargo/mutants.toml`); it is run by hand, not in CI. A change to a clinical rule should be seen failing a test before it is trusted.
- **Fuzzing:** `fuzz/fuzz_targets/` in the service has targets for the MLLP framer, the HL7 reader and the FHIR
  Patient reader: any input from another system. The matcher has one for `compare`, and its README lists planted faults.
- **Golden files:** `tests/golden/` keeps answers (HL7 acknowledgements) that must not drift.

## Exercises

1. Pattern 2's "try it", then explain to someone why a passing check digit was not enough.
2. Find a `checked_*` call in the matcher, replace it with the plain operator, and run
   `sh scripts/gates/matcher-clippy-arithmetic.sh`. Read the lint it names. Put it back.
3. Add an unknown key to `packs/uk/pack.toml`, and run the service's `packs` tests
   (`cargo test --test main packs` in the service). Put it back.
4. Read `withhold_values` and its test. What would happen to a finding with an unmatched quote, and why is that the
   safe choice?

## Not done, not verified

Written 2026-12-13 from this repository's code. Pattern 2's "try it" was run: three matcher tests failed and passed
again once restored. Exercises 2 to 4 were not run. The patterns are this project's choices; nobody with a clinical
or regulatory role has reviewed this page, and following them does not make software safe or compliant.

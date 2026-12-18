# The matcher's fuzz target (CQ-30)

Two patients, as anyone could type them, run through `MatchingEngine::compare` with `cargo-fuzz` (libFuzzer) on nightly
Rust. **Not run in CI**: a person runs it, and this page says when they last did.

`compare` must not panic, and for every pair, with the Australian IHI off and on:

- the result is the same whichever record comes first, and the same a second time;
- the score and every similarity are between 0 and 1, and each field has a note;
- the conflict messages are those of the conflict codes, in the same order;
- an automatic link has a verified identifier both records carry, no conflict, no temporary identity, and a given name, a
  family name and a birth date to check.

Only the default thresholds and weights are used.

The input is lines, each a one-letter tag and a value: `f` family name (starts a new name), `g` given name, `b` birth date,
`d` date of death, `s` sex, `n` national health number, `i` IHI, `p` postcode, `t` telephone, `e` email, `x` temporary
identity. A lower-case tag adds to the first record and the same letter in upper case to the second. `seeds/` holds made-up
pairs in that form. `corpus/`, `artifacts/` and `target/` are made by a run and ignored by git.

## Running

From the matcher's directory, with `cargo-fuzz` (`cargo install cargo-fuzz`) and a nightly toolchain:

```sh
mkdir -p fuzz/corpus/compare
cargo +nightly fuzz run -O compare fuzz/corpus/compare fuzz/seeds/compare -- -max_total_time=600 -max_len=1024
```

A failure is written to `fuzz/artifacts/compare/`; `cargo +nightly fuzz run compare <file>` repeats it. Turn it into an
ordinary test in the matcher before fixing it, so it stays fixed. Keep the matcher's dependencies in `fuzz/Cargo.lock` at
the versions in the matcher's own `Cargo.lock`.

## Runs

| Date | Where | How long | Result |
|---|---|---|---|
| 2026-12-18 | macOS, Apple silicon, a heavily loaded machine; `-O`, `-max_len=1024` | 10 minutes: 1,401,237 runs | No crash, no failed check |

## Does it catch a fault?

Five faults were planted in a copy of the engine on 2026-12-18, one at a time, with a limit of 60 seconds each:

| Fault | Result |
|---|---|
| A link allowed with no shared identifier | Caught by a seed |
| A temporary identity treated as an ordinary one when only one record is temporary | Caught by a seed |
| A shared number accepted with no birth date to check | Caught after about 50 runs |
| Names of several parts compared one way only, so that the order matters | Caught after about 800 runs |
| The guard against an empty name part removed (it would give NaN) | **Not caught.** `compare` drops such a name before the guard, so no input reaches it; a unit test in `src/engine.rs` checks the guard itself |

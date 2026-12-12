# Fuzz targets (QI-29)

The service's readers of outside input, run with `cargo-fuzz` (libFuzzer) on nightly Rust. **Not run in CI**: a
person runs them, and this page says when they last did.

| Target | What it reads | What must hold besides "no panic" |
|---|---|---|
| `hl7_adt` | An HL7 v2 message as a sender could send it: `patient_from_adt`, then `acknowledgement`, `msa_text` and `message_time` | An acknowledgement starts `MSH`; the `MSA-3` note is one line of at most `MSA_TEXT_MAX` characters |
| `mllp_frame` | A TCP byte stream as the MLLP listener reads it: `take_frame` until it needs more or refuses | Each frame is within the limit, holds no start-of-block byte, and shortens what is left, so the loop ends |
| `fhir_patient` | FHIR R4 `Patient` JSON: `from_fhir_json` | (no panic only) |

`seeds/` holds starting inputs: the HL7 samples of `operations/hl7/samples`, two of them framed for MLLP, and one
Patient. `corpus/`, `artifacts/` and `target/` are made by a run and ignored by git.

## Running

From the service directory, with `cargo-fuzz` (`cargo install cargo-fuzz`) and a nightly toolchain:

```sh
cargo +nightly fuzz build -O
cargo +nightly fuzz run -O hl7_adt fuzz/corpus/hl7_adt fuzz/seeds/hl7_adt -- -max_total_time=600 -max_len=8192
```

The first build compiles the whole service with coverage instrumentation: 36 minutes on a busy machine here, and about
10 GB in `fuzz/target`. A crash is written to `fuzz/artifacts/<target>/`; `cargo +nightly fuzz run <target> <file>`
repeats it. Turn a crash into an ordinary test in the service before fixing it, so it stays fixed.

`fuzz/Cargo.lock` was started from the service's `Cargo.lock`, so the fuzz build uses the versions the service
does. After the service's lock changes, copy it here again (`cp Cargo.lock fuzz/Cargo.lock`) before a run.

## Runs

| Date | Where | Each target | Result |
|---|---|---|---|
| 2026-12-12 | macOS, Apple silicon, a heavily loaded machine; `-O`, `-max_len=8192` | 10 minutes, the three in parallel: `hl7_adt` 424,017 runs, `mllp_frame` 461,260, `fhir_patient` 451,642 | No crash, no failed check |

Ten minutes is short: the inputs had grown only to a few hundred bytes. Nothing has checked that a target would catch
a planted fault.

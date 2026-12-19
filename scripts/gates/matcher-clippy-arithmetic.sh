#!/bin/sh
# Gate matcher-clippy-arithmetic (LC-3, LC-26): the arithmetic and conversion lints of spec/rust-checked-arithmetic
# (RCA-ENF-1), denied on production code: the library and binary. The 16 lints live in the crate roots
# (`#![cfg_attr(not(test), deny(...))]` in `src/lib.rs` and `#![deny(...)]` in `src/main.rs`) so tests and benchmarks
# may use plain operators (RCA-SCOPE-4, RCA-EXC-5) while `--all-targets` and `--lib --bins` share one Cargo
# fingerprint cache instead of invalidating each other (the matcher allows floats: `float_arithmetic` is off, sums are
# folds checked finite, RCA-FLT-2). Run by .github/workflows/ci.yml and scripts/ci-local.sh.
set -eu
cd "$(dirname "$0")/../../electronic-patient-record-matcher-with-rust"
cargo clippy --lib --bins --all-features -- -D warnings

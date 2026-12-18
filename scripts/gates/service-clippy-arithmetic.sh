#!/bin/sh
# Gate service-clippy-arithmetic (LC-3, LC-26): the arithmetic and conversion lints of spec/rust-checked-arithmetic
# (RCA-ENF-1), denied on production code: the libraries and the binary. The 16 lints live in the crate roots
# (`#![cfg_attr(not(test), deny(...))]` in `lib.rs` and `#![deny(...)]` in `src/bin/main.rs`) so tests and benchmarks
# may use plain operators (RCA-SCOPE-4, RCA-EXC-5) while `--all-targets` and `--lib --bins` share one Cargo
# fingerprint cache instead of invalidating each other. Run by .github/workflows/ci.yml and scripts/ci-local.sh.
set -eu
cd "$(dirname "$0")/../../electronic-patient-record-service-with-rust"
cargo clippy --workspace --lib --bins --all-features -- -D warnings

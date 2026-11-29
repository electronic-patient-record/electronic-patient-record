#!/bin/sh
# Gate coverage-service (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
set -eu
cd "$(dirname "$0")/../../electronic-patient-record-service-with-rust"
# Database-free tests only (the service's and the domain crate's unit tests), measured by cargo-llvm-cov (LLVM
# source-based coverage). The floor sits just under the measured figure (55.74 percent, 23,989 of 43,038 lines, on
# 2026-11-29; 52.24 on 2026-10-30, 53.44 on CI on 2026-11-17). A floor may rise; lowering one needs a written reason.
# History: tarpaulin was used from 2026-11-17 with a floor of 36; it leaves test code out, llvm-cov counts the unit
# tests' own lines, so the floor is back at 50.
# cargo-llvm-cov keeps its own target directory (target/llvm-cov-target), so a coverage build does not throw away the
# ordinary one.
cargo llvm-cov --locked --workspace --lib --lcov --output-path lcov.info --fail-under-lines 50

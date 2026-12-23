#!/bin/sh
# Gate coverage-service (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
#
#   coverage-service.sh             the database-free tests (the service's and the domain crate's unit tests)
#   coverage-service.sh --database  every test, the database ones included; DB_URL names the database (AD-35)
#
# Measured by cargo-llvm-cov (LLVM source-based coverage), which counts the tests' own lines. A floor may rise; lowering
# one needs a written reason. It keeps its own target directory (target/llvm-cov-target), so a coverage build does not
# throw away the ordinary one.
#
# Every test: 96.99 percent (52,168 of 53,786 lines) on 2026-12-22, floor 96. Most of the service is reached only through the
# database, so this is the figure that says whether a change is tested. CI runs it.
# Unit tests only: 58.64 percent (31,530 of 53,771) on CI on 2026-12-20, floor 57; 55.74 on 2026-11-29, 52.24 on 2026-10-30.
# History: tarpaulin was used from 2026-11-17 with a floor of 36; it leaves test code out.
set -eu
cd "$(dirname "$0")/../../electronic-patient-record-service-with-rust"
case "${1:-}" in
  --database)
    : "${DB_URL:?names the database for the tests that need one}"
    # The same seed and the same tests as the service-database gate, and the ones that need no database.
    export EPR_CHAOS_SEED="${EPR_CHAOS_SEED:-20261028}"
    cargo llvm-cov --locked --workspace --lcov --output-path lcov.info --fail-under-lines 96 -- \
      --include-ignored --test-threads=1 --skip fhir_validator_
    ;;
  "") cargo llvm-cov --locked --workspace --lib --lcov --output-path lcov.info --fail-under-lines 57 ;;
  *)
    echo "usage: $0 [--database]" >&2
    exit 2
    ;;
esac

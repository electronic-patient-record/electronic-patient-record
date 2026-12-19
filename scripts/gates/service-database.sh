#!/bin/sh
# Gate service-database (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
set -eu
cd "$(dirname "$0")/../../electronic-patient-record-service-with-rust"
# Every ignored (database-gated) test wherever it lives, every binary even after a failure; DB_URL names the
# database. The FHIR validator tests are `#[ignore]` too, but need java and the jar: the fhir-validator gate runs them.
# EPR_CHAOS_SEED pins the hostile-input sweep (PA-12) so a red run repeats.
export EPR_CHAOS_SEED="${EPR_CHAOS_SEED:-20261028}"
# `cargo test`, one test at a time (they share one database). cargo-nextest is opt-in with EPR_DB_RUNNER=nextest: it
# runs each test in its own process, so a test that sets a process-wide setting cannot reach another, but measured
# here it took 109 s for these 214 tests against 50 s, because every test pays for a new process and a new app boot
# (spec/local-ci.md). The `database` profile in .config/nextest.toml keeps nextest to one test at a time.
#
# EPR_DB_SPLIT=1 (LC-24) runs every other test in each of two processes, each with a database of its own: the one DB_URL
# names, and a scratch one made on the same server and dropped after (so the role needs CREATEDB, and psql must be here).
# About half the time (spec/local-ci.md). The tests run are counted against the tests listed, so a split that drops one fails.
if [ "${EPR_DB_SPLIT:-}" = 1 ]; then
  : "${DB_URL:?names the database of the first half}"
  root="$(cd .. && pwd)"
  logs="$(mktemp -d "${TMPDIR:-/tmp}/epr-db-split.XXXXXX")"
  # shellcheck source=scripts/scratch-db.sh
  . "$root/scripts/scratch-db.sh"
  halves=""
  # A half is a shell, cargo and the test binary: stopping the first alone would leave the tests running.
  # shellcheck disable=SC2329 # called by finish
  stop_tree() { # process id
    for child in $(pgrep -P "$1" || true); do stop_tree "$child"; done
    kill "$1" 2>/dev/null || true
  }
  # shellcheck disable=SC2329 # called by the trap
  finish() {
    for p in $halves; do stop_tree "$p"; done
    for p in $halves; do wait "$p" 2>/dev/null || true; done
    clean_up
    rm -rf "$logs"
  }
  trap finish EXIT
  trap 'exit 130' INT TERM
  cargo test --workspace --locked -- --ignored --list --skip fhir_validator_ >"$logs/list"
  sed -n 's/: test$//p' "$logs/list" >"$logs/tests"
  listed="$(wc -l <"$logs/tests" | tr -d ' ')"
  if [ "$listed" = 0 ] || grep -q ' ' "$logs/tests"; then
    echo "service-database: no tests were listed, or one has a space in its name and cannot be split" >&2
    exit 1
  fi
  # A name in two test binaries is one name: the half that has it runs both.
  sort -u "$logs/tests" | awk -v one="$logs/half1" -v two="$logs/half2" '{ print > (NR % 2 ? one : two) }'
  first="$DB_URL"
  if ! { scratch_server && create_scratch; }; then
    # shellcheck disable=SC2154 # set by scratch-db.sh
    echo "service-database: $why" >&2
    cat "$logs/postgres.log" >&2 2>/dev/null || true
    exit 1
  fi
  second="$DB_URL"
  half() { # number, database
    # shellcheck disable=SC2046 # one argument for each name, and none holds a space
    DB_URL="$2" cargo test --workspace --locked --no-fail-fast -- --ignored --exact --test-threads=1 $(cat "$logs/half$1") \
      >"$logs/out$1" 2>&1
  }
  half 1 "$first" &
  one=$!
  half 2 "$second" &
  two=$!
  halves="$one $two"
  code=0
  wait "$one" || code=1
  wait "$two" || code=1
  halves=""
  cat "$logs/out1" "$logs/out2"
  ran="$(sed -n 's/^test result:.* \([0-9]*\) passed; \([0-9]*\) failed;.*/\1 \2/p' "$logs/out1" "$logs/out2" |
    awk '{ n += $1 + $2 } END { print n + 0 }')"
  echo "service-database: $ran of $listed tests ran, in two halves"
  [ "$ran" = "$listed" ] || code=1
  exit "$code"
fi
if [ "${EPR_DB_RUNNER:-cargo}" = nextest ] && command -v cargo-nextest >/dev/null 2>&1; then
  cargo nextest run --profile database --workspace --locked --no-fail-fast --run-ignored only -E 'not test(fhir_validator_)'
else
  cargo test --workspace --locked --no-fail-fast -- --ignored --test-threads=1 --skip fhir_validator_
fi

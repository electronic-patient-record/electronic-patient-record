#!/bin/sh
# Try the unsafe case pack (SM-4, spec/clinical-safety/unsafe-cases.md) against this working tree: a scratch database, the
# service with login off on a free port of 127.0.0.1, every case, and the score in target/unsafe-cases/score.json.
# EPR_UNSAFE_CASES_BINARY names a binary to try in place of building one. Everything it starts is stopped.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
service="$root/electronic-patient-record-service-with-rust"
logs="$root/target/unsafe-cases"
mkdir -p "$logs"
binary="${EPR_UNSAFE_CASES_BINARY:-}"
if [ -z "$binary" ]; then
  (cd "$service" && cargo build --locked --quiet --bin electronic-patient-record)
  binary="$service/target/debug/electronic-patient-record"
fi
# shellcheck source=scripts/scratch-db.sh
. "$root/scripts/scratch-db.sh"

pid=""
# shellcheck disable=SC2329 # called by the traps
stop_all() {
  if [ -n "$pid" ]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=""
  fi
  clean_up
}
trap stop_all EXIT
trap 'stop_all; exit 130' INT TERM

if ! { scratch_server && create_scratch; }; then
  # shellcheck disable=SC2154 # set by scratch-db.sh
  echo "unsafe-cases: $why" >&2
  exit 3
fi
port="$(free_port)"
# A time limit for each priority, so that the case of a referral nobody answered can be tried.
export APP_ENV=container-dev PORT="$port" BINDING=127.0.0.1 DB_ALLOW_INSECURE=true LOG_LEVEL=warn \
  EPR_REFERRAL_TIMEOUTS='{"no_response_days":{"routine":14,"urgent":2,"asap":1,"stat":1}}'
"$binary" db migrate >"$logs/migrate.log" 2>&1 || {
  echo "unsafe-cases: the migration failed: see $logs/migrate.log" >&2
  exit 3
}
"$binary" start >"$logs/service.log" 2>&1 &
pid=$!
tries=0
until curl -fsS "http://127.0.0.1:$port/_health/live" >/dev/null 2>&1; do
  tries=$((tries + 1))
  if [ "$tries" -gt 120 ] || ! kill -0 "$pid" 2>/dev/null; then
    echo "unsafe-cases: the service did not start: see $logs/service.log" >&2
    exit 3
  fi
  sleep 0.5
done
status=0
node "$root/scripts/unsafe-cases/run.mjs" --base "http://127.0.0.1:$port" --all --out "$logs/score.json" || status=$?
exit "$status"

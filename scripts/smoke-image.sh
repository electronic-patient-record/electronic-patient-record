#!/bin/sh
# Start a built API image and ask it two things (CQ-57): is it live, and does it refuse a request with no token. Its
# migrations run first, on a throwaway PostgreSQL on a private network. Nothing is published on the host except the
# API on a free port of 127.0.0.1, and everything it creates is removed.
#
#   sh scripts/smoke-image.sh <image> [--tls-verify=false]
set -eu
image="${1:?usage: smoke-image.sh <image> [--tls-verify=false]}"
pull="${2:-}"
root="$(cd "$(dirname "$0")/.." && pwd)"
run="epr-smoke-$$"
cleanup() {
  podman rm -f "$run-api" "$run-db" >/dev/null 2>&1 || true
  podman network rm "$run" >/dev/null 2>&1 || true
}
trap cleanup EXIT INT TERM
fail() {
  echo "smoke-image: $1" >&2
  podman logs "$run-api" 2>&1 | tail -30 >&2 || true
  exit 1
}
# A public key for tests, the one CI starts the stack with: it verifies tokens and cannot make one.
keys='{"keys":[{"kty":"OKP","crv":"Ed25519","use":"sig","kid":"sUcFiI9KaDkaCapZaN0l0Ww7unuzttFb81TY3KroWkc","x":"11l5O7wTooGagnx2rbb7qKSa7gB_SfLQmS2ZuCWtLEg"}]}'
db="postgres://epr:smoke-only@$run-db:5432/electronic_patient_record"

podman network create "$run" >/dev/null
podman run -d --name "$run-db" --network "$run" -e POSTGRES_USER=epr -e POSTGRES_PASSWORD=smoke-only \
  -e POSTGRES_DB=electronic_patient_record -v "$root/ci/postgres-init:/docker-entrypoint-initdb.d:ro,z" \
  docker.io/library/postgres:18-alpine >/dev/null
i=0
# Over TCP: the server that runs the init scripts listens on the socket only.
until podman exec "$run-db" pg_isready -q -h 127.0.0.1 -U epr -d electronic_patient_record; do
  i=$((i + 1))
  [ "$i" -lt 60 ] || fail "the database did not become ready"
  sleep 1
done
# shellcheck disable=SC2086 # $pull is one flag or nothing
podman run --rm ${pull} --network "$run" -e DB_URL="$db" -e DB_ALLOW_INSECURE=true -e EPR_PASETO_KEYS="$keys" \
  "$image" /app/electronic-patient-record db migrate || fail "db migrate failed"
podman run -d --name "$run-api" --network "$run" -p 127.0.0.1::1241 -e DB_URL="$db" -e DB_ALLOW_INSECURE=true \
  -e EPR_PASETO_KEYS="$keys" -e EPR_REQUIRE_AUTH=true "$image" >/dev/null
address="$(podman port "$run-api" 1241/tcp | head -n 1)"
i=0
until curl -fsS -o /dev/null "http://$address/_health/live" 2>/dev/null; do
  i=$((i + 1))
  [ "$i" -lt 60 ] || fail "the API did not become live"
  [ "$(podman inspect -f '{{.State.Status}}' "$run-api")" != exited ] || fail "the API stopped"
  sleep 1
done
status="$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://$address/api/patients/compare")"
[ "$status" = 401 ] || fail "a request with no token was answered $status, not 401"
echo "smoke-image: $image is live and demands a token"

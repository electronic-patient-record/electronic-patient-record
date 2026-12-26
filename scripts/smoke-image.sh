#!/bin/sh
# Start a built API image under full runtime restrictions and verify:
#   - non-root UID:GID 1000:1000
#   - read-only rootfs, /tmp noexec/nosuid/nodev, cap-drop ALL, no-new-privileges, CPU/memory/pids limits
#   - secrets delivered via Podman secret mounts (DB_URL_FILE, EPR_PASETO_KEYS_FILE) and absent from Config.Env
#   - DNS + TLS 1.3 connection to PostgreSQL 19 (X25519MLKEM768 hybrid group)
#   - persistent storage across a PostgreSQL restart
#   - /_health/live, /_health/ready, `/app/electronic-patient-record health --ready`
#   - 401 on an unauthenticated request to /api/patients/compare
#   - graceful shutdown (`podman stop -t 10`)
#
#   sh scripts/smoke-image.sh <image> [--tls-verify=false]
set -eu
image="${1:?usage: smoke-image.sh <image> [--tls-verify=false]}"
pull="${2:-}"
root="$(cd "$(dirname "$0")/.." && pwd)"
pg_image="${EPR_POSTGRES_IMAGE:-docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8}"
run="epr-smoke-$$"
work="$(mktemp -d)"

cleanup() {
  podman rm -f "$run-api" "$run-db" >/dev/null 2>&1 || true
  podman secret rm "$run-db-url" "$run-paseto" "$run-pg-ca" >/dev/null 2>&1 || true
  podman volume rm -f "$run-pgdata" >/dev/null 2>&1 || true
  podman network rm "$run" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

fail() {
  echo "smoke-image: $1" >&2
  podman logs "$run-api" 2>&1 | tail -40 >&2 || true
  podman logs "$run-db" 2>&1 | tail -20 >&2 || true
  exit 1
}

# Throwaway CA and server certificate for the Postgres container's DNS name on the private network.
(
  cd "$work"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=epr-smoke-ca" \
    -keyout ca.key -out ca.pem 2>/dev/null
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=$run-db" \
    -keyout server.key -out server.csr 2>/dev/null
  printf 'subjectAltName=DNS:%s\n' "$run-db" >ext
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 -extfile ext -out server.pem 2>/dev/null
)

# Public test key only: verifies tokens and cannot mint them.
keys='{"keys":[{"kty":"OKP","crv":"Ed25519","use":"sig","kid":"sUcFiI9KaDkaCapZaN0l0Ww7unuzttFb81TY3KroWkc","x":"11l5O7wTooGagnx2rbb7qKSa7gB_SfLQmS2ZuCWtLEg"}]}'
db_url="postgres://epr:smoke-only@$run-db:5432/electronic_patient_record?sslmode=verify-full&sslrootcert=/run/secrets/pg_ca.pem"

printf '%s' "$db_url" >"$work/db_url"
printf '%s' "$keys" >"$work/paseto_keys"

podman network create "$run" >/dev/null
podman volume create "$run-pgdata" >/dev/null
podman secret create "$run-db-url" "$work/db_url" >/dev/null
podman secret create "$run-paseto" "$work/paseto_keys" >/dev/null
podman secret create "$run-pg-ca" "$work/ca.pem" >/dev/null

start_db() {
  podman run -d --name "$run-db" --network "$run" \
    -v "$run-pgdata:/var/lib/postgresql" \
    -e POSTGRES_USER=epr -e POSTGRES_PASSWORD=smoke-only -e POSTGRES_DB=electronic_patient_record \
    -e "EPR_TLS_CERT=$(cat "$work/server.pem")" -e "EPR_TLS_KEY=$(cat "$work/server.key")" \
    "$pg_image" sh -c '
      printf "%s\n" "$EPR_TLS_CERT" >/tmp/server.pem
      printf "%s\n" "$EPR_TLS_KEY" >/tmp/server.key
      printf "local all all trust\nhostssl all all all scram-sha-256\nhostnossl all all all reject\n" >/tmp/pg_hba.conf
      chown postgres:postgres /tmp/server.pem /tmp/server.key /tmp/pg_hba.conf
      chmod 600 /tmp/server.key
      exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.pem -c ssl_key_file=/tmp/server.key \
        -c ssl_min_protocol_version=TLSv1.3 -c ssl_groups=X25519MLKEM768 -c hba_file=/tmp/pg_hba.conf
    ' >/dev/null
}

wait_db() {
  i=0
  until podman exec "$run-db" pg_isready -q -h 127.0.0.1 -U epr -d electronic_patient_record; do
    i=$((i + 1))
    [ "$i" -lt 60 ] || fail "the database did not become ready"
    sleep 1
  done
}

start_db
wait_db
podman exec -i "$run-db" psql -q -v ON_ERROR_STOP=1 -U epr -d electronic_patient_record <"$root/ci/postgres-init/00-extensions.sql" >/dev/null \
  || fail "failed to install PostgreSQL extensions"

locked="--read-only --tmpfs /tmp:size=16m,noexec,nosuid,nodev --cap-drop ALL --security-opt no-new-privileges --cpus 1 --memory 512m --pids-limit 128"
secrets="--secret $run-db-url,type=mount,target=/run/secrets/db_url,uid=1000,gid=1000,mode=0400 --secret $run-paseto,type=mount,target=/run/secrets/paseto_keys,uid=1000,gid=1000,mode=0400 --secret $run-pg-ca,type=mount,target=/run/secrets/pg_ca.pem,uid=1000,gid=1000,mode=0444"

# shellcheck disable=SC2086 # $pull, $locked, $secrets are intentional word-split flags
podman run --rm ${pull} $locked $secrets --network "$run" \
  -e DB_URL_FILE=/run/secrets/db_url \
  -e EPR_PASETO_KEYS_FILE=/run/secrets/paseto_keys \
  "$image" /app/electronic-patient-record db migrate || fail "db migrate failed"

# Restart PostgreSQL using the same named volume to prove persistence across restart.
podman stop -t 10 "$run-db" >/dev/null
podman rm "$run-db" >/dev/null
start_db
wait_db
applied="$(podman exec "$run-db" psql -U epr -d electronic_patient_record -Atc 'SELECT count(*) FROM _sqlx_migrations WHERE success')"
[ "${applied:-0}" -ge 1 ] || fail "migrations did not persist across PostgreSQL restart"

# shellcheck disable=SC2086
podman run -d --name "$run-api" $locked $secrets --network "$run" -p 127.0.0.1::1241 \
  -e DB_URL_FILE=/run/secrets/db_url \
  -e EPR_PASETO_KEYS_FILE=/run/secrets/paseto_keys \
  -e EPR_REQUIRE_AUTH=true \
  "$image" >/dev/null

# Verify runtime user is explicit non-root 1000:1000 and Config.Env leaks no secrets.
cfg_user="$(podman inspect -f '{{.Config.User}}' "$run-api")"
[ "$cfg_user" = "1000:1000" ] || fail "expected container user 1000:1000, got '$cfg_user'"
cfg_env="$(podman inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$run-api")"
case "$cfg_env" in
  *smoke-only* | *sUcFiI9KaDkaCapZaN0l0Ww7unuzttFb81TY3KroWkc*)
    fail "secret value leaked into container Config.Env"
    ;;
esac

address="$(podman port "$run-api" 1241/tcp | head -n 1)"
i=0
until curl -fsS -o /dev/null "http://$address/_health/live" 2>/dev/null; do
  i=$((i + 1))
  [ "$i" -lt 60 ] || fail "the API did not become live"
  [ "$(podman inspect -f '{{.State.Status}}' "$run-api")" != exited ] || fail "the API stopped"
  sleep 1
done

curl -fsS -o /dev/null "http://$address/_health/ready" || fail "/_health/ready failed"
podman exec "$run-api" /app/electronic-patient-record health --ready >/dev/null \
  || fail "the image's health --ready command failed"

status="$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://$address/api/patients/compare")"
[ "$status" = 401 ] || fail "a request with no token was answered $status, not 401"

# Verify graceful shutdown on SIGTERM.
podman stop -t 10 "$run-api" >/dev/null || fail "graceful stop failed"
exit_code="$(podman inspect -f '{{.State.ExitCode}}' "$run-api")"
case "$exit_code" in
  0 | 143) ;;
  *) fail "unexpected exit code after graceful stop: $exit_code" ;;
esac

echo "smoke-image: $image passed read-only, non-root 1000:1000, secret-mount, DNS/TLS 1.3, persistence, readiness, 401, and graceful-stop checks"

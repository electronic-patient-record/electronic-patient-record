#!/bin/sh
# Try the record on your own machine, with made-up patients: one command, about ten minutes on a first run.
#
#   sh scripts/try-it.sh up       start everything, load the synthetic sandbox, print where to sign in
#   sh scripts/try-it.sh status   say what is running
#   sh scripts/try-it.sh down     stop everything this script started and delete its data
#
# NOT FOR CLINICAL USE. DEVELOPMENT ONLY. Everything listens on 127.0.0.1 only, over plain HTTP, with a development
# Keycloak and passwords made up on the spot (kept in .try-it/env, which git ignores). Never enter real patient data,
# and never put this on a network. The walkthrough is docs/tutorials/02-run-the-record/index.md.
#
# What "up" does, in order (each step is a command you can run by hand; the tutorial lists them):
#   1. PostgreSQL 19 and Keycloak under Podman (compose.yaml with compose.dev.yaml, profile keycloak);
#   2. the API built and run on this machine (cargo), migrated, with sign-in enforced;
#   3. two development users: dev.clinician (role clinician) and dev.admin (role clinical-admin);
#   4. the synthetic sandbox loaded through the API (operations/sandbox), dev.clinician on each care team;
#   5. the clinician UI built and served.
#
# Needs: podman (with a running machine), cargo, node, pnpm, curl, openssl. Ports (all on 127.0.0.1), each changed by
# its variable: EPR_TRY_PG_PORT 5599, EPR_TRY_API_PORT 1241, EPR_TRY_UI_PORT 4310 (must be 3000, 4310 or 5173: the
# development realm allows only those); Keycloak is fixed at 8081 by compose.yaml. EPR_TRY_STATE moves the state
# directory (default .try-it at the repository root). Tested by scripts/test_try_it.sh, which starts nothing.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
state=${EPR_TRY_STATE:-$here/.try-it}
svc="$here/electronic-patient-record-service-with-rust"
ui="$here/electronic-patient-record-ui-with-svelte"
pg_port=${EPR_TRY_PG_PORT:-5599}
api_port=${EPR_TRY_API_PORT:-1241}
ui_port=${EPR_TRY_UI_PORT:-4310}
kc_port=8081
api="http://127.0.0.1:$api_port"
kc="http://127.0.0.1:$kc_port"

say() { printf '\n== %s\n' "$*"; }
die() {
  printf 'try-it: %s\n' "$*" >&2
  exit 1
}

compose() {
  (cd "$here" && EPR_DEV_PG_PORT="$pg_port" podman compose -f compose.yaml -f compose.dev.yaml --profile keycloak "$@")
}

# Whether the process this script recorded in the file $1 is still running.
alive() { [ -f "$1" ] && kill -0 "$(cat "$1")" 2>/dev/null; }

# Stop the process recorded in the file $1, and only that one.
stop() {
  if alive "$1"; then
    kill "$(cat "$1")" 2>/dev/null || true
    i=0
    while alive "$1" && [ "$i" -lt 20 ]; do
      sleep 1
      i=$((i + 1))
    done
    if alive "$1"; then kill -9 "$(cat "$1")" 2>/dev/null || true; fi
  fi
  rm -f "$1"
}

# Whether anything accepts a connection on 127.0.0.1 at port $1: curl exits 7 only when the connection is refused.
port_busy() {
  code=0
  curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$1/" 2>/dev/null || code=$?
  [ "$code" -ne 7 ]
}

wait_for() { # url, seconds, what
  i=0
  until curl -fsS -o /dev/null --max-time 3 "$1" 2>/dev/null; do
    i=$((i + 1))
    [ "$i" -lt "$2" ] || die "$3 did not answer at $1 within $2 seconds (see the logs in $state)"
    sleep 1
  done
}

load_env() {
  [ -f "$state/env" ] || die "nothing to read: run 'sh scripts/try-it.sh up' first"
  # shellcheck disable=SC1091
  . "$state/env"
  export POSTGRES_PASSWORD KEYCLOAK_ADMIN_PASSWORD DEV_USER_PASSWORD EPR_INTEGRITY_MAC_KEY
}

up() {
  case "$ui_port" in
    3000 | 4310 | 5173) ;;
    *) die "EPR_TRY_UI_PORT must be 3000, 4310 or 5173 (operations/keycloak/epr-realm.json)" ;;
  esac
  if [ -d "$state" ]; then
    die "$state exists: a try-it stack may be running. Run 'sh scripts/try-it.sh down' first."
  fi
  for tool in podman cargo node pnpm curl openssl; do
    command -v "$tool" >/dev/null 2>&1 || die "'$tool' is needed and was not found"
  done
  podman info >/dev/null 2>&1 || die "podman is not running (on macOS: podman machine start)"
  for port in "$pg_port" "$kc_port" "$api_port" "$ui_port"; do
    if port_busy "$port"; then
      die "port $port on 127.0.0.1 is in use; free it, or see the EPR_TRY_*_PORT variables at the top of this script"
    fi
  done

  mkdir -p "$state"
  chmod 700 "$state"
  (
    umask 077
    {
      echo "POSTGRES_PASSWORD=$(openssl rand -hex 12)"
      echo "KEYCLOAK_ADMIN_PASSWORD=$(openssl rand -hex 12)"
      echo "DEV_USER_PASSWORD=$(openssl rand -hex 8)"
      echo "EPR_INTEGRITY_MAC_KEY=$(openssl rand -hex 32)"
      echo "EPR_TRY_PG_PORT=$pg_port"
    } >"$state/env"
  )
  load_env

  say "1 of 5: PostgreSQL 19 and Keycloak (Podman)"
  compose up -d --wait postgres keycloak

  say "2 of 5: the API (a first build takes several minutes)"
  (cd "$svc" && cargo build --bin electronic-patient-record)
  bin="${CARGO_TARGET_DIR:-$svc/target}/debug/electronic-patient-record"
  [ -x "$bin" ] || die "the API binary is not at $bin"
  (
    cd "$svc"
    export DB_URL="postgres://epr:$POSTGRES_PASSWORD@127.0.0.1:$pg_port/electronic_patient_record"
    export PORT="$api_port" EPR_REQUIRE_AUTH=true
    export EPR_KEYCLOAK_URL="$kc" EPR_KEYCLOAK_REALM=epr EPR_KEYCLOAK_AUDIENCES=epr-api
    export EPR_KEYCLOAK_ROLE_MAP_FILE="$here/operations/keycloak/role-map.json"
    # Europe/London unless set; set and empty (EPR_SITE_TIME_ZONE=) runs with no site zone, to see that case (HO-6).
    export EPR_SITE_TIME_ZONE="${EPR_SITE_TIME_ZONE-Europe/London}"
    "$bin" db migrate >"$state/migrate.log" 2>&1 || die "the migrations failed: see $state/migrate.log"
    nohup "$bin" start --binding 127.0.0.1 >"$state/api.log" 2>&1 &
    echo $! >"$state/api.pid"
  )
  wait_for "$api/_health/ready" 60 "the API"

  say "3 of 5: two development users"
  (
    cd "$here"
    sh scripts/keycloak-dev-user.sh dev.clinician clinician
    sh scripts/keycloak-dev-user.sh dev.admin clinical-admin
  ) 2>/dev/null || die "the development users were not made"

  say "4 of 5: the synthetic sandbox (24 made-up patients)"
  (
    cd "$here"
    EPR_SANDBOX_BEARER=$(KEYCLOAK_URL="$kc" sh scripts/keycloak-dev-token.sh dev.clinician)
    EPR_SANDBOX_ADMIN_BEARER=$(KEYCLOAK_URL="$kc" sh scripts/keycloak-dev-token.sh dev.admin)
    export EPR_SANDBOX_BEARER EPR_SANDBOX_ADMIN_BEARER
    node scripts/sandbox/load.mjs --yes-this-is-a-sandbox --url "$api"
  )

  say "5 of 5: the clinician UI"
  (
    cd "$ui"
    pnpm install --frozen-lockfile >"$state/ui-install.log" 2>&1 || die "pnpm install failed: see $state/ui-install.log"
    pnpm run build >"$state/ui-build.log" 2>&1 || die "the UI build failed: see $state/ui-build.log"
    export EPR_ENVIRONMENT=local EPR_ALLOW_INSECURE_COOKIE=1 EPR_API_URL="$api"
    export EPR_OIDC_ISSUER="$kc/realms/epr" EPR_OIDC_CLIENT_ID=epr-web EPR_PUBLIC_URL="http://127.0.0.1:$ui_port"
    nohup node node_modules/vite/bin/vite.js preview --host 127.0.0.1 --port "$ui_port" --strictPort >"$state/ui.log" 2>&1 &
    echo $! >"$state/ui.pid"
  )
  wait_for "http://127.0.0.1:$ui_port/" 60 "the UI"

  cat <<EOF

Ready. NOT FOR CLINICAL USE: made-up patients only, on this machine only.

  Open       http://127.0.0.1:$ui_port   (use 127.0.0.1, not localhost)
  Sign in    dev.clinician   password $DEV_USER_PASSWORD   (a clinician, on every sandbox patient's care team)
             dev.admin       password $DEV_USER_PASSWORD   (a clinical administrator)
  Search     family name "Sandbox"
  API        $api   (a token: DEV_USER_PASSWORD=$DEV_USER_PASSWORD sh scripts/keycloak-dev-token.sh)
  Logs       $state/api.log, $state/ui.log
  Stop       sh scripts/try-it.sh down   (stops it and deletes the data)

What to try next: docs/tutorials/02-run-the-record/index.md
EOF
}

down() {
  [ -d "$state" ] || die "nothing to stop: $state does not exist"
  stop "$state/ui.pid"
  stop "$state/api.pid"
  if [ -f "$state/env" ]; then
    load_env
    pg_port=${EPR_TRY_PG_PORT:-$pg_port}
    # Rootless Podman on GitHub's runners can fail to remove a container's network on the first try ("Error while
    # Stopping ... removing container ... network"), leaving that container stopped and the volumes in place. A
    # second pass removes them. What must not be left is any container, running or stopped, or a volume: the next
    # "up" would reuse the old database, whose passwords this run no longer has (seen 2026-12-12: Keycloak exited).
    if ! compose down -v; then
      echo "try-it: compose down failed; trying once more" >&2
      compose rm -f -s -v >/dev/null 2>&1 || true
      compose down -v >/dev/null 2>&1 || true
    fi
    # A compose that cannot reach Podman lists nothing: that is not "nothing left" (seen 2026-12-12).
    left=$(compose ps -a -q 2>/dev/null) ||
      die "podman compose failed, so whether the stack is down is not known; if it says 'could not find a matching machine', see the troubleshooting table in docs/tutorials/02-run-the-record"
    left_volumes=$(podman volume ls -q --filter label=com.docker.compose.project=electronic-patient-record 2>/dev/null || true)
    if [ -n "$left" ] || [ -n "$left_volumes" ]; then
      die "the stack did not come down: containers [$left], volumes [$left_volumes]"
    fi
  fi
  rm -rf "$state"
  echo "try-it: stopped, and its data deleted"
}

status() {
  if [ ! -d "$state" ]; then
    echo "try-it: not running"
    return 0
  fi
  for name in api ui; do
    if alive "$state/$name.pid"; then
      echo "$name: running (pid $(cat "$state/$name.pid"))"
    else
      echo "$name: not running"
    fi
  done
  load_env
  compose ps
}

case "${1:-}" in
  up) up ;;
  down) down ;;
  status) status ;;
  *)
    echo "usage: sh scripts/try-it.sh up|status|down" >&2
    exit 2
    ;;
esac

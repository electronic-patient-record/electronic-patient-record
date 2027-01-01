#!/bin/sh
# Tests for what scripts/test_backup_restore_drill.sh does where no PostgreSQL 19 is installed (AD-64): it runs the
# drill in the postgres:19 image under Podman, and with no Podman either it says SKIP and exits 77, never 0. An older
# pg_ctl and a podman that only records what it was asked stand in for the machine.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fails=0

mkdir -p "$tmp/bin"
printf '#!/bin/sh\necho "pg_ctl (PostgreSQL) 18.0"\n' >"$tmp/bin/pg_ctl"
cat >"$tmp/bin/podman" <<'EOF'
#!/bin/sh
[ "$1" = info ] && exit "$PODMAN_INFO"
printf '%s\n' "$*" >>"$PODMAN_LOG"
EOF
chmod +x "$tmp/bin/pg_ctl" "$tmp/bin/podman"

run() { # podman info's exit status, whether already in the container
  : >"$tmp/log"
  code=0
  out=$(HOME="$tmp" PATH="$tmp/bin:$PATH" PODMAN_INFO="$1" PODMAN_LOG="$tmp/log" EPR_DRILL_IN_CONTAINER="$2" \
    sh scripts/test_backup_restore_drill.sh 2>&1) || code=$?
}
expect() { # what, a condition
  if eval "$2"; then
    echo "ok: $1"
  else
    echo "FAIL: $1 (exit $code; podman was asked: $(cat "$tmp/log"); output: $out)"
    fails=$((fails + 1))
  fi
}

run 1 ""
expect "with neither, the exit status is 77" '[ "$code" = 77 ]'
expect "and it says SKIP" 'printf "%s\n" "$out" | grep -q "^SKIP: "'
run 0 ""
expect "with Podman, the drill runs in the pinned postgres:19 image" 'grep -q "^run .*postgres:19-alpine@sha256:.* sh scripts/test_backup_restore_drill.sh" "$tmp/log"'
expect "with no network, and told not to start another container" 'grep -q -- "--network none .*EPR_DRILL_IN_CONTAINER=1" "$tmp/log"'
run 0 1
expect "inside the container, no PostgreSQL 19 is a skip and starts nothing" '[ "$code" = 77 ] && [ ! -s "$tmp/log" ]'

[ "$fails" -eq 0 ] || { echo "$fails failed"; exit 1; }
echo "restore-drill skip: all passed"

#!/bin/sh
# Tests for scripts/try-it.sh that start nothing: what it refuses, and that it never touches a stack it did not start.
# The whole run (Podman, a build, a browser) is done by hand; docs/tutorials/02-run-the-record/index.md says when.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fails=0
check() { # name, expected exit code, text expected in the output, then the command
  name=$1 want=$2 text=$3
  shift 3
  code=0
  out=$("$@" 2>&1) || code=$?
  if [ "$code" -ne "$want" ] || ! printf '%s' "$out" | grep -q -- "$text"; then
    echo "FAIL: $name (exit $code, wanted $want; output: $out)"
    fails=$((fails + 1))
  else
    echo "ok: $name"
  fi
}
run() { env EPR_TRY_STATE="$tmp/state" "$@"; }

check "no command prints usage" 2 "usage:" run sh scripts/try-it.sh
check "an unknown command prints usage" 2 "usage:" run sh scripts/try-it.sh restart
check "status with nothing started says so" 0 "not running" run sh scripts/try-it.sh status
check "down with nothing started stops nothing" 1 "nothing to stop" run sh scripts/try-it.sh down
check "a UI port the realm does not allow is refused before anything starts" 1 "must be 3000, 4310 or 5173" \
  run env EPR_TRY_UI_PORT=8080 sh scripts/try-it.sh up
[ ! -e "$tmp/state" ] || { echo "FAIL: a refused 'up' left a state directory"; fails=$((fails + 1)); }

# A second 'up' never starts over a stack that may be running, and leaves its state alone.
mkdir "$tmp/state"
echo keep >"$tmp/state/env"
check "up refuses while a state directory exists" 1 "down' first" run sh scripts/try-it.sh up
[ "$(cat "$tmp/state/env")" = keep ] || { echo "FAIL: a refused 'up' changed the state"; fails=$((fails + 1)); }
rm -rf "$tmp/state"

# The state directory is ignored by git, so the made-up passwords cannot be committed by accident.
if git check-ignore -q .try-it/env; then echo "ok: .try-it is ignored by git"; else
  echo "FAIL: .try-it/env is not ignored by git"
  fails=$((fails + 1))
fi

[ "$fails" -eq 0 ] || exit 1
echo "try-it: all checks passed"

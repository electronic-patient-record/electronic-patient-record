#!/bin/sh
# Tests of scripts/nightly-report.sh (AD-3) with a stand-in `gh` that writes down what it was asked.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$2', got '$3'"; fails=$((fails + 1)); fi; }
mkdir "$work/bin"
cat >"$work/bin/gh" <<'GH'
#!/bin/sh
case "$1 $2" in
  "issue list") cat "$WORK/open" ;;
  "run view") echo "- Try it as a newcomer: failure" ;;
  *) echo "$1 $2 $3" >>"$WORK/asked"; printf '%s\n' "$@" >>"$WORK/words" ;;
esac
GH
chmod +x "$work/bin/gh"
export WORK="$work" GH_REPO=o/r RUN_ID=7 PATH="$work/bin:$PATH"
run() { : >"$work/asked"; : >"$work/words"; printf '%s' "$2" >"$work/open"; sh "$root/scripts/nightly-report.sh" "$1"; cat "$work/asked"; }

check "a first failed night opens an issue" "issue create --title" "$(run failure "")"
check "it names the job" 1 "$(grep -c 'Try it as a newcomer: failure' "$work/words")"
check "and links the run" 1 "$(grep -c 'https://github.com/o/r/actions/runs/7' "$work/words")"
check "the next failed night comments on it" "issue comment 12" "$(run failure 12)"
check "a run with no answer is a failed night" "issue comment 12" "$(run abandoned 12)"
check "a night that passes closes it" "issue close 12" "$(run success 12)"
check "and says nothing when none is open" "" "$(run success "")"
[ "$fails" = 0 ] || { echo "$fails failed"; exit 1; }

#!/bin/sh
# Tests of scripts/hazard-base.sh (AD-5) with a stand-in `gh`, and of two pushes in a row through check-hazard-log.py.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$2', got '$3'"; fails=$((fails + 1)); fi; }

# `gh api .../commits/<sha>/check-runs...`: 1 when the sha is in $work/passed, else 0; fails when $work/down exists.
mkdir "$work/bin"
cat >"$work/bin/gh" <<'GH'
#!/bin/sh
[ ! -e "$WORK/down" ] || exit 1
sha="$(printf '%s' "$2" | sed 's|.*/commits/\([0-9a-f]*\)/.*|\1|')"
if grep -q "$sha" "$WORK/passed"; then echo 1; else echo 0; fi
GH
chmod +x "$work/bin/gh"
export WORK="$work" GH_REPO=o/r PATH="$work/bin:$PATH"
unset PR_BASE

repo="$work/repo"
g() { git -C "$repo" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
mkdir -p "$repo/governance/clinical-safety"
git init -q -b main "$repo"
log="$repo/governance/clinical-safety/hazard-log.csv"
echo evidence >"$repo/e.py"
echo 'def test_it(): pass' >>"$repo/e.py"
header="id,title,hazard,cause,effect,severity,likelihood,score,controls,evidence,residual,status,reviewed_by,added,closed_on,closure_evidence,closure_note"
printf '%s\nH-001,t,h,c,e,3,2,6,x,e.py::test_it,r,open,,2026-10-21,,,\n' "$header" >"$log"
printf '# nobody yet\n' >"$repo/governance/clinical-safety/reviewers.txt"
g add -A && g commit -qm good
good="$(g rev-parse HEAD)"
echo "$good" >"$work/passed"
base() { (cd "$repo" && sh "$root/scripts/hazard-base.sh" 2>/dev/null) || echo "exit $?"; }
signoff() { python3 "$root/scripts/check-hazard-log.py" --base "$1" --author agent "$repo" >/dev/null 2>&1 && echo pass || echo fail; }

# Push A closes the hazard without the right to; its sign-off fails, so it is not in `passed`.
printf '%s\nH-001,t,h,c,e,3,2,6,x,e.py::test_it,r,closed,Agent,2026-10-21,2026-12-22,e.py,said so\n' "$header" >"$log"
g commit -qam "push A"
a="$(g rev-parse HEAD)"
check "push A is compared with the last that passed" "$good" "$(base)"
check "push A fails" fail "$(signoff "$(base)")"
# Push B changes something else. Compared with A it would pass.
echo more >"$repo/README.md"
g add -A && g commit -qm "push B"
check "compared with the push before, B would pass" pass "$(signoff "$a")"
check "push B is still compared with the last that passed" "$good" "$(base)"
check "push B fails" fail "$(signoff "$(base)")"
# Reopened: passes again.
printf '%s\nH-001,t,h,c,e,3,2,6,x,e.py::test_it,r,open,,2026-10-21,,,\n' "$header" >"$log"
g commit -qam "push C"
check "push C reopens it and passes" pass "$(signoff "$(base)")"

check "a pull request is compared with its base branch" origin/main "$(PR_BASE=main base)"
: >"$work/passed"
check "no commit that passed is a failure" "exit 1" "$(base)"
echo "$good" >"$work/passed"
: >"$work/down"
check "no answer from GitHub is a failure" "exit 1" "$(base)"
check "a base git does not have is a failure" fail "$(signoff 0000000000000000000000000000000000000000)"

[ "$fails" = 0 ] || { echo "$fails failed"; exit 1; }

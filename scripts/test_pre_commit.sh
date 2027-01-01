#!/bin/sh
# A match near the start of a long list must still select the check under pipefail.
set -eu
hook="$(cd "$(dirname "$0")/.." && pwd)/.githooks/pre-commit"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir bin electronic-patient-record-ui-with-svelte
cat >bin/git <<'STUB'
#!/bin/sh
case "$1" in
  rev-parse) pwd ;;
  diff)
    echo electronic-patient-record-ui-with-svelte/package.json
    awk 'BEGIN {for (i=0; i<50000; i++) print "other/directory/file-" i}'
    ;;
  *) exit 1 ;;
esac
STUB
cat >bin/pnpm <<'STUB'
#!/bin/sh
echo "$*" >../called
exit 1
STUB
printf '%s\n' '#!/bin/sh' 'exit 0' >bin/python3
chmod +x bin/git bin/pnpm bin/python3
if PATH="$work/bin:$PATH" bash -o pipefail "$hook" >log 2>&1; then
  cat log >&2
  echo "pre-commit missed a failing UI lint at the start of the staged list" >&2
  exit 1
fi
test "$(cat called)" = 'run lint'
grep -q 'pre-commit: failed' log
echo "ok: a long staged list still runs and enforces UI lint"

# A file moved or deleted out of the UI still runs its lint (RV-64). A real repository, so that git's own rename
# detection and status filter are what is tested.
unset $(git rev-parse --local-env-vars) 2>/dev/null || true
rm bin/git
git init -q -b main repo
cd repo
[ "$(git rev-parse --absolute-git-dir)" = "$(pwd -P)/.git" ] || { echo "not in the throwaway repository" >&2; exit 1; }
git config user.email test@example.invalid
git config user.name test
git config commit.gpgsign false
mkdir electronic-patient-record-ui-with-svelte
echo "export const moved = 'the same content in both places';" >electronic-patient-record-ui-with-svelte/moved.ts
git add electronic-patient-record-ui-with-svelte/moved.ts
git commit -q -m init

lint_ran_after() { # what
  rm -f called
  if PATH="$work/bin:$PATH" bash -o pipefail "$hook" >log 2>&1; then
    cat log >&2
    echo "pre-commit did not run UI lint after $1" >&2
    exit 1
  fi
  test "$(cat called)" = 'run lint'
  echo "ok: $1 still runs UI lint"
}

git mv electronic-patient-record-ui-with-svelte/moved.ts elsewhere.ts
lint_ran_after "a move out of the UI"
git reset -q --hard HEAD
git rm -q electronic-patient-record-ui-with-svelte/moved.ts
mkdir -p electronic-patient-record-ui-with-svelte
lint_ran_after "a deletion in the UI"

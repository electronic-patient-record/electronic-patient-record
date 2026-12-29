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

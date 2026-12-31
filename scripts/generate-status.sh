#!/bin/sh
# Regenerate the GENERATED block in spec/14-implementation-status.md.
#
#   scripts/generate-status.sh           rewrite the block in place
#   scripts/generate-status.sh --check   regenerate to a temp file, diff against the committed file,
#                                        exit 1 (printing the diff) if they differ
#
# Everything is derived from the source tree with grep/find/awk: no network, no database, no
# compilation. Output is deterministic (sorted, no timestamps). POSIX sh, BSD and GNU tools.
set -eu
LC_ALL=C
export LC_ALL

ROOT=$(cd "$(dirname "$0")/.." && pwd)
STATUS="$ROOT/spec/14-implementation-status.md"
API="$ROOT/electronic-patient-record-service-with-rust"
MATCHER="$ROOT/electronic-patient-record-matcher-with-rust"
UI="$ROOT/electronic-patient-record-ui-with-svelte"
TASKS="$ROOT/tasks.md"
START='<!-- generated:start -->'
END='<!-- generated:end -->'

count_rs() {
  pat=$1; shift
  find "$@" -name '*.rs' -not -path '*/target/*' -print0 | xargs -0 cat | grep -cE "$pat" || true
}
count_ts() {
  pat=$1; shift
  find "$@" -name '*.ts' -not -path '*/node_modules/*' -not -path '*/.svelte-kit/*' -print0 | xargs -0 cat | grep -cE "$pat" || true
}
# The task prefixes, in the order of the table in tasks.md. A new prefix goes here too.
PREFIXES="SF ID AU RC SE DO OR IO CA AS CQ TR PN EM PA EC OS OF PC PR LC XP VC SM MT DX PM TO QA RA PI HM VW BV SG SW TT PX WL RS AX IW SC CN OE NF MA PP AN PH RD TH IH DEP TL MP CF EH AG QI RF DR DM PQ HO OM AR NA AC RV MB MN CP AD"
cargo_version() { sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$1" | sed -n 1p; }

generate() {
  migrations=$(find "$API/migrations" -name '*.sql' | wc -l | tr -d ' ')
  routes=$(find "$API/src/controllers" -name '*.rs' -print0 | xargs -0 cat | grep -cE '\.add\(' || true)
  svc_tests=$(count_rs '^[[:space:]]*#\[(tokio::)?test' "$API/src" "$API/electronic-patient-record-domain/src" "$API/tests")
  svc_ignored=$(count_rs '^[[:space:]]*#\[ignore' "$API/src" "$API/electronic-patient-record-domain/src" "$API/tests")
  mat_tests=$(count_rs '^[[:space:]]*#\[(tokio::)?test' "$MATCHER/src" "$MATCHER/tests")
  mat_ignored=$(count_rs '^[[:space:]]*#\[ignore' "$MATCHER/src" "$MATCHER/tests")
  vitest=$(count_ts '^[[:space:]]*(it|test)(\.each)?[(`]' "$UI/tests/unit")
  playwright=$(count_ts '^[[:space:]]*test(\.each)?\(' "$UI/tests/e2e")
  locales=$(awk '/^export const LOCALES = \[/{f=1;next} f&&/\] as const/{exit} f&&/"/{n++} END{print n+0}' "$UI/src/lib/locales.ts")
  counts=$(python3 scripts/check-hazard-log.py --counts .)
  if ! printf '%s\n' "$counts" | awk 'NF != 4 || NR != 1 { exit 1 }
    { for (i = 1; i <= NF; i++) if ($i !~ /^[0-9]+$/) exit 1 }'; then
    echo "expected four hazard counts" >&2
    exit 2
  fi
  read -r hazards open reviewed named <<EOF
$counts
EOF
  ui_version=$(sed -n 's/^  "version": *"\([^"]*\)".*/\1/p' "$UI/package.json" | sed -n 1p)

  echo "$START"
  echo "<!-- This block is written by scripts/generate-status.sh; do not edit it by hand. -->"
  echo
  echo "**Generated facts** (counted from the source tree by \`scripts/generate-status.sh\`;"
  echo "no network, database or compilation; counts are source lines, not test runs):"
  echo
  echo "| Fact | Value | Method |"
  echo "|---|---|---|"
  echo "| Service version | $(cargo_version "$API/Cargo.toml") | \`version\` in the service \`Cargo.toml\` |"
  echo "| Matcher version | $(cargo_version "$MATCHER/Cargo.toml") | \`version\` in the matcher \`Cargo.toml\` |"
  echo "| Front-end version | $ui_version | \`version\` in the front-end \`package.json\` |"
  echo "| Migrations | $migrations | files named \`*.sql\` in \`migrations\` |"
  echo "| Route registrations | $routes | \`.add(\` calls in \`src/controllers/*.rs\` |"
  echo "| Service tests | $svc_tests total, including $svc_ignored ignored by default | \`#[test]\` and \`#[tokio::test]\` lines; \`#[ignore]\` lines |"
  echo "| Matcher tests | $mat_tests total, including $mat_ignored ignored by default | the same patterns in the matcher |"
  echo "| Front-end unit tests (vitest) | $vitest | \`it(\` / \`test(\` lines in \`tests/unit\` |"
  echo "| Front-end end-to-end tests (Playwright) | $playwright | \`test(\` lines in \`tests/e2e\` |"
  echo "| Hazards | $hazards, of which $open open and $reviewed accepted or closed. $named name a test | \`scripts/check-hazard-log.py --counts\` |"
  echo "| Locales | $locales | entries of \`LOCALES\` in \`src/lib/locales.ts\` |"
  echo
  echo "**Task boxes in [\`tasks.md\`](../tasks.md)** (ticked / open, by prefix):"
  echo
  echo "| Prefix | Ticked | Open |"
  echo "|---|---|---|"
  awk -v prefixes="$PREFIXES" '
    BEGIN {
      n = split(prefixes, order, " ")
      for (i = 1; i <= n; i++) { ticked[order[i]] = 0; open[order[i]] = 0 }
    }
    /^- \[[ x]\] \*\*[A-Z]+-[0-9]/ {
      state = substr($0, 4, 1)
      rest = $0
      sub(/^- \[[ x]\] \*\*/, "", rest)
      sub(/-.*/, "", rest)
      if (state == "x") ticked[rest]++
      else open[rest]++
    }
    END {
      tt = 0; to = 0
      for (i = 1; i <= n; i++) {
        p = order[i]
        t = ticked[p] + 0
        o = open[p] + 0
        tt += t; to += o
        printf "| %s | %d | %d |\n", p, t, o
      }
      printf "| **Total** | **%d** | **%d** |\n", tt, to
    }
  ' "$TASKS"
  echo
  echo "$END"
}

splice() { # <status file> <block file> -> stdout
  awk -v s="$START" -v e="$END" -v blk="$2" '
    $0==s { while ((getline line < blk) > 0) print line; skip=1; next }
    $0==e { skip=0; next }
    !skip { print }' "$1"
}

if ! awk -v s="$START" -v e="$END" '
  $0 == s { first = NR; starts++ }
  $0 == e { last = NR; ends++ }
  END { exit !(starts == 1 && ends == 1 && first < last) }
' "$STATUS"; then
  echo "expected one ordered pair of generation markers in $STATUS" >&2
  exit 2
fi
# Every prefix used by a task box must be counted, or its boxes silently go missing from the totals.
unknown=$(grep -oE '^- \[[ x]\] \*\*[A-Z]+-[0-9]' "$TASKS" | sed -E 's/.*\*\*([A-Z]+)-.*/\1/' | sort -u |
  grep -vxF -e "$(echo "$PREFIXES" | tr ' ' '\n')" || true)
[ -z "$unknown" ] || { echo "tasks.md uses prefix(es) not in PREFIXES: $unknown" >&2; exit 2; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
generate > "$tmp/block"
splice "$STATUS" "$tmp/block" > "$tmp/new"

case "${1:-}" in
  --check)
    if diff -u "$STATUS" "$tmp/new"; then echo "status block is up to date"; else
      echo "spec/14-implementation-status.md is stale: run scripts/generate-status.sh" >&2; exit 1; fi ;;
  "") cat "$tmp/new" > "$STATUS" ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

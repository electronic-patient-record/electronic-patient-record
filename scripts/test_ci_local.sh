#!/bin/sh
# Checks for scripts/ci-local.sh --smoke and --changed (LC-27).
set -eu
unset EPR_CI_ONLY EPR_CI_KEEP_CACHE EPR_SMOKE_SCRIPT_TESTS EPR_CI_ALLOW_SKIP 2>/dev/null || true
unset $(git rev-parse --local-env-vars) 2>/dev/null || true

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0

check() { # what, expected, actual
  if [ "$2" = "$3" ]; then
    echo "ok: $1"
  else
    echo "FAIL: $1: expected '$2', got '$3'" >&2
    fails=$((fails + 1))
  fi
}

check_contains() { # what, needle, haystack
  case " $3 " in
    *" $2 "*) echo "ok: $1" ;;
    *)
      echo "FAIL: $1: expected '$2' in '$3'" >&2
      fails=$((fails + 1))
      ;;
  esac
}

check_not_contains() { # what, needle, haystack
  case " $3 " in
    *" $2 "*)
      echo "FAIL: $1: did not expect '$2' in '$3'" >&2
      fails=$((fails + 1))
      ;;
    *) echo "ok: $1" ;;
  esac
}

cd "$root"
full_count="$(sh scripts/ci-local.sh --list | wc -l | tr -d ' ')"
check "--list still lists all 54 canonical gates" "54" "$full_count"

smoke_list="$(sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"
check_contains "--smoke --list includes matcher-fmt" "matcher-fmt" "$smoke_list"
check_contains "--smoke --list includes matcher-test-smoke" "matcher-test-smoke" "$smoke_list"
check_contains "--smoke --list includes service-test-smoke" "service-test-smoke" "$smoke_list"
check_contains "--smoke --list includes ui-unit" "ui-unit" "$smoke_list"
check_not_contains "--smoke --list defers service-database" "service-database" "$smoke_list"
check_not_contains "--smoke --list defers docs-alert-rules" "docs-alert-rules" "$smoke_list"
check_not_contains "--smoke --list defers docs-backup-drill" "docs-backup-drill" "$smoke_list"

check "EPR_CI_ONLY narrows --smoke --list to service" \
  "service-fmt service-checked-arithmetic service-clippy-arithmetic service-test-smoke" \
  "$(EPR_CI_ONLY=service sh scripts/ci-local.sh --smoke --list | paste -sd' ' -)"

status=0
sh scripts/ci-local.sh --bogus >/dev/null 2>&1 || status=$?
check "unknown flag exits 64" "64" "$status"

status=0
sh scripts/ci-local.sh --changed no-such-revision >/dev/null 2>&1 || status=$?
check "unknown --changed base exits 64" "64" "$status"

# Throwaway repository tests for --changed and fail-fast behaviour.
repo="$work/repo"
git init -q -b main "$repo"
cd "$repo"
[ "$(git rev-parse --absolute-git-dir)" = "$(pwd -P)/.git" ] || { echo "not in throwaway repo" >&2; exit 1; }
git config user.email test@example.invalid
git config user.name test
git config commit.gpgsign false
mkdir -p scripts/gates
cp "$root/scripts/ci-local.sh" scripts/ci-local.sh
cp "$root/scripts/ci-changes.sh" scripts/ci-changes.sh

commit() { # path, msg
  mkdir -p "$(dirname "$1")"
  echo "$2" >>"$1"
  git add "$1"
  git commit -q -m "$2"
  git rev-parse HEAD
}

git add scripts/ci-local.sh scripts/ci-changes.sh
git commit -q -m init
base="$(git rev-parse HEAD)"
check "clean initial commit with no HEAD~1 runs nothing" "" "$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check "--changed HEAD runs nothing" "" "$(sh scripts/ci-local.sh --changed HEAD --list | paste -sd' ' -)"

docs_sha="$(commit README.md docs)"
docs_only_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "docs commit selects docs-links" "docs-links" "$docs_only_list"
check_not_contains "docs commit skips service-fmt" "service-fmt" "$docs_only_list"
check_not_contains "docs commit skips ui-lint" "ui-lint" "$docs_only_list"

matcher_sha="$(commit electronic-patient-record-matcher-with-rust/src/lib.rs matcher)"
ui_sha="$(commit electronic-patient-record-ui-with-svelte/src/app.ts ui)"
span_list="$(sh scripts/ci-local.sh --changed "$docs_sha" --list | paste -sd' ' -)"
check_contains "--changed <base> across matcher + UI includes matcher-fmt" "matcher-fmt" "$span_list"
check_contains "--changed <base> across matcher + UI includes ui-unit" "ui-unit" "$span_list"
check_contains "--changed <base> across matcher + UI includes service-fmt" "service-fmt" "$span_list"

mkdir -p electronic-patient-record-service-with-rust/src
echo "// dirty" >electronic-patient-record-service-with-rust/src/app.rs
wt_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "dirty service file selects service-fmt" "service-fmt" "$wt_list"
check_not_contains "dirty service file ignores earlier UI commit" "ui-unit" "$wt_list"
rm electronic-patient-record-service-with-rust/src/app.rs

# A renamed file counts under both names (RV-64), committed or not: git would otherwise list only the new one.
before_rename="$(git rev-parse HEAD)"
git mv electronic-patient-record-ui-with-svelte/src/app.ts moved.md
staged_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "a staged move out of the UI still selects ui-unit" "ui-unit" "$staged_list"
git commit -q -m rename-out-of-ui
last_list="$(sh scripts/ci-local.sh --changed --list | paste -sd' ' -)"
check_contains "a committed move out of the UI still selects ui-unit (HEAD~1)" "ui-unit" "$last_list"
base_list="$(sh scripts/ci-local.sh --changed "$before_rename" --list | paste -sd' ' -)"
check_contains "a committed move out of the UI still selects ui-unit (base)" "ui-unit" "$base_list"

# Fail-fast vs --keep-going in --smoke.
cat >scripts/gates/matcher-fmt.sh <<'EOF'
#!/bin/sh
# If unset, Cargo falls back to the wrapper in config.toml.
printf '%s' "${RUSTC_WRAPPER-fallback}" >target/wrapper
exit 1
EOF
cat >scripts/gates/matcher-clippy-arithmetic.sh <<'EOF'
#!/bin/sh
touch target/second_ran
exit 0
EOF
mkdir -p target

rc=0
EPR_CI_ONLY=matcher sh scripts/ci-local.sh --smoke >/dev/null 2>&1 || rc=$?
check "smoke overrides even a Cargo-configured wrapper" "" "$(cat target/wrapper)"
check "--smoke fail-fast exits 1" "1" "$rc"
check "--smoke fail-fast stops before second gate" "no" "$([ -e target/second_ran ] && echo yes || echo no)"

rc=0
EPR_CI_KEEP_CACHE=1 RUSTC_WRAPPER=/example/kache EPR_CI_ONLY=matcher sh scripts/ci-local.sh --smoke --keep-going >/dev/null 2>&1 || rc=$?
check "the cache opt-in preserves an explicit wrapper" "/example/kache" "$(cat target/wrapper)"
check "--smoke --keep-going exits 1" "1" "$rc"
check "--smoke --keep-going runs subsequent gate" "yes" "$([ -e target/second_ran ] && echo yes || echo no)"

# A skipped gate is named in the closing lines and is not called passed (RV-67). No Xcode, so the iOS test skips.
mkdir -p "$work/bin"
printf '#!/bin/sh\nexit 1\n' >"$work/bin/xcodebuild"
chmod +x "$work/bin/xcodebuild"
for name in ui-lint ui-check ui-unit; do printf '#!/bin/sh\nexit 0\n' >"scripts/gates/$name.sh"; done
closing() { # EPR_CI_ONLY, EPR_CI_ALLOW_SKIP: the exit status, then what follows the table of gates
  status=0
  PATH="$work/bin:$PATH" EPR_CI_ONLY="$1" EPR_CI_ALLOW_SKIP="$2" sh scripts/ci-local.sh --smoke >out 2>/dev/null || status=$?
  printf '%s %s' "$status" "$(sed -n '/^gate  *result/,$p' out | sed -e '1,/^$/d' | paste -sd' ' -)"
}
says() { # what, needle, haystack
  case "$3" in
    *"$2"*) echo "ok: $1" ;;
    *) echo "FAIL: $1: expected '$2' in '$3'" >&2; fails=$((fails + 1)) ;;
  esac
}
does_not_say() { # what, needle, haystack
  case "$3" in
    *"$2"*) echo "FAIL: $1: did not expect '$2' in '$3'" >&2; fails=$((fails + 1)) ;;
    *) echo "ok: $1" ;;
  esac
}
only_skipped="$(closing swift 1)"
says "an allowed skip still exits 0" "0 " "$only_skipped"
says "the only gate, skipped, is named" "mobile-swift-test" "$only_skipped"
says "and no gate is said to have run" "No gate ran" "$only_skipped"
does_not_say "nor to have passed" "gates passed" "$only_skipped"
one_skipped="$(closing "ui swift" 1)"
says "a skip beside passes is named" "mobile-swift-test" "$one_skipped"
says "and the run is not a full pass" "not a full pass" "$one_skipped"
refused="$(closing swift "")"
says "a skip that is not allowed exits 2" "2 " "$refused"
says "and is named" "mobile-swift-test" "$refused"
none_skipped="$(closing ui "")"
says "a run with no skip says that the smoke gates passed" "Smoke gates passed" "$none_skipped"
does_not_say "and names no skip" "skipped" "$none_skipped"

# A gate that says it could not run, exit 77 and a "SKIP: why" line, is a skip, never a pass (AD-64).
printf '#!/bin/sh\necho "SKIP: nothing to restore with"\necho "ok: the rest"\nexit 77\n' >scripts/gates/ui-lint.sh
status=0
PATH="$work/bin:$PATH" EPR_CI_ONLY=ui sh scripts/ci-local.sh --smoke --keep-going >out 2>/dev/null || status=$?
check "a gate that skips itself makes the run exit 2" "2" "$status"
says "and its row says SKIP and why" "SKIP 0 nothing to restore with" "$(grep '^ui-lint ' out | tr -s ' ')"
says "and it is named in the closing lines" "could not run (ui-lint)" "$(cat out)"
printf '#!/bin/sh\necho "broke"\nexit 77\n' >scripts/gates/ui-lint.sh
status=0
PATH="$work/bin:$PATH" EPR_CI_ONLY=ui EPR_CI_ALLOW_SKIP=1 sh scripts/ci-local.sh --smoke --keep-going >out 2>/dev/null || status=$?
check "exit 77 with no SKIP line is a failure" "1" "$status"

if [ "$fails" -ne 0 ]; then
  echo "$fails check(s) failed" >&2
  exit 1
fi
echo "all ci-local checks passed"

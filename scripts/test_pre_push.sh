#!/bin/sh
# Checks for the pre-push hook (LC-5) and ci-local.sh's EPR_CI_ONLY. The hook's choice of projects is tested in a
# throwaway repository whose commits touch known paths, with EPR_PRE_PUSH_DRY_RUN=1, so no gate runs.
# The real run (a badly formatted Rust file stopped before the push) is in spec/local-ci.md, done by hand.
set -eu
# It runs inside the hook too (as the docs-hooks gate), where git and the hook have set these.
unset EPR_CI_ONLY EPR_PRE_PUSH_DRY_RUN EPR_PRE_PUSH_MODE EPR_PRE_PUSH_STAMP EPR_PRE_PUSH_NO_CACHE EPR_PRE_PUSH_RUNNER EPR_SMOKE_SCRIPT_TESTS 2>/dev/null || true
# Every variable that names a repository, so that `git config` below cannot reach the real one. This test's name and
# unsigned commits were found in the real settings on 2026-11-25; how they got there was not reproduced.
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

repo="$work/repo"
git init -q -b main "$repo"
cd "$repo"
# Nothing below may reach another repository's settings.
[ "$(git rev-parse --absolute-git-dir)" = "$(pwd -P)/.git" ] || { echo "not in the throwaway repository" >&2; exit 1; }
git config user.email test@example.invalid
git config user.name test
git config commit.gpgsign false
mkdir -p .githooks scripts
cp "$root/.githooks/pre-push" .githooks/pre-push
cp "$root/scripts/ci-changes.sh" scripts/ci-changes.sh

commit() { # path, message
  mkdir -p "$(dirname "$1")"
  echo "$2" >>"$1"
  git add "$1"
  git commit -q -m "$2"
  git rev-parse HEAD
}

base="$(commit README.md base)"
git update-ref refs/remotes/origin/main "$base"
docs="$(commit tasks.md docs)"
matcher="$(commit electronic-patient-record-matcher-with-rust/src/lib.rs matcher)"
ui="$(commit electronic-patient-record-ui-with-svelte/src/app.ts ui)"
service="$(commit electronic-patient-record-service-with-rust/src/app.rs service)"
toolchain="$(commit rust-toolchain.toml toolchain)"
swift="$(commit electronic-patient-record-mobile-app-with-swift/Package.swift swift)"
kotlin="$(commit electronic-patient-record-mobile-app-with-kotlin/app/build.gradle.kts kotlin)"
lily="$(commit scripts/fetch-lily.sh lily)"
svc_changelog="$(commit electronic-patient-record-service-with-rust/CHANGELOG.md svc-changelog)"
sec_md="$(commit SECURITY.md sec-md)"
zero=0000000000000000000000000000000000000000

projects() { # stdin lines for the hook
  EPR_PRE_PUSH_DRY_RUN=1 sh .githooks/pre-push origin https://example.invalid/repo.git
}

check "documents only" "docs" "$(echo "refs/heads/main $docs refs/heads/main $base" | projects)"
check "service changelog alone is docs only" "docs" "$(echo "refs/heads/main $svc_changelog refs/heads/main $lily" | projects)"
check "SECURITY.md selects service, ui and docs" "service ui docs" "$(echo "refs/heads/main $sec_md refs/heads/main $svc_changelog" | projects)"
check "matcher" "matcher service docs" "$(echo "refs/heads/main $matcher refs/heads/main $docs" | projects)"
check "matcher and ui" "matcher service ui docs" "$(echo "refs/heads/main $ui refs/heads/main $docs" | projects)"
check "service" "service docs" "$(echo "refs/heads/main $service refs/heads/main $ui" | projects)"
check "the toolchain pin is both Rust projects'" "matcher service docs" \
  "$(echo "refs/heads/main $toolchain refs/heads/main $service" | projects)"
check "a new branch is compared with origin/main" "matcher service ui docs" \
  "$(echo "refs/heads/topic $toolchain refs/heads/topic $zero" | projects)"
check "the iOS app" "swift docs" "$(echo "refs/heads/main $swift refs/heads/main $toolchain" | projects)"
check "the Android app" "kotlin docs" "$(echo "refs/heads/main $kotlin refs/heads/main $swift" | projects)"
check "the Lily pin is both apps'" "swift kotlin docs" "$(echo "refs/heads/main $lily refs/heads/main $kotlin" | projects)"
check "a deleted branch checks nothing" "" "$(echo "(delete) $zero refs/heads/topic $service" | projects)"
check "nothing new checks nothing" "" "$(echo "refs/heads/main $service refs/heads/main $service" | projects)"
check "an unknown remote commit checks everything" "matcher service ui swift kotlin docs" \
  "$(echo "refs/heads/main $service refs/heads/main 1111111111111111111111111111111111111111" | projects)"
check "two refs at once" "matcher service docs" \
  "$(printf '%s\n' "refs/heads/a $matcher refs/heads/a $docs" "refs/heads/b $service refs/heads/b $ui" | projects)"

# A renamed file counts under both names (RV-64): git's rename detection would list only the new one.
git mv electronic-patient-record-ui-with-svelte/src/app.ts docs-app.md
git commit -q -m rename-out-of-ui
renamed="$(git rev-parse HEAD)"
check "a file moved out of the UI still checks the UI" "ui docs" "$(echo "refs/heads/main $renamed refs/heads/main $sec_md" | projects)"
git reset -q --hard "$sec_md"

# Mirror deduplication and delta execution tests (LC-23).
runs_log="$work/runs.log"
fake_runner="$work/fake_runner.sh"
cat >"$fake_runner" <<EOF
#!/bin/sh
printf '%s|%s\n' "\$1" "\${EPR_CI_ONLY:-}" >>"$runs_log"
[ "\${FAKE_FAIL:-0}" = "0" ]
EOF
chmod +x "$fake_runner"
stamp_file="$work/pre-push.stamp"

run_hook() { # remote_name remote_url base_sha local_sha [extra env]
  printf 'refs/heads/main %s refs/heads/main %s\n' "$4" "$3" |
    EPR_PRE_PUSH_RUNNER="sh $fake_runner" EPR_PRE_PUSH_STAMP="$stamp_file" \
    sh .githooks/pre-push "$1" "$2" >/dev/null 2>&1
}

# 1. Three consecutive pushes of the same commit (3 pushurls on origin): runner executes once.
: >"$runs_log"
rm -f "$stamp_file"
for url in https://github.invalid/r.git https://gitlab.invalid/r.git https://codefloe.invalid/r.git; do
  run_hook origin "$url" "$docs" "$matcher"
done
check "3-mirror push runs gates only once" "1" "$(wc -l <"$runs_log" | tr -d ' ')"
check "default mode is --smoke with matcher service docs" "--smoke|matcher service docs" "$(sed -n '1p' "$runs_log")"

# 2. A mirror at an older base commit requiring ui too runs only the missing delta (`ui`).
run_hook origin https://codefloe.invalid/r.git "$matcher" "$ui"
check "older-mirror push runs only missing delta" "2" "$(wc -l <"$runs_log" | tr -d ' ')"
check "delta run checks only ui" "--smoke|ui" "$(sed -n '2p' "$runs_log")"

# 3. Failed gate leaves no stamp and re-runs on the next push.
: >"$runs_log"
rm -f "$stamp_file"
rc=0
printf 'refs/heads/main %s refs/heads/main %s\n' "$matcher" "$docs" |
  FAKE_FAIL=1 EPR_PRE_PUSH_RUNNER="sh $fake_runner" EPR_PRE_PUSH_STAMP="$stamp_file" \
  sh .githooks/pre-push origin https://github.invalid/r.git >/dev/null 2>&1 || rc=$?
check "failed runner exits 1" "1" "$rc"
check "failed run writes no stamp" "no" "$([ -e "$stamp_file" ] && echo yes || echo no)"
: >"$runs_log"
run_hook origin https://github.invalid/r.git "$docs" "$matcher"
check "retry after failure runs again" "1" "$(wc -l <"$runs_log" | tr -d ' ')"

# 4. Dirtying the working tree invalidates the stamp.
echo "// change" >>README.md
run_hook origin https://gitlab.invalid/r.git "$docs" "$matcher"
check "dirty working tree invalidates stamp" "2" "$(wc -l <"$runs_log" | tr -d ' ')"
git checkout -- README.md

# 4b. Untracked file and EPR_CI_ALLOW_SKIP=1 invalidate the stamp.
echo "new" >untracked.txt
run_hook origin https://gitlab.invalid/r.git "$docs" "$matcher"
check "untracked file invalidates stamp" "3" "$(wc -l <"$runs_log" | tr -d ' ')"
echo "newer" >untracked.txt
run_hook origin https://gitlab.invalid/r.git "$docs" "$matcher"
check "untracked file edit invalidates stamp" "4" "$(wc -l <"$runs_log" | tr -d ' ')"
rm -f untracked.txt
(export EPR_CI_ALLOW_SKIP=1 && run_hook origin https://gitlab.invalid/r.git "$docs" "$matcher")
check "EPR_CI_ALLOW_SKIP=1 invalidates stamp" "5" "$(wc -l <"$runs_log" | tr -d ' ')"

# 5. Switching EPR_PRE_PUSH_MODE=fast invalidates a smoke stamp.
EPR_PRE_PUSH_MODE=fast run_hook origin https://github.invalid/r.git "$docs" "$matcher"
check "mode change invalidates stamp" "6" "$(wc -l <"$runs_log" | tr -d ' ')"
check "fast mode passes --fast" "--fast|matcher service docs" "$(sed -n '6p' "$runs_log")"

# 6. EPR_PRE_PUSH_MODE=off skips without running.
EPR_PRE_PUSH_MODE=off run_hook origin https://github.invalid/r.git "$docs" "$matcher"
check "EPR_PRE_PUSH_MODE=off skips runner" "6" "$(wc -l <"$runs_log" | tr -d ' ')"

cd "$root"
check "EPR_CI_ONLY narrows --list" "matcher-fmt matcher-clippy matcher-clippy-arithmetic matcher-test matcher-doc matcher-bench coverage-matcher" \
  "$(EPR_CI_ONLY=matcher sh scripts/ci-local.sh --list | paste -sd' ' -)"
check "EPR_CI_ONLY unset lists every project's gates" "matcher-fmt service-fmt ui-lint mobile-swift-test mobile-kotlin-test docs-links" \
  "$(sh scripts/ci-local.sh --list | grep -E '^(matcher-fmt|service-fmt|ui-lint|mobile-swift-test|mobile-kotlin-test|docs-links)$' | paste -sd' ' -)"
check "EPR_CI_ONLY narrows --list to the iOS app" "mobile-swift-test mobile-swift-build" \
  "$(EPR_CI_ONLY=swift sh scripts/ci-local.sh --list | paste -sd' ' -)"
check "EPR_CI_ONLY narrows --list to the Android app" "mobile-kotlin-test mobile-kotlin-build" \
  "$(EPR_CI_ONLY=kotlin sh scripts/ci-local.sh --list | paste -sd' ' -)"
status=0
EPR_CI_ONLY=bogus sh scripts/ci-local.sh --fast >/dev/null 2>&1 || status=$?
check "an unknown project is refused" "64" "$status"

if [ "$fails" -ne 0 ]; then
  echo "$fails check(s) failed" >&2
  exit 1
fi
echo "all pre-push checks passed"

#!/bin/sh
# One command for the gates (LC-2, LC-27). See spec/local-ci.md.
#
#   sh scripts/ci-local.sh --smoke           cheap-first local smoke checks; defers integration/DB/browser/containers to --fast/--full/CI
#   sh scripts/ci-local.sh --changed [base]  classify changed files via scripts/ci-changes.sh --local-projects (defaults to --smoke)
#   sh scripts/ci-local.sh --fast            fmt, clippy, docs, database-free tests, UI lint and check, doc checks
#   sh scripts/ci-local.sh --full            adds the database tests, UI browser tests, the FHIR validator, containers
#   sh scripts/ci-local.sh --list            the gates, without running them (combinable with --smoke, --fast, --changed)
#   sh scripts/ci-local.sh --verify <commit> check the signed record a --full run wrote for that commit (LC-6)
#
# Prints a table of gate, result and seconds, and keeps each gate's output in target/ci-local/<gate>.log.
# By default, --smoke stops on the first failing gate (--keep-going overrides), while --fast and --full run every
# gate even after a failure (--fail-fast overrides). Exit status: 0 all passed, 1 a gate failed, 2 a gate could not
# run, 3 the preflight (--full only, scripts/preflight.sh) found a problem.
# A gate that cannot run says SKIP and why, and that fails the run: nothing is skipped silently. EPR_CI_ALLOW_SKIP=1
# lets skips exit 0, and the table still shows them.
#
# It bypasses the kache compiler cache, which has served stale libraries and fails under load. Set
# EPR_CI_KEEP_CACHE=1 to keep it. The database gates use a scratch database made for the run and dropped after:
# on the server DB_URL names, if set, or in a throwaway Postgres 19 on a free port.
#
# EPR_CI_ONLY="matcher service ui swift kotlin docs" (any of the six, space-separated) runs only those projects' gates;
# the others show in the table as "off", so a narrowed run never reads as a whole one. The pre-push hook sets it (LC-5).
#
# This proves the gates passed on this machine. It is not the CI run, and it does not replace it: cargo deny,
# CodeQL, the secret scan, the coverage floor and the fresh clone stay on GitHub.
set -u

# Run from a git hook (pre-push), GIT_DIR and the like name this repository; a gate that makes a throwaway repository,
# or works in another one, would act on this one instead (on 2026-11-23 a test's `git init` set core.bare=true here).
unset $(git rev-parse --local-env-vars) 2>/dev/null || true

root="$(cd "$(dirname "$0")/.." && pwd)"
service="$root/electronic-patient-record-service-with-rust"
matcher="$root/electronic-patient-record-matcher-with-rust"
ui="$root/electronic-patient-record-ui-with-svelte"
logs="$root/target/ci-local"

usage() {
  echo "usage: sh scripts/ci-local.sh [--smoke | --fast | --full] [--changed [base]] [--list] [--fail-fast | --keep-going] | --verify <commit>" >&2
  exit 64
}

mode=""
list_only=no
changed=no
changed_base=""
fail_fast=""

while [ $# -gt 0 ]; do
  case "$1" in
    --smoke | --fast | --full)
      [ -z "$mode" ] || usage
      mode="$1"
      ;;
    --list)
      list_only=yes
      ;;
    --changed)
      changed=yes
      if [ $# -ge 2 ]; then
        case "$2" in
          -*) ;;
          *) shift; changed_base="$1" ;;
        esac
      fi
      ;;
    --fail-fast)
      fail_fast=yes
      ;;
    --keep-going)
      fail_fast=no
      ;;
    --verify)
      [ $# -eq 2 ] || { echo "usage: sh scripts/ci-local.sh --verify <commit>" >&2; exit 64; }
      cd "$root" && exec sh scripts/gate-record.sh verify "$2"
      ;;
    *)
      usage
      ;;
  esac
  shift
done

if [ -z "$mode" ]; then
  if [ "$changed" = yes ]; then
    mode="--smoke"
  elif [ "$list_only" = yes ]; then
    mode="--full"
  else
    usage
  fi
fi

if [ -z "$fail_fast" ]; then
  if [ "$mode" = "--smoke" ]; then
    fail_fast=yes
  else
    fail_fast=no
  fi
fi

if [ "${EPR_CI_KEEP_CACHE:-}" != "1" ]; then
  PATH="$(printf '%s' "$PATH" | tr ':' '\n' | grep -v 'kache/shims' | paste -sd: -)"
  export PATH
  # Unsetting this would restore build.rustc-wrapper from Cargo config.
  export RUSTC_WRAPPER=""
  unset CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER CC_KNOWN_WRAPPER_CUSTOM
  case "${CC:-}" in *kache*) unset CC ;; esac
  case "${CXX:-}" in *kache*) unset CXX ;; esac
  case "${HOST_CC:-}" in *kache*) unset HOST_CC ;; esac
  case "${HOST_CXX:-}" in *kache*) unset HOST_CXX ;; esac
fi

only="${EPR_CI_ONLY:-}"
script_docs=false
if [ "${EPR_SMOKE_SCRIPT_TESTS:-}" = "1" ]; then
  script_docs=true
fi

collect_worktree_changes() {
  {
    git -C "$root" diff --no-renames --name-only HEAD 2>/dev/null || true
    git -C "$root" diff --cached --no-renames --name-only 2>/dev/null || true
    git -C "$root" ls-files --others --exclude-standard 2>/dev/null || true
  } | awk 'NF && !seen[$0]++'
}

if [ "$changed" = yes ]; then
  changed_files=""
  changed_scope=""
  if [ -n "$changed_base" ]; then
    resolved_base="$changed_base"
    if [ "$changed_base" = "upstream" ]; then
      resolved_base="$(git -C "$root" rev-parse --verify '@{upstream}' 2>/dev/null || git -C "$root" merge-base HEAD origin/main 2>/dev/null || true)"
      [ -n "$resolved_base" ] || {
        echo "ci-local: --changed upstream: no @{upstream} or origin/main merge-base found" >&2
        exit 64
      }
      changed_scope="upstream..HEAD + working tree"
    else
      git -C "$root" cat-file -e "$resolved_base^{commit}" 2>/dev/null || {
        echo "ci-local: --changed: unknown base revision '$changed_base'" >&2
        exit 64
      }
      changed_scope="$changed_base..HEAD + working tree"
    fi
    changed_files="$({
      git -C "$root" diff --no-renames --name-only "$resolved_base" HEAD 2>/dev/null || true
      collect_worktree_changes
    } | awk 'NF && !seen[$0]++')"
  else
    wt="$(collect_worktree_changes)"
    if [ -n "$wt" ]; then
      changed_files="$wt"
      changed_scope="working tree"
    elif git -C "$root" rev-parse --verify HEAD~1 >/dev/null 2>&1; then
      changed_files="$(git -C "$root" diff --no-renames --name-only HEAD~1 HEAD | awk 'NF && !seen[$0]++')"
      changed_scope="HEAD~1..HEAD"
    else
      [ "$list_only" = yes ] || echo "ci-local: no parent commit (HEAD~1) and working tree is clean; nothing to run." >&2
      exit 0
    fi
  fi

  if [ -z "$changed_files" ]; then
    [ "$list_only" = yes ] || echo "ci-local: no changed files ($changed_scope); nothing to run locally." >&2
    exit 0
  fi

  if [ -z "$only" ]; then
    only="$(printf '%s\n' "$changed_files" | sh "$root/scripts/ci-changes.sh" --local-projects)"
  fi
  if [ "$script_docs" = false ]; then
    script_docs="$(printf '%s\n' "$changed_files" | sh "$root/scripts/ci-changes.sh" --needs-script-docs)"
  fi
  if [ -z "$only" ]; then
    [ "$list_only" = yes ] || echo "ci-local: no local projects affected ($changed_scope); nothing to run." >&2
    exit 0
  fi
  [ "$list_only" = yes ] || printf 'ci-local (%s, changed in %s): projects: %s\n' "$mode" "$changed_scope" "$only" >&2
fi

for project in $only; do
  case "$project" in
    matcher | service | ui | swift | kotlin | docs) ;;
    *)
      echo "EPR_CI_ONLY: unknown project '$project' (use matcher, service, ui, swift, kotlin, docs)" >&2
      exit 64
      ;;
  esac
done

project_of() { # gate name -> the project it checks
  case "$1" in
    matcher-* | coverage-matcher) echo matcher ;;
    service-* | scratch-* | fhir-* | container-api | coverage-service | rust-msrv) echo service ;;
    ui-* | container-ui) echo ui ;;
    mobile-swift-*) echo swift ;;
    mobile-kotlin-*) echo kotlin ;;
    *) echo docs ;;
  esac
}

selected() { # gate name
  [ -z "$only" ] && return 0
  case " $only " in *" $(project_of "$1") "*) return 0 ;; esac
  return 1
}

rows=""
failed=0
skipped=0
skipped_names=""
off=0

record() { # name, result, seconds, note
  rows="$rows$(printf '%-24s %-5s %6s  %s' "$1" "$2" "$3" "$4")
"
  [ "$list_only" = yes ] || printf '%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" >>"$logs/results.tsv"
}

gate() { # name, directory, command
  if [ "$list_only" = yes ]; then
    selected "$1" && printf '%s\n' "$1"
    return
  fi
  if [ "$fail_fast" = yes ] && [ "$failed" -gt 0 ]; then
    return
  fi
  if ! selected "$1"; then
    off=$((off + 1))
    record "$1" off - "not in EPR_CI_ONLY"
    return
  fi
  printf '%s ... ' "$1" >&2
  start=$(date +%s)
  status=0
  (cd "$2" && sh -c "$3") >"$logs/$1.log" 2>&1 || status=$?
  note=""
  if [ "$status" -eq 0 ]; then
    result=pass
  elif [ "$status" -eq 77 ] && note="$(grep -m 1 '^SKIP: ' "$logs/$1.log")"; then
    # The gate says part of it could not run here (AD-64). Both the status and the line, or it is a failure.
    result=SKIP
    note="${note#SKIP: }"
    skipped=$((skipped + 1))
    skipped_names="$skipped_names $1"
  else
    result=FAIL
    note=""
    failed=$((failed + 1))
  fi
  seconds=$(($(date +%s) - start))
  printf '%s (%ss)\n' "$result" "$seconds" >&2
  record "$1" "$result" "$seconds" "$note"
}

gate_script() { # name: the gate's one definition, scripts/gates/<name>.sh, also run by ci.yml (LC-3)
  gate "$1" "$root" "sh scripts/gates/$1.sh"
}

skip() { # name, why
  if [ "$list_only" = yes ]; then
    selected "$1" && printf '%s\n' "$1"
    return
  fi
  if [ "$fail_fast" = yes ] && [ "$failed" -gt 0 ]; then
    return
  fi
  if ! selected "$1"; then
    off=$((off + 1))
    record "$1" off - "not in EPR_CI_ONLY"
    return
  fi
  printf '%s ... SKIP: %s\n' "$1" "$2" >&2
  skipped=$((skipped + 1))
  skipped_names="$skipped_names $1"
  record "$1" SKIP - "$2"
}

[ "$list_only" = yes ] || { mkdir -p "$logs" && : >"$logs/results.tsv"; }
# A --full run on a clean tree writes a signed record of its gates (LC-6): HEAD now, and whether tracked files match it.
start_head="$(git -C "$root" rev-parse HEAD 2>/dev/null || true)"
start_clean="$([ -z "$(git -C "$root" status --porcelain --untracked-files=no 2>/dev/null)" ] && echo yes || echo no)"

# The traps that have failed a full run here, checked before any gate (LC-12): ports, the validator jar, the Podman
# VM's clock, memory and disk. Exit 3 names each problem and its fix.
if [ "$list_only" = no ] && [ "$mode" = "--full" ] && [ "${EPR_CI_SKIP_PREFLIGHT:-}" != "1" ]; then
  sh "$root/scripts/preflight.sh" || exit 3
fi

# The mobile apps (spec/mobile-apps, MP-4): tests here, builds in --full. Each needs its platform's tools, so a machine
# without them says SKIP and why. The iOS app needs Xcode (macOS); the Android app a JDK and the Android SDK.
have_xcode() { command -v xcodebuild >/dev/null 2>&1 && xcodebuild -version >/dev/null 2>&1; }
have_java() {
  if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ] && "$JAVA_HOME/bin/java" -version >/dev/null 2>&1; then
    return 0
  fi
  command -v java >/dev/null 2>&1 && java -version >/dev/null 2>&1
}
have_android_java() {
  have_java && return 0
  for jdk in /opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home /opt/homebrew/opt/openjdk /usr/local/opt/openjdk "/Applications/Android Studio.app/Contents/jbr/Contents/Home"; do
    if [ -x "$jdk/bin/java" ] && "$jdk/bin/java" -version >/dev/null 2>&1; then
      return 0
    fi
  done
  return 1
}
have_android() {
  have_android_java || return 1
  [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME" ] && return 0
  [ -d "$HOME/Library/Android/sdk" ] || [ -d "$HOME/Android/Sdk" ]
}

if [ "$mode" = "--smoke" ]; then
  # Stage 1: zero-build formatting, checked-arithmetic grep, UI lint, and fast repository doc checks.
  gate_script matcher-fmt
  gate_script service-fmt
  gate_script service-checked-arithmetic
  gate_script ui-lint
  gate_script docs-links
  gate_script docs-status
  gate_script docs-llms
  gate_script docs-schema-map
  gate docs-hazard-log "$root" "python3 scripts/check-hazard-log.py --report ."
  gate docs-private-identifiers "$root" "python3 scripts/check-private-identifiers.py --all"
  gate_script docs-locale-sitemaps
  gate docs-gates "$root" "python3 scripts/check-gates.py"
  gate_script docs-claims
  if [ "$script_docs" = true ]; then
    gate_script docs-hooks
    gate_script docs-preflight
    gate_script docs-ci-changes
    gate_script docs-ci-ok
    gate_script docs-release
    gate_script docs-gate-record
    gate_script docs-load-harness
  fi

  # Stage 2: single-pass production compile/lint/type-check.
  gate_script matcher-clippy-arithmetic
  gate_script service-clippy-arithmetic
  gate_script ui-check

  # Stage 3: fast unit/smoke tests (deferring integration binaries, exhaustive property grids, rustdoc, DB/browser/containers).
  gate matcher-test-smoke "$matcher" '
    if command -v cargo-nextest >/dev/null 2>&1; then
      cargo nextest run --workspace --locked -E "not (test(compare_is_symmetric_over_a_grid) | test(no_pair_without_a_shared_verified_identifier_is_linked_automatically) | test(/^properties::compare_/) | test(/^properties::comparing_/) | test(/^properties::removing_/))"
    else
      cargo test --workspace --locked -- --skip compare_is_symmetric_over_a_grid --skip no_pair_without_a_shared_verified_identifier_is_linked_automatically --skip properties::compare_ --skip properties::comparing_ --skip properties::removing_
    fi
  '
  gate service-test-smoke "$service" '
    if command -v cargo-nextest >/dev/null 2>&1; then
      cargo nextest run --workspace --lib --locked
    else
      cargo test --workspace --lib --locked
    fi
  '
  gate_script ui-unit
  if [ "$list_only" = yes ] || have_xcode; then
    gate_script mobile-swift-test
  else
    skip mobile-swift-test "Xcode is not installed (the iOS app builds on macOS only)"
  fi
  if [ "$list_only" = yes ] || have_android; then
    gate_script mobile-kotlin-test
  else
    skip mobile-kotlin-test "no java on PATH, or no Android SDK (set ANDROID_HOME)"
  fi
else
  gate_script matcher-fmt
  gate_script matcher-clippy
  gate_script matcher-clippy-arithmetic
  gate_script matcher-test
  gate_script matcher-doc
  gate_script service-fmt
  gate_script service-clippy
  gate_script service-checked-arithmetic
  gate_script service-clippy-arithmetic
  gate_script service-test
  gate_script service-doc
  gate_script ui-lint
  gate_script ui-check
  gate_script ui-check-tests
  gate_script ui-unit

  if [ "$list_only" = yes ] || have_xcode; then
    gate_script mobile-swift-test
  else
    skip mobile-swift-test "Xcode is not installed (the iOS app builds on macOS only)"
  fi
  if [ "$list_only" = yes ] || have_android; then
    gate_script mobile-kotlin-test
  else
    skip mobile-kotlin-test "no java on PATH, or no Android SDK (set ANDROID_HOME)"
  fi
  gate_script docs-links
  gate_script docs-status
  gate_script docs-llms
  gate_script docs-schema-map
  gate_script docs-hazard-log
  gate_script docs-hooks
  gate_script docs-private-identifiers
  gate_script docs-locale-sitemaps
  gate_script docs-preflight
  gate_script docs-ci-changes
  gate_script docs-ci-ok
  gate_script docs-release
  gate_script docs-backup-drill
  gate_script docs-gate-record
  gate_script docs-gates
  gate_script docs-load-harness
  gate_script docs-containers
  gate_script docs-claims
  if [ "$list_only" = yes ] || podman info >/dev/null 2>&1; then
    gate_script docs-alert-rules
  else
    skip docs-alert-rules "podman is not answering"
  fi

  # The database gates run against a scratch database made for this run and dropped after it (LC-4).
  . "$root/scripts/scratch-db.sh"

  if [ "$mode" != "--fast" ]; then
    trap clean_up EXIT
    trap 'clean_up; exit 130' INT TERM
    ready=yes
    if [ "$list_only" = no ] && [ "$mode" = "--full" ]; then
      : >"$logs/postgres.log"
      scratch_server && create_scratch || ready=no
    fi
    if [ "$ready" = yes ]; then
      gate service-migrate "$service" 'cargo run --locked --quiet -- db migrate'
      gate_script service-database
    else
      skip service-migrate "$why"
      skip service-database "$why"
    fi
    clean_up

    if [ "$list_only" = yes ] || find_postgres || command -v psql >/dev/null 2>&1; then
      gate_script scratch-db-test
    else
      skip scratch-db-test "no Postgres tools found"
    fi

    # The unsafe case pack (SM-4): what must not happen, tried against the service on a scratch database.
    if [ "$list_only" = yes ] || find_postgres || command -v psql >/dev/null 2>&1; then
      gate_script service-unsafe-cases
    else
      skip service-unsafe-cases "no Postgres tools found"
    fi

    # The service to a PostgreSQL 19 that allows only the hybrid key exchange (HO-4, PQ-11): a throwaway container.
    if [ "$list_only" = yes ] || { podman info >/dev/null 2>&1 && command -v openssl >/dev/null 2>&1; }; then
      gate_script service-pq-tls-db
    else
      skip service-pq-tls-db "podman is not answering, or no openssl"
    fi

    # Performance (spec/performance-testing.md): every load scenario briefly on a scratch database, and every
    # benchmark once. They check that it works and nothing fails; they measure nothing worth keeping.
    if [ "$list_only" = yes ] || find_postgres || command -v psql >/dev/null 2>&1; then
      gate_script service-load-smoke
    else
      skip service-load-smoke "no Postgres tools found"
    fi
    gate_script matcher-bench
    gate_script service-bench
    # What a newcomer does (NA-3): the try-it stack, its sign-in browser tests and the tutorials. Ports 1241, 4310,
    # 5599 and 8081; a try-it stack already up is left alone and the gate skipped.
    if [ "$list_only" = yes ] || { podman info >/dev/null 2>&1 && [ ! -e "$root/.try-it" ]; }; then
      gate_script try-it
    else
      skip try-it "podman is not answering, or a try-it stack is already up"
    fi
    # Each crate on the oldest Rust it claims (QA-8): another toolchain's build, so --full only.
    if [ "$list_only" = yes ] || command -v rustup >/dev/null 2>&1; then
      gate_script rust-msrv
    else
      skip rust-msrv "rustup is not installed"
    fi

    if [ "$list_only" = yes ] || have_xcode; then
      gate_script mobile-swift-build
    else
      skip mobile-swift-build "Xcode is not installed (the iOS app builds on macOS only)"
    fi
    if [ "$list_only" = yes ] || have_android; then
      gate_script mobile-kotlin-build
    else
      skip mobile-kotlin-build "no java on PATH, or no Android SDK (set ANDROID_HOME)"
    fi

    if [ "$list_only" = yes ] || [ -d "$ui/node_modules/.bin" ]; then
      gate ui-browser "$root" "PW_PORT=${PW_PORT:-4183} sh scripts/gates/ui-browser.sh"
    else
      skip ui-browser "run pnpm install first"
    fi

    if [ "$list_only" = yes ] || command -v cargo-llvm-cov >/dev/null 2>&1; then
      gate_script coverage-matcher
      gate_script coverage-service
    else
      skip coverage-matcher "cargo-llvm-cov is not installed (cargo install cargo-llvm-cov --locked)"
      skip coverage-service "cargo-llvm-cov is not installed (cargo install cargo-llvm-cov --locked)"
    fi

    if [ "$list_only" = yes ] || have_java; then
      gate_script fhir-validator
    else
      skip fhir-validator "no working java runtime on PATH"
    fi

    if [ "$list_only" = yes ] || podman info >/dev/null 2>&1; then
      gate_script container-api
      gate_script container-ui
    else
      skip container-api "podman is not answering"
      skip container-ui "podman is not answering"
    fi
  fi
fi

[ "$list_only" = no ] || exit 0

if [ "$mode" = "--full" ]; then
  if [ "$start_clean" != yes ]; then
    printf '\nNo gate record: tracked files differed from HEAD when the run started.\n'
  elif [ "$(git -C "$root" rev-parse HEAD)" != "$start_head" ]; then
    printf '\nNo gate record: HEAD moved during the run.\n'
  else
    printf '\n'
    (cd "$root" && sh scripts/gate-record.sh write "$logs/results.tsv") || true
  fi
fi

printf '\n%-24s %-5s %6s  %s\n' gate result secs note
printf '%s' "$rows"
if [ "$failed" -gt 0 ]; then
  printf '\n%s failed, %s could not run. Logs: target/ci-local/\n' "$failed" "$skipped"
  exit 1
fi
if [ "$skipped" -gt 0 ] && [ "${EPR_CI_ALLOW_SKIP:-}" != "1" ]; then
  printf '\n%s could not run (%s), so this is not a full pass.\n' "$skipped" "${skipped_names# }"
  exit 2
fi
deferred=""
[ "$mode" != "--smoke" ] ||
  deferred=" Integration binaries, exhaustive property grids, rustdoc, DB/browser/container suites and Podman/Postgres script drills are deferred to --fast / --full / GitHub CI."
others=""
[ "$off" -eq 0 ] || others="; $off were off (EPR_CI_ONLY=\"$only\")"
# A skip that is allowed exits 0, and is still not a pass: the closing line names what did not run (RV-67).
if [ "$skipped" -gt 0 ]; then
  if printf '%s' "$rows" | awk '$2 == "pass" { found = 1 } END { exit !found }'; then
    ran="The gates that ran passed on this machine"
  else
    ran="No gate ran on this machine"
  fi
  printf '\n%s%s; %s skipped (EPR_CI_ALLOW_SKIP=1) and did not run: %s. This is not a full pass.%s\n' \
    "$ran" "$others" "$skipped" "${skipped_names# }" "$deferred"
  exit 0
fi
if [ "$mode" = "--smoke" ]; then
  printf '\nSmoke gates passed on this machine%s.%s\n' "$others" "$deferred"
  exit 0
fi
if [ "$off" -gt 0 ]; then
  printf '\nThe gates run passed on this machine%s. CI is still the independent check.\n' "$others"
  exit 0
fi
printf '\nAll gates passed on this machine. CI is still the independent check.\n'

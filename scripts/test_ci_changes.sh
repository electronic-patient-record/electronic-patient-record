#!/bin/sh
# Checks for scripts/ci-changes.sh (LC-7, LC-22, LC-27).
#
# 1. Fixed cases: documents skip the build jobs, each project's files run its jobs, an unknown file runs everything,
#    and --local-projects maps changed paths locally.
# 2. A census of what the tests read: every file outside a project's own directory that its tests or source name
#    (a "../path" literal, or a join("dir/...") from the repository root) must run that project's jobs when it
#    changes (and `service=true` when the reading test file has `#[ignore` DB/FHIR tests). A new test that reads a
#    document fails here until ci-changes.sh lists the document.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
fails=0

classify() { printf '%s\n' "$@" | sh scripts/ci-changes.sh | paste -sd' ' -; }
local_projects() { printf '%s\n' "$@" | sh scripts/ci-changes.sh --local-projects; }
needs_script_docs() { printf '%s\n' "$@" | sh scripts/ci-changes.sh --needs-script-docs; }

check() { # what, expected, paths...
  what="$1"
  expected="$2"
  shift 2
  got="$(classify "$@")"
  if [ "$got" = "$expected" ]; then
    echo "ok: $what"
  else
    echo "FAIL: $what: expected '$expected', got '$got'" >&2
    fails=$((fails + 1))
  fi
}

check_local() { # what, expected, paths...
  what="$1"
  expected="$2"
  shift 2
  got="$(local_projects "$@")"
  if [ "$got" = "$expected" ]; then
    echo "ok: local: $what"
  else
    echo "FAIL: local: $what: expected '$expected', got '$got'" >&2
    fails=$((fails + 1))
  fi
}

check "nothing changed" "rust=false service=false ui=false swift=false kotlin=false"
check "documents only" "rust=false service=false ui=false swift=false kotlin=false" tasks.md plan.md spec/16-open-questions.md governance/hazard-log/x.md \
  locales/en-us/communications/github-discussions/general.txt llms.txt
check "the hazard log alone" "rust=false service=false ui=false swift=false kotlin=false" governance/clinical-safety/hazard-log.csv
check "matcher source builds the service" "rust=true service=true ui=false swift=false kotlin=false" electronic-patient-record-matcher-with-rust/src/lib.rs
check "the matcher's lock file" "rust=true service=false ui=false swift=false kotlin=false" electronic-patient-record-matcher-with-rust/Cargo.lock
check "the first tutorial, read by the matcher's tests" "rust=true service=false ui=false swift=false kotlin=false" \
  docs/tutorials/01-match-two-records/any
check "the matcher and the service together" "rust=true service=true ui=false swift=false kotlin=false" \
  electronic-patient-record-service-with-rust/Cargo.lock electronic-patient-record-matcher-with-rust/src/lib.rs
check "a service document" "rust=true service=true ui=false swift=false kotlin=false" electronic-patient-record-service-with-rust/spec/index.md
check "the UI's tests" "rust=false service=false ui=true swift=false kotlin=false" electronic-patient-record-ui-with-svelte/tests/e2e/smoke.spec.ts
check "the UI's source (read by the service's censuses, skips DB/FHIR)" "rust=true service=false ui=true swift=false kotlin=false" \
  electronic-patient-record-ui-with-svelte/src/lib/strings.ts
check "service files read by UI tests (relative_history, problem, openapi)" "rust=true service=true ui=true swift=false kotlin=false" \
  electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/relative_history.rs \
  electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/problem.rs \
  electronic-patient-record-service-with-rust/openapi.json
check "the workflow itself" "rust=true service=true ui=true swift=true kotlin=true" .github/workflows/ci.yml
check "a script" "rust=true service=true ui=true swift=true kotlin=true" scripts/ci-local.sh
check "chart requests drive the browser and load harness" "rust=true service=true ui=true swift=false kotlin=false" scripts/load/chart.json
check "load harness runs service jobs without mobile" "rust=true service=true ui=false swift=false kotlin=false" scripts/load/scenarios.mjs
check "container recipes and compose run service and UI without mobile" "rust=true service=true ui=true swift=false kotlin=false" \
  containers/postgres/Containerfile compose.yaml .containerignore
check "alert rules run rust API census without DB/FHIR/container" "rust=true service=false ui=false swift=false kotlin=false" operations/monitoring/alerts.yml
check "an unknown file" "rust=true service=true ui=true swift=true kotlin=true" something-new.yaml
check "a document among code (service)" "rust=true service=true ui=false swift=false kotlin=false" README.md electronic-patient-record-service-with-rust/src/app.rs
check "a document among code (matcher)" "rust=true service=true ui=false swift=false kotlin=false" README.md electronic-patient-record-matcher-with-rust/src/lib.rs
check "the iOS app" "rust=false service=false ui=false swift=true kotlin=false" electronic-patient-record-mobile-app-with-swift/Sources/EPRCore/Banner.swift
check "the Android app" "rust=false service=false ui=false swift=false kotlin=true" electronic-patient-record-mobile-app-with-kotlin/app/build.gradle.kts
check "an iOS gate" "rust=false service=false ui=false swift=true kotlin=false" scripts/gates/mobile-swift-test.sh
check "an Android gate" "rust=false service=false ui=false swift=false kotlin=true" scripts/gates/mobile-kotlin-build.sh
check "the Lily pin is both apps'" "rust=false service=false ui=false swift=true kotlin=true" scripts/fetch-lily.sh
check "the banner cases shared by the web UI and both apps" "rust=false service=false ui=true swift=true kotlin=true" spec/mobile-apps/fixtures/national-numbers.json
check "a handoff commit (31ea7cf04): changelogs, a generator and its output" "rust=false service=false ui=false swift=false kotlin=false" \
  CHANGELOG.md electronic-patient-record-service-with-rust/CHANGELOG.md scripts/generate-status.sh spec/14-implementation-status.md tasks.md
check "a project's changelog" "rust=false service=false ui=false swift=false kotlin=false" electronic-patient-record-ui-with-svelte/CHANGELOG.md \
  electronic-patient-record-mobile-app-with-swift/CHANGELOG.md
check "a generator and a docs gate" "rust=false service=false ui=false swift=false kotlin=false" scripts/generate-llms.py scripts/generate-status.sh \
  scripts/gates/docs-links.sh
check "a gate that is not a docs gate still runs everything" "rust=true service=true ui=true swift=true kotlin=true" scripts/gates/service-test.sh
check "editor settings are read by no build" "rust=false service=false ui=false swift=false kotlin=false" .vscode/launch.json .run/Service.run.xml
check "the editor config is read by Prettier" "rust=false service=false ui=true swift=false kotlin=false" .editorconfig
check "the mobile contract is a document" "rust=false service=false ui=false swift=false kotlin=false" spec/mobile-apps/index.md

check_local "nothing changed" ""
check_local "documents only" "docs" tasks.md spec/local-ci.md
check_local "per-project changelog is docs only" "docs" electronic-patient-record-service-with-rust/CHANGELOG.md
check_local "matcher code" "matcher service" electronic-patient-record-matcher-with-rust/src/lib.rs
check_local "matcher doc" "matcher docs" electronic-patient-record-matcher-with-rust/README.md
check_local "UI source defers Rust census locally" "ui" electronic-patient-record-ui-with-svelte/src/lib/strings.ts
check_local "chart requests drive the browser and load harness" "service ui docs" scripts/load/chart.json
check_local "service code" "service" electronic-patient-record-service-with-rust/src/app.rs
check_local "SECURITY.md runs service, ui and docs" "service ui docs" SECURITY.md
check_local "rust-toolchain.toml runs matcher and service" "matcher service" rust-toolchain.toml
check_local "mobile banner fixture runs ui, swift, kotlin and docs" "ui swift kotlin docs" spec/mobile-apps/fixtures/national-numbers.json
check_local "unknown file runs all projects" "matcher service ui swift kotlin docs" .github/workflows/ci.yml

if [ "$(needs_script_docs scripts/generate-status.sh)" = "true" ] && [ "$(needs_script_docs tasks.md)" = "false" ]; then
  echo "ok: --needs-script-docs separates script harnesses from prose"
else
  echo "FAIL: --needs-script-docs" >&2
  fails=$((fails + 1))
fi
bad_rc=0
sh scripts/ci-changes.sh --bogus </dev/null >/dev/null 2>&1 || bad_rc=$?
if [ "$bad_rc" -eq 64 ]; then
  echo "ok: unknown flag exits 64"
else
  echo "FAIL: unknown flag exited $bad_rc, expected 64" >&2
  fails=$((fails + 1))
fi

# The matcher is a path dependency (RV-24). Both the manifest and source feed the service image.
matcher=electronic-patient-record-matcher-with-rust
service=electronic-patient-record-service-with-rust
for input in Cargo.toml src/engine.rs; do
  check "the service builds matcher $input" "rust=true service=true ui=false swift=false kotlin=false" "$matcher/$input"
  check_local "the service builds matcher $input" "matcher service" "$matcher/$input"
done
grep -Fq "path = \"../$matcher\"" "$service/Cargo.toml" || { echo "FAIL: service must build the local matcher" >&2; fails=$((fails + 1)); }
for input in Cargo.toml src; do
  grep -Fq "COPY $matcher/$input " "$service/Containerfile" || { echo "FAIL: service image lacks matcher $input" >&2; fails=$((fails + 1)); }
done

# The census: (flag, path read) for every read outside the project's directory.
# If a service test file holds #[ignore] (DB/FHIR tests), require `service` too, not only `rust`.
reads="$(python3 - <<'EOF'
import os, re
root = os.getcwd()
projects = {
    "electronic-patient-record-matcher-with-rust": "rust",
    "electronic-patient-record-service-with-rust": "rust",
    "electronic-patient-record-ui-with-svelte": "ui",
}
up = re.compile(r'"\.\./([^"]+)"')
joined = re.compile(r'join\(\s*"([^"]+)"\s*\)')
found = set()
for project, flag in projects.items():
    for base in ("src", "tests"):
        top = os.path.join(root, project, base)
        for dirpath, _, files in os.walk(top):
            for name in files:
                if not name.endswith((".rs", ".ts")):
                    continue
                text = open(os.path.join(dirpath, name), encoding="utf-8").read()
                flags = [flag]
                if project == "electronic-patient-record-service-with-rust" and "#[ignore" in text:
                    flags.append("service")
                for path in up.findall(text):
                    if not path.startswith("../") and os.path.exists(os.path.join(root, path)):
                        for f in flags:
                            found.add((f, path))
                for path in joined.findall(text):
                    first = path.split("/")[0]
                    if (first and os.path.exists(os.path.join(root, first))
                            and not os.path.exists(os.path.join(root, project, first))
                            and os.path.exists(os.path.join(root, path))):
                        for f in flags:
                            found.add((f, path))
for flag, path in sorted(found):
    if os.path.isdir(os.path.join(root, path)):
        path = path.rstrip("/") + "/any"
    print(flag, path)
EOF
)"
count=0
while read -r flag path; do
  [ -n "$flag" ] || continue
  count=$((count + 1))
  case " $(classify "$path") " in
    *" $flag=true "*) ;;
    *)
      echo "FAIL: $path is read by the $flag tests, and a change to it would not run them (list it in scripts/ci-changes.sh)" >&2
      fails=$((fails + 1))
      ;;
  esac
done <<EOF
$reads
EOF
if [ "$count" -lt 5 ]; then
  echo "FAIL: the census found only $count reads outside a project; the scan is broken" >&2
  fails=$((fails + 1))
else
  echo "ok: $count files read across projects each run the projects that read them"
fi

# Every list of changed paths that chooses jobs or gates has both names of a renamed file (RV-64): git's rename
# detection would list only the new one, and the old path's jobs would be skipped.
renames="$(grep -nE 'git( -C [^ ]+)? diff [^|)]*--name-only' .github/workflows/*.yml .githooks/pre-commit .githooks/pre-push \
  scripts/ci-local.sh || true)"
listed="$(printf '%s\n' "$renames" | grep -c -- 'diff ' || true)"
missing="$(printf '%s\n' "$renames" | grep -v -- '--no-renames' || true)"
if [ "$listed" -lt 7 ]; then
  echo "FAIL: only $listed lists of changed paths found; the scan is broken" >&2
  fails=$((fails + 1))
elif [ -n "$missing" ]; then
  printf 'FAIL: a list of changed paths without --no-renames:\n%s\n' "$missing" >&2
  fails=$((fails + 1))
else
  echo "ok: all $listed lists of changed paths name both sides of a rename"
fi

if [ "$fails" -ne 0 ]; then
  echo "$fails check(s) failed" >&2
  exit 1
fi
echo "all ci-changes checks passed"

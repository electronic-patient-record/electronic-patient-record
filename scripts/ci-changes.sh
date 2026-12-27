#!/bin/sh
# Which CI jobs or local projects a set of changed files needs (LC-7, LC-22, LC-27). Reads paths, one per line, on stdin.
#
# Default (no flag): prints GitHub Actions outputs:
#   rust=true|false     the matcher, the service and everything that builds or tests them
#   service=true|false  the service's binary: its database tests, what it writes in FHIR, and the images. Never true when
#                       rust is false. Includes the matcher manifest and source built by the service (RV-24).
#   ui=true|false       the clinician UI
#   swift=true|false    the iOS app (MP-4)
#   kotlin=true|false   the Android app (MP-4)
#
# With --local-projects: prints space-separated local ci-local.sh project names (`matcher service ui swift kotlin docs`)
# for the changed files, deferring cross-project census checks (e.g. UI -> Rust censuses) to GitHub CI.
# With --needs-script-docs: prints `true` or `false` (whether script/workflow/monitoring/tutorial tests were touched).
#
# A path it does not know sets everything, so a new kind of file runs everything until it is listed here. Documents set
# neither in CI, except the ones a project's tests read: those set that project. `scripts/test_ci_changes.sh` scans
# the tests for files they read outside their own directory and fails if one would set nothing, so this list cannot
# fall behind a new census test. The docs, secret-scan, toolchain and hazard-log jobs run on every push regardless,
# and the nightly run (`schedule` in ci.yml) runs everything.
set -eu
mode="ci"
case "${1:-}" in
  "") ;;
  --local-projects) mode="local" ;;
  --needs-script-docs) mode="script-docs" ;;
  *)
    echo "usage: sh scripts/ci-changes.sh [--local-projects | --needs-script-docs]" >&2
    exit 64
    ;;
esac

rust=false
service=false
ui=false
swift=false
kotlin=false

l_matcher=false
l_service=false
l_ui=false
l_swift=false
l_kotlin=false
l_docs=false
l_script_docs=false

while IFS= read -r path; do
  [ -n "$path" ] || continue
  case "$path" in
    # Known inputs of the docs job only (LC-20): a project's changelog, the generators of the generated documents and
    # the docs gates. Named here, above the project directories and the catch-all, so a handoff commit does not
    # compile every project. The docs job runs on every push. A test that came to read one of these would fail
    # scripts/test_ci_changes.sh until it is moved to a rule of its own.
    electronic-patient-record-*/CHANGELOG.md)
      l_docs=true ;;
    scripts/generate-*.sh | scripts/generate-*.py | scripts/gates/docs-*)
      l_docs=true
      l_script_docs=true ;;
    # Container recipes, compose files, and build-context ignore rules: service, UI, and docs (not mobile).
    containers/* | compose.yaml | compose.dev.yaml | .containerignore)
      rust=true
      service=true
      ui=true
      l_service=true
      l_ui=true
      l_docs=true
      l_script_docs=true ;;
    # Load harness (spec/performance-testing.md) and unsafe case pack (SM-4): service jobs in CI, no mobile runners.
    scripts/load/* | scripts/unsafe-cases/*)
      if [ "$path" = scripts/load/chart.json ]; then
        ui=true
        l_ui=true
      fi
      rust=true
      service=true
      l_service=true
      l_docs=true
      l_script_docs=true ;;
    # Toolchain pin covers both Rust crates locally and all Rust jobs in CI.
    rust-toolchain.toml)
      rust=true
      service=true
      l_matcher=true
      l_service=true ;;
    # Read by the service's tests, or built into the service.
    governance/personal-data-inventory.csv | governance/crypto-inventory.csv)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    packs/* | ci/* | Cargo.lock)
      rust=true
      service=true
      l_service=true ;;
    # Read by the service's tests (standards::tests keeps the table of standard versions equal to src/standards.rs; data_rules_census; features).
    spec/interoperability/index.md | spec/data-quality/rules.csv | spec/features/*.feature)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    # Read by the service's alert census (tests/alert_rules.rs: every alert has a runbook section) and docs-alert-rules.
    operations/monitoring/*)
      rust=true
      l_service=true
      l_docs=true
      l_script_docs=true ;;
    # Read by the service's licence census (tests/licence_files.rs).
    LICENSE.md | LICENSES/*)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    # Read by the service's documentation census and the UI's security.txt test.
    SECURITY.md)
      rust=true
      service=true
      ui=true
      l_service=true
      l_ui=true
      l_docs=true ;;
    # Read by the UI's security.txt test (its review date).
    docs/security/policy.md)
      ui=true
      l_ui=true
      l_docs=true ;;
    # Read by the UI's tests.
    governance/production-readiness.md | governance/translation-review.md | operations/keycloak/*)
      ui=true
      l_ui=true
      l_docs=true ;;
    # Read by the UI's tests (adjustments, decision-ability, relative-history, problem-list, summary, shape).
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/adjustments.rs | \
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/decision_ability.rs | \
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/relative_history.rs | \
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/problem.rs | \
    electronic-patient-record-service-with-rust/src/routes.rs | \
    electronic-patient-record-service-with-rust/openapi.json)
      rust=true
      service=true
      ui=true
      l_service=true
      l_ui=true ;;
    # The service and its image consume the local matcher (RV-24). Its own tests and lockfile remain separate.
    electronic-patient-record-matcher-with-rust/Cargo.toml | electronic-patient-record-matcher-with-rust/src/*)
      rust=true
      service=true
      l_matcher=true
      l_service=true ;;
    electronic-patient-record-matcher-with-rust/*.md | electronic-patient-record-matcher-with-rust/*/*.md)
      rust=true
      l_matcher=true
      l_docs=true ;;
    electronic-patient-record-matcher-with-rust/*)
      rust=true
      l_matcher=true ;;
    # Read by the matcher's tests (tests/main/tutorial.rs holds the first tutorial's files to what the page says).
    docs/tutorials/01-match-two-records/*)
      rust=true
      l_matcher=true
      l_docs=true
      l_script_docs=true ;;
    electronic-patient-record-service-with-rust/*.md | electronic-patient-record-service-with-rust/*/*.md)
      rust=true
      service=true
      l_service=true
      l_docs=true ;;
    electronic-patient-record-service-with-rust/*)
      rust=true
      service=true
      l_service=true ;;
    # The service's census tests read the UI's source (risk_field_census, grief_census), so CI runs api + ui + container
    # (skipping api-db and fhir-validator); locally run ui and defer the Rust censuses to CI.
    electronic-patient-record-ui-with-svelte/src/*)
      ui=true
      rust=true
      l_ui=true ;;
    electronic-patient-record-ui-with-svelte/*.md | electronic-patient-record-ui-with-svelte/*/*.md)
      ui=true
      l_ui=true
      l_docs=true ;;
    electronic-patient-record-ui-with-svelte/*)
      ui=true
      l_ui=true ;;
    # The mobile apps (spec/mobile-apps): each app's own files and gates; the pinned Lily checkout is both apps'.
    electronic-patient-record-mobile-app-with-swift/*.md | electronic-patient-record-mobile-app-with-swift/*/*.md)
      swift=true
      l_swift=true
      l_docs=true ;;
    electronic-patient-record-mobile-app-with-swift/*)
      swift=true
      l_swift=true ;;
    scripts/gates/mobile-swift-*)
      swift=true
      l_swift=true
      l_docs=true
      l_script_docs=true ;;
    electronic-patient-record-mobile-app-with-kotlin/*.md | electronic-patient-record-mobile-app-with-kotlin/*/*.md)
      kotlin=true
      l_kotlin=true
      l_docs=true ;;
    electronic-patient-record-mobile-app-with-kotlin/*)
      kotlin=true
      l_kotlin=true ;;
    scripts/gates/mobile-kotlin-*)
      kotlin=true
      l_kotlin=true
      l_docs=true
      l_script_docs=true ;;
    scripts/fetch-lily.sh)
      swift=true
      kotlin=true
      l_swift=true
      l_kotlin=true
      l_docs=true
      l_script_docs=true ;;
    # Read by the UI's, the iOS app's and the Android app's tests: the three banners are held to one set of cases (CQ-65).
    spec/mobile-apps/fixtures/*)
      ui=true
      swift=true
      kotlin=true
      l_ui=true
      l_swift=true
      l_kotlin=true
      l_docs=true ;;
    # Read by Prettier, so by the UI's lint.
    .editorconfig)
      ui=true
      l_ui=true ;;
    docs/tutorials/*)
      l_docs=true
      l_script_docs=true ;;
    # Documents and editor settings that no build or test reads: the docs job checks docs.
    *.md | spec/* | agents/* | docs/* | locales/* | governance/* | llms.txt | llms.json | CITATION.cff | CODEOWNERS | .vscode/* | .run/*)
      l_docs=true ;;
    *)
      rust=true
      service=true
      ui=true
      swift=true
      kotlin=true
      l_matcher=true
      l_service=true
      l_ui=true
      l_swift=true
      l_kotlin=true
      l_docs=true
      l_script_docs=true ;;
  esac
done

case "$mode" in
  ci)
    echo "rust=$rust"
    echo "service=$service"
    echo "ui=$ui"
    echo "swift=$swift"
    echo "kotlin=$kotlin"
    ;;
  local)
    out=""
    [ "$l_matcher" = true ] && out="$out matcher"
    [ "$l_service" = true ] && out="$out service"
    [ "$l_ui" = true ] && out="$out ui"
    [ "$l_swift" = true ] && out="$out swift"
    [ "$l_kotlin" = true ] && out="$out kotlin"
    [ "$l_docs" = true ] && out="$out docs"
    printf '%s\n' "${out# }"
    ;;
  script-docs)
    echo "$l_script_docs"
    ;;
esac

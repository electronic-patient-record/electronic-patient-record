#!/bin/sh
# Which CI jobs a set of changed files needs (LC-7). Reads paths, one per line, on stdin and prints
#
#   rust=true|false    the matcher, the service and everything that builds or tests them
#   service=true|false the service's binary: its database tests, what it writes in FHIR, and the images. Never true when
#                      rust is false. False for the matcher alone (LC-22): the service is built from the published
#                      matcher, and only its database-free censuses, which `rust` runs, read the matcher's files
#   ui=true|false      the clinician UI
#   swift=true|false   the iOS app (MP-4)
#   kotlin=true|false  the Android app (MP-4)
#
# A path it does not know sets all five, so a new kind of file runs everything until it is listed here. Documents set
# neither, except the ones a project's tests read: those set that project. `scripts/test_ci_changes.sh` scans the
# tests for files they read outside their own directory and fails if one would set nothing, so this list cannot
# fall behind a new census test. The docs, secret-scan, toolchain and hazard-log jobs run on every push regardless,
# and the nightly run (`schedule` in ci.yml) runs everything.
set -eu
rust=false
service=false
ui=false
swift=false
kotlin=false
while IFS= read -r path; do
  [ -n "$path" ] || continue
  case "$path" in
    # Known inputs of the docs job only (LC-20): a project's changelog, the generators of the generated documents and
    # the docs gates. Named here, above the project directories and the catch-all, so a handoff commit does not
    # compile every project. The docs job runs on every push. A test that came to read one of these would fail
    # scripts/test_ci_changes.sh until it is moved to a rule of its own.
    electronic-patient-record-*/CHANGELOG.md | scripts/generate-*.sh | scripts/generate-*.py | scripts/gates/docs-*)
      ;;
    # Read by the service's tests, or built into the service.
    governance/personal-data-inventory.csv | governance/crypto-inventory.csv | packs/* | ci/* | rust-toolchain.toml | Cargo.lock)
      rust=true
      service=true ;;
    # Read by the service's tests (standards::tests keeps the table of standard versions equal to src/standards.rs; data_rules_census; features).
    spec/interoperability/index.md | spec/data-quality/rules.csv | spec/features/*.feature)
      rust=true
      service=true ;;
    # Read by the service's alert census (tests/alert_rules.rs: every alert has a runbook section).
    operations/monitoring/runbook.md)
      rust=true
      service=true ;;
    # Read by the service's licence census (tests/licence_files.rs).
    LICENSE.md | LICENSES/*)
      rust=true
      service=true ;;
    # Read by the service's documentation census and the UI's security.txt test.
    SECURITY.md)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's security.txt test (its review date).
    docs/security/policy.md)
      ui=true ;;
    # Read by the UI's tests.
    governance/production-readiness.md | governance/translation-review.md | operations/keycloak/*)
      ui=true ;;
    # Read by the UI's tests (adjustments.test.ts keeps the UI's list equal to the service's).
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/adjustments.rs)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's tests (decision-ability.test.ts keeps the UI's gap words equal to the service's).
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/decision_ability.rs)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's tests (relative-history.test.ts keeps the form's words equal to the service's).
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/relative_history.rs)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's tests (problem-list.test.ts keeps the form's words equal to the service's).
    electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/problem.rs)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's tests (summary.test.ts holds what the summary says it does not show to the service's routes).
    electronic-patient-record-service-with-rust/src/routes.rs)
      rust=true
      service=true
      ui=true ;;
    # Read by the UI's tests (shape.test.ts holds what a page takes an answer for to the service's own document).
    electronic-patient-record-service-with-rust/openapi.json)
      rust=true
      service=true
      ui=true ;;
    # The matcher alone: not the service's binary (LC-22). scripts/test_ci_changes.sh fails if that stops being true.
    electronic-patient-record-matcher-with-rust/*)
      rust=true ;;
    electronic-patient-record-service-with-rust/*)
      rust=true
      service=true ;;
    # The service's census tests read the UI's source (risk_field_census, grief_census), so that runs both.
    electronic-patient-record-ui-with-svelte/src/*)
      ui=true
      rust=true
      service=true ;;
    electronic-patient-record-ui-with-svelte/*)
      ui=true ;;
    # The mobile apps (spec/mobile-apps): each app's own files and gates; the pinned Lily checkout is both apps'.
    electronic-patient-record-mobile-app-with-swift/* | scripts/gates/mobile-swift-*)
      swift=true ;;
    electronic-patient-record-mobile-app-with-kotlin/* | scripts/gates/mobile-kotlin-*)
      kotlin=true ;;
    scripts/fetch-lily.sh)
      swift=true
      kotlin=true ;;
    # Read by the UI's, the iOS app's and the Android app's tests: the three banners are held to one set of cases (CQ-65).
    spec/mobile-apps/fixtures/*)
      ui=true
      swift=true
      kotlin=true ;;
    # Read by the matcher's tests (tests/main/tutorial.rs holds the first tutorial's files to what the page says).
    docs/tutorials/01-match-two-records/*)
      rust=true ;;
    # Read by Prettier, so by the UI's lint.
    .editorconfig)
      ui=true ;;
    # Documents that no build or test reads: the docs job checks them.
    *.md | spec/* | agents/* | docs/* | locales/* | governance/* | llms.txt | llms.json | CITATION.cff | CODEOWNERS | .vscode/* | .run/*)
      ;;
    *)
      rust=true
      service=true
      ui=true
      swift=true
      kotlin=true ;;
  esac
done
echo "rust=$rust"
echo "service=$service"
echo "ui=$ui"
echo "swift=$swift"
echo "kotlin=$kotlin"

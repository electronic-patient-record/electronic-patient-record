#!/bin/sh
# Gate docs-backup-drill (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# Where no Postgres 19 is installed (the docs job on GitHub), the restore runs in the postgres:19 image under Podman.
# With neither it exits 77: ci-local.sh shows SKIP, not pass, and in CI the step fails (AD-64).
set -eu
cd "$(dirname "$0")/../.."
sh scripts/test_restore_drill_skip.sh
drill=0
sh scripts/test_backup_restore_drill.sh || drill=$?
[ "$drill" -eq 0 ] || [ "$drill" -eq 77 ] || exit "$drill"
# The scheduled audit chain check (QA-3), against a stub service.
sh scripts/test_audit_verify_check.sh
exit "$drill"

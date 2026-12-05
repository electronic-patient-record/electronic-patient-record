#!/bin/sh
# Gate docs-backup-drill (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# Where no Postgres 18 is installed (the docs job on GitHub), only the checks that need none are run, and it says so.
set -eu
cd "$(dirname "$0")/../.."
sh scripts/test_backup_restore_drill.sh

#!/bin/sh
# Gate docs-hooks (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
set -eu
cd "$(dirname "$0")/../.."
sh scripts/test_pre_commit.sh
sh scripts/test_pre_push.sh
sh scripts/test_ci_local.sh
sh scripts/test_fetch_lily.sh

#!/bin/sh
# Gate docs-ci-ok: the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# The rules of CI's own answers: what `ci-ok` counts as a pass (AD-4), which commit a hazard sign-off is compared with
# (AD-5), and the report of a failed night (AD-3).
set -eu
cd "$(dirname "$0")/../.."
python3 scripts/test_ci_ok.py
sh scripts/test_hazard_base.sh
sh scripts/test_nightly_report.sh

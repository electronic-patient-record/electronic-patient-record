#!/bin/sh
# Gate docs-claims: the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# Facts that documents state and the code settles (RV-69), and no audit finding without a task (RV-54).
set -eu
cd "$(dirname "$0")/../.."
python3 scripts/check-doc-claims.py
python3 scripts/test_check_doc_claims.py
python3 scripts/test_check_audit_tasks.py
python3 scripts/check-audit-tasks.py

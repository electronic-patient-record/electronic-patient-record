#!/bin/sh
# Gate docs-private-identifiers (LC-17): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# No private identifier in a tracked file (spec/local-ci.md); the output never prints the matched text.
set -eu
cd "$(dirname "$0")/../.."
python3 scripts/test_check_private_identifiers.py
python3 scripts/check-private-identifiers.py --all

#!/bin/sh
# Gate docs-locale-sitemaps: the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# The sitemaps under locales/ are current and the locale directories have the right shape.
set -eu
cd "$(dirname "$0")/../.."
python3 scripts/generate-locale-sitemaps.py --check

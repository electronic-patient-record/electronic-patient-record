#!/bin/sh
# Gate service-unsafe-cases (SM-4): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# Every unsafe case against the service on a scratch database: none may be unsafe, and none left untried.
set -eu
cd "$(dirname "$0")/../.."
sh scripts/unsafe-cases/run-local.sh

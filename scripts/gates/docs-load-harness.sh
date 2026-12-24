#!/bin/sh
# Gate docs-load-harness (LC-3): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# The Node tools' own tests, against fakes: no build, no database. The load harness (spec/performance-testing.md),
# the HL7 sample sender (operations/hl7/samples, IH-11), and the sandbox loader (operations/sandbox, TL-9), the unsafe case pack (SM-4); and what
# can be checked of the tutorials with no stack (NA-20): shell syntax, the files and the API paths they name.
set -eu
cd "$(dirname "$0")/../.."
node --test scripts/load/test_load.mjs
node --test scripts/load/test_slow_link.mjs
node --test scripts/hl7/test_send.mjs
node --test scripts/sandbox/test_load.mjs
node --test scripts/sandbox/test_generate.mjs
node --test scripts/unsafe-cases/test_run.mjs
sh scripts/test_try_it.sh
python3 scripts/check-tutorials.py

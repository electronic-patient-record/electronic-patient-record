#!/bin/sh
# Gate try-it (NA-3): the one definition, run nightly by .github/workflows/ci.yml and by scripts/ci-local.sh --full.
# What a newcomer does: the try-it stack (scripts/try-it.sh up), the sign-in browser tests against it
# (scripts/try-it-browser.sh), the stack taken down, then every tutorial's commands as written
# (scripts/check-tutorials.py --run, which starts and stops a stack of its own). Needs Podman, cargo, node, pnpm and
# the Playwright browser; refuses to start when a try-it stack is already up (.try-it exists), and never stops one it
# did not start. EPR_MLLP_BIND=127.0.0.1:2575 adds the refused-message test.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
if [ -e .try-it ]; then
  echo "gate try-it: a try-it stack is already up (.try-it exists): take it down first" >&2
  exit 2
fi
started=no
finish() {
  if [ "$started" = yes ]; then sh scripts/try-it.sh down || echo "gate try-it: the stack did not come down cleanly" >&2; fi
}
trap finish EXIT
trap 'finish; exit 130' INT TERM
started=yes
sh scripts/try-it.sh up
# The tutorials run even when the browser tests fail, so that one fault does not hide another (AD-3).
browser=0
sh scripts/try-it-browser.sh || browser=$?
finish
started=no
tutorials=0
python3 scripts/check-tutorials.py --run || tutorials=$?
if [ "$browser" != 0 ] || [ "$tutorials" != 0 ]; then
  echo "gate try-it: browser tests exit $browser, tutorials exit $tutorials" >&2
  exit 1
fi

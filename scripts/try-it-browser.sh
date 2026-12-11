#!/bin/sh
# The sign-in browser tests (tests/e2e-keycloak) against the stack scripts/try-it.sh started (NA-3): a real Keycloak,
# the real API and the synthetic sandbox. Run by the nightly CI job `try-it`, and by hand:
#
#   EPR_MLLP_BIND=127.0.0.1:2575 sh scripts/try-it.sh up
#   sh scripts/try-it-browser.sh
#   sh scripts/try-it.sh down
#
# The tests use the try-it UI (EPR_E2E_UI_URL) and start none of their own. It adds three development users to the try-it Keycloak with the try-it password: dev.norole (no role),
# dev.patient, dev.auditor, and uses dev.clinician and dev.admin as they are. The refused-message test runs only when
# the API was started with EPR_MLLP_BIND, at the port given there. NOT FOR CLINICAL USE: made-up users and patients.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
state=${EPR_TRY_STATE:-$here/.try-it}
[ -f "$state/env" ] || { echo "try-it-browser: no try-it stack: run 'sh scripts/try-it.sh up' first" >&2; exit 2; }
# shellcheck disable=SC1091
. "$state/env"
export POSTGRES_PASSWORD KEYCLOAK_ADMIN_PASSWORD DEV_USER_PASSWORD
cd "$here"
sh scripts/keycloak-dev-user.sh dev.norole >/dev/null
sh scripts/keycloak-dev-user.sh dev.patient patient >/dev/null
sh scripts/keycloak-dev-user.sh dev.auditor auditor >/dev/null
mllp=${EPR_MLLP_BIND:-}
cd "$here/electronic-patient-record-ui-with-svelte"
EPR_E2E_UI_URL="http://127.0.0.1:${EPR_TRY_UI_PORT:-4310}" \
  EPR_E2E_API_URL="http://127.0.0.1:${EPR_TRY_API_PORT:-1241}" \
  EPR_E2E_PASSWORD="$DEV_USER_PASSWORD" \
  EPR_E2E_USERNAME=dev.clinician \
  EPR_E2E_ADMIN_USERNAME=dev.admin \
  EPR_E2E_NOROLE_USERNAME=dev.norole \
  EPR_E2E_PATIENT_USERNAME=dev.patient \
  EPR_E2E_AUDITOR_USERNAME=dev.auditor \
  EPR_E2E_MLLP_PORT="${mllp##*:}" \
  pnpm exec playwright test -c playwright.keycloak.config.ts "$@"

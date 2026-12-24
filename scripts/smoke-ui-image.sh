#!/bin/sh
# Start a built image of the clinician UI, with no API behind it, and ask it three things (CQ-22): does a public page
# answer, does it run as UID 1000 on a read-only root, and does its own health check pass. Nothing is published on the host
# except the UI on a free port of 127.0.0.1, and everything it creates is removed.
#
#   sh scripts/smoke-ui-image.sh <image> [--tls-verify=false]
set -eu
image="${1:?usage: smoke-ui-image.sh <image> [--tls-verify=false]}"
pull="${2:-}"
name="epr-smoke-ui-$$"
trap 'podman rm -f "$name" >/dev/null 2>&1 || true' EXIT INT TERM
fail() {
  echo "smoke-ui-image: $1" >&2
  podman logs "$name" 2>&1 | tail -30 >&2 || true
  exit 1
}
# As compose.yaml runs it (CQ-27). The API's address must be set; nothing answers there, and no page asked for needs it.
# shellcheck disable=SC2086 # $pull is one flag or nothing
podman run -d ${pull} --name "$name" --read-only --tmpfs /tmp:size=16m --cap-drop ALL --security-opt no-new-privileges \
  -p 127.0.0.1::3000 -e EPR_API_URL=http://127.0.0.1:9 "$image" >/dev/null
address="$(podman port "$name" 3000/tcp | head -n 1)"
i=0
until curl -fsS -o /dev/null "http://$address/en-001/accessibility" 2>/dev/null; do
  i=$((i + 1))
  [ "$i" -lt 60 ] || fail "a public page did not answer"
  [ "$(podman inspect -f '{{.State.Status}}' "$name")" != exited ] || fail "the UI stopped"
  sleep 1
done
[ "$(podman exec "$name" id -u)" = 1000 ] || fail "it does not run as UID 1000"
podman healthcheck run "$name" >/dev/null || fail "the image's health check failed"
echo "smoke-ui-image: $image answers read-only as UID 1000, and passes its own health check"

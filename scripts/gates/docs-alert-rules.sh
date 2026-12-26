#!/bin/sh
# Gate docs-alert-rules (QI-53): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
# promtool checks the Prometheus alert rules and runs their unit tests on synthetic series (operations/monitoring/).
# Needs Podman. The image is pinned by version tag and SHA-256 digest.
set -eu
cd "$(dirname "$0")/../../operations/monitoring"
image=quay.io/prometheus/prometheus:v3.16.0@sha256:9332054523223e2ddc18d8101799d54a4a8d823b030c53216f063a6c117773cd
podman run --rm -v "$PWD":/rules:ro -w /rules --entrypoint /bin/promtool "$image" check rules alerts.yml
podman run --rm -v "$PWD":/rules:ro -w /rules --entrypoint /bin/promtool "$image" test rules alerts.test.yml

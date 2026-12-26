#!/bin/sh
# Gate container-api (LC-3): build the FROM scratch API image, confirm it refuses to start
# without token keys, run the restricted smoke test, and run the vulnerability scan.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
image="${1:-epr-api:local}"

podman build --format oci \
  -f electronic-patient-record-service-with-rust/Containerfile \
  -t "$image" .

# Startup gate check: production mode with a DB URL and no token keys must fail closed.
if podman run --rm --read-only --tmpfs /tmp:size=16m,noexec,nosuid,nodev \
  --cap-drop ALL --security-opt no-new-privileges \
  -e APP_ENV=production \
  -e DB_URL=postgres://epr:unused@127.0.0.1:1/unused \
  -e DB_ALLOW_INSECURE=true \
  -e EPR_REQUIRE_AUTH=true \
  "$image" >/dev/null 2>&1; then
  echo "container-api: image started without token keys" >&2
  exit 1
fi

sh scripts/smoke-image.sh "$image"
sh scripts/scan-image.sh "$image" --from-podman --label "$image"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
podman save --format oci-dir -o "$work/api.oci" "$image"
trivy_bin="$(sh scripts/trivy.sh)"
"$trivy_bin" image --input "$work/api.oci" --format cyclonedx --output "$work/api.cdx.json"
python3 scripts/check-image-sbom.py "$work/api.cdx.json"

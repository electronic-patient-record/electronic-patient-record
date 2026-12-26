#!/bin/sh
# Gate container-ui (LC-3): build the FROM scratch UI image, run the restricted smoke test,
# and run the vulnerability scan.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
image="${1:-epr-ui:local}"

podman build --format oci \
  -f electronic-patient-record-ui-with-svelte/Containerfile \
  -t "$image" .

sh scripts/smoke-ui-image.sh "$image"
sh scripts/scan-image.sh "$image" --from-podman --label "$image"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
podman save --format oci-dir -o "$work/ui.oci" "$image"
trivy_bin="$(sh scripts/trivy.sh)"
"$trivy_bin" image --input "$work/ui.oci" --format cyclonedx --output "$work/ui.cdx.json"
python3 scripts/check-image-sbom.py "$work/ui.cdx.json"

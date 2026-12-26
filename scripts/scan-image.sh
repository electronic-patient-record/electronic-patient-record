#!/bin/sh
# Scan an OCI image (OS packages and compiled/bundled application dependencies) with pinned Trivy
# and enforce blocking rules via scripts/check-vuln-scan.py.
#
# Usage:
#   sh scripts/scan-image.sh <image> [--platform linux/amd64] [--insecure] [--from-podman] [--out report.json] [--label name]
set -eu

image="${1:?usage: scan-image.sh <image> [--platform <p>] [--insecure] [--from-podman] [--out <file>] [--label <name>]}"
shift
platform=""
insecure=""
from_podman=0
out=""
label="$image"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --platform) platform="$2"; shift 2 ;;
    --insecure) insecure="--insecure"; shift ;;
    --from-podman) from_podman=1; shift ;;
    --out) out="$2"; shift 2 ;;
    --label) label="$2"; shift 2 ;;
    *) echo "scan-image: unknown option '$1'" >&2; exit 2 ;;
  esac
done

root="$(cd "$(dirname "$0")/.." && pwd)"
trivy_bin="$(sh "$root/scripts/trivy.sh")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM

if [ -z "$out" ]; then
  out="$work/report.json"
fi

if [ "$from_podman" -eq 1 ]; then
  oci_dir="$work/image.oci"
  podman save --format oci-dir -o "$oci_dir" "$image"
  # shellcheck disable=SC2086 # optional flags
  "$trivy_bin" image \
    --input "$oci_dir" \
    --scanners vuln \
    --list-all-pkgs \
    --format json \
    --output "$out"
else
  # shellcheck disable=SC2086 # optional flags
  "$trivy_bin" image \
    ${insecure} \
    ${platform:+--platform "$platform"} \
    --scanners vuln \
    --list-all-pkgs \
    --format json \
    --output "$out" \
    "$image"
fi

python3 "$root/scripts/check-vuln-scan.py" \
  "$out" \
  --image "$label" \
  --exceptions "$root/governance/container-vulnerability-exceptions.csv"

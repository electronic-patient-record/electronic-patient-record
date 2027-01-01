#!/bin/sh
# Scan an OCI image (OS packages and compiled/bundled application dependencies) with pinned Trivy
# and enforce blocking rules via scripts/check-vuln-scan.py.
#
# The known-exploited list (CISA KEV) is fetched for each scan, from cisa.gov or else from CISA's own GitHub mirror, and
# a scan without it fails: a listed vulnerability with no fix is blocked only by the list (RV-51). EPR_KEV_FILE names a
# copy to use instead, offline.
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

kev="${EPR_KEV_FILE:-}"
if [ -z "$kev" ]; then
  kev="$work/kev.json"
  fetch() { curl -fsSL --retry 3 --max-time 120 -o "$kev" "$1"; }
  fetch "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json" ||
    fetch "https://raw.githubusercontent.com/cisagov/kev-data/develop/known_exploited_vulnerabilities.json" || {
    echo "scan-image: the known-exploited list could not be fetched, so the image is not scanned" >&2
    exit 1
  }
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
  --kev "$kev" \
  --exceptions "$root/governance/container-vulnerability-exceptions.csv"

#!/bin/sh
# Rescan released container images by digest even when application code has not changed.
# Default targets are the latest release images named in EPR_RESCAN_IMAGES (space-separated). A rescan that names no
# image fails: a green job that scanned nothing reads as a clean one (RV-51). The repository variable is task CP-7.
#
# Usage:
#   EPR_RESCAN_IMAGES="ghcr.io/org/repo@sha256:... ghcr.io/org/repo-ui@sha256:..." \
#     sh scripts/rescan-released-images.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
images="${EPR_RESCAN_IMAGES:-}"
out_dir="${EPR_RESCAN_OUT:-$root/target/rescan}"
mkdir -p "$out_dir"
fails=0
idx=0

for ref in $images; do
  idx=$((idx + 1))
  report="$out_dir/image-$idx.json"
  echo "rescan-released-images: scanning $ref"
  if ! sh "$root/scripts/scan-image.sh" "$ref" --out "$report" --label "$ref"; then
    fails=$((fails + 1))
  fi
done

if [ "$idx" -eq 0 ]; then
  echo "rescan-released-images: EPR_RESCAN_IMAGES names no image, so nothing was rescanned (CP-7)" >&2
  exit 1
fi
if [ "$fails" -ne 0 ]; then
  echo "rescan-released-images: $fails image(s) failed policy checks" >&2
  exit 1
fi
echo "rescan-released-images: all $idx image(s) passed policy checks"

#!/bin/sh
# Test container independence steps from spec/containerization-with-podman:
#   1. Static supply-chain policy check (no Docker CLI, no registry:2, pinned digests, FROM scratch)
#   2. Portable OCI archive + provenance + SSH sign/verify + registry-free load-and-smoke
#      against an already-built local image (EPR_TEST_API_IMAGE / EPR_TEST_UI_IMAGE).
#
# Records clearly what passed and what was skipped (e.g., offline Fedora dnf5 mirror rebuild).
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM

echo "=== Step 1: static supply-chain policy and offline self-tests ==="
sh "$root/scripts/gates/docs-containers.sh"

echo "=== Step 2: portable OCI archive, provenance, signing, and offline load-and-smoke ==="
ssh-keygen -q -t ed25519 -N "" -C "independence-test@example.invalid" -f "$work/signing_key"
printf 'independence-test@example.invalid namespaces="epr-oci-release" %s\n' "$(cat "$work/signing_key.pub")" >"$work/allowed_signers"

tested=0
for spec in "api:${EPR_TEST_API_IMAGE:-epr-api:local}" "ui:${EPR_TEST_UI_IMAGE:-epr-ui:local}"; do
  part="${spec%%:*}"
  img="${spec#*:}"
  if ! podman image exists "$img" >/dev/null 2>&1; then
    echo "test-container-independence: SKIP $part ($img not present locally)"
    continue
  fi
  tested=$((tested + 1))
  archive="$work/$part.oci.tar"
  prov="$work/$part.provenance.json"
  payload="$work/$part.payload"
  sig="$work/$part.sig"
  digest="$(podman inspect -f '{{.Digest}}' "$img")"
  case "$digest" in
    sha256:*) ;;
    *) digest="sha256:$(podman inspect -f '{{.Id}}' "$img")" ;;
  esac
  sh "$root/scripts/release-bundle.sh" archive "$img" "$archive"
  sh "$root/scripts/release-bundle.sh" provenance "$img" "$digest" "local" "$(GIT_CONFIG_GLOBAL=/dev/null git -C "$root" rev-parse HEAD)" "$prov"
  sh "$root/scripts/release-bundle.sh" sign "$digest" "$work/signing_key" independence-test@example.invalid "$payload" "$sig"
  sh "$root/scripts/release-bundle.sh" load-and-smoke "$part" "$archive" "$digest" "$work/allowed_signers" independence-test@example.invalid "$payload" "$sig" "$prov"
done

echo "=== Summary ==="
echo "Passed: docs-containers, OCI archive/provenance/sign/verify/load-and-smoke for $tested image(s)"
echo "Skipped: air-gapped runner rebuild with AlmaLinux/Fedora RPM mirror disabled (requires cached RPM mirror); cross-host transfer"

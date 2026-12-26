#!/bin/sh
# Verify a shared base image built by build-mmdebstrap.sh.
# Inspects the image filesystem via `podman image mount` (or `podman export` on rootless setups)
# without requiring a shell inside the image.
#
# Usage:
#   sh containers/base/test-base.sh [tag]
set -eu

tag="${1:-epr-base-trixie:local}"
work="$(mktemp -d)"
ctr="epr-base-test-$$"
cleanup() {
  podman rm -f "$ctr" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

podman create --name "$ctr" "$tag" /nonexistent >/dev/null
podman export "$ctr" -o "$work/rootfs.tar"

# Required runtime files must exist.
for required in \
  etc/ssl/certs/ca-certificates.crt \
  etc/nsswitch.conf \
  etc/passwd \
  etc/group; do
  tar -tf "$work/rootfs.tar" | grep -Eq "^(\./)?${required}$" || {
    echo "test-base: missing required file: $required" >&2
    exit 1
  }
done

# NSS DNS library must exist so glibc resolves DNS names.
tar -tf "$work/rootfs.tar" | grep -q 'libnss_dns\.so' || {
  echo "test-base: missing libnss_dns.so*" >&2
  exit 1
}

# Shells and package managers must be absent.
for forbidden in bin/sh usr/bin/sh bin/bash usr/bin/bash usr/bin/dash usr/bin/apt usr/bin/dpkg; do
  if tar -tf "$work/rootfs.tar" | grep -Eq "^(\./)?${forbidden}$"; then
    echo "test-base: forbidden tool present: $forbidden" >&2
    exit 1
  fi
done

user="$(podman inspect -f '{{.Config.User}}' "$tag")"
[ "$user" = "1000:1000" ] || {
  echo "test-base: expected Config.User 1000:1000, got '$user'" >&2
  exit 1
}

echo "test-base: $tag passed required-file, NSS DNS, no-shell, and non-root checks"

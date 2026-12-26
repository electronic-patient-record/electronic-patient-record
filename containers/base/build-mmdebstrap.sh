#!/bin/sh
# Build a minimal shared OCI base image from Debian Trixie signed packages using mmdebstrap,
# without Docker or Google services.
#
# Owner of security updates: Electronic Patient Record maintainers.
# Rebuild regularly (or when Debian publishes security advisories) and run test-base.sh.
#
# Usage:
#   sh containers/base/build-mmdebstrap.sh [tag]
#
# Environment:
#   EPR_DEBIAN_MIRROR   Debian archive mirror (default: https://deb.debian.org/debian)
#   EPR_DEBIAN_SUITE    Debian suite (default: trixie)
set -eu

tag="${1:-epr-base-trixie:local}"
mirror="${EPR_DEBIAN_MIRROR:-https://deb.debian.org/debian}"
suite="${EPR_DEBIAN_SUITE:-trixie}"
here="$(cd "$(dirname "$0")" && pwd)"
pkg_file="$here/packages.debian-trixie.txt"

command -v mmdebstrap >/dev/null 2>&1 || {
  echo "build-mmdebstrap: mmdebstrap is not installed (install mmdebstrap on a Debian/Ubuntu/Fedora builder)" >&2
  exit 1
}

packages="$(grep -v '^[[:space:]]*#' "$pkg_file" | grep -v '^[[:space:]]*$' | paste -sd, -)"
[ -n "$packages" ] || {
  echo "build-mmdebstrap: package list $pkg_file is empty" >&2
  exit 1
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
tarball="$work/rootfs.tar"

echo "build-mmdebstrap: bootstrapping $suite from $mirror with packages: $packages"
mmdebstrap \
  --variant=custom \
  --include="$packages" \
  --setup-hook='mkdir -p "$1/etc/ssl/certs" "$1/tmp"' \
  --customize-hook='printf "hosts: files dns\n" > "$1/etc/nsswitch.conf"' \
  --customize-hook='printf "root:x:0:0:root:/root:/sbin/nologin\nepr:x:1000:1000::/nonexistent:/sbin/nologin\n" > "$1/etc/passwd"' \
  --customize-hook='printf "root:x:0:\nepr:x:1000:\n" > "$1/etc/group"' \
  --customize-hook='chmod 1777 "$1/tmp"' \
  --customize-hook='rm -rf "$1/bin/sh" "$1/usr/bin/sh" "$1/bin/bash" "$1/usr/bin/bash" "$1/usr/bin/dash" "$1/usr/bin/apt"* "$1/usr/bin/dpkg"* "$1/var/lib/apt" "$1/var/lib/dpkg" "$1/var/cache" "$1/var/log" "$1/usr/share/doc" "$1/usr/share/man" "$1/usr/share/info"' \
  "$suite" "$tarball" "$mirror"

if command -v buildah >/dev/null 2>&1; then
  ctr="$(buildah from scratch)"
  trap 'buildah rm "$ctr" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT INT TERM
  buildah add "$ctr" "$tarball" /
  buildah config \
    --user 1000:1000 \
    --label "org.opencontainers.image.title=epr-base-trixie" \
    --label "org.opencontainers.image.description=Minimal Debian Trixie base image built with mmdebstrap" \
    --label "org.opencontainers.image.source=https://github.com/electronic-patient-record/electronic-patient-record" \
    "$ctr"
  buildah commit --format oci "$ctr" "$tag"
else
  podman import \
    --change 'USER 1000:1000' \
    --change 'LABEL org.opencontainers.image.title=epr-base-trixie' \
    --change 'LABEL org.opencontainers.image.description=Minimal Debian Trixie base image built with mmdebstrap' \
    "$tarball" "$tag"
fi

echo "build-mmdebstrap: built $tag"

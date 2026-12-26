#!/bin/sh
# Resolve or download the pinned Trivy CLI binary, verifying its SHA-256 checksum.
# Prints the absolute path to the verified `trivy` executable on stdout.
#
# Usage:
#   TRIVY="$(sh scripts/trivy.sh)"
#
# Environment:
#   EPR_TRIVY_CACHE   cache directory (default: <repo>/.cache/trivy)
set -eu

TRIVY_VERSION="0.77.0"
root="$(cd "$(dirname "$0")/.." && pwd)"
cache="${EPR_TRIVY_CACHE:-$root/.cache/trivy}"

if command -v trivy >/dev/null 2>&1; then
  have="$(trivy --version 2>/dev/null | sed -n 's/^Version: *//p' | head -n 1 || true)"
  if [ "$have" = "$TRIVY_VERSION" ]; then
    command -v trivy
    exit 0
  fi
fi

os="$(uname -s)"
arch="$(uname -m)"
case "$os:$arch" in
  Linux:x86_64)
    file="trivy_${TRIVY_VERSION}_Linux-64bit.tar.gz"
    sha="c9504e6ff8184b91e8e7266c84ad8538f76347f1e5488e07cb083855883cd9a6"
    ;;
  Linux:aarch64 | Linux:arm64)
    file="trivy_${TRIVY_VERSION}_Linux-ARM64.tar.gz"
    sha="fd74c0251b136a68532f1cdbe38c3a52c2da1b4f11b0b81f643babfbc36ca595"
    ;;
  Darwin:x86_64)
    file="trivy_${TRIVY_VERSION}_macOS-64bit.tar.gz"
    sha="80418b41b3371b2013a28d438f6051e0d430ba6619a71efb4bcb423b367fdfd7"
    ;;
  Darwin:arm64 | Darwin:aarch64)
    file="trivy_${TRIVY_VERSION}_macOS-ARM64.tar.gz"
    sha="83a0ed9b360e31c07b9bdfed3dadea01136f83fbe3b7f6f57112b2aa033783c5"
    ;;
  *)
    echo "trivy.sh: unsupported platform $os:$arch" >&2
    exit 1
    ;;
esac

dest="$cache/$TRIVY_VERSION/$os-$arch"
bin="$dest/trivy"
if [ -x "$bin" ]; then
  echo "$bin"
  exit 0
fi

mkdir -p "$dest"
tgz="$dest/$file"
url="https://github.com/aquasecurity/trivy/releases/download/v${TRIVY_VERSION}/${file}"
curl -fsSL "$url" -o "$tgz"

if command -v sha256sum >/dev/null 2>&1; then
  echo "$sha  $tgz" | sha256sum -c - >&2
elif command -v shasum >/dev/null 2>&1; then
  echo "$sha  $tgz" | shasum -a 256 -c - >&2
else
  echo "trivy.sh: neither sha256sum nor shasum found" >&2
  exit 1
fi

tar -xzf "$tgz" -C "$dest" trivy
rm -f "$tgz"
chmod +x "$bin"
echo "$bin"

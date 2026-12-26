#!/bin/sh
# Cache pinned build inputs for offline container rebuilds (spec/containerization-with-podman "Test independence").
# Writes tarballs and vendored Cargo/pnpm dependencies into .cache/epr-inputs (or EPR_INPUTS_DIR).
#
# Usage:
#   sh scripts/cache-container-inputs.sh [arch]    # arch: x86_64 or aarch64 (default: host uname -m)
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${EPR_INPUTS_DIR:-$root/.cache/epr-inputs}"
arch="${1:-$(uname -m)}"

RUST_VERSION=1.100.1
RUST_SHA256_X86_64=cf0d1dc00dbccc0bc63ec0bdb3da8bafe3e969cb3fbfa36dc5e6205467a50fea
RUST_SHA256_AARCH64=480fe52727ce7372f0b2597c24e462bb3f25d1dc534a05c3e003cf7254e69153
CARGO_AUDITABLE_VERSION=0.7.8
CARGO_AUDITABLE_SHA256_X86_64=6de0005fc0d414551da45d679bca258565d521ff8ee51c9da10ceed6b957a033
CARGO_AUDITABLE_SHA256_AARCH64=3a84e9242f1309e519e7eeb941e08c7857ca62ce663913c222a73481120461a5
NODE_VERSION=26.15.1
NODE_SHA256_X64=382e7f8a496c242fcfa2063d23d7904cb5b0629a6cb059e26548f047511e41ae
NODE_SHA256_ARM64=47740c479c839dec174bfffccda8207540211c4d33031759fa168472f2fa6420
PNPM_VERSION=11.21.0
PNPM_SHA512=521705bce689924eac72f5a3587122f362689ef6571e55ba80076fd637c11132ecffada26fad4ea79c485bfddbfd3d5a2a5b05805a77e893de71ec8a6cca3bb1

case "$arch" in
  x86_64)  rust_target=x86_64-unknown-linux-gnu;  rust_sha="$RUST_SHA256_X86_64";  aud_target=x86_64-unknown-linux-musl;  aud_sha="$CARGO_AUDITABLE_SHA256_X86_64";  node_arch=x64;   node_sha="$NODE_SHA256_X64" ;;
  aarch64 | arm64) rust_target=aarch64-unknown-linux-gnu; rust_sha="$RUST_SHA256_AARCH64"; aud_target=aarch64-unknown-linux-musl; aud_sha="$CARGO_AUDITABLE_SHA256_AARCH64"; node_arch=arm64; node_sha="$NODE_SHA256_ARM64" ;;
  *) echo "cache-container-inputs: unsupported arch '$arch'" >&2; exit 2 ;;
esac

mkdir -p "$out"

check_sum() {
  algo="$1"; sum="$2"; file="$3"
  if command -v sha256sum >/dev/null 2>&1 && [ "$algo" = 256 ]; then
    echo "$sum  $file" | sha256sum -c -
  elif command -v sha512sum >/dev/null 2>&1 && [ "$algo" = 512 ]; then
    echo "$sum  $file" | sha512sum -c -
  else
    shasum -a "$algo" -c - <<EOF
$sum  $file
EOF
  fi
}

rust_tgz="rust-${RUST_VERSION}-${rust_target}.tar.xz"
if [ ! -f "$out/$rust_tgz" ]; then
  curl -fsSL "https://static.rust-lang.org/dist/$rust_tgz" -o "$out/$rust_tgz"
fi
check_sum 256 "$rust_sha" "$out/$rust_tgz"

aud_tgz="cargo-auditable-${CARGO_AUDITABLE_VERSION}-${aud_target}.tar.xz"
if [ ! -f "$out/$aud_tgz" ]; then
  curl -fsSL "https://github.com/rust-secure-code/cargo-auditable/releases/download/v${CARGO_AUDITABLE_VERSION}/cargo-auditable-${aud_target}.tar.xz" -o "$out/$aud_tgz"
fi
check_sum 256 "$aud_sha" "$out/$aud_tgz"

node_tgz="node-v${NODE_VERSION}-linux-${node_arch}.tar.xz"
if [ ! -f "$out/$node_tgz" ]; then
  curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/$node_tgz" -o "$out/$node_tgz"
fi
check_sum 256 "$node_sha" "$out/$node_tgz"

pnpm_tgz="pnpm-${PNPM_VERSION}.tgz"
if [ ! -f "$out/$pnpm_tgz" ]; then
  curl -fsSL "https://registry.npmjs.org/pnpm/-/$pnpm_tgz" -o "$out/$pnpm_tgz"
fi
check_sum 512 "$PNPM_SHA512" "$out/$pnpm_tgz"

if command -v cargo >/dev/null 2>&1; then
  mkdir -p "$out/cargo-vendor"
  (cd "$root/electronic-patient-record-service-with-rust" && cargo vendor --locked "$out/cargo-vendor") >"$out/cargo-config.toml"
fi

if command -v pnpm >/dev/null 2>&1; then
  mkdir -p "$out/pnpm-store"
  (cd "$root/electronic-patient-record-ui-with-svelte" && pnpm fetch --store-dir "$out/pnpm-store")
fi

echo "cache-container-inputs: cached pinned inputs for $arch in $out"

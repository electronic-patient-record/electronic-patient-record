#!/bin/sh
# Run from the crate directory with the floor, optional --production report, then cargo-llvm-cov arguments.
set -eu
floor=$1
shift
production=
if [ "${1:-}" = --production ]; then
  production=--production
  shift
fi
wrapper=${RUSTC_WRAPPER:-}
# An unset RUSTC_WRAPPER falls back to Cargo's configured wrapper.
case "${wrapper##*/}" in ""|kache) export RUSTC_WRAPPER="" ;; esac
cargo llvm-cov --version
echo "Line coverage floor $floor%"
cargo llvm-cov --locked --lcov --output-path lcov.info --fail-under-lines "$floor" "$@"
python3 "$(dirname "$0")/coverage-lines.py" ${production:+"$production"} <lcov.info

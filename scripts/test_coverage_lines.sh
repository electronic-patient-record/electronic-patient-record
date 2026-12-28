#!/bin/sh
# AD-45. A DA recount in this fixture would give 100%, even though LLVM reports 98%.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
cat >cargo <<'EOF'
#!/bin/sh
set -eu
test -z "$RUSTC_WRAPPER"
if [ "$*" = "llvm-cov --version" ]; then echo "cargo-llvm-cov test"; exit 0; fi
test "$*" = "llvm-cov --locked --lcov --output-path lcov.info --fail-under-lines 97 --workspace -- --include-ignored"
printf 'SF:a.rs\nDA:1,1\nLF:30\nLH:28\nend_of_record\nSF:b.rs\nDA:1,1\nLF:70\nLH:70\nend_of_record\n' >lcov.info
exit "${RESULT:-0}"
EOF
chmod +x cargo
export PATH="$work:$PATH" RUSTC_WRAPPER=/example/kache
report() { sh "$root/scripts/coverage-lines.sh" 97 --workspace -- --include-ignored; }
report >out
grep -Fx 'cargo-llvm-cov test' out
grep -Fx 'LCOV lines (LH/LF) 98/100 (98.00%)' out
# A missing variable would restore the rustc-wrapper from Cargo configuration.
unset RUSTC_WRAPPER
report >out
export RESULT=1
if report >out; then echo "a failed gate must stay failed" >&2; exit 1; fi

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
cat fixture >lcov.info
exit "${RESULT:-0}"
EOF
chmod +x cargo
export PATH="$work:$PATH" RUSTC_WRAPPER=/example/kache
report() { sh "$root/scripts/coverage-lines.sh" 97 --workspace -- --include-ignored; }
printf 'SF:a.rs\nDA:1,1\nLF:30\nLH:28\nend_of_record\nSF:b.rs\nDA:1,1\nLF:70\nLH:70\nend_of_record\n' >fixture
report >out
grep -Fx 'cargo-llvm-cov test' out
grep -Fx 'LCOV lines (LH/LF) 98/100 (98.00%)' out
# A missing variable would restore the rustc-wrapper from Cargo configuration.
unset RUSTC_WRAPPER
report >out
export RESULT=1
if report >out; then echo "a failed gate must stay failed" >&2; exit 1; fi
unset RESULT

reject_report() {
  printf '%b' "$1" >fixture
  if report >out 2>err; then echo "accepted an invalid report: $1" >&2; exit 1; fi
  grep -q 'Invalid LCOV' err
}
# One impossible file used to be offset by the other file's missed lines.
reject_report 'SF:a.rs\nLF:1\nLH:2\nend_of_record\nSF:b.rs\nLF:2\nLH:1\nend_of_record\n'
reject_report 'SF:a.rs\nLF:2\nLH:2\nend_of_record\nSF:./a.rs\nLF:2\nLH:2\nend_of_record\n'
reject_report 'SF:a.rs\nLF:2\nend_of_record\n'
reject_report 'SF:a.rs\nLF:2\nLH:1\nLH:1\nend_of_record\n'
reject_report 'SF:a.rs\nLF:2\nLH:1\n'
reject_report 'SF:a.rs\nLF:2\nLH:-1\nend_of_record\n'
reject_report 'SF:a.rs\nLF:2\nLH:bad\nend_of_record\n'
reject_report 'SF:a.rs\nLF:0\nLH:0\nend_of_record\n'

for file in g f e d c b a; do
  printf 'SF:%s.rs\nLF:100\nLH:99\nend_of_record\n' "$file"
done >fixture
printf 'SF:src/top.rs\nLF:100\nLH:98\nend_of_record\n' >>fixture
report >out
grep '^Uncovered lines: ' out >actual
printf 'Uncovered lines: %s\n' '2 src/top.rs' '1 a.rs' '1 b.rs' '1 c.rs' '1 d.rs' >expected
diff -u expected actual

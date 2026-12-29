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

# QA-15. Keep the existing LLVM totals. Independently count mapped lines across
# the two production crates, including the code that follows an inline test.
mkdir -p src electronic-patient-record-domain/src tests
cat >src/lib.rs <<'RS'
fn first() {}
#[cfg(test)]
mod tests {
    #[test]
    fn check() {}
}
fn last() {}
RS
echo 'pub struct Record;' >src/types.rs
echo 'fn other() {}' >electronic-patient-record-domain/src/lib.rs
echo 'fn fixture() {}' >tests/setup.rs
cat >fixture <<'LCOV'
SF:src/lib.rs
DA:1,3
DA:5,1
DA:7,0
LF:4
LH:3
end_of_record
SF:tests/setup.rs
DA:1,1
LF:1
LH:1
end_of_record
SF:electronic-patient-record-domain/src/lib.rs
DA:1,0
LF:1
LH:0
end_of_record
LCOV
production() { sh "$root/scripts/coverage-lines.sh" 97 --production --workspace -- --include-ignored; }
production >out
grep -Fx 'LCOV lines (LH/LF) 4/6 (66.67%)' out
grep -Fx 'Production source lines (DA) 1/3 (33.33%)' out
grep -Fx 'Uncovered production lines: 1 src/lib.rs' out
grep -Fx 'Uncovered production lines: 1 electronic-patient-record-domain/src/lib.rs' out
grep -Fx 'No mapped lines: src/types.rs' out

# Rust can attribute thread-local code to std in the compiler's own sysroot.
cat >test-rustc <<'EOF'
#!/bin/sh
set -eu
test "$*" = "--print sysroot"
echo /example/toolchain
EOF
chmod +x test-rustc
export RUSTC="$work/test-rustc"
std=/example/toolchain/lib/rustlib/src/rust/library/std/src/sys/thread_local/native/mod.rs
printf 'SF:%s\nDA:7,2\nLH:1\nLF:1\nend_of_record\n' "$std" >>fixture
production >out
grep -Fx 'LCOV lines (LH/LF) 5/7 (71.43%)' out
grep -Fx 'Production source lines (DA) 1/3 (33.33%)' out
grep -Fx 'Rust library (inclusive only): std/src/sys/thread_local/native/mod.rs' out

reject_production() {
  printf '%b' "$1" >fixture
  if production >out 2>err; then echo "accepted invalid source lines: $1" >&2; exit 1; fi
  grep -q 'Invalid LCOV' err
  grep -q "$2" err
}
record='SF:src/lib.rs\nDA:1,0\nLF:1\nLH:0\nend_of_record\n'
reject_production "$record" 'no production lines for .*electronic-patient-record-domain/src'
reject_production "SF:$std\nLF:1\nLH:2\nend_of_record\n" 'invalid file totals'
reject_production "SF:$std\nLF:1\nLH:1\nend_of_record\n" 'missing DA'
reject_production "SF:tests/setup.rs\nLF:1\nLH:1\nend_of_record\n" 'missing DA'
reject_production "SF:$std\nDA:7,1\nLF:1\nLH:1\nend_of_record\nSF:$std\n" 'repeated source'
reject_production "SF:${std%.rs}.txt\nLF:1\nLH:1\nend_of_record\n" 'outside'
reject_production "SF:/remapped$std\nLF:1\nLH:1\nend_of_record\n" 'outside'
reject_production "SF:/example/toolchain/src/lib.rs\nLF:1\nLH:1\nend_of_record\n" 'outside'
reject_production "${record}SF:other/src/lib.rs\nDA:1,1\nLF:1\nLH:1\nend_of_record\n" 'unknown source'
reject_production "${record}SF:/src/src/lib.rs\nDA:1,1\nLF:1\nLH:1\nend_of_record\n" 'outside'
reject_production 'SF:src/lib.rs\nLF:1\nLH:0\nend_of_record\n' 'missing DA'
reject_production 'SF:src/lib.rs\nDA:7,1\nDA:7,0\nLF:2\nLH:1\nend_of_record\n' 'repeated DA'
for bad in '0,1' '8,1' 'a,1' '1,-1' '1' '1,y'; do
  reject_production "SF:src/lib.rs\nDA:$bad\nLF:1\nLH:0\nend_of_record\n" 'invalid DA'
done
printf '#[cfg(test)]\nmod extra;\n' >>src/lib.rs
reject_production "$record" 'unrecognised test'

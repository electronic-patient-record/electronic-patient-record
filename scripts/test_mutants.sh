#!/bin/sh
# QA-2. Check the paths passed to cargo-mutants without compiling the workspaces.
set -eu
unset $(git rev-parse --local-env-vars) 2>/dev/null || true
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
git init -q
mkdir -p scripts bin
cp "$root/scripts/mutants.sh" scripts/
service=electronic-patient-record-service-with-rust
matcher=electronic-patient-record-matcher-with-rust
domain=electronic-patient-record-domain
for dir in "$matcher" "$service" "$service/$domain"; do
  mkdir -p "$dir/src"
  echo 'pub fn value() -> u8 { 1 }' >"$dir/src/lib.rs"
  git add "$dir/src/lib.rs"
done
base="$(git write-tree)"
for dir in "$matcher" "$service" "$service/$domain"; do
  echo 'pub fn value() -> u8 { 2 }' >"$dir/src/lib.rs"
done

cat >bin/cargo <<'EOF'
#!/bin/sh
set -eu
test "$1" = mutants
# cargo-mutants copies the crate into a directory under $TMPDIR; the service's path to the matcher must lead somewhere.
copy="$(mktemp -d "$TMPDIR/cargo-mutants-XXXXXX")"
test -f "$copy/../electronic-patient-record-matcher-with-rust/src/lib.rs" || test "$(basename "$PWD")" = electronic-patient-record-matcher-with-rust || {
  echo "the matcher is not beside the copy of the service" >&2
  exit 1
}
while [ "$1" != --in-diff ]; do shift; done
grep '^+++ ' "$2" | LC_ALL=C sort
EOF
chmod +x bin/cargo
ln -s cargo bin/cargo-mutants
ln -s cargo bin/cargo-nextest
export PATH="$work/bin:$PATH"
sh scripts/mutants.sh matcher --in-diff "$base" >actual
echo '+++ b/src/lib.rs' >expected
diff -u expected actual
sh scripts/mutants.sh service --in-diff "$base" >actual
printf '%s\n' "+++ b/$domain/src/lib.rs" '+++ b/src/lib.rs' >expected
diff -u expected actual

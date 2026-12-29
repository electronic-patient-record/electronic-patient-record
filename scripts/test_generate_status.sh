#!/bin/sh
# CQ-29: ignored Rust tests are a subset of the total.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
api=electronic-patient-record-service-with-rust
domain="$api/electronic-patient-record-domain"
matcher=electronic-patient-record-matcher-with-rust
ui=electronic-patient-record-ui-with-svelte
mkdir -p scripts spec "$api/src/controllers" "$api/migrations" "$api/tests" "$domain/src" \
  "$matcher/src" "$matcher/tests" "$ui/src/lib" "$ui/tests/unit" "$ui/tests/e2e"
cp "$root/scripts/generate-status.sh" scripts/
echo 'print("0 0 0 0")' >scripts/check-hazard-log.py
echo 'version = "0.1.0"' >"$api/Cargo.toml"
cp "$api/Cargo.toml" "$matcher/Cargo.toml"
echo '"version": "0.1.0"' >"$ui/package.json"
: >"$ui/src/lib/locales.ts"
: >tasks.md
printf '%s\n' '<!-- generated:start -->' '<!-- generated:end -->' >spec/14-implementation-status.md
printf '%s\n' '#[test]' 'fn unit() {}' >"$api/src/lib.rs"
cp "$api/src/lib.rs" "$domain/src/lib.rs"
cp "$api/src/lib.rs" "$matcher/src/lib.rs"
printf '%s\n' '#[tokio::test]' '#[ignore = "needs Postgres"]' 'async fn database() {}' >"$api/tests/main.rs"
printf '%s\n' '#[test]' '#[ignore]' 'fn validator() {}' >"$api/tests/fhir_validator.rs"
sh scripts/generate-status.sh
grep -Fq '| Service tests | 4 total, including 2 ignored by default |' spec/14-implementation-status.md
grep -Fq '| Matcher tests | 1 total, including 0 ignored by default |' spec/14-implementation-status.md
cp "$api/tests/fhir_validator.rs" "$matcher/tests/main.rs"
if sh scripts/generate-status.sh --check >/dev/null 2>&1; then
  echo "A new ignored test did not invalidate the generated status" >&2
  exit 1
fi
sh scripts/generate-status.sh
grep -Fq '| Matcher tests | 2 total, including 1 ignored by default |' spec/14-implementation-status.md

unchanged_on_error() {
  cp spec/14-implementation-status.md before
  if sh scripts/generate-status.sh >/dev/null 2>&1; then
    echo "Invalid generator inputs were accepted" >&2
    exit 1
  fi
  cmp before spec/14-implementation-status.md
}
echo 'print("1 2 3 4"); raise SystemExit(1)' >scripts/check-hazard-log.py
unchanged_on_error
echo 'print("0 0 0 missing")' >scripts/check-hazard-log.py
unchanged_on_error
echo 'print("0 0 0 0")' >scripts/check-hazard-log.py
start='<!-- generated:start -->'
end='<!-- generated:end -->'
printf '%s\n' "$start" >spec/14-implementation-status.md
unchanged_on_error
printf '%s\n' "$end" "$start" >spec/14-implementation-status.md
unchanged_on_error
printf '%s\n' "$start" "$start" "$end" >spec/14-implementation-status.md
unchanged_on_error

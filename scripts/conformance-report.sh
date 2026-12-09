#!/bin/sh
# Conformance evidence for a release (OM-14): write a Markdown report from the validator output that
# tests/fhir_validator.rs keeps when FHIR_VALIDATOR_REPORT_DIR is set.
#
#   sh scripts/conformance-report.sh <report-dir> <version> > conformance-report.md
#
# Exits 1, after writing a report that says so, when the directory holds no kept output or any check failed:
# a release is not published on a failed or missing check. Names what is not run (Inferno, UK Core).
set -eu
dir="$1"
version="$2"
root="$(cd "$(dirname "$0")/.." && pwd)"
validator="$(sed -n 's/^VERSION=//p' "$root/scripts/fhir-validator.sh")"
status=0
echo "# Conformance report for $version"
echo
echo "The official HL7 FHIR validator (\`validator_cli.jar\` $validator, pinned by SHA-256 in \`scripts/fhir-validator.sh\`),"
echo "run on the resources the service writes, as \`tests/fhir_validator.rs\` builds them. Terminology is not checked (\`-tx n/a\`)."
echo
set -- "$dir"/*.txt
if [ ! -e "$1" ]; then
  echo "**No validator output was kept: this is not evidence of conformance.**"
  status=1
else
  echo "| Check | Result | Resources |"
  echo "| --- | --- | --- |"
  for f in "$@"; do
    name="$(basename "$f" .txt)"
    result="$(sed -n 's/^result: //p' "$f" | head -1)"
    files="$(sed -n 's/^files: //p' "$f" | head -1 | wc -w | tr -d ' ')"
    [ "$result" = pass ] || status=1
    echo "| $name | $result | $files |"
  done
fi
echo
echo "## Not run"
echo
echo "- Inferno (ONC (g)(10)) and the UK Core validator are not run: no report from either is attached (OM-14, IO-3)."
echo "- Search, \`\$export\` and the SMART launch are not validated here."
if [ -e "$1" ]; then
  echo
  echo "## Validator output"
  for f in "$@"; do
    echo
    echo "### $(basename "$f" .txt)"
    echo
    echo '```text'
    cat "$f"
    echo '```'
  done
fi
exit "$status"

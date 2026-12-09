#!/bin/sh
# The line release notes carry about conformance evidence (OM-14): the report attached, or a plain statement
# that there is none. A release never says nothing.
#
#   sh scripts/release-conformance-note.sh <report-file>
set -eu
if [ -s "$1" ]; then
  echo "Conformance: the FHIR validator report is attached as \`$(basename "$1")\`. Inferno and the UK Core validator are not run."
else
  echo "Conformance: **no conformance report is attached to this release.**"
fi

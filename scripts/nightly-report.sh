#!/bin/sh
# Say when the nightly run fails (AD-3): one open issue, commented on each failed night and closed by a night that passes.
# Nobody is told of a failed scheduled run otherwise, and a push does not run those jobs, so `main` looks green.
#
#   GH_REPO=owner/name RUN_ID=<id> sh scripts/nightly-report.sh <result of ci-ok>
set -eu
result="${1:?usage: nightly-report.sh <result of ci-ok>}"
: "${GH_REPO:?set GH_REPO (owner/name)}" "${RUN_ID:?set RUN_ID}"
title="The nightly CI run is failing"
url="https://github.com/$GH_REPO/actions/runs/$RUN_ID"
open="$(gh issue list --state open --limit 500 --json number,title --jq "[.[] | select(.title == \"$title\")][0].number // empty")"

if [ "$result" = success ]; then
  [ -n "$open" ] || exit 0
  gh issue close "$open" --comment "The nightly run passed: $url"
  exit 0
fi

jobs="$(gh run view "$RUN_ID" --json jobs --jq '.jobs[] | select(.name != "ci-ok" and .status == "completed" and .conclusion != "success" and .conclusion != "skipped") | "- " + .name + ": " + (.conclusion // "no result")')"
body="$(printf 'The nightly run did not pass: %s\n\n%s\n\nA push does not run every one of these jobs, so the main branch can look green while this is open.' "$url" "${jobs:-- no job is named; see the run}")"
if [ -n "$open" ]; then
  gh issue comment "$open" --body "$body"
else
  gh issue create --title "$title" --body "$body"
fi

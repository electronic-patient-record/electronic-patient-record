#!/bin/sh
# A release is of a commit CI passed (CQ-57): the newest `ci-ok` check run of GitHub Actions on the commit must have
# succeeded. None, one still running, or one that did not succeed stops the release. Needs `gh`, GH_TOKEN and GH_REPO.
#
#   sh scripts/require-ci-ok.sh <commit sha>
set -eu
sha="${1:?usage: require-ci-ok.sh <commit sha>}"
: "${GH_REPO:?set GH_REPO (owner/name)}"
answer="$(gh api "repos/$GH_REPO/commits/$sha/check-runs?check_name=ci-ok&filter=all&per_page=100")"
newest="$(printf '%s' "$answer" | python3 -c '
import json, sys
runs = [r for r in json.load(sys.stdin)["check_runs"] if r["name"] == "ci-ok" and r["app"]["slug"] == "github-actions"]
last = max(runs, key=lambda r: r.get("started_at") or "", default=None)
print("none" if last is None else last["status"] + " " + (last.get("conclusion") or "-"))
')"
if [ "$newest" != "completed success" ]; then
  echo "require-ci-ok: ci-ok on $sha is '$newest', not 'completed success': no release" >&2
  exit 1
fi
echo "require-ci-ok: ci-ok passed on $sha"

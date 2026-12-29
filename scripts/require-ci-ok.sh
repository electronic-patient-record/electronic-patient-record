#!/bin/sh
# A release is of a commit CI passed (CQ-57): the newest `ci-ok` check run of GitHub Actions on the commit must have
# succeeded. None, one still running, or one that did not succeed stops the release. Needs `gh`, GH_TOKEN and GH_REPO.
#
#   sh scripts/require-ci-ok.sh <commit sha>
set -eu
sha="${1:?usage: require-ci-ok.sh <commit sha>}"
: "${GH_REPO:?set GH_REPO (owner/name)}"
answer="$(gh api --paginate --slurp "repos/$GH_REPO/commits/$sha/check-runs?check_name=ci-ok&filter=all&per_page=100")"
newest="$(printf '%s' "$answer" | python3 -c '
import json, sys
from datetime import datetime

pages = json.load(sys.stdin)
runs = [run for page in pages for run in page["check_runs"]]
if any(page["total_count"] != len(runs) for page in pages):
    sys.exit("require-ci-ok: incomplete or changing check list")
latest = None
results = set()
for run in runs:
    if run["name"] != "ci-ok" or (run.get("app") or {}).get("slug") != "github-actions":
        continue
    try:
        start = datetime.fromisoformat((run.get("started_at") or "").replace("Z", "+00:00"))
        if start.tzinfo is None:
            raise ValueError
    except ValueError:
        sys.exit("require-ci-ok: cannot order ci-ok runs without a valid start time")
    if latest is None or start > latest:
        latest = start
        results.clear()
    if start == latest:
        results.add(run["status"] + " " + (run.get("conclusion") or "-"))
print(", ".join(sorted(results)) or "none")
')"
if [ "$newest" != "completed success" ]; then
  echo "require-ci-ok: ci-ok on $sha is '$newest', not 'completed success': no release" >&2
  exit 1
fi
echo "require-ci-ok: ci-ok passed on $sha"

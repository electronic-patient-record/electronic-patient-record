#!/bin/sh
# Print the revision a hazard sign-off is compared with (AD-5, spec/hazard/index.md).
#
# A pull request: its base branch (PR_BASE). A push: the newest earlier commit whose own sign-off job passed, not the
# push before this one. Compared with the push before, a closure nobody was allowed to make fails once, is then part of
# the next push's base, and passes. The job's own result is used, not the whole run's: a run that fails for another
# reason does not make the next author answer for a reviewer's closure.
#
# Fails, with nothing printed, when GitHub does not answer or no such commit is found: no base means no check.
#   PR_BASE=main sh scripts/hazard-base.sh
#   GH_REPO=owner/name GH_TOKEN=... sh scripts/hazard-base.sh
set -eu
job="Hazard%20log%20sign-off"
if [ -n "${PR_BASE:-}" ]; then
  echo "origin/$PR_BASE"
  exit 0
fi
: "${GH_REPO:?set GH_REPO (owner/name)}"
passed='[.check_runs[] | select(.app.slug == "github-actions" and .conclusion == "success")] | length'
for sha in $(git rev-list --first-parent --max-count=200 --skip=1 HEAD); do
  if ! n="$(gh api "repos/$GH_REPO/commits/$sha/check-runs?check_name=$job&filter=all&per_page=100" --jq "$passed")"; then
    echo "hazard-base: GitHub did not say whether the sign-off passed on $sha" >&2
    exit 1
  fi
  if [ "$n" -gt 0 ]; then
    echo "$sha"
    exit 0
  fi
done
echo "hazard-base: no commit in the last 200 has a sign-off that passed" >&2
exit 1

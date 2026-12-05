#!/bin/sh
# The registry tags of a release (CQ-57), one per line: the version, `sha-<commit>`, and `major.minor` only when no
# release tag in git has a higher patch of that `major.minor`, so that releasing an older patch does not move it back.
# Needs every tag fetched.
#
#   sh scripts/release-tags.sh <X.Y.Z> <commit sha>
set -eu
version="${1:?usage: release-tags.sh <X.Y.Z> <commit sha>}"
sha="${2:?usage: release-tags.sh <X.Y.Z> <commit sha>}"
case "$version" in
  *[!0-9.]* | *.*.*.* | .* | *. | *..*) bad=1 ;;
  *.*.*) bad="" ;;
  *) bad=1 ;;
esac
[ -z "$bad" ] || { echo "release-tags: '$version' is not X.Y.Z" >&2; exit 2; }
series="${version%.*}"
highest="$({ git tag --list "v$series.*" | sed -n "s/^v\($series\.[0-9][0-9]*\)$/\1/p"; echo "$version"; } |
  sort -t . -k 3,3n | tail -n 1)"
echo "$version"
echo "sha-$sha"
if [ "$highest" = "$version" ]; then
  echo "$series"
fi

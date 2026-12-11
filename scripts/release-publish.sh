#!/bin/sh
# Publish a release image in two steps (CQ-57): first by digest, which gives it no name anyone would follow, and only
# after the attestation and the SBOMs, its tags. Copies with skopeo, which keeps the digest or fails.
#
#   sh scripts/release-publish.sh digest <staging repo> <sha256:...> <public repo>
#   sh scripts/release-publish.sh tag <public repo> <sha256:...> <tag>...
#   sh scripts/release-publish.sh promote <public repo> <sha256:...> <X.Y.Z> <commit sha>
#
# `promote` works out the tags itself, from the git tags as they stand when it runs (scripts/release-tags.sh), gives
# them, and prints them (CQ-66): a patch release that is promoted after a newer one of its series leaves `major.minor`
# where it is, whichever began first. Run it in the repository, with every tag fetched.
#
# Repositories are given without a scheme (ghcr.io/owner/name). A staging registry on this machine speaks plain HTTP.
set -eu
step="${1:?usage: release-publish.sh digest|tag|promote ...}"
shift
skopeo="${SKOPEO:-skopeo}"
tls() { case "$1" in localhost:* | 127.0.0.1:*) echo false ;; *) echo true ;; esac; }
copy() { # <from repo@digest> <to reference>
  $skopeo copy --all --preserve-digests --src-tls-verify="$(tls "$1")" --dest-tls-verify="$(tls "$2")" \
    "docker://$1" "docker://$2"
}
case "$step" in
  digest)
    [ "$#" -eq 3 ] || { echo "usage: release-publish.sh digest <staging repo> <digest> <public repo>" >&2; exit 2; }
    staging="$1" digest="$2" public="$3"
    ;;
  tag)
    [ "$#" -ge 3 ] || { echo "usage: release-publish.sh tag <public repo> <digest> <tag>..." >&2; exit 2; }
    public="$1" digest="$2"
    shift 2
    ;;
  promote)
    [ "$#" -eq 4 ] || { echo "usage: release-publish.sh promote <public repo> <digest> <X.Y.Z> <commit sha>" >&2; exit 2; }
    public="$1" digest="$2" version="$3" sha="$4"
    ;;
  *) echo "release-publish: unknown step '$step'" >&2; exit 2 ;;
esac
case "$digest" in
  sha256:????????????????????????????????????????????????????????????????) ;;
  *) echo "release-publish: '$digest' is not a sha256 digest" >&2; exit 2 ;;
esac
if [ "$step" = digest ]; then
  copy "$staging@$digest" "$public@$digest"
elif [ "$step" = promote ]; then
  tags="$(sh "$(dirname "$0")/release-tags.sh" "$version" "$sha")" # on its own line: a bad version stops here
  for tag in $tags; do
    copy "$public@$digest" "$public:$tag" >&2
    echo "$tag"
  done
else
  for tag in "$@"; do
    copy "$public@$digest" "$public:$tag"
  done
fi

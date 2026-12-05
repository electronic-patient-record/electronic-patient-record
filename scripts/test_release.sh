#!/bin/sh
# Checks for the release steps (CQ-57), with no registry and no GitHub: what stops a release, which tags it gets, what
# is copied where, and that release.yml gives the image a name in one job only, after the others.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0
check() { # <what> <expected> <got>
  if [ "$2" != "$3" ]; then
    printf 'FAIL %s: expected [%s], got [%s]\n' "$1" "$2" "$3"
    fails=$((fails + 1))
  fi
}

# --- require-ci-ok.sh, with a gh that answers from a file
mkdir -p "$work/bin"
# shellcheck disable=SC2016 # the stubs expand these when they run
printf '#!/bin/sh\n[ -n "${GH_FAILS:-}" ] && exit 1\ncat "$GH_ANSWER"\n' >"$work/bin/gh"
# shellcheck disable=SC2016
printf '#!/bin/sh\necho "$*" >>"$SKOPEO_LOG"\n' >"$work/bin/skopeo"
chmod +x "$work/bin/gh" "$work/bin/skopeo"
one() { # <status> <conclusion> <started> [app] [name]
  c="\"$2\""
  [ "$2" = null ] && c=null
  printf '{"name":"%s","status":"%s","conclusion":%s,"started_at":"%s","app":{"slug":"%s"}}' \
    "${5:-ci-ok}" "$1" "$c" "$3" "${4:-github-actions}"
}
ci() { # <expected exit> <what> <check runs>
  printf '{"check_runs":[%s]}' "$3" >"$work/answer.json"
  code=0
  env PATH="$work/bin:$PATH" GH_REPO=o/r GH_ANSWER="$work/answer.json" sh "$root/scripts/require-ci-ok.sh" abc \
    >/dev/null 2>&1 || code=$?
  check "$2" "$1" "$code"
}
old=2026-01-01T00:00:00Z
new=2026-01-02T00:00:00Z
ci 0 "ci passed" "$(one completed success $old)"
ci 1 "no ci run" ""
ci 1 "ci failed" "$(one completed failure $old)"
ci 1 "ci cancelled" "$(one completed cancelled $old)"
ci 1 "ci skipped" "$(one completed skipped $old)"
ci 1 "ci still running" "$(one in_progress null $old)"
ci 1 "a newer failure" "$(one completed success $old),$(one completed failure $new)"
ci 0 "a newer success" "$(one completed success $new),$(one completed failure $old)"
ci 1 "another app's ci-ok" "$(one completed success $old other-app)"
ci 1 "another check" "$(one completed success $old github-actions lint)"
code=0
env PATH="$work/bin:$PATH" GH_REPO=o/r GH_FAILS=1 GH_ANSWER=/dev/null sh "$root/scripts/require-ci-ok.sh" abc \
  >/dev/null 2>&1 || code=$?
[ "$code" != 0 ] || check "gh fails" "not 0" "$code"

# --- release-tags.sh, in a repository with its own tags
repo="$work/repo"
git init -q "$repo"
git -C "$repo" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -q --allow-empty -m one
for t in v0.1.0 v0.1.2 v0.1.10 v0.2.0 v0.1.99-rc1; do
  git -C "$repo" -c tag.gpgsign=false -c tag.forceSignAnnotated=false tag "$t"
done
tags() { (cd "$repo" && sh "$root/scripts/release-tags.sh" "$1" abc 2>/dev/null | tr '\n' ' '); }
check "highest patch of its series" "0.1.10 sha-abc 0.1 " "$(tags 0.1.10)"
check "an older patch leaves 0.1 where it is" "0.1.3 sha-abc " "$(tags 0.1.3)"
check "a newer patch moves it" "0.1.11 sha-abc 0.1 " "$(tags 0.1.11)"
check "another series" "0.2.0 sha-abc 0.2 " "$(tags 0.2.0)"
for bad in 1.2 v1.2.3 1.2.3-rc1 1..3 1.2.3.4; do
  check "not a version: $bad" "" "$(tags "$bad")"
done

# --- release-publish.sh, with a skopeo that writes down what it was asked
d="sha256:0000000000000000000000000000000000000000000000000000000000000000"
publish() {
  : >"$work/skopeo.log"
  env SKOPEO="$work/bin/skopeo" SKOPEO_LOG="$work/skopeo.log" sh "$root/scripts/release-publish.sh" "$@" 2>/dev/null
}
publish digest 127.0.0.1:5000/epr "$d" ghcr.io/o/r
check "by digest, to a digest, no tag" \
  "copy --all --preserve-digests --src-tls-verify=false --dest-tls-verify=true docker://127.0.0.1:5000/epr@$d docker://ghcr.io/o/r@$d" \
  "$(cat "$work/skopeo.log")"
publish tag ghcr.io/o/r "$d" 0.1.0 0.1
check "each tag from the digest" \
  "docker://ghcr.io/o/r@$d docker://ghcr.io/o/r:0.1.0|docker://ghcr.io/o/r@$d docker://ghcr.io/o/r:0.1|" \
  "$(sed 's/.* \(docker:[^ ]* docker:[^ ]*\)$/\1/' "$work/skopeo.log" | tr '\n' '|')"
code=0
publish tag ghcr.io/o/r latest 0.1.0 || code=$?
check "not a digest" 2 "$code"
check "nothing copied" "" "$(cat "$work/skopeo.log")"

# --- release.yml: the order
yml="$root/.github/workflows/release.yml"
job() { awk -v j="  $1:" '$0 == j { on = 1; next } on && /^  [a-z]/ { exit } on' "$yml"; }
has() { job "$1" | grep -q -- "$2" && echo yes || echo no; }
check "verify requires ci-ok" yes "$(has verify 'sh scripts/require-ci-ok.sh')"
check "image starts it" yes "$(has image 'sh scripts/smoke-image.sh')"
check "image publishes by digest" yes "$(has image 'release-publish.sh digest')"
check "image attests" yes "$(has image 'attest-build-provenance')"
check "promote waits" yes "$(has promote 'needs: \[verify, image, sbom\]')"
check "release waits" yes "$(has release 'needs: \[verify, image, sbom, promote\]')"
check "one place tags" 1 "$(grep -c 'release-publish.sh tag' "$yml")"
check "and it is promote" yes "$(has promote 'release-publish.sh tag')"
# The only push by podman is into the runner's own registry.
check "one podman push" 1 "$(grep -c 'podman.* push' "$yml")"
check "to the runner" yes "$(has image 'docker://127.0.0.1:5000/epr:candidate')"
check "nothing else copies" 0 "$(grep -c 'skopeo copy' "$yml" || true)"

[ "$fails" -eq 0 ] || { echo "$fails release check(s) failed"; exit 1; }
echo "release checks passed"

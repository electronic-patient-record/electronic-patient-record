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
cat >"$work/bin/gh" <<'SH'
#!/bin/sh
[ -n "${GH_FAILS:-}" ] && exit 1
case " $* " in *" --paginate "*) ;; *) exit 2 ;; esac
case " $* " in *" --slurp "*) ;; *) exit 2 ;; esac
cat "$GH_ANSWER"
SH
# shellcheck disable=SC2016
printf '#!/bin/sh\necho "$*" >>"$SKOPEO_LOG"\n' >"$work/bin/skopeo"
chmod +x "$work/bin/gh" "$work/bin/skopeo"
one() { # <status> <conclusion> <started> [app] [name]
  c="\"$2\""
  [ "$2" = null ] && c=null
  started="\"$3\""
  [ "$3" = null ] && started=null
  printf '{"name":"%s","status":"%s","conclusion":%s,"started_at":%s,"app":{"slug":"%s"}}' \
    "${5:-ci-ok}" "$1" "$c" "$started" "${4:-github-actions}"
}
ci() { # <expected exit> <what> <check runs> [second page] [reported count]
  python3 - "$3" "${4:-}" "${5:-}" >"$work/answer.json" <<'PY'
import json, sys
pages = [json.loads("[" + runs + "]") for runs in sys.argv[1:3] if runs] or [[]]
count = int(sys.argv[3]) if sys.argv[3] else sum(map(len, pages))
print(json.dumps([{"total_count": count, "check_runs": page} for page in pages]))
PY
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
ci 1 "queued without a start" "$(one completed success $old),$(one queued null null)"
ci 1 "unreadable start" "$(one completed success $old),$(one completed success invalid)"
ci 1 "tied success and failure" "$(one completed success $new),$(one completed failure $new)"
ci 1 "same instant in different offsets" "$(one completed success $new),$(one completed failure 2026-01-01T23:00:00-01:00)"
ci 0 "tied successes" "$(one completed success $new),$(one completed success $new)"
ci 1 "a later page has a newer failure" "$(one completed success $old)" "$(one completed failure $new)"
ci 0 "a later page has a newer success" "$(one completed failure $old)" "$(one completed success $new)"
ci 1 "an incomplete response" "$(one completed success $old)" "" 2
ci 0 "another app has no start" "$(one completed success $old),$(one queued null null other-app)"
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
# CQ-66: two patches of one series promoted in the wrong order. 0.1.11 is tagged in git and promoted first; 0.1.10,
# which began earlier, is promoted after it, and `0.1` stays on the newer digest.
newer="sha256:1111111111111111111111111111111111111111111111111111111111111111"
git -C "$repo" -c tag.gpgsign=false -c tag.forceSignAnnotated=false tag v0.1.11
promote() { (cd "$repo" && publish promote ghcr.io/o/r "$@" | tr '\n' ' '); }
: >"$work/all.log"
check "the newer patch gets the series" "0.1.11 sha-new 0.1 " "$(promote "$newer" 0.1.11 new)"
cat "$work/skopeo.log" >>"$work/all.log"
check "the older one, promoted later, does not" "0.1.10 sha-old " "$(promote "$d" 0.1.10 old)"
cat "$work/skopeo.log" >>"$work/all.log"
check "0.1 was given once, to the newer digest" "docker://ghcr.io/o/r@$newer docker://ghcr.io/o/r:0.1" \
  "$(sed -n 's/.* \(docker:[^ ]* docker:[^ ]*:0\.1\)$/\1/p' "$work/all.log")"
code=0
(cd "$repo" && publish promote ghcr.io/o/r "$d" 1.2 abc) >/dev/null || code=$?
check "promote refuses what is not a version" 2 "$code"
check "and copies nothing" "" "$(cat "$work/skopeo.log")"
git -C "$repo" tag -d v0.1.11 >/dev/null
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
# LC-28: each platform is built and started on a machine of its own, and the image is joined from those.
check "a machine for amd64" yes "$(has platform 'platform: amd64, runner: ubuntu-latest')"
check "a machine for arm64" yes "$(has platform 'platform: arm64, runner: ubuntu-.*-arm')"
check "each is built and started there" yes "$(has platform 'sh scripts/release-platform.sh build')"
# shellcheck disable=SC2016 # the script's own words
check "build starts it by its digest" 1 "$(grep -c 'scripts/$smoke" "$staging@$digest"' "$root/scripts/release-platform.sh")"
# The clinician UI goes the same way (CQ-22): built, started, joined, listed, published by digest, attested and tagged.
check "both are built on each platform" yes "$(has platform 'for part in api ui; do')"
check "both are joined" yes "$(has image 'for part in api ui; do')"
check "the UI is started" yes "$(has image 'sh scripts/smoke-ui-image.sh')"
check "the UI's layers are listed" yes "$(has image 'electronic-patient-record-ui-image 127.0.0.1:5000/epr-ui@')"
check "both are published by digest" 2 "$(job image | grep -c 'release-publish.sh digest')"
# RV-34. Exercise both login clients with synthetic credentials and a port.
registry="$root/scripts/release-registry.sh"
check "default image" "image=ghcr.io/team/epr" "$(GITHUB_REPOSITORY=Team/EPR RELEASE_REGISTRY="" sh "$registry" resolve)"
check "custom image" "image=zot.example:5443/team/epr" "$(RELEASE_REGISTRY=Zot.Example:5443/Team/EPR sh "$registry" resolve)"
for invalid in 'https://registry.example/epr' 'example.org/x:tag' 'repo' 'host/../image' 'host/with space'; do
  if RELEASE_REGISTRY="$invalid" sh "$registry" resolve >/dev/null 2>&1; then check "invalid registry" rejected "$invalid"; fi
done
mkdir "$work/login"
cat >"$work/login/podman" <<'STUB'
#!/bin/sh
printf '%s|%s' "$*" "$(cat)"
STUB
chmod +x "$work/login/podman"
cp "$work/login/podman" "$work/login/skopeo"
for client in podman skopeo; do
  args=login
  if [ "$client" = podman ]; then args="login --authfile $work/.docker/config.json"; fi
  login_test() {
    env HOME="$work" PATH="$work/login:$PATH" RELEASE_IMAGE="$1" GITHUB_ACTOR=user GITHUB_TOKEN=github RELEASE_USERNAME=robot RELEASE_PASSWORD="$2" sh "$registry" "$client"
  }
  check "$client default" "$args ghcr.io -u user --password-stdin|github" "$(login_test ghcr.io/o/r custom)"
  check "$client custom" "$args zot.example:5443 -u robot --password-stdin|custom" "$(login_test zot.example:5443/o/r custom)"
  if login_test zot.example/o/r "" >/dev/null 2>&1; then check "no credential fallback" refused accepted; fi
done
check "both attestations use resolved image" 2 "$(job image | grep -c 'subject-name: .*needs.verify.outputs.image')"
check "both notes use resolved image" 2 "$(job release | grep -c 'image: .*needs.verify.outputs.image')"
check "both logins and all publication steps use resolved image" 5 "$(grep -c 'RELEASE_IMAGE: .*needs.verify.outputs.image' "$root/.github/workflows/release.yml")"
check "both are attested" 2 "$(job image | grep -c 'uses: actions/attest-build-provenance')"
check "image can write artifact metadata" yes "$(has image '^      artifact-metadata: write$')"
check "only image can write artifact metadata" 1 "$(grep -c 'artifact-metadata: write' "$yml")"
# shellcheck disable=SC2016 # the workflow's own words
check "both are tagged" yes "$(has promote 'for each in "$image-ui $UI_DIGEST" "$image $DIGEST"; do')"
check "the notes name the UI's" yes "$(has release 'needs.image.outputs.ui_digest')"
for bad in "build web amd64 1.2.3 abc $work/x" "build api s390x 1.2.3 abc $work/x" "build api" "join ui 1.2.3" ""; do
  code=0
  # shellcheck disable=SC2086 # several arguments
  env PODMAN=false SKOPEO=false sh "$root/scripts/release-platform.sh" $bad >/dev/null 2>&1 || code=$?
  check "refused: release-platform.sh $bad" 2 "$code"
done
check "image waits for both" yes "$(has image 'needs: \[verify, platform, sbom\]')"
check "image joins them" yes "$(has image 'release-platform.sh join')"
check "nothing is emulated" 0 "$(grep -c 'qemu' "$yml" || true)"
# A rehearsal publishes nothing: every step that logs in, publishes or attests, and both last jobs, need a pushed tag.
check "a rehearsal can be started" 1 "$(grep -c '^  workflow_dispatch:$' "$yml")"
guard="if: github.event_name == 'push'"
after() { job image | grep -A1 -- "$1" | grep -qF -- "$guard" && echo yes || echo no; }
check "logging in needs a tag" yes "$(after 'name: Log in to release registry')"
check "publishing needs a tag" yes "$(after 'name: Publish by digest')"
check "attesting needs a tag, twice" 2 "$(job image | grep -A1 'uses: actions/attest-build-provenance' | grep -cF -- "$guard")"
check "promote needs a tag" yes "$(job promote | sed -n '1,3p' | grep -qF -- "$guard" && echo yes || echo no)"
check "release needs a tag" yes "$(job release | sed -n '1,3p' | grep -qF -- "$guard" && echo yes || echo no)"
# check-image-platforms.py: the joined image holds what was started, and nothing else.
for p in amd64 arm64; do
  mkdir -p "$work/kept-$p"
  echo "$p" >"$work/kept-$p/platform"
  echo "sha256:$p" >"$work/kept-$p/digest"
done
joined() { # <expected exit> <what> <manifests>
  code=0
  printf '{"manifests":[%s]}' "$3" |
    python3 "$root/scripts/check-image-platforms.py" "$work/kept-amd64" "$work/kept-arm64" >/dev/null 2>&1 || code=$?
  check "$2" "$1" "$code"
}
m() { printf '{"digest":"sha256:%s","platform":{"os":"linux","architecture":"%s"}}' "$1" "$2"; }
joined 0 "both images that were started" "$(m arm64 arm64),$(m amd64 amd64)"
joined 1 "one is missing" "$(m amd64 amd64)"
joined 1 "one is another image" "$(m amd64 amd64),$(m other arm64)"
joined 1 "one is under the wrong platform" "$(m amd64 arm64),$(m arm64 amd64)"
joined 1 "one more than was started" "$(m amd64 amd64),$(m arm64 arm64),$(m other s390x)"
joined 1 "none" ""
check "image publishes by digest" yes "$(has image 'release-publish.sh digest')"
check "image attests" yes "$(has image 'attest-build-provenance')"
# The components are listed (NA-16): both Rust crates and the UI, each checked against its lock file, and none may be missing.
check "sbom lists the crates" yes "$(has sbom 'cargo cyclonedx --format json')"
# shellcheck disable=SC2016 # the workflow's own words
check "sbom checks the crates" yes "$(has sbom 'check-sbom.py "sbom/\$crate.cdx.json" "\$crate/Cargo.lock"')"
check "sbom lists the UI" yes "$(has sbom 'pnpm sbom --sbom-format cyclonedx')"
check "sbom checks the UI" yes "$(has sbom 'check-sbom.py.*pnpm-lock.yaml')"
check "sbom needs its files" yes "$(has sbom 'if-no-files-found: error')"
check "the release attaches them" yes "$(has release 'sbom/\*.cdx.json')"
# And the image's own layers, read from the image by its digest before it is public, checked, and attached.
# shellcheck disable=SC2016 # the workflow's own text, matched as written
check "image lists its layers" yes "$(has image 'trivy image --insecure --platform "linux/$platform" --format cyclonedx')"
# shellcheck disable=SC2016 # the workflow's own text, matched as written
check "image reads it by digest" yes "$(has image '"127.0.0.1:5000/epr@$DIGEST"')"
check "trivy is pinned" yes "$(has image 'sha256sum -c -')"
# shellcheck disable=SC2016 # the workflow's own text, matched as written
check "image checks it" yes "$(has image 'check-image-sbom.py "$sbom"')"
check "image keeps it" yes "$(has image 'name: image-sbom')"
check "the release attaches it" yes "$(has release 'name: image-sbom')"
# check-image-sbom.py: a real shape passes; no system package, or no operating system, fails.
printf '{"bomFormat":"CycloneDX","components":[{"type":"operating-system","name":"debian","version":"13"},{"type":"library","name":"libc6","purl":"pkg:deb/debian/libc6@2.41"}]}' >"$work/img.json"
code=0; python3 "$root/scripts/check-image-sbom.py" "$work/img.json" >/dev/null || code=$?
check "an image SBOM with its packages passes" 0 "$code"
printf '{"bomFormat":"CycloneDX","components":[{"type":"operating-system","name":"debian","version":"13"}]}' >"$work/img.json"
code=0; python3 "$root/scripts/check-image-sbom.py" "$work/img.json" >/dev/null || code=$?
check "an image SBOM with no package fails" 1 "$code"
printf '{"bomFormat":"CycloneDX","components":[{"type":"library","name":"libc6","purl":"pkg:deb/debian/libc6@2.41"}]}' >"$work/img.json"
code=0; python3 "$root/scripts/check-image-sbom.py" "$work/img.json" >/dev/null || code=$?
check "an image SBOM with no operating system fails" 1 "$code"
check "promote waits" yes "$(has promote 'needs: \[verify, image, sbom, conformance\]')"
check "release waits" yes "$(has release 'needs: \[verify, image, sbom, promote, conformance\]')"
# Conformance evidence (OM-14): the validator runs for the release, the report is attached, and the notes say so.
check "conformance validates" yes "$(has conformance 'sh scripts/gates/fhir-validator.sh')"
check "conformance keeps the reports" yes "$(has conformance 'FHIR_VALIDATOR_REPORT_DIR')"
check "release attaches the report" yes "$(has release 'cdx.json conformance/conformance-report.md')"
check "release notes name it" yes "$(has release 'release-conformance-note.sh')"
check "one place tags" 1 "$(grep -c 'release-publish.sh \(tag\|promote\)' "$yml")"
check "and it is promote" yes "$(has promote 'release-publish.sh promote')"
# CQ-66: one promotion at a time for a series, and the tags are worked out then, from every tag as it stands then.
# shellcheck disable=SC2016 # the workflow's own words
check "promote takes turns by series" yes "$(has promote 'group: release-promote-${{ needs.verify.outputs.series }}')"
check "and none is cancelled" yes "$(has promote 'cancel-in-progress: false')"
check "promote fetches the tags" yes "$(has promote 'fetch-tags: true')"
check "verify hands on no tags" 0 "$(grep -c 'outputs.tags' "$yml" || true)"
# Every push by podman is in release-platform.sh, into the runner's own registry.
check "no podman push here" 0 "$(grep -c 'podman.* push' "$yml" || true)"
# shellcheck disable=SC2016 # the script's own words
check "staging is this machine" 1 "$(grep -c 'registry="${EPR_STAGING:-127.0.0.1:5000}"' "$root/scripts/release-platform.sh")"
check "and nothing sets another" 0 "$(grep -c 'EPR_STAGING' "$yml" || true)"
check "nothing else copies" 0 "$(grep -c 'skopeo copy' "$yml" || true)"
check "staging uses zot, not registry:2" 0 "$(grep -c 'docker.io/library/registry:2' "$yml" || true)"
check "image runs blocking vuln scan" yes "$(has image 'scripts/scan-image.sh')"
check "image builds portable OCI bundle" yes "$(has image 'scripts/release-bundle.sh archive')"

# The release by hand scans what the workflow scans, before anything is public (RV-66).
before_publish() { sed -n '/^### 7\. /q;p' "$root/operations/release/by-hand.md"; }
job image | sed -n 's/^ *\(sh scripts\/scan-image\.sh .*\) --out .*/\1/p' >"$work/scans"
check "the workflow scans both images" 2 "$(wc -l <"$work/scans" | tr -d ' ')"
while IFS= read -r scan; do
  check "by hand, before publishing: $scan" yes "$(before_publish | grep -qF -- "$scan" && echo yes || echo no)"
done <"$work/scans"

# --- conformance-report.sh and release-conformance-note.sh
mkdir -p "$work/kept" "$work/none"
printf 'result: pass\nfiles: a.json b.json\n\nSuccess: 0 errors\n' >"$work/kept/r4-base.txt"
code=0
sh "$root/scripts/conformance-report.sh" "$work/kept" 9.9.9 >"$work/report.md" || code=$?
check "report passes" 0 "$code"
check "report row" "| r4-base | pass | 2 |" "$(grep '^| r4-base' "$work/report.md")"
check "report names what is not run" 1 "$(grep -c 'Inferno' "$work/report.md")"
printf 'result: fail\nfiles: c.json\n\nError @ x\n' >"$work/kept/r5-base.txt"
code=0
sh "$root/scripts/conformance-report.sh" "$work/kept" 9.9.9 >/dev/null || code=$?
check "a failed check fails the report" 1 "$code"
code=0
sh "$root/scripts/conformance-report.sh" "$work/none" 9.9.9 >"$work/empty.md" || code=$?
check "no output fails the report" 1 "$code"
check "and says so" 1 "$(grep -c 'not evidence of conformance' "$work/empty.md")"
check "note with a report" 1 "$(sh "$root/scripts/release-conformance-note.sh" "$work/report.md" | grep -c 'attached as .report.md.')"
check "note with none" 1 "$(sh "$root/scripts/release-conformance-note.sh" "$work/missing.md" | grep -c 'no conformance report is attached')"

[ "$fails" -eq 0 ] || { echo "$fails release check(s) failed"; exit 1; }
echo "release checks passed"

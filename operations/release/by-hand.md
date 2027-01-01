# A release by hand, when GitHub cannot make it

**NOT FOR CLINICAL USE.** No release has been made this way. This page says what the release workflow
([`.github/workflows/release.yml`](../../.github/workflows/release.yml)) does, step by step, so that a person can do
the same when GitHub Actions or GitHub itself is not available (task LC-11). Part of it was run as a dry run on
2026-12-11; [the record](#what-was-run-and-what-was-not) is at the end.

**A release made by hand is a weaker release, and must say so.** The workflow's image carries a build provenance
attestation signed for this repository's workflow; a hand-made image cannot have one, so
`gh attestation verify` fails for it and a deployer has only the maintainer's word and signature. Make one only when
waiting is worse: a security fix that deployers need while GitHub is down. Otherwise wait.

## Who may do it

The maintainer, who is the security owner ([security policy, section 2](../../docs/security/policy.md)), and nobody
else: the release is published under the maintainer's name and key. There is no deputy.

## Where the source is, if GitHub is not

The same history is pushed to GitLab and CodeFloe after every commit. Either of them, or the maintainer's own clone,
is the source. Check the commit before building from it:

```sh
git fetch --tags <remote>
git verify-commit 'vX.Y.Z^{commit}'      # a good signature from the maintainer's key
git ls-remote <another remote> refs/tags/vX.Y.Z   # the same commit there
```

The tag `v0.2.0` itself is not signed (`git tag -v` finds no signature); its commit is. Sign the tag of a release
made by hand: `git tag -s vX.Y.Z`.

## What you need

A machine you trust, with: Rust 1.101.0 (`rust-toolchain.toml` pins it), Node 26 and pnpm 11, Podman with a machine of
about 16 GB or more (the API image needs it), `skopeo`, `cargo-deny`, `cargo-cyclonedx`, Python 3, a JDK 25 for the
FHIR validator, and a clean clone at the tag. Set these once:

```sh
API=electronic-patient-record-service-with-rust
MATCHER=electronic-patient-record-matcher-with-rust
UI=electronic-patient-record-ui-with-svelte
TAG=vX.Y.Z; VERSION=${TAG#v}; SHA=$(git rev-parse "$TAG^{commit}")
```

## The steps, in the workflow's order

Stop at the first step that fails. Nothing is public until step 7.

### 1. Verify the tag and the versions (job `verify`)

```sh
git status --short                      # nothing: a clean clone at the tag
grep -m1 '^version' "$API/Cargo.toml"   # must equal $VERSION
grep -m1 '"version"' "$UI/package.json" # must equal $VERSION
scripts/release-notes.sh "$TAG" "$API/CHANGELOG.md" > release-notes.md   # fails if the changelog has no entry
sh scripts/release-tags.sh "$VERSION" "$SHA"   # the tags the image will get; needs every git tag fetched
```

The workflow also refuses a commit that CI did not pass (`GH_REPO=<owner>/<name> sh scripts/require-ci-ok.sh "$SHA"`).
With GitHub down that cannot be asked, so run the gates yourself, all of them, and keep the table:
`sh scripts/ci-local.sh --full` ([`spec/local-ci.md`](../../spec/local-ci.md)).

### 2. Advisories and licences (job `deny`)

```sh
(cd "$API" && cargo deny --all-features check)
(cd "$MATCHER" && cargo deny --all-features check)
```

### 3. Tests (job `test`)

`ci-local.sh --full` in step 1 covers more than the workflow's own tests (the matcher's, the service's library tests,
the interface's lint, check and unit tests). If you did not run it, run those.

### 4. SBOMs (job `sbom`)

```sh
mkdir -p sbom
for crate in "$API" "$MATCHER"; do
  (cd "$crate" && cargo cyclonedx --format json --override-filename "$crate.cdx")
  mv "$crate/$crate.cdx.json" "sbom/$crate.cdx.json"
  python3 scripts/check-sbom.py "sbom/$crate.cdx.json" "$crate/Cargo.lock"
done
(cd "$UI" && pnpm install --frozen-lockfile && pnpm sbom --sbom-format cyclonedx > "../sbom/$UI.cdx.json" \
  && python3 ../scripts/check-sbom.py "../sbom/$UI.cdx.json" pnpm-lock.yaml)
git status --short    # cargo cyclonedx also leaves a file in the domain crate's directory: delete it
```

The image's own SBOM is made in step 6, once the image has its digest.

### 5. Conformance report (job `conformance`)

```sh
mkdir -p conformance
FHIR_VALIDATOR_REPORT_DIR="$PWD/conformance/kept" sh scripts/gates/fhir-validator.sh
sh scripts/conformance-report.sh conformance/kept "$VERSION" > conformance/conformance-report.md
```

### 6. Build the image and start it (job `image`)

Build into a registry on your own machine, so that the image has its digest before anything is public. It needs
`skopeo`, and **a machine of each platform**: `build` refuses to build for another, builds, starts the image and asks it
two things, and keeps it in a directory. On each machine, in a clone at the tag:

```sh
podman run -d --name staging -p 127.0.0.1:5000:5000 \
  ghcr.io/project-zot/zot-minimal:v2.1.24-nonroot@sha256:c2fb30cdd087f5e2e670cfcbc2baf605c487f5511609ed45bb450d22d2f66a94
platform=amd64    # on an x86-64 machine; arm64 on an ARM one
for part in api ui; do
  sh scripts/release-platform.sh build "$part" "$platform" "$VERSION" "$SHA" "kept/$platform/$part"
done
```

Copy both directories to one of the machines, and join them there. It fails unless the whole holds the two images that
were started, by digest:

```sh
for part in api ui; do
  sh scripts/release-platform.sh join "$part" "$VERSION" "digest-$part.txt" "kept/amd64/$part" "kept/arm64/$part"
done
DIGEST=$(cat digest-api.txt)
UI_DIGEST=$(cat digest-ui.txt)
for platform in amd64 arm64; do
  for image in "electronic-patient-record-image 127.0.0.1:5000/epr@$DIGEST" "electronic-patient-record-ui-image 127.0.0.1:5000/epr-ui@$UI_DIGEST"; do
    list="sbom/${image%% *}-$platform.cdx.json"
    trivy image --insecure --platform "linux/$platform" --format cyclonedx --output "$list" "${image#* }"
    python3 scripts/check-image-sbom.py "$list"
  done
done
```

Install `trivy` at the version and checksum `release.yml` pins. With one machine only, join its directories alone and say in the
release notes that the image is for that platform alone.

Then scan both images for vulnerabilities, on each platform that was built. A finding with a fix (`HIGH` or
`CRITICAL`), or one on CISA's known-exploited list, stops the release, and so does a list that cannot be fetched
(`EPR_KEV_FILE` names a copy kept from elsewhere). `scripts/scan-image.sh` fetches its own pinned `trivy`.

```sh
(set -eu
mkdir -p vuln-reports
for platform in amd64 arm64; do
  sh scripts/scan-image.sh "127.0.0.1:5000/epr@$DIGEST" --platform "linux/$platform" --insecure --label epr --out "vuln-reports/epr-$platform.json"
  sh scripts/scan-image.sh "127.0.0.1:5000/epr-ui@$UI_DIGEST" --platform "linux/$platform" --insecure --label epr-ui --out "vuln-reports/epr-ui-$platform.json"
done)
```

### 7. Publish by digest, then tag (jobs `image` and `promote`)

The workflow publishes to `ghcr.io` by default, or to the replaceable OCI registry named in the repository variable
`EPR_RELEASE_REGISTRY` to the full untagged API image path, for example `registry.example:5443/team/epr`.
The UI uses that path with `-ui` appended. Outside ghcr.io set the repository secrets `EPR_RELEASE_USERNAME`
and `EPR_RELEASE_PASSWORD` for an account that can push both images and their attestations. If the primary registry is down, keep the portable
OCI archives and provenance files produced by `scripts/release-bundle.sh` and restore or migrate with `load-and-smoke`.

```sh
IMAGE=ghcr.io/electronic-patient-record/electronic-patient-record
podman login ghcr.io          # and: skopeo login ghcr.io
sh scripts/release-publish.sh digest 127.0.0.1:5000/epr "$DIGEST" "$IMAGE"    # no tag yet: nobody follows it
sh scripts/release-publish.sh digest 127.0.0.1:5000/epr-ui "$UI_DIGEST" "$IMAGE-ui"
sh scripts/release-publish.sh promote "$IMAGE-ui" "$UI_DIGEST" "$VERSION" "$SHA"    # the tags, worked out now
sh scripts/release-publish.sh promote "$IMAGE" "$DIGEST" "$VERSION" "$SHA"
podman rm -f staging
```

**Skipped, and it cannot be done by hand:** the build provenance attestation (`actions/attest-build-provenance`).

### 8. The release (job `release`)

```sh
{ echo; echo "Container image: \`$IMAGE:$VERSION\` (digest \`$DIGEST\`)"; echo
  echo "Clinician UI image: \`$IMAGE-ui:$VERSION\` (digest \`$UI_DIGEST\`)"; echo
  echo "**Made by hand, not by the release workflow: this image has no build provenance attestation.**"; echo
  sh scripts/release-conformance-note.sh conformance/conformance-report.md; } >> release-notes.md
gh release create "$TAG" sbom/*.cdx.json conformance/conformance-report.md \
  --title "$TAG" --notes-file release-notes.md --verify-tag
```

With GitHub down, keep `release-notes.md`, the SBOMs and the report, and create the release when it is back. Record
in the [changelog](../../CHANGELOG.md) that the release was made by hand, why, and by whom.

## Afterwards

When GitHub is back: push the tag if it is not there, and decide whether to run the workflow for the same tag. It
would build a second image with a different digest and an attestation; then the notes must name both and say which
one deployers should move to.

## What was run, and what was not

On 2026-12-11, on macOS, at the commit of `v0.2.0` for steps 1 and on `main` for the rest. Nothing was published.

| Step | Run? | What happened |
|---|---|---|
| 1. Versions, notes, tags | Yes | Tag 0.2.0, API 0.2.0, UI 0.2.0; notes extracted; tags `0.2.0`, `sha-…`, `0.2`. `require-ci-ok.sh` answered that `ci-ok` passed on the tag's commit |
| 1. `ci-local.sh --full` | No | Its gates were run one by one through the same night for other changes, not as one run |
| 2. `cargo deny` | Yes | The service passed. The matcher passed in CI; in the working tree it failed, on a lock file with an uncommitted change that is not part of the repository's history |
| 3. Tests | In part | As for step 1 |
| 4. SBOMs | In part | The service's (368 components) and the interface's (260) were made and passed `check-sbom.py`; the matcher's was not made. The stray file in the domain crate's directory was seen |
| 5. Conformance report | No | |
| 6. Image build and smoke test | Yes, one platform | Later the same day, at `main` (`fa43bf547`), for `linux/arm64` only (the machine's own; amd64 under emulation was not tried): built with the release's arguments into a manifest, pushed to a registry on this machine, `smoke-image.sh` by digest (live, and 401 with no token), and the image SBOM made by trivy and passed `check-image-sbom.py` (Debian 13.8, 104 packages). The version label read `0.2.0` and the revision the commit |
| 7. Publish and tag | No | `skopeo` is not installed on this machine and was not installed for this. `scripts/test_release.sh` runs `release-publish.sh` against a stand-in |
| 8. Release | No | |

Step 6 has changed since (LC-28: each platform on its own machine), and has not been run by hand as it is now. Its
vulnerability scan was added to this page on 2026-12-31 (RV-66) and has not been run by hand either.

So the acceptance of LC-11 is mostly met: the runbook exists, and every step up to publishing has been run by hand except the conformance report and the second platform. Publishing, tagging and the release have not.

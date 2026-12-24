#!/bin/sh
# A release image is built and started on a machine of each platform, then joined under one digest (LC-28). Both steps
# work on a registry on this machine (127.0.0.1:5000), so nothing here is public.
#
#   sh scripts/release-platform.sh build <api|ui> <amd64|arm64> <X.Y.Z> <commit sha> <directory>
#       Builds this machine's platform, starts the image by its digest (smoke-image.sh, or smoke-ui-image.sh for the
#       clinician UI, CQ-22), and keeps it in <directory>.
#   sh scripts/release-platform.sh join <api|ui> <X.Y.Z> <digest file> <directory>...
#       Puts the kept images in the registry, joins them, and writes the digest of the whole to <digest file>. It fails
#       unless the whole holds exactly the images that were started, by digest.
#
# Copies with skopeo and --preserve-digests, so an image that was started is the image that is published, byte for byte.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
podman="${PODMAN:-podman}"
skopeo="${SKOPEO:-skopeo}"
registry="${EPR_STAGING:-127.0.0.1:5000}"
usage() {
  echo "usage: release-platform.sh build <api|ui> <amd64|arm64> <X.Y.Z> <sha> <dir> | join <api|ui> <X.Y.Z> <digest file> <dir>..." >&2
  exit 2
}
[ "$#" -gt 2 ] || usage
step="$1" part="$2"
shift 2
case "$part" in
  api) staging="$registry/epr" project=electronic-patient-record-service-with-rust smoke=smoke-image.sh ;;
  ui) staging="$registry/epr-ui" project=electronic-patient-record-ui-with-svelte smoke=smoke-ui-image.sh ;;
  *) usage ;;
esac
case "$step" in
  build)
    [ "$#" -eq 4 ] || usage
    platform="$1" version="$2" sha="$3" dir="$4"
    # Emulation took four hours for 0.4.0, and an emulated start shows little: each platform needs its own machine.
    case "$platform:$(uname -m)" in
      amd64:x86_64 | arm64:aarch64 | arm64:arm64) ;;
      amd64:* | arm64:*) echo "release-platform: this machine is $(uname -m), not $platform" >&2; exit 1 ;;
      *) usage ;;
    esac
    mkdir -p "$dir"
    # `--format docker` keeps the HEALTHCHECK, which the OCI format drops. The API's build fails unless VERSION equals the
    # crate's version (see its Containerfile); the workflow checks the UI's.
    $podman build --format docker --platform "linux/$platform" -t "epr-release-$part:$version-$platform" \
      --build-arg "VERSION=$version" --build-arg "REVISION=$sha" \
      -f "$root/$project/Containerfile" "$root"
    $podman push --format v2s2 --tls-verify=false --digestfile "$dir/digest" \
      "epr-release-$part:$version-$platform" "docker://$staging:$platform"
    digest="$(cat "$dir/digest")"
    sh "$root/scripts/$smoke" "$staging@$digest" --tls-verify=false
    $skopeo copy --preserve-digests --src-tls-verify=false "docker://$staging@$digest" "dir:$dir/image"
    echo "$platform" >"$dir/platform"
    echo "release-platform: $part for $platform is $digest"
    ;;
  join)
    [ "$#" -ge 3 ] || usage
    version="$1" out="$2"
    shift 2
    whole="epr-release-$part:$version"
    $podman manifest create "$whole" >/dev/null
    for dir in "$@"; do
      platform="$(cat "$dir/platform")" digest="$(cat "$dir/digest")"
      $skopeo copy --preserve-digests --dest-tls-verify=false "dir:$dir/image" "docker://$staging:$platform"
      $podman manifest add --tls-verify=false "$whole" "docker://$staging@$digest" >/dev/null
    done
    $podman manifest push --all --format v2s2 --tls-verify=false --digestfile "$out" "$whole" "docker://$staging:candidate"
    $skopeo inspect --raw --tls-verify=false "docker://$staging@$(cat "$out")" |
      python3 "$root/scripts/check-image-platforms.py" "$@"
    ;;
  *) usage ;;
esac

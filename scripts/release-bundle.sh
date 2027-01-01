#!/bin/sh
# Portable OCI release bundle tooling: archive, provenance, independent SSH signing,
# verification, and registry-free load-and-smoke.
#
# Subcommands:
#   archive <image-ref> <out.oci.tar> [--tls-verify=false]
#   provenance <image-ref> <digest> <version> <commit-sha> <out.provenance.json>
#   sign <digest> <private-key> <signer-id> <out.payload> <out.sig>
#   verify <digest> <allowed-signers> <signer-id> <payload> <sig> [provenance.json]
#   load-and-smoke <api|ui> <archive.oci.tar> <digest> <allowed-signers> <signer-id> <payload> <sig> [provenance.json]
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
NAMESPACE="epr-oci-release"
podman="${PODMAN:-podman}"
skopeo="${SKOPEO:-skopeo}"

usage() {
  echo "usage: release-bundle.sh archive|provenance|sign|verify|load-and-smoke ..." >&2
  exit 2
}

check_digest() {
  case "$1" in
    sha256:????????????????????????????????????????????????????????????????) ;;
    *) echo "release-bundle: '$1' is not a sha256 digest" >&2; exit 2 ;;
  esac
}

# The signature is over a digest, so an offline archive must hold the image of that digest and no other, with every
# blob matching its name (RV-71).
check_archive() { # <archive.oci.tar> <digest>
  python3 -I - "$1" "$2" <<'PY'
import hashlib
import json
import sys
import tarfile

archive, expected = sys.argv[1:]


def refuse(why):
    sys.exit(f"release-bundle: {archive} is not loaded: {why}")


with tarfile.open(archive) as tar:
    files = {}
    for member in tar.getmembers():
        name = member.name.removeprefix("./")
        if member.isdir():
            continue
        if not member.isfile() or name in files:
            refuse(f"it holds a link or the same name twice ({name})")
        files[name] = member

    def read(name):
        if name not in files:
            refuse(f"{name} is missing")
        return tar.extractfile(files[name]).read()

    def blob(descriptor):
        algorithm, _, hexed = str(descriptor.get("digest", "")).partition(":")
        if algorithm != "sha256" or not hexed.isalnum():
            refuse("it names a blob by something other than sha256")
        data = read(f"blobs/sha256/{hexed}")
        if hashlib.sha256(data).hexdigest() != hexed:
            refuse(f"a blob does not match its digest (sha256:{hexed})")
        return data

    top = json.loads(read("index.json")).get("manifests", [])
    if len(top) != 1 or top[0].get("digest") != expected:
        refuse(f"it is not the image of the signed digest {expected}")
    pending = [top[0]]
    while pending:
        document = json.loads(blob(pending.pop()))
        pending.extend(document.get("manifests", []))
        for part in [document.get("config"), *document.get("layers", [])]:
            if part:
                blob(part)
PY
}

cmd="${1:-}"
[ -n "$cmd" ] || usage
shift

case "$cmd" in
  archive)
    [ "$#" -ge 2 ] || usage
    ref="$1"
    out="$2"
    shift 2
    tls_flag=""
    for arg in "$@"; do
      case "$arg" in
        --tls-verify=false) tls_flag="--src-tls-verify=false" ;;
        *) usage ;;
      esac
    done
    mkdir -p "$(dirname "$out")"
    if command -v "$skopeo" >/dev/null 2>&1; then
      # shellcheck disable=SC2086
      $skopeo copy --all --preserve-digests $tls_flag "docker://$ref" "oci-archive:$out"
    else
      $podman save --format oci-archive -o "$out" "$ref"
    fi
    # A bundle that could not be loaded is not published: the archive keeps the digest it was asked for by.
    case "$ref" in
      *@sha256:*) check_archive "$out" "${ref##*@}" ;;
    esac
    echo "release-bundle: archived $ref to $out"
    ;;

  provenance)
    [ "$#" -eq 5 ] || usage
    image_ref="$1" digest="$2" version="$3" sha="$4" out="$5"
    check_digest "$digest"
    mkdir -p "$(dirname "$out")"
    python3 - "$image_ref" "$digest" "$version" "$sha" "$out" <<'PY'
import datetime as dt
import json
import sys

image_ref, digest, version, sha, out = sys.argv[1:]
doc = {
    "_type": "https://in-toto.io/Statement/v1",
    "subject": [
        {
            "name": image_ref,
            "digest": {"sha256": digest.removeprefix("sha256:")},
        }
    ],
    "predicateType": "https://slsa.dev/provenance/v1",
    "predicate": {
        "buildDefinition": {
            "buildType": "https://electronic-patient-record.github.io/oci-release/v1",
            "externalParameters": {
                "version": version,
                "sourceRevision": sha,
            },
        },
        "runDetails": {
            "metadata": {
                "finishedOn": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            }
        },
    },
}
with open(out, "w", encoding="utf-8") as fh:
    json.dump(doc, fh, indent=2)
    fh.write("\n")
PY
    echo "release-bundle: wrote provenance to $out"
    ;;

  sign)
    [ "$#" -eq 5 ] || usage
    digest="$1" key="$2" signer="$3" payload="$4" sig="$5"
    check_digest "$digest"
    mkdir -p "$(dirname "$payload")" "$(dirname "$sig")"
    printf '%s\n' "$digest" >"$payload"
    rm -f "$sig" "$payload.sig"
    ssh-keygen -Y sign -f "$key" -n "$NAMESPACE" "$payload" >/dev/null
    if [ "$payload.sig" != "$sig" ]; then
      mv "$payload.sig" "$sig"
    fi
    echo "release-bundle: signed $digest as $signer -> $sig"
    ;;

  verify)
    [ "$#" -ge 5 ] || usage
    digest="$1" allowed="$2" signer="$3" payload="$4" sig="$5"
    prov="${6:-}"
    check_digest "$digest"
    got="$(tr -d '\r\n' <"$payload")"
    if [ "$got" != "$digest" ]; then
      echo "release-bundle: payload digest '$got' does not match expected '$digest'" >&2
      exit 1
    fi
    ssh-keygen -Y verify -f "$allowed" -I "$signer" -n "$NAMESPACE" -s "$sig" <"$payload" >/dev/null
    if [ -n "$prov" ]; then
      python3 - "$prov" "$digest" <<'PY'
import json
import sys

prov_path, expected = sys.argv[1:]
hex_digest = expected.removeprefix("sha256:")
with open(prov_path, encoding="utf-8") as fh:
    doc = json.load(fh)
subjects = doc.get("subject") or []
if not any((s.get("digest") or {}).get("sha256") == hex_digest for s in subjects):
    print(f"release-bundle: provenance {prov_path} does not match digest {expected}", file=sys.stderr)
    sys.exit(1)
PY
    fi
    echo "release-bundle: verified digest, signature ($signer), and provenance"
    ;;

  load-and-smoke)
    [ "$#" -ge 7 ] || usage
    part="$1" archive="$2" digest="$3" allowed="$4" signer="$5" payload="$6" sig="$7"
    prov="${8:-}"
    sh "$0" verify "$digest" "$allowed" "$signer" "$payload" "$sig" "$prov"
    # The signature is over a digest, so the archive must be the one with that digest, every blob as named (RV-71).
    check_archive "$archive" "$digest"
    loaded_line="$($podman load -i "$archive")"
    loaded_ref="$(printf '%s\n' "$loaded_line" | sed -n 's/^Loaded image: //p; s/^Loaded image(s): //p' | head -n 1)"
    [ -n "$loaded_ref" ] || {
      echo "release-bundle: could not determine loaded image reference from: $loaded_line" >&2
      exit 1
    }
    case "$part" in
      api) sh "$root/scripts/smoke-image.sh" "$loaded_ref" ;;
      ui) sh "$root/scripts/smoke-ui-image.sh" "$loaded_ref" ;;
      *) usage ;;
    esac
    echo "release-bundle: loaded and smoke-tested $loaded_ref from offline archive $archive"
    ;;

  *) usage ;;
esac

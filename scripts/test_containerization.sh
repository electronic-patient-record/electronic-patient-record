#!/bin/sh
# Self-tests for check-containerization.py, check-vuln-scan.py and release-bundle.sh (offline, no Podman or network needed;
# check-containerization.py needs PyYAML).
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM
fails=0

check() { # <what> <expected exit> <command...>
  what="$1"; want="$2"; shift 2
  code=0
  "$@" >/dev/null 2>&1 || code=$?
  if [ "$code" -ne "$want" ]; then
    echo "FAIL $what: expected exit $want, got $code" >&2
    fails=$((fails + 1))
  fi
}

# --- check-containerization.py: the compose policy (RV-50) ---
# Each case is a copy of the files the check reads, with one setting weakened. The check reads the tree it sits in.
tree="$work/tree"
fresh_tree() {
  rm -rf "$tree"
  mkdir -p "$tree"
  (cd "$root" && tar -cf - .containerignore .dockerignore compose.yaml compose.dev.yaml governance containers \
    scripts .github/workflows \
    electronic-patient-record-service-with-rust/src electronic-patient-record-ui-with-svelte/src/env.ts \
    electronic-patient-record-service-with-rust/Containerfile electronic-patient-record-service-with-rust/compose.test.yaml \
    electronic-patient-record-ui-with-svelte/Containerfile) | (cd "$tree" && tar -xf -)
}

mutate() { # <compose file> <python statement on `s`, the services>: rewrite the copy with that change
  python3 - "$tree/$1" "$2" <<'PY'
import sys
import yaml

with open(sys.argv[1], encoding="utf-8") as fh:
    doc = yaml.safe_load(fh)
exec(sys.argv[2], {"s": doc["services"]})
with open(sys.argv[1], "w", encoding="utf-8") as fh:
    yaml.safe_dump(doc, fh, sort_keys=False, width=1000)
PY
}

weakened() { # <what> <compose file> <python statement>: the check must exit 1
  fresh_tree
  mutate "$2" "$3"
  check "$1" 1 python3 "$tree/scripts/check-containerization.py"
}

fresh_tree
check "the compose files as they are pass" 0 python3 "$tree/scripts/check-containerization.py"
fresh_tree
mutate compose.yaml 'pass'
check "a rewritten but unchanged compose.yaml passes" 0 python3 "$tree/scripts/check-containerization.py"

weakened "audit mutation: hardening gone, ports on every address, a privileged UI" compose.yaml '
for name in ("migrate", "api", "ui"):
    for key in ("read_only", "cap_drop", "security_opt"):
        s[name].pop(key)
s["api"]["ports"] = ["0.0.0.0:1241:1241"]
s["ui"]["ports"] = ["0.0.0.0:3000:3000"]
s["ui"]["privileged"] = True'
weakened "api without a read-only root" compose.yaml 'del s["api"]["read_only"]'
weakened "migrate with a writable root" compose.yaml 's["migrate"]["read_only"] = False'
weakened "api keeping capabilities" compose.yaml 'del s["api"]["cap_drop"]'
weakened "ui without no-new-privileges" compose.yaml 'del s["ui"]["security_opt"]'
weakened "postgres without no-new-privileges" compose.yaml 'del s["postgres"]["security_opt"]'
weakened "an unconfined seccomp profile" compose.yaml 's["api"]["security_opt"].append("seccomp=unconfined")'
weakened "a port on every address" compose.yaml 's["api"]["ports"] = ["0.0.0.0:1241:1241"]'
weakened "a bind address that defaults to every address" compose.yaml 's["ui"]["ports"] = ["${EPR_BIND_HOST:-0.0.0.0}:3000:3000"]'
weakened "a port with no address" compose.yaml 's["ui"]["ports"] = ["3000:3000"]'
weakened "a long-form port with no address" compose.yaml 's["ui"]["ports"] = [{"target": 3000, "published": "3000"}]'
weakened "a privileged ui" compose.yaml 's["ui"]["privileged"] = True'
weakened "an added capability" compose.yaml 's["redis"]["cap_add"] = ["SYS_ADMIN"]'
weakened "the host network" compose.yaml 's["ui"]["network_mode"] = "host"'
weakened "the engine socket mounted" compose.yaml 's["api"]["volumes"] = ["/run/podman/podman.sock:/run/podman/podman.sock"]'
weakened "an app running as root" compose.yaml 's["api"]["user"] = "0:0"'
weakened "no process limit" compose.yaml 'del s["postgres"]["pids_limit"]'
weakened "no memory limit" compose.yaml 'del s["ui"]["mem_limit"]'
weakened "no processor limit" compose.yaml 'del s["keycloak"]["cpus"]'
weakened "an executable /tmp" compose.yaml 's["ui"]["tmpfs"] = ["/tmp:size=16m"]'
weakened "a new service with no hardening" compose.yaml 's["extra"] = {"image": s["redis"]["image"], "cpus": 1, "mem_limit": "64m", "pids_limit": 8, "security_opt": ["no-new-privileges:true"]}'
weakened "a renamed app service" compose.yaml 's["web"] = s.pop("ui")'
weakened "the api without its key file settings" compose.yaml 'del s["api"]["environment"]["EPR_CURSOR_KEY_FILE"]'
weakened "a test database on every address" electronic-patient-record-service-with-rust/compose.test.yaml 's["postgres"]["ports"] = ["5432:5432"]'
weakened "an overlay that publishes on every address" compose.dev.yaml 's["postgres"]["ports"] = ["5432:5432"]'
weakened "an overlay that unlocks the api's root" compose.dev.yaml 's["api"] = {"read_only": False}'

# Compose passes a container only settings that something in it reads (RV-68): the API has no Redis cache and no mail.
for key in EPR_REDIS_URL SMTP_HOST; do
  weakened "the api passed $key, which nothing reads" compose.yaml "s[\"api\"][\"environment\"][\"$key\"] = \"x\""
done
weakened "the ui passed a setting it does not declare" compose.yaml 's["ui"]["environment"]["EPR_REDIS_URL"] = "x"'

# The compose UI can be given sign-in (RV-52): the settings of both halves reach their containers.
for key in EPR_OIDC_ISSUER EPR_OIDC_CLIENT_ID EPR_PUBLIC_URL EPR_ENVIRONMENT EPR_ALLOW_INSECURE_COOKIE EPR_TRUST_FORWARDED_PROTO; do
  weakened "the ui without $key" compose.yaml "s[\"ui\"][\"environment\"].pop(\"$key\", None)"
done
for key in EPR_KEYCLOAK_URL EPR_KEYCLOAK_REALM EPR_KEYCLOAK_AUDIENCES EPR_KEYCLOAK_ROLE_MAP EPR_KEYCLOAK_REQUIRE_VERIFIED_EMAIL; do
  weakened "the api without $key" compose.yaml "s[\"api\"][\"environment\"].pop(\"$key\", None)"
done
weakened "an issuer fixed in the file, which the operator cannot set" compose.yaml 's["ui"]["environment"]["EPR_OIDC_ISSUER"] = ""'

# --- check-vuln-scan.py ---
printf '{"Results":[]}\n' >"$work/empty-results.json"
check "empty Results fails coverage" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/empty-results.json" --today 2026-12-26

printf '{"Results":[{"Target":"os","Packages":[]}]}\n' >"$work/zero-pkgs.json"
check "zero packages fails coverage" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/zero-pkgs.json" --today 2026-12-26

printf '{"Results":[{"Target":"os","Packages":[{"Name":"glibc"}]}]}\n' >"$work/clean.json"
check "clean report with packages passes" 0 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/clean.json" --today 2026-12-26

printf '{"Results":[{"Target":"os","Packages":[{"Name":"glibc"}],"Vulnerabilities":[{"VulnerabilityID":"CVE-2026-0001","Severity":"HIGH","PkgName":"glibc","FixedVersion":"2.40"}]}]}\n' >"$work/fixable-high.json"
check "fixable HIGH blocks" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/fixable-high.json" --today 2026-12-26

printf '{"Results":[{"Target":"os","Packages":[{"Name":"glibc"}],"Vulnerabilities":[{"VulnerabilityID":"CVE-2026-0002","Severity":"CRITICAL","PkgName":"glibc","FixedVersion":""}]}]}\n' >"$work/unfixed-crit.json"
check "unfixed CRITICAL without KEV warns and passes" 0 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/unfixed-crit.json" --today 2026-12-26

printf '{"vulnerabilities":[{"cveID":"CVE-2026-0002"}]}\n' >"$work/kev.json"
check "unfixed CRITICAL in KEV blocks" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/unfixed-crit.json" --kev "$work/kev.json" --today 2026-12-26

printf 'id,image,reason,owner,mitigation,expires\nCVE-2026-0001,test:1,no exploit path,maintainers,not exposed,2027-03-01\n' >"$work/exc-valid.csv"
check "valid expiring exception passes" 0 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/fixable-high.json" --image test:1 --exceptions "$work/exc-valid.csv" --today 2026-12-26

printf 'id,image,reason,owner,mitigation,expires\nCVE-2026-0001,test:1,old,maintainers,none,2026-12-01\n' >"$work/exc-expired.csv"
check "expired exception fails" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/fixable-high.json" --image test:1 --exceptions "$work/exc-expired.csv" --today 2026-12-26

printf 'id,image,reason,owner,mitigation,expires\nCVE-2026-0001,test:1,too long,maintainers,none,2028-01-01\n' >"$work/exc-long.csv"
check "exception over 190 days fails" 1 \
  python3 "$root/scripts/check-vuln-scan.py" "$work/fixable-high.json" --image test:1 --exceptions "$work/exc-long.csv" --today 2026-12-26

# --- scan-image.sh: the known-exploited list reaches the check, and its absence fails (RV-51) ---
# A trivy that writes the report we give it, and a curl that serves the list we give it: no network.
bin="$work/bin"
mkdir -p "$bin"
cat >"$bin/trivy" <<'SH'
#!/bin/sh
[ "$1" = "--version" ] && { echo "Version: 0.77.0"; exit 0; }
while [ "$#" -gt 0 ]; do
  [ "$1" = "--output" ] && cp "$FAKE_REPORT" "$2"
  shift
done
SH
cat >"$bin/curl" <<'SH'
#!/bin/sh
[ -n "${FAKE_KEV:-}" ] || exit 22
while [ "$#" -gt 0 ]; do
  [ "$1" = "-o" ] && cp "$FAKE_KEV" "$2"
  shift
done
SH
chmod +x "$bin/trivy" "$bin/curl"
printf '{"vulnerabilities":[{"cveID":"CVE-2026-9999"}]}\n' >"$work/kev-other.json"
printf '{"vulnerabilities":[]}\n' >"$work/kev-empty.json"
printf '<html>Access Denied</html>\n' >"$work/kev-page.json"

scan() { # <report> <list curl serves, or ""> [EPR_KEV_FILE]
  env PATH="$bin:$PATH" FAKE_REPORT="$1" FAKE_KEV="$2" EPR_KEV_FILE="${3:-}" \
    sh "$root/scripts/scan-image.sh" example.invalid/image:1
}

check "a listed, unfixed CRITICAL blocks the scan" 1 scan "$work/unfixed-crit.json" "$work/kev.json"
check "a listed one blocks with the list given as a file" 1 scan "$work/unfixed-crit.json" "" "$work/kev.json"
check "an unlisted one does not" 0 scan "$work/unfixed-crit.json" "$work/kev-other.json"
check "a list that cannot be fetched fails the scan" 1 scan "$work/clean.json" ""
check "an empty list fails the scan" 1 scan "$work/clean.json" "$work/kev-empty.json"
check "a page instead of the list fails the scan" 1 scan "$work/clean.json" "$work/kev-page.json"
check "a list file that is not there fails the scan" 1 scan "$work/clean.json" "$work/kev-other.json" "$work/absent.json"

rescan() { # <EPR_RESCAN_IMAGES>
  env PATH="$bin:$PATH" FAKE_REPORT="$work/clean.json" FAKE_KEV="$work/kev-other.json" EPR_KEV_FILE="" \
    EPR_RESCAN_IMAGES="$1" EPR_RESCAN_OUT="$work/rescan" sh "$root/scripts/rescan-released-images.sh"
}

check "a rescan with no images fails" 1 rescan ""
check "a rescan with only blanks fails" 1 rescan "  "
check "a rescan of a clean image passes" 0 rescan example.invalid/image@sha256:0

# --- release-bundle.sh sign/verify/provenance ---
digest="sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
wrong="sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
ssh-keygen -q -t ed25519 -N "" -C "test@example.invalid" -f "$work/release_key"
printf 'test@example.invalid namespaces="epr-oci-release" %s\n' "$(cat "$work/release_key.pub")" >"$work/allowed_signers"

check "provenance writes valid JSON" 0 \
  sh "$root/scripts/release-bundle.sh" provenance ghcr.io/example/epr "$digest" 0.8.0 deadbeef "$work/prov.json"
check "sign writes detached signature" 0 \
  sh "$root/scripts/release-bundle.sh" sign "$digest" "$work/release_key" test@example.invalid "$work/payload" "$work/payload.sig"
check "verify succeeds for matching digest, signer, and provenance" 0 \
  sh "$root/scripts/release-bundle.sh" verify "$digest" "$work/allowed_signers" test@example.invalid "$work/payload" "$work/payload.sig" "$work/prov.json"
check "verify fails for mismatched digest" 1 \
  sh "$root/scripts/release-bundle.sh" verify "$wrong" "$work/allowed_signers" test@example.invalid "$work/payload" "$work/payload.sig" "$work/prov.json"
check "verify fails for wrong signer" 255 \
  sh "$root/scripts/release-bundle.sh" verify "$digest" "$work/allowed_signers" other@example.invalid "$work/payload" "$work/payload.sig" "$work/prov.json"

[ "$fails" -eq 0 ] || { echo "$fails containerization test(s) failed" >&2; exit 1; }
echo "containerization tests passed"

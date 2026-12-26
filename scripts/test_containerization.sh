#!/bin/sh
# Self-tests for check-vuln-scan.py and release-bundle.sh (offline, no Podman or network needed).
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

#!/bin/sh
# Start a built image of the clinician UI under full runtime restrictions and verify:
#   - non-root UID:GID 1000:1000 (via node process.getuid/getgid, no shell or `id` needed)
#   - read-only rootfs, /tmp noexec/nosuid/nodev, cap-drop ALL, no-new-privileges, CPU/memory/pids limits
#   - public page responds over HTTP
#   - container health probe via `/usr/local/bin/node` passes
#   - DNS resolution and verified TLS handshake to an ephemeral HTTPS peer on the same network
#   - graceful shutdown (`podman stop -t 10`)
#
#   sh scripts/smoke-ui-image.sh <image> [--tls-verify=false]
set -eu
image="${1:?usage: smoke-ui-image.sh <image> [--tls-verify=false]}"
pull="${2:-}"
run="epr-smoke-ui-$$"
work="$(mktemp -d)"

cleanup() {
  podman rm -f "$run" "$run-peer" >/dev/null 2>&1 || true
  podman secret rm "$run-ca" >/dev/null 2>&1 || true
  podman network rm "$run" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

fail() {
  echo "smoke-ui-image: $1" >&2
  podman logs "$run" 2>&1 | tail -30 >&2 || true
  exit 1
}

(
  cd "$work"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=epr-ui-smoke-ca" \
    -keyout ca.key -out ca.pem 2>/dev/null
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=$run-peer" \
    -keyout server.key -out server.csr 2>/dev/null
  printf 'subjectAltName=DNS:%s\n' "$run-peer" >ext
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 -extfile ext -out server.pem 2>/dev/null
)

podman network create "$run" >/dev/null
podman secret create "$run-ca" "$work/ca.pem" >/dev/null

# Ephemeral HTTPS peer using the same UI image so DNS + TLS are checked with zero extra images.
# shellcheck disable=SC2086
podman run -d ${pull} --name "$run-peer" --network "$run" \
  --read-only --tmpfs /tmp:size=8m,noexec,nosuid,nodev --cap-drop ALL --security-opt no-new-privileges \
  --cpus 0.25 --memory 128m --pids-limit 64 \
  -e "TLS_CERT=$(cat "$work/server.pem")" -e "TLS_KEY=$(cat "$work/server.key")" \
  "$image" /usr/local/bin/node -e \
  'const https=require("node:https");https.createServer({cert:process.env.TLS_CERT,key:process.env.TLS_KEY},(q,s)=>{s.writeHead(200);s.end("ok")}).listen(8443,"0.0.0.0")' \
  >/dev/null

# shellcheck disable=SC2086 # $pull is one flag or nothing
podman run -d ${pull} --name "$run" --network "$run" \
  --read-only --tmpfs /tmp:size=16m,noexec,nosuid,nodev --cap-drop ALL --security-opt no-new-privileges \
  --cpus 0.5 --memory 256m --pids-limit 128 \
  --secret "$run-ca,type=mount,target=/run/secrets/ca.pem,uid=1000,gid=1000,mode=0444" \
  -p 127.0.0.1::3000 \
  -e EPR_API_URL=http://127.0.0.1:9 \
  -e NODE_EXTRA_CA_CERTS=/run/secrets/ca.pem \
  "$image" >/dev/null

address="$(podman port "$run" 3000/tcp | head -n 1)"
i=0
until curl -fsS -o /dev/null "http://$address/en-001/accessibility" 2>/dev/null; do
  i=$((i + 1))
  [ "$i" -lt 60 ] || fail "a public page did not answer"
  [ "$(podman inspect -f '{{.State.Status}}' "$run")" != exited ] || fail "the UI stopped"
  sleep 1
done

uid_gid="$(podman exec "$run" /usr/local/bin/node -p 'process.getuid() + ":" + process.getgid()')"
[ "$uid_gid" = "1000:1000" ] || fail "expected UID:GID 1000:1000, got '$uid_gid'"

podman exec "$run" /usr/local/bin/node -e \
  "fetch('http://127.0.0.1:3000/').then(r=>process.exit(r.status<500?0:1),()=>process.exit(1))" \
  || fail "the UI health probe failed"

# Exercise DNS resolution (by container name) and TLS certificate verification (against NODE_EXTRA_CA_CERTS).
i=0
until podman exec "$run" /usr/local/bin/node -e \
  "fetch('https://$run-peer:8443/').then(r=>process.exit(r.status===200?0:1),()=>process.exit(1))" >/dev/null 2>&1; do
  i=$((i + 1))
  [ "$i" -lt 30 ] || fail "DNS/TLS probe to https://$run-peer:8443/ failed"
  sleep 0.5
done

# Verify graceful shutdown on SIGTERM.
podman stop -t 10 "$run" >/dev/null || fail "graceful stop failed"
exit_code="$(podman inspect -f '{{.State.ExitCode}}' "$run")"
[ "$exit_code" = "0" ] || fail "unexpected exit code after graceful stop: $exit_code"

echo "smoke-ui-image: $image passed read-only, UID:GID 1000:1000, health probe, DNS/TLS, and graceful-stop checks"

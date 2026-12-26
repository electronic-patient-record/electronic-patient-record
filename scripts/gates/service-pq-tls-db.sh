#!/bin/sh
# Gate service-pq-tls-db (HO-4, PQ-11): the one definition, run by .github/workflows/ci.yml and scripts/ci-local.sh.
#
# The service reaches a PostgreSQL 19 over TLS that allows only the hybrid key exchange X25519MLKEM768, and runs its
# migrations there (spec/post-quantum-cryptography/project.md). A client that offered only classical groups could not
# finish the handshake, and a connection without TLS is refused by pg_hba.conf, so a migrated database proves the
# hybrid was used. Throwaway certificates and a throwaway container; both are removed on exit. Needs podman and
# openssl. EPR_PQ_TLS_PORT sets the loopback port (default 5571).
set -eu
cd "$(dirname "$0")/../.."
root="$(pwd)"
port="${EPR_PQ_TLS_PORT:-5571}"
name="epr-pq-tls-db-$$"
work="$(mktemp -d)"
clean_up() {
  podman rm -f "$name" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap clean_up EXIT
trap 'clean_up; exit 130' INT TERM

# A CA and a server certificate for 127.0.0.1, for one day. P-256 signatures: the key exchange is under test here.
(
  cd "$work"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=epr-pq-tls-test-ca" \
    -keyout ca.key -out ca.pem 2>/dev/null
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=127.0.0.1" \
    -keyout server.key -out server.csr 2>/dev/null
  printf 'subjectAltName=IP:127.0.0.1\n' >ext
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 -extfile ext -out server.pem 2>/dev/null
)

# The certificate and key go in as environment values, not a mount (a Podman VM may not share the temporary
# directory); the entrypoint's root step writes them for the postgres user. Only TLS 1.3 with X25519MLKEM768; local
# socket connections (the image's own set-up) are trusted, TCP without TLS is rejected.
podman run -d --name "$name" -p "127.0.0.1:$port:5432" \
  -e POSTGRES_USER=loco -e POSTGRES_PASSWORD=loco -e POSTGRES_DB=epr_pq_tls \
  -e "EPR_TLS_CERT=$(cat "$work/server.pem")" -e "EPR_TLS_KEY=$(cat "$work/server.key")" \
  "${EPR_POSTGRES_IMAGE:-docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8}" sh -c '
    printf "%s\n" "$EPR_TLS_CERT" >/tmp/server.pem
    printf "%s\n" "$EPR_TLS_KEY" >/tmp/server.key
    printf "local all all trust\nhostssl all all all scram-sha-256\nhostnossl all all all reject\n" >/tmp/pg_hba.conf
    chown postgres:postgres /tmp/server.pem /tmp/server.key /tmp/pg_hba.conf
    chmod 600 /tmp/server.key
    exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.pem -c ssl_key_file=/tmp/server.key \
      -c ssl_min_protocol_version=TLSv1.3 -c ssl_groups=X25519MLKEM768 -c hba_file=/tmp/pg_hba.conf
  ' >/dev/null

# Ready when the server answers on TCP (the image's first start restarts it once, on the socket only).
tries=0
until podman exec "$name" pg_isready -h 127.0.0.1 -U loco -d epr_pq_tls >/dev/null 2>&1; do
  tries=$((tries + 1))
  if [ "$tries" -gt 60 ]; then
    podman logs "$name" >&2 || true
    echo "service-pq-tls-db: PostgreSQL did not start" >&2
    exit 2
  fi
  sleep 1
done

groups="$(podman exec "$name" psql -U loco -d epr_pq_tls -Atc 'SHOW ssl_groups')"
if [ "$groups" != "X25519MLKEM768" ]; then
  echo "service-pq-tls-db: the server allows '$groups', not X25519MLKEM768 alone" >&2
  exit 1
fi

# A client offering only the classical X25519 is refused in the handshake (OpenSSL 1.1.1 or later can ask).
classical="$(echo | openssl s_client -starttls postgres -connect "127.0.0.1:$port" -tls1_3 -groups X25519 2>&1 || true)"
if printf '%s' "$classical" | grep -q 'Cipher is TLS_'; then
  printf '%s\n' "$classical" >&2
  echo "service-pq-tls-db: a classical-only client was let in" >&2
  exit 1
fi
if ! printf '%s' "$classical" | grep -q 'alert handshake failure'; then
  printf '%s\n' "$classical" >&2
  echo "service-pq-tls-db: could not show the classical client refused" >&2
  exit 2
fi

cd "$root/electronic-patient-record-service-with-rust"
if ! DB_URL="postgres://loco:loco@127.0.0.1:$port/epr_pq_tls?sslmode=verify-full&sslrootcert=$work/ca.pem" \
  cargo run --locked --quiet -- db migrate >"$work/migrate.log" 2>&1; then
  tail -40 "$work/migrate.log" >&2
  echo "service-pq-tls-db: the service could not migrate over the hybrid-only connection" >&2
  exit 1
fi

# Migrated: the service's connection used TLS 1.3 with the hybrid, the only way in.
applied="$(podman exec "$name" psql -U loco -d epr_pq_tls -Atc 'SELECT count(*) FROM _sqlx_migrations WHERE success')"
if [ "${applied:-0}" -lt 1 ]; then
  echo "service-pq-tls-db: no migration was applied" >&2
  exit 1
fi
echo "service-pq-tls-db: $applied migrations applied over TLS 1.3 with X25519MLKEM768 only"

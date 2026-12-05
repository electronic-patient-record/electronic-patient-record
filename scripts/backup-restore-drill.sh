#!/bin/sh
# Backup and restore drill for the Electronic Patient Record PostgreSQL database (AS-7 / NFR-3).
#
# Takes a custom-format pg_dump of SOURCE_DB_URL, restores it into an EMPTY scratch TARGET_DB_URL, and compares the
# two: every table's rows (count and a digest of their contents), every sequence, trigger and function. With
# --service-binary it then starts that service on the restored database and asks it to verify the audit chain, with
# the environment it is run in (EPR_INTEGRITY_MAC_KEY among it). It prints a record with the times, for a person to sign.
#
# What it cannot show: a dump holds nothing written after it began, so this is no point-in-time recovery and says
# nothing about a recovery point of minutes. Stop writes to the source for the drill: a source that changes while it
# runs fails it. The target must be empty, so a live database is refused.

set -eu

usage() {
  cat <<'EOF'
Usage: sh scripts/backup-restore-drill.sh [options]

Options:
  --source-url URL       Source PostgreSQL URL (or set SOURCE_DB_URL)
  --target-url URL       Empty scratch target PostgreSQL URL (or set TARGET_DB_URL)
  --keep-dump PATH       Keep the custom-format dump at PATH instead of deleting it
  --service-binary PATH  Optional electronic-patient-record binary, started on the target for /api/audit/verify
  --verify-token TOKEN   Optional Bearer token (or set VERIFY_TOKEN) for /api/audit/verify
  --dry-run              Validate arguments and print planned steps without touching any database
  -h, --help             Show this help
EOF
}

SOURCE_URL="${SOURCE_DB_URL:-}"
TARGET_URL="${TARGET_DB_URL:-}"
KEEP_DUMP=""
SERVICE_BINARY="${SERVICE_BINARY:-}"
VERIFY_TOKEN="${VERIFY_TOKEN:-}"
DRY_RUN=0

while [ $# -gt 0 ]; do
  case "$1" in
    --source-url)
      [ $# -ge 2 ] || { echo "error: --source-url requires a value" >&2; exit 2; }
      SOURCE_URL="$2"
      shift 2
      ;;
    --target-url)
      [ $# -ge 2 ] || { echo "error: --target-url requires a value" >&2; exit 2; }
      TARGET_URL="$2"
      shift 2
      ;;
    --keep-dump)
      [ $# -ge 2 ] || { echo "error: --keep-dump requires a value" >&2; exit 2; }
      KEEP_DUMP="$2"
      shift 2
      ;;
    --service-binary)
      [ $# -ge 2 ] || { echo "error: --service-binary requires a value" >&2; exit 2; }
      SERVICE_BINARY="$2"
      shift 2
      ;;
    --verify-token)
      [ $# -ge 2 ] || { echo "error: --verify-token requires a value" >&2; exit 2; }
      VERIFY_TOKEN="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [ -z "$SOURCE_URL" ] || [ -z "$TARGET_URL" ]; then
  echo "error: both --source-url (or SOURCE_DB_URL) and --target-url (or TARGET_DB_URL) are required" >&2
  exit 2
fi

if [ "$SOURCE_URL" = "$TARGET_URL" ]; then
  echo "error: refusing to restore onto the source database (source and target URLs are identical)" >&2
  exit 2
fi

need_tool() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "error: required tool not found in PATH: $1" >&2
    exit 1
  fi
}

hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "unavailable"
  fi
}

# One line per thing compared: kind, name, then what must be the same in both databases.
fingerprint() { # <url>
  PGTZ=UTC PGDATESTYLE=ISO psql "$1" -X -Atq -v ON_ERROR_STOP=1 <<'SQL'
SELECT format('SELECT %L || count(*) || '' '' || coalesce(md5(string_agg(md5(t::text), '''' ORDER BY md5(t::text))), ''-'') FROM ONLY %I.%I t;',
              'table ' || n.nspname || '.' || c.relname || ' ', n.nspname, c.relname)
  FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
 WHERE c.relkind = 'r' AND n.nspname NOT IN ('pg_catalog', 'information_schema')
 ORDER BY n.nspname, c.relname
\gexec
SELECT 'sequence ' || schemaname || '.' || sequencename || ' ' || coalesce(last_value::text, '-')
  FROM pg_sequences ORDER BY schemaname, sequencename;
SELECT 'trigger ' || n.nspname || '.' || c.relname || '.' || t.tgname || ' ' || t.tgenabled::text || ' ' || md5(pg_get_triggerdef(t.oid))
  FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace
 WHERE NOT t.tgisinternal ORDER BY 1;
SELECT 'function ' || n.nspname || '.' || p.proname || '(' || pg_get_function_identity_arguments(p.oid) || ') ' || md5(coalesce(p.prosrc, ''))
  FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
 WHERE n.nspname NOT IN ('pg_catalog', 'information_schema') ORDER BY 1;
SQL
}

if [ "$DRY_RUN" -eq 1 ]; then
  echo "dry-run: backup-restore drill plan"
  echo "  1. refuse a target that is not empty"
  echo "  2. fingerprint the source; pg_dump --format=custom --no-owner --no-privileges; fingerprint it again"
  echo "  3. sha256 checksum of dump"
  echo "  4. pg_restore --no-owner --no-privileges --exit-on-error into the empty target"
  echo "  5. compare every table's rows, every sequence, trigger and function"
  if [ -n "$SERVICE_BINARY" ]; then
    echo "  6. start $SERVICE_BINARY on the target and GET /api/audit/verify"
  fi
  exit 0
fi

need_tool pg_dump
need_tool pg_restore
need_tool psql

WORK="$(mktemp -d "${TMPDIR:-/tmp}/epr-backup-drill.XXXXXX")"
SERVICE_PID=""
trap '[ -z "$SERVICE_PID" ] || kill "$SERVICE_PID" 2>/dev/null || true; rm -rf "$WORK"' EXIT INT TERM
[ -z "$SERVICE_BINARY" ] || [ -x "$SERVICE_BINARY" ] || { echo "error: not a program: $SERVICE_BINARY" >&2; exit 2; }
DUMP_FILE="${KEEP_DUMP:-$WORK/drill.dump}"

# Before anything is written: the target holds no table. This also refuses the source under another spelling.
in_target="$(psql "$TARGET_URL" -X -Atq -v ON_ERROR_STOP=1 -c "SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.relkind IN ('r','p') AND n.nspname NOT IN ('pg_catalog','information_schema');")"
if [ "$in_target" != "0" ]; then
  echo "error: refusing to restore: the target is not empty ($in_target tables)" >&2
  exit 2
fi

STARTED_AT="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
fingerprint "$SOURCE_URL" >"$WORK/source-before"
DUMP_START="$(date +%s)"
DUMP_STARTED_AT="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
# A dump holds patient data: only its owner may read it.
(umask 077 && pg_dump --format=custom --no-owner --no-privileges --file "$DUMP_FILE" "$SOURCE_URL")
DUMP_SECONDS=$(($(date +%s) - DUMP_START))
fingerprint "$SOURCE_URL" >"$WORK/source"
if ! cmp -s "$WORK/source-before" "$WORK/source"; then
  echo "error: the source changed while it was dumped: stop writes to it and run the drill again" >&2
  exit 1
fi
DUMP_BYTES="$(wc -c <"$DUMP_FILE" | tr -d ' ')"
DUMP_SHA256="$(hash_file "$DUMP_FILE")"

RECOVERY_START="$(date +%s)"
pg_restore --no-owner --no-privileges --exit-on-error --dbname "$TARGET_URL" "$DUMP_FILE"
RESTORE_SECONDS=$(($(date +%s) - RECOVERY_START))
# For scripts/test_backup_restore_drill.sh only: damage the restored copy, to see that the comparison notices.
if [ -n "${DRILL_TEST_AFTER_RESTORE:-}" ]; then
  psql "$TARGET_URL" -X -q -v ON_ERROR_STOP=1 -c "$DRILL_TEST_AFTER_RESTORE" >/dev/null
fi

fingerprint "$TARGET_URL" >"$WORK/target"
FAILED=0
if cmp -s "$WORK/source" "$WORK/target"; then
  COMPARISON="the same"
else
  COMPARISON="DIFFERENT"
  FAILED=1
fi

# What the drill is meant to bring back. None of a kind in the source means the drill did not show it.
rows() { # <url> <table>; counts a partitioned table through its partitions, which `audit_events` is
  if [ "$(psql "$1" -X -Atq -c "SELECT to_regclass('public.$2') IS NOT NULL;")" != t ]; then
    echo "no table"
  else
    psql "$1" -X -Atq -v ON_ERROR_STOP=1 -c "SELECT count(*) FROM public.$2;"
  fi
}
EVIDENCE=""
for tbl in patient_versions result_versions result_signoffs axa_outbox_events axa_outbox_owed audit_events; do
  had="$(rows "$SOURCE_URL" "$tbl")"
  got="$(rows "$TARGET_URL" "$tbl")"
  case "$had" in
    0 | "no table") verdict="NOT SHOWN (none in the source)" ;;
    "$got") verdict="OK" ;;
    *) verdict="FAIL" FAILED=1 ;;
  esac
  EVIDENCE="${EVIDENCE}
| \`${tbl}\` | ${had} | ${got} | ${verdict} |"
done

VERIFY_STATUS="NOT RUN (pass --service-binary)"
if [ -n "$SERVICE_BINARY" ]; then
  need_tool curl
  need_tool python3
  port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
  DB_URL="$TARGET_URL" PORT="$port" "$SERVICE_BINARY" start >"$WORK/service.log" 2>&1 &
  SERVICE_PID=$!
  # The service listens on the name `localhost`, which may be ::1 only.
  base="http://localhost:$port"
  i=0
  while [ "$i" -lt 60 ] && ! curl -fsS -o /dev/null "$base/_health/live" 2>/dev/null; do
    kill -0 "$SERVICE_PID" 2>/dev/null || break
    i=$((i + 1))
    sleep 1
  done
  if [ -n "$VERIFY_TOKEN" ]; then
    code="$(curl -sS -o "$WORK/verify" -w '%{http_code}' -H "Authorization: Bearer ${VERIFY_TOKEN}" "$base/api/audit/verify" 2>/dev/null)" || code=000
  else
    code="$(curl -sS -o "$WORK/verify" -w '%{http_code}' "$base/api/audit/verify" 2>/dev/null)" || code=000
  fi
  if [ "$code" = 200 ] && grep -q '"intact": *true' "$WORK/verify"; then
    keyed="unkeyed"
    if grep -q '"keyed": *true' "$WORK/verify"; then keyed="keyed"; fi
    VERIFY_STATUS="intact, ${keyed} chain, by the service on the restored database"
  else
    VERIFY_STATUS="FAIL (HTTP ${code}): $(head -c 300 "$WORK/verify" 2>/dev/null || tail -n 3 "$WORK/service.log")"
    FAILED=1
  fi
fi
RECOVERY_SECONDS=$(($(date +%s) - RECOVERY_START))

cat <<EOF
# Backup and restore drill record

- Started (UTC): ${STARTED_AT}
- Dump size (bytes): ${DUMP_BYTES}
- Dump SHA-256: \`${DUMP_SHA256}\`
- Dump elapsed (s): ${DUMP_SECONDS}
- Restore elapsed (s): ${RESTORE_SECONDS}
- Restore and checks elapsed (s): ${RECOVERY_SECONDS} (not the time to bring a service back: no server was built, no one was told)
- Loss: everything written after ${DUMP_STARTED_AT}, when the dump began, would be lost
- Every table's rows, every sequence, trigger and function: ${COMPARISON}
- Audit chain verification: ${VERIFY_STATUS}
- Operator: <fill in>
- Witness: <fill in>

| What must come back | Source rows | Restored rows | Check |
|---|---:|---:|---|${EVIDENCE}
EOF

if [ "$COMPARISON" = "DIFFERENT" ]; then
  echo
  echo "Differences (source <, restored >):"
  diff "$WORK/source" "$WORK/target" | head -40 || true
fi
if [ "$FAILED" -ne 0 ]; then
  echo "error: backup-restore drill failed verification checks" >&2
  exit 1
fi

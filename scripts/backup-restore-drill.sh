#!/bin/sh
# Backup and restore drill for the Electronic Patient Record PostgreSQL database (AS-7 / NFR-3).
#
# Takes a custom-format pg_dump of SOURCE_DB_URL, restores it into a clean scratch TARGET_DB_URL,
# measures restore duration (RTO), verifies table row-count parity and audit_events trigger presence,
# and optionally calls GET /api/audit/verify on a service instance pointing at the restored database.
#
# Never point --target-url at a live or source database: the script refuses when source and target
# URLs match, and pg_restore runs with --clean --if-exists.

set -eu

usage() {
  cat <<'EOF'
Usage: sh scripts/backup-restore-drill.sh [options]

Options:
  --source-url URL       Source PostgreSQL URL (or set SOURCE_DB_URL)
  --target-url URL       Clean scratch target PostgreSQL URL (or set TARGET_DB_URL)
  --keep-dump PATH       Keep the custom-format dump at PATH instead of deleting it
  --verify-api-url URL   Optional API base URL wired to TARGET_DB_URL for /api/audit/verify
  --verify-token TOKEN   Optional Bearer token (or set VERIFY_TOKEN) for /api/audit/verify
  --dry-run              Validate arguments and print planned steps without touching any database
  -h, --help             Show this help
EOF
}

SOURCE_URL="${SOURCE_DB_URL:-}"
TARGET_URL="${TARGET_DB_URL:-}"
KEEP_DUMP=""
VERIFY_API_URL="${VERIFY_API_URL:-}"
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
    --verify-api-url)
      [ $# -ge 2 ] || { echo "error: --verify-api-url requires a value" >&2; exit 2; }
      VERIFY_API_URL="$2"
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

TABLES="_sqlx_migrations patient_versions result_versions result_signoffs outbox_events audit_events"

if [ "$DRY_RUN" -eq 1 ]; then
  echo "dry-run: backup-restore drill plan"
  echo "  1. pg_dump --format=custom --no-owner --no-privileges from source"
  echo "  2. sha256 checksum of dump"
  echo "  3. pg_restore --clean --if-exists --no-owner --no-privileges --exit-on-error into scratch target"
  echo "  4. row-count parity check on: $TABLES"
  echo "  5. verify non-internal triggers remain present on audit_events"
  if [ -n "$VERIFY_API_URL" ]; then
    echo "  6. GET ${VERIFY_API_URL%/}/api/audit/verify"
  fi
  exit 0
fi

need_tool pg_dump
need_tool pg_restore
need_tool psql

if [ -n "$KEEP_DUMP" ]; then
  DUMP_FILE="$KEEP_DUMP"
  CLEANUP_DUMP=0
else
  DUMP_FILE="$(mktemp "${TMPDIR:-/tmp}/epr-backup-drill.XXXXXX.dump")"
  CLEANUP_DUMP=1
fi

cleanup() {
  if [ "$CLEANUP_DUMP" -eq 1 ] && [ -f "$DUMP_FILE" ]; then
    rm -f "$DUMP_FILE"
  fi
}
trap cleanup EXIT INT TERM

STARTED_AT="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
DUMP_START="$(date +%s)"
pg_dump --format=custom --no-owner --no-privileges --file "$DUMP_FILE" "$SOURCE_URL"
DUMP_END="$(date +%s)"
DUMP_SECONDS=$((DUMP_END - DUMP_START))
DUMP_BYTES="$(wc -c < "$DUMP_FILE" | tr -d ' ')"
DUMP_SHA256="$(hash_file "$DUMP_FILE")"

RESTORE_START="$(date +%s)"
pg_restore --clean --if-exists --no-owner --no-privileges --exit-on-error --dbname "$TARGET_URL" "$DUMP_FILE"
RESTORE_END="$(date +%s)"
RESTORE_SECONDS=$((RESTORE_END - RESTORE_START))

PARITY_FAILED=0
PARITY_REPORT=""

for tbl in $TABLES; do
  src_exists="$(psql "$SOURCE_URL" -Atq -c "SELECT to_regclass('public.${tbl}') IS NOT NULL;")"
  tgt_exists="$(psql "$TARGET_URL" -Atq -c "SELECT to_regclass('public.${tbl}') IS NOT NULL;")"
  if [ "$src_exists" != "$tgt_exists" ]; then
    PARITY_REPORT="${PARITY_REPORT}
| \`${tbl}\` | exists=${src_exists} | exists=${tgt_exists} | FAIL |"
    PARITY_FAILED=1
    continue
  fi
  if [ "$src_exists" = "f" ]; then
    PARITY_REPORT="${PARITY_REPORT}
| \`${tbl}\` | absent | absent | SKIP |"
    continue
  fi
  src_count="$(psql "$SOURCE_URL" -Atq -c "SELECT count(*) FROM public.${tbl};")"
  tgt_count="$(psql "$TARGET_URL" -Atq -c "SELECT count(*) FROM public.${tbl};")"
  if [ "$src_count" = "$tgt_count" ]; then
    PARITY_REPORT="${PARITY_REPORT}
| \`${tbl}\` | ${src_count} | ${tgt_count} | OK |"
  else
    PARITY_REPORT="${PARITY_REPORT}
| \`${tbl}\` | ${src_count} | ${tgt_count} | FAIL |"
    PARITY_FAILED=1
  fi
done

TRIGGER_COUNT="$(psql "$TARGET_URL" -Atq -c "SELECT count(*) FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid WHERE c.relname = 'audit_events' AND NOT t.tgisinternal;")"
TRIGGER_STATUS="OK"
if [ -z "$TRIGGER_COUNT" ] || [ "$TRIGGER_COUNT" -lt 1 ]; then
  TRIGGER_STATUS="FAIL"
  PARITY_FAILED=1
fi

VERIFY_STATUS="not run (pass --verify-api-url to check /api/audit/verify)"
if [ -n "$VERIFY_API_URL" ]; then
  need_tool curl
  verify_endpoint="${VERIFY_API_URL%/}/api/audit/verify"
  if [ -n "$VERIFY_TOKEN" ]; then
    verify_body="$(curl -fsS -H "Authorization: Bearer ${VERIFY_TOKEN}" "$verify_endpoint")"
  else
    verify_body="$(curl -fsS "$verify_endpoint")"
  fi
  case "$verify_body" in
    *'"ok":true'*|*'"ok": true'*)
      VERIFY_STATUS="OK (${verify_endpoint})"
      ;;
    *)
      VERIFY_STATUS="FAIL (${verify_endpoint}: unexpected body)"
      PARITY_FAILED=1
      ;;
  esac
fi

cat <<EOF
# Backup and restore drill record

- Started (UTC): ${STARTED_AT}
- Dump size (bytes): ${DUMP_BYTES}
- Dump SHA-256: \`${DUMP_SHA256}\`
- Dump elapsed (s): ${DUMP_SECONDS}
- Restore elapsed / measured RTO (s): ${RESTORE_SECONDS}
- \`audit_events\` immutability triggers present: ${TRIGGER_COUNT} (${TRIGGER_STATUS})
- Audit chain verification: ${VERIFY_STATUS}
- Operator: <fill in>
- Witness: <fill in>

| Table | Source rows | Restored rows | Check |
|---|---:|---:|---|${PARITY_REPORT}
EOF

if [ "$PARITY_FAILED" -ne 0 ]; then
  echo "error: backup-restore drill failed verification checks" >&2
  exit 1
fi

#!/bin/sh
# Offline tests for scripts/backup-restore-drill.sh (no PostgreSQL required).

set -eu

SCRIPT="scripts/backup-restore-drill.sh"

# 1. Valid POSIX shell syntax.
sh -n "$SCRIPT"

# 2. --help succeeds and prints usage.
out="$(sh "$SCRIPT" --help)"
case "$out" in
  *"--source-url"*--target-url*) ;;
  *) echo "FAIL: --help missing expected options" >&2; exit 1 ;;
esac

# 3. Missing URLs fail with exit code 2.
if sh "$SCRIPT" >/dev/null 2>&1; then
  echo "FAIL: missing URLs should fail" >&2
  exit 1
fi

# 4. Identical source and target URLs are refused to prevent clobbering a live database.
if sh "$SCRIPT" \
  --source-url "postgres://user:pass@127.0.0.1:5432/epr" \
  --target-url "postgres://user:pass@127.0.0.1:5432/epr" \
  --dry-run >/dev/null 2>&1; then
  echo "FAIL: identical source and target URLs should be refused" >&2
  exit 1
fi

# 5. Distinct URLs in --dry-run succeed and print the verification plan.
plan="$(sh "$SCRIPT" \
  --source-url "postgres://user:pass@127.0.0.1:5432/epr" \
  --target-url "postgres://user:pass@127.0.0.1:5543/epr_restore" \
  --verify-api-url "http://127.0.0.1:1241" \
  --dry-run)"
case "$plan" in
  *"pg_dump"*"pg_restore"*"audit_events"*"/api/audit/verify"*) ;;
  *) echo "FAIL: --dry-run output missing planned steps: $plan" >&2; exit 1 ;;
esac

echo "ok: test_backup_restore_drill.sh"

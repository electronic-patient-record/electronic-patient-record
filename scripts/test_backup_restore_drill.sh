#!/bin/sh
# Tests for scripts/backup-restore-drill.sh. The first part needs no PostgreSQL. The second runs the drill on a
# throwaway Postgres 19: the one installed here, or else in the pinned postgres:19 image under Podman. With neither it
# says SKIP and exits 77, as automake's tests do, so that no caller calls a restore that did not run a pass (AD-64).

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
  --service-binary "target/debug/electronic-patient-record" \
  --dry-run)"
case "$plan" in
  *"pg_dump"*"pg_restore"*"trigger"*"/api/audit/verify"*) ;;
  *) echo "FAIL: --dry-run output missing planned steps: $plan" >&2; exit 1 ;;
esac

# 6. On a real PostgreSQL.
# shellcheck disable=SC2034,SC2154,SC1091 # shared with scratch-db.sh
# shellcheck disable=SC2034,SC2154 # root and logs are read by scratch-db.sh, which sets why, pg_bin and admin_url
root="$(pwd)"
logs="$(mktemp -d)"
unset DB_URL
. scripts/scratch-db.sh
if ! scratch_server; then
  # A Postgres 19 that is here and does not start is a failure, not a skip.
  if find_postgres; then
    printf 'FAIL: %s\n' "$why" >&2
    cat "$logs/postgres.log" >&2 || true
    rm -rf "$logs"
    exit 1
  fi
  rm -rf "$logs"
  echo "ok: the offline checks of test_backup_restore_drill.sh"
  if [ -z "${EPR_DRILL_IN_CONTAINER:-}" ] && podman info >/dev/null 2>&1; then
    echo "$why here: running the drill in the postgres:19 image"
    image="${EPR_POSTGRES_IMAGE:-docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8}"
    exec podman run --rm --network none --user postgres -e EPR_DRILL_IN_CONTAINER=1 -e EPR_CI_PG_PORT=5432 \
      -v "$root/scripts:/repo/scripts:ro" -w /repo "$image" sh scripts/test_backup_restore_drill.sh
  fi
  echo "SKIP: the restore drill did not run: $why, and no Podman to run it in"
  exit 77
fi
trap 'stop_postgres; rm -rf "$logs"' EXIT
PATH="$pg_bin:$PATH"
server="${admin_url%/postgres}"
sql() { psql "$server/$1" -X -Atq -v ON_ERROR_STOP=1 -c "$2"; }
sql postgres "CREATE DATABASE source_db"
sql source_db "CREATE TABLE patient_versions (id serial PRIMARY KEY, body text);
  CREATE TABLE audit_events (id bigserial, what text) PARTITION BY RANGE (id);
  CREATE TABLE audit_events_1 PARTITION OF audit_events FOR VALUES FROM (MINVALUE) TO (MAXVALUE);
  CREATE SCHEMA audit_archive; CREATE TABLE audit_archive.old (n int);
  CREATE FUNCTION no_change() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RAISE EXCEPTION ''append only''; END';
  CREATE TRIGGER audit_stays BEFORE UPDATE OR DELETE ON audit_events FOR EACH ROW EXECUTE FUNCTION no_change();
  INSERT INTO patient_versions (body) VALUES ('a'), ('b'); INSERT INTO audit_events (what) VALUES ('read');
  INSERT INTO audit_archive.old VALUES (1)"

drill() { # <target database> <damage>; sets out and code
  sql postgres "DROP DATABASE IF EXISTS $1"
  sql postgres "CREATE DATABASE $1"
  code=0
  out="$(DRILL_TEST_AFTER_RESTORE="$2" sh "$SCRIPT" --source-url "$server/source_db" --target-url "$server/$1" 2>&1)" ||
    code=$?
}
expect() { # <what> <exit> <words in the output>
  if [ "$code" != "$2" ]; then
    printf 'FAIL: %s: exit %s, expected %s\n%s\n' "$1" "$code" "$2" "$out" >&2
    exit 1
  fi
  case "$out" in
    *"$3"*) echo "ok: $1" ;;
    *) printf 'FAIL: %s: no "%s" in\n%s\n' "$1" "$3" "$out" >&2; exit 1 ;;
  esac
}

drill t1 ""
expect "a good restore passes" 0 "trigger and function: the same"
expect "and says what it did not show" 0 "NOT SHOWN"
drill t2 "UPDATE patient_versions SET body = 'x' WHERE id = 1"
expect "an altered row, the counts unchanged, fails" 1 "DIFFERENT"
drill t3 "DELETE FROM audit_archive.old"
expect "a row lost from an archive schema fails" 1 "DIFFERENT"
drill t4 "ALTER TABLE audit_events DISABLE TRIGGER audit_stays"
expect "a disabled trigger fails" 1 "DIFFERENT"
drill t5 "SELECT setval('patient_versions_id_seq', 1)"
expect "a sequence behind fails" 1 "DIFFERENT"
case "$(drill t0 ""; echo "$out")" in
  *'| `audit_events` | 1 | 1 | OK |'*) echo "ok: a partitioned table is counted" ;;
  *) echo "FAIL: the partitioned audit table was not counted" >&2; exit 1 ;;
esac
drill t6 "DELETE FROM patient_versions WHERE id = 2"
expect "a lost patient version is named" 1 "| 2 | 1 | FAIL |"

# 7. A target with anything in it, the source under another spelling among them, is not written to.
code=0
out="$(sh "$SCRIPT" --source-url "$server/source_db" --target-url "$server/source_db?connect_timeout=5" 2>&1)" || code=$?
expect "a target that is not empty is refused" 2 "not empty"
[ "$(sql source_db 'SELECT count(*) FROM patient_versions')" = 2 ] || { echo "FAIL: the source changed" >&2; exit 1; }

echo "ok: test_backup_restore_drill.sh"

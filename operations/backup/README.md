# Backup and restore runbook (AS-7 / NFR-3)

**NOT FOR CLINICAL USE.** This runbook describes how a deployment backs up and restores the Electronic Patient Record PostgreSQL database and how to run a witnessed restore drill. No production deployment exists yet and no restore has been witnessed on live data; [`governance/production-readiness.md`](../../governance/production-readiness.md) stays at 0% for Data until a real deployment completes and records a witnessed restore.

## Recovery objectives ([`spec/07-non-functional-requirements.md`](../../spec/07-non-functional-requirements.md))

- **RPO ≤ 5 minutes:** a daily `pg_dump` alone cannot meet RPO ≤ 5 minutes. Production deployments must combine periodic base backups with continuous PostgreSQL WAL archiving:
  - `archive_mode = on`
  - `archive_timeout = 300` (forces WAL segment switch at least every 5 minutes even during quiet periods)
  - Encrypted, off-host, append-only / object-locked archive storage (for example via `pgBackRest` or `WAL-G`) with keys stored outside the database host.
- **RTO ≤ 4 hours:** measured empirically by timing a full restore onto clean infrastructure and verifying clinical tables, `audit_events` immutability triggers, and the audit hash chain (`GET /api/audit/verify`).

## What must be backed up alongside PostgreSQL

1. **PostgreSQL cluster** (base backups + WAL archive, or logical `pg_dump --format=custom` for a drill).
2. **External secrets in the deployment secret store** (never stored inside the database or container image):
   - `EPR_INTEGRITY_MAC_KEY` (required to verify existing audit chain MACs after restore; losing it prevents verifying historical audit anchors);
   - `EPR_CURSOR_KEY` (rotating on restore is safe — active pagination cursors return `400` and callers re-query);
   - Keycloak realm export / IdP configuration and client secrets;
   - TLS certificates / trust bundles for database, API, UI, and MLLP ingress.

## Running a restore drill locally (Podman)

Use [`scripts/backup-restore-drill.sh`](../../scripts/backup-restore-drill.sh) against a **clean scratch database** (the script refuses to run if `--source-url` and `--target-url` are identical):

```sh
# 1. Start a scratch Postgres 18 target on a free port (example: 5544)
podman run --rm -d --name epr-restore-scratch \
  -p 127.0.0.1:5544:5432 \
  -e POSTGRES_USER=epr -e POSTGRES_PASSWORD=epr -e POSTGRES_DB=epr_restore \
  docker.io/library/postgres:18

# 2. Run the dump, restore, row-count parity check, and audit_events trigger check
sh scripts/backup-restore-drill.sh \
  --source-url "postgres://epr:epr@127.0.0.1:5432/electronic_patient_record" \
  --target-url "postgres://epr:epr@127.0.0.1:5544/epr_restore"

# 3. Point a scratch API instance (with the matching EPR_INTEGRITY_MAC_KEY) at the restored DB
#    and verify the audit hash chain:
#    GET http://127.0.0.1:<port>/api/audit/verify
#    (or pass --verify-api-url and --verify-token directly to backup-restore-drill.sh)

# 4. Tear down the scratch container when finished
podman rm -f epr-restore-scratch
```

## Post-restore verification checklist

A restore is not complete until every check below passes and is recorded by both the operator and a witness:

1. `_sqlx_migrations` matches the deployed binary's migration set.
2. Row counts match source snapshots for `patient_versions`, `result_versions`, `result_signoffs`, `outbox_events`, and `audit_events` (zero missing clinical rows).
3. Non-internal triggers on `audit_events` are present (`UPDATE` / `DELETE` still fail at the database level).
4. `GET /api/audit/verify` returns `200 OK` with `"ok": true` using the deployment's `EPR_INTEGRITY_MAC_KEY`.
5. Measured restore elapsed time is compared against the 4-hour RTO target and any bottleneck is logged.

## Witnessed restore record template

Save each drill's stdout from `scripts/backup-restore-drill.sh` with the fields below filled in by two people:

```markdown
- Date (UTC): YYYY-MM-DDTHH:MM:SSZ
- Deployment / site:
- Backup source & WAL / dump timestamp:
- Dump SHA-256:
- Measured RTO (seconds):
- Audit chain verification (`/api/audit/verify`): pass / fail
- Operator:
- Witness:
- Deviations / follow-up actions:
```

## Not done / Not verified

- `scripts/backup-restore-drill.sh` has been syntax-checked and dry-run tested offline (`sh scripts/test_backup_restore_drill.sh`), but has **not** been executed against a live PostgreSQL 18 instance here.
- Continuous WAL archiving (`archive_mode=on`, `archive_timeout=300`) and PITR recovery are deployment-infrastructure responsibilities and are not provisioned by `compose.yaml`.
- No restore has been witnessed on a real deployment.

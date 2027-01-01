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
   - `EPR_INTEGRITY_MAC_KEY`, or the file `EPR_INTEGRITY_MAC_KEY_FILE` names (required to verify existing audit chain MACs after restore; losing it prevents verifying historical audit anchors);
   - `EPR_INTEGRITY_MAC_KEYS_RETIRED`, if set (the older keys, `id:hex` separated by commas). Restore `EPR_INTEGRITY_MAC_KEY_ID` too, if set. **To change the integrity key,** give the new one an id that no earlier key had (`EPR_INTEGRITY_MAC_KEY_ID=k2`; with none set the id is `k1`) and list the old one here under its old id (`k1:…`). A new key under an old id makes that key's rows read as broken; the service logs an error that says so (tested in the library, not rehearsed on a deployment);
   - `EPR_CURSOR_KEY` (rotating on restore is safe — active pagination cursors return `400` and callers re-query);
   - Keycloak realm export / IdP configuration and client secrets;
   - TLS certificates / trust bundles for database, API, UI, and MLLP ingress.

## Moving a PostgreSQL 18 database to 19

PostgreSQL 19 does not read a data directory written by 18. The official 19 image **refuses to start** on a volume that holds 18 data (`there appears to be PostgreSQL data in /var/lib/postgresql/18/docker`); it does not start empty. Keep the old volume until the new database has been checked.

**A development stack from `compose.yaml`.** Dump while the stack still runs 18. If you have already updated the checkout, set the `postgres` image back to `postgres:18-alpine` for these first steps.

```sh
export POSTGRES_PASSWORD=...                     # the one the stack was started with
podman compose --profile ui --profile keycloak stop api ui keycloak     # nothing may write after the dump
podman compose exec -T postgres pg_dump -U epr -Fc electronic_patient_record > epr18.dump
podman compose exec -T postgres pg_dump -U epr -Fc keycloak > signin18.dump
# check that both files are there and not empty, and copy them somewhere safe
podman compose --profile ui --profile keycloak down
podman volume create epr-postgres-data-18         # keep a copy of the 18 files
podman run --rm -v electronic-patient-record_postgres-data:/from:ro -v epr-postgres-data-18:/to \
  docker.io/library/postgres:18-alpine cp -a /from/. /to/
# only if the copy and both dumps succeeded:
podman volume rm electronic-patient-record_postgres-data
# now with the postgres:19-alpine image
podman compose up -d --wait postgres
podman compose exec -T postgres pg_restore -U epr -d electronic_patient_record --exit-on-error < epr18.dump
podman compose exec -T postgres pg_restore -U epr -d keycloak --exit-on-error < signin18.dump
podman compose up -d --wait
```

The dump files hold the whole record: protect them as you protect the database, and delete them when done. Delete the copy (`podman volume rm epr-postgres-data-18`) only after the new database has been checked. [`scripts/podman-postgres.sh`](../../scripts/podman-postgres.sh) keeps its data in `epr-postgres-data` and is moved the same way.

**A deployment.** Use `pg_upgrade`, or a dump taken with the **19** `pg_dump` and restored into an empty 19 database. [`scripts/backup-restore-drill.sh`](../../scripts/backup-restore-drill.sh), run with the 19 tools on `PATH`, `--source-url` naming the 18 database and `--target-url` an empty 19 one, with writes stopped, compares every table, sequence, trigger and function afterwards. Rehearse on a copy first, run `ANALYZE`, and have the checklist below witnessed. `pg_upgrade` has not been tried with this project. Read the [version 19 release notes](https://www.postgresql.org/docs/19/release-19.html) for the settings your site has changed; `max_locks_per_transaction` and `jit` have new defaults.

## Running a restore drill locally (Podman)

Use [`scripts/backup-restore-drill.sh`](../../scripts/backup-restore-drill.sh) against a **clean scratch database** (the script refuses to run if `--source-url` and `--target-url` are identical):

```sh
# 1. Start a scratch Postgres 19 target on a free port (example: 5544)
podman run --rm -d --name epr-restore-scratch \
  -p 127.0.0.1:5544:5432 \
  -e POSTGRES_USER=epr -e POSTGRES_PASSWORD=epr -e POSTGRES_DB=epr_restore \
  docker.io/library/postgres:19-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8

# 2. Dump, restore, and compare every table's rows and every sequence, trigger and function
sh scripts/backup-restore-drill.sh \
  --source-url "postgres://epr:epr@127.0.0.1:5432/electronic_patient_record" \
  --target-url "postgres://epr:epr@127.0.0.1:5544/epr_restore"

# 3. Point a scratch API instance (with the matching EPR_INTEGRITY_MAC_KEY) at the restored DB
#    and verify the audit hash chain:
#    GET http://127.0.0.1:<port>/api/audit/verify
#    Or add --service-binary PATH (and --verify-token TOKEN, an auditor's bearer token) to step 2: the script then
#    starts that service on the restored database, with the environment you run it in, and does this step itself.

# 4. Tear down the scratch container when finished
podman rm -f epr-restore-scratch
```

## Post-restore verification checklist

A restore is not complete until every check below passes and is recorded by both the operator and a witness:

1. `_sqlx_migrations` matches the deployed binary's migration set.
2. Row counts match source snapshots for `patient_versions`, `result_versions`, `result_signoffs`, `axa_outbox_events`, `axa_outbox_owed`, and `audit_events` (zero missing clinical rows).
3. Non-internal triggers on `audit_events` are present (`UPDATE` / `DELETE` still fail at the database level).
4. `GET /api/audit/verify` returns `200 OK` with `"intact": true` and `"keyed": true` using the deployment's `EPR_INTEGRITY_MAC_KEY`.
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

- `scripts/test_backup_restore_drill.sh` runs `scripts/backup-restore-drill.sh` on a throwaway PostgreSQL 19, installed on the machine or else in the `postgres:19` image under Podman, with a few made-up tables. The drill has **not** been run here on a database with the service's own schema and data, from a PostgreSQL 18 source, or with `--service-binary`.
- Continuous WAL archiving (`archive_mode=on`, `archive_timeout=300`) and PITR recovery are deployment-infrastructure responsibilities and are not provisioned by `compose.yaml`.
- No restore has been witnessed on a real deployment.

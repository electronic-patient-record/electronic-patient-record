## 10. Persistence

PostgreSQL 19 (moved from 18 on 2026-12-05). CI, the compose files and the local gates run 19 only, so 18 is no longer tested. A data directory written by an older major version is not read by 19: [move the data](../operations/backup/README.md#moving-a-postgresql-18-database-to-19) first.

**Built**: `audit_events` (append-only; triggers refuse UPDATE/DELETE/TRUNCATE; action in C/R/U/D/E;
outcome in 0/4/8/12; `prev_digest`/`digest` reserved for the hash chain).

**Built (OS-3, migration 28):** the outbox record of `axa-outbox` 0.2, `axa_outbox_events`, `axa_outbox_payloads` and `axa_outbox_attempts`, insert-only under triggers, with the working tables `axa_outbox_owed` and `axa_outbox_leases`; migration 17's `outbox_events` and `outbox_attempts` are kept and closed to new rows ([08](08-architecture.md), "Outbox").

**Planned**: `resource_version` (type, id, version_id, tenant_id, patient_id, recorded_at, author_ref, provenance_id,
status, `data` JSONB, security labels) and `resource_current`; typed search index tables (token, string, date,
reference, quantity, URI); per-tenant data-encryption keys; row-level security. No SQL path deletes a
version. Retention follows the UK Records Management Code of Practice 2023 and US state ranges ([12](12-compliance.md));
legal hold and defensible destruction are deployer workflows.

**Current views.** Each record is a run of append-only versions, and a `*_current` view gives the latest. When a
query filters the view on a column other than the record's own key (a patient's consents, allergies, relationships,
links), the view is an anti-join: a version with no later version of the same record. The filter then reaches the
versions table and its index. `DISTINCT ON (key)` hides such a filter from the index and builds every record's current
version first, so it is used only for views keyed by what they are filtered on (`patient_photo_current`,
`allergy_assertion_current`). `patient_current` is an anti-join too, because search filters it on the record body. Seven more were changed on
2026-12-23 (migration 61), and `tests/current_views.rs` reads the plan of each such view (AD-12).
`patient_versions` has a GIN index on `body->'identifiers'` (`jsonb_path_ops`, for `@>`) and an expression index on
`body->>'birth_date'`. Family-name search and the duplicate check's family arm have no index yet (RC-2). Ids are
bound as `uuid`, never compared as text (`tests/sql_census.rs`).

**Appending a version.** A new version is an insert of version N+1 in a savepoint (`store::append_version`). When
two writers pass the version check at once, the primary key refuses the second. That refusal is read from the
driver's error kind (a unique violation; the version tables have no other unique constraint), never from the
message text, and is answered as a version conflict naming the version now current.

**No rollback.** Migrations are `.sql` files in the service's `migrations/`, embedded in the binary, and none has a down file, so the clinical record cannot be rolled back through them. `db down` refuses. `db reset` drops everything and is refused unless the environment is `development` or `test` **and** `AXA_DESTROY_DATA=true`. `axa` refuses it, and `db down` and `db truncate`, before the service runs, on the process's own environment, so `--environment` cannot lift it; the service then checks again before it drops anything, and has no `down` or `truncate` to run.

Migrations run with `db migrate`; production does not migrate at start, and runs the `migrate` compose service.

**`start` refuses a database it was not made for (H-074).** A database with a migration the build does not know is refused: an older build would not know what a newer one withholds (a security label) or requires. One with a migration not applied, or failed, is refused too. `EPR_START_ON_NEWER_DATABASE=true` starts on a newer one, with a warning, for a person who has decided that an outage is worse; anything but `true` or `false` stops the start. **So a release that adds a migration is not undone by starting the one before it.** Not covered: a build from before 2026-11-25 does not make the check, and a server already running when the database is migrated is not stopped, so stop the old ones before `db migrate` when a migration adds something to withhold. `db` commands do not make it.

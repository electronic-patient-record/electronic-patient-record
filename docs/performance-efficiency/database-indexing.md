# Database indexing: how the record is read fast

For a contributor who adds a table, a view or a query to the service. It describes what the migrations already do and
how a test proves an index is used. It sets no target; measured figures are in [`BENCHMARKS.md`](../../BENCHMARKS.md)
and the [load harness](../../spec/performance-testing.md).

## The shape: versions, and a view of the latest

The clinical record is append-only. Each kind of record is a `*_versions` table, keyed by the record's id and its
version (for example `PRIMARY KEY (allergy_id, version)`), and a page reads a `*_current` view that holds only the
latest version of each record. Nothing is updated in place, so there is no "current" column to index.

**Write a current view as an anti-join, not `DISTINCT ON`.** Migration
[`20261021000011_current_views_seek.sql`](../../electronic-patient-record-service-with-rust/migrations/20261021000011_current_views_seek.sql) rewrote the first views
because a page asks for one patient's records, and under `DISTINCT ON (record_id)` Postgres cannot push the
`patient_id` filter below the `DISTINCT ON`: it built the current version of every record first. As

```sql
SELECT v.* FROM allergy_versions v
WHERE NOT EXISTS (SELECT 1 FROM allergy_versions n WHERE n.allergy_id = v.allergy_id AND n.version > v.version);
```

the filter reaches the versions table and its patient index, and the "no later version" probe uses the primary key.

**Index what a page filters on**, usually the patient and the time: `CREATE INDEX allergy_versions_patient_idx ON
allergy_versions (patient_id, recorded_at)`.

## Searching inside the body

A record's body is `jsonb`. Patient search does not index expressions over it; it keeps **stored generated columns**
made from the body and indexes those:

- `id_keys` (identifiers as `system|value`) and `family_name_keys` are `text[]` columns with **GIN** indexes,
  queried with `@>` and `&&` ([`20261125000045_identifier_keys.sql`](../../electronic-patient-record-service-with-rust/migrations/20261125000045_identifier_keys.sql),
  [`20261125000046_name_keys.sql`](../../electronic-patient-record-service-with-rust/migrations/20261125000046_name_keys.sql)).
- Why stored: as index expressions the keys were computed again for each row while ranking; for one name among 50,000
  people that was 54 ms, and stored it is 6 ms (measured when the migration was written, recorded in its header).
- The cost: adding a stored column rewrites the table once and holds a lock while it does (about 3 seconds for 50,000
  rows there). Say the time in the migration's header, as that one does.
- A function used for a stored column or an index must be `IMMUTABLE`. Name folding uses the `pg_c_utf8` collation,
  not the database's, so it gives the same key on every server.

## Proving an index is used

A test, not a reading by eye. [`tests/current_views.rs`](../../electronic-patient-record-service-with-rust/tests/current_views.rs)
runs `EXPLAIN` on the query inside a transaction with `SET LOCAL enable_seqscan = off` (test tables are so small
that a scan would win anyway) and asserts what the plan must hold: an `Index Cond` on the column, or the index's name,
and no `Unique` node (which would mean the view still builds every record). Add your view or query to its lists.
These tests need Postgres:

```sh
DB_URL=postgres://loco:loco@127.0.0.1:5543/electronic_patient_record_test \
  cargo test --test main current_views:: -- --ignored --test-threads=1
```

`enable_seqscan = off` shows that the index **can** be used, not that the planner will choose it on real data; for
that, measure with the load harness on a database of realistic size.

## Rules a migration keeps

- No migration deletes or rewrites clinical data, and there are no down files ([`AGENTS.md`](../../AGENTS.md)). An
  index or a stored column derived from the body changes no recorded value; the append-only triggers stay as they were.
- Migrations run in a transaction, and none here uses `CREATE INDEX CONCURRENTLY` (which cannot). On a large table an
  index build holds writes while it runs: say so in the header, with a measured time.
- After a migration adds a table or a view, run `python3 scripts/generate-schema-map.py` ([schema map](../../spec/schema-map.md)).
- Run every database test after a migration, on a new `*_test` database ([local CI](../../spec/local-ci.md)).

## Where an index will not help

- **Writing the audit trail.** Each audit row is chained to the one before under one advisory lock, and under load
  most busy sessions were waiting on that lock ([`BENCHMARKS.md`](../../BENCHMARKS.md), CQ-18). Faster reads do not
  change it.
- **A list that must be complete.** Lists that may be cut short say so (`more`, `truncated`;
  [API surface](../../spec/09-api-surface.md#lists-that-are-cut-short-pr-1)); an index does not replace that.

## Not covered

Partitioning (only the audit trail is partitioned, monthly: OS-13), connection pool sizes (measured, none chosen:
QI-60), and FHIR search, which has not been measured on its own (QI-64).

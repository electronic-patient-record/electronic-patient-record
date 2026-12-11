# When a release is bad

See also: [a release by hand, when GitHub cannot make it](by-hand.md).

**NOT FOR CLINICAL USE.** No production deployment exists, and this runbook has never been followed on one. It says
what the software allows after a bad release and what it refuses, so that the decision is made before the night it is
needed (task QI-70, hazard H-074).

**There is no rollback of the database.** Migrations have no down files, so that the clinical record cannot be rolled
back through them ([`spec/10-persistence.md`](../../spec/10-persistence.md)); `db down` refuses. A release that
changed the database is **fixed forward**.

## First: did the release change the database?

List the migrations in each version:

```sh
git diff --stat <previous tag> <bad tag> -- electronic-patient-record-service-with-rust/migrations/
```

No output means no migration: go to A. Any file means go to B.

## A. No migration: go back to the previous image

1. Start the previous release **by digest**, not by a moving tag (`major.minor` may already name the bad one):
   `ghcr.io/electronic-patient-record/electronic-patient-record@sha256:...`. The digest is in the release's notes.
2. It starts only if the database's migrations are exactly the ones it knows
   (`src/schema_match.rs`): that is the check that this really is case A.
3. Check `/_health/ready` and `/_dependencies`, sign in, open a patient, and run `GET /api/audit/verify` as an auditor.
4. Write down what happened and when. What was written by the bad release stays in the record; if it wrote something
   wrong, that is corrected by a new version of the entry, never by removing a row.

## B. With a migration: fix forward

The previous build **refuses to start** on the migrated database, and says so: "the database is newer than this build".
That is deliberate. An older build does not know what the newer one withholds (a security label it has never heard
of) or requires (a rule added since), and would show or write accordingly.

In order of preference:

1. **Fix forward.** A new release that corrects the fault, through the usual checks. While it is made, the service is
   down or running the bad release: decide which is worse for patients, and say so to the people using it. The
   downtime procedures (paper, the last printed summaries) are the deployer's.
2. **Run the previous build on the newer database, knowingly.** `EPR_START_ON_NEWER_DATABASE=true` starts it, with a
   warning in the log. Only for a named person who has read what the new migrations added and decided that an outage
   is worse. Record who, when and why. Remove the setting when the fixed release is in.
3. **Restore from a backup** ([backup runbook](../backup/README.md)). This removes everything recorded since the
   backup, so it is for a database that is damaged, not for a bad release. What was recorded in between must be
   entered again from paper or from the damaged copy, which is kept.

Never: `db down`, `db reset`, deleting rows from `sqlx`'s migration table to make an old build start, editing or
deleting clinical rows or audit rows. The database refuses some of these; all of them destroy evidence.

## Before the next release

- Take a backup, and know how long a restore takes (the drill in the backup runbook).
- Read the release's migrations. A release with one cannot be undone by going back.
- Keep the previous release's digest to hand.
- A server already running is not stopped when the database is migrated under it: stop the old servers first.

## Not done

- Never followed on a deployment; no drill of case A or B has been run.
- No on-call and no incident route exist; a deployer names them
  ([production readiness](../../governance/production-readiness.md), "Support").
- The UI image is not released, so going back there is the deployer's own build.
- Nothing tells a deployer in advance that a release holds a migration, except its changelog and the command above.

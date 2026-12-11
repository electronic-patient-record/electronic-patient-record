# Tasks: Electronic Patient Record

Derived from [plan.md](plan.md) (research 2026-10-20). Spec: [spec/index.md](spec/index.md).
**As of 2026-10-20 no box is ticked: no code exists.**

IDs are grouped by prefix so they do not collide with the numbered build-out in
`spec/13-tasks.md`. Promote an item there (as `T-n`) when it is scheduled.

| Prefix | Area | Milestone |
|---|---|---|
| `SF-` | Scaffold and repository | M0 |
| `ID-` | Patient identity, matcher, MPI | M1 |
| `AU-` | Audit | M1 |
| `RC-` | Record core, resource store | M2 |
| `SE-` | Security, access control, consent | M3 |
| `DO-` | Documentation (notes, forms, flowsheets) | M4 |
| `OR-` | Orders, results, CDS | M5 |
| `IO-` | Interoperability, apps, export | M6 |
| `CA-` | Care coordination, scheduling, portal, downtime | M7 |
| `AS-` | Assurance: safety, usability, compliance, operations | M0–M8 |
| `CQ-` | Code quality and defects found in review (research 2026-10-21) | any |
| `TR-` | Emergency triage, Manchester Triage System (research 2026-10-23) | post-1.0 unless OQ-T2 says otherwise |
| `PN-` | Pain assessment, Wong-Baker FACES and 0-10 scale (research 2026-10-23) | with RC-6 (M2) |
| `EM-` | Typical EPR modules and the gaps against them (research 2026-10-23) | M7 or post-1.0, decided by EM-1 |
| `PA-` | Ideas from the Patient Administration System and the boundary with it (research 2026-10-23) | PA-1 first; the rest by milestone |
| `EC-` | Ideas from the emergency care system repository (research 2026-10-24; a synthetic source) | EC-1 first; the rest by milestone |
| `OS-` | Ideas from other open-source EPR and EHR systems: engineering practice, capabilities, configuration (research 2026-10-30) | OS-9 first; the rest by milestone |
| `XP-` | Mobile viewability, care settings, specialty views, clinician pathway design, privacy-preserving analysis (user request 2026-11-04) | XP-1 first; the rest in plan.md §27.3 order |
| `LC-` | Local CI/CD: more of the checking on the author's machine, less waiting on GitHub (research 2026-11-04) | LC-1 first; the rest in plan.md §26.8 order |
| `MP-` | Native mobile apps: iOS (Swift, SwiftUI) and Android (Kotlin, Jetpack Compose), both on Lily Design System (user request 2026-11-23) | MP-1 first; the rest in plan.md §39 order |

`HO-` is work left at a handoff. `NA-` is the newcomer's path and adoption for production (2026-12-10, [spec](spec/newcomers.md)). `PQ-` is post-quantum cryptography (SE-12), in the order of [its page](spec/post-quantum-cryptography/project.md#order-of-work).

Sizes: S ≈ one business day, M ≈ a few business days, L ≈ a business week or
more.

A box is ticked only when an automated test, or a clearly described manual
check, confirms the acceptance criterion. When an item is ticked, its entry
records what landed, what tests cover it and what is "Not built".

Conventions:

- Absent evidence is `null` with a reason (FHIR `dataAbsentReason`), never
  zero.
- Every new endpoint is pinned in the OpenAPI document (`src/openapi.rs`, derived from the route table; refresh `openapi.json` with `EPR_BLESS=1 cargo test --test main openapi_census::`), and FHIR interactions are
  pinned in the CapabilityStatement.
- Every read and write is audited.
- People stay references.
- The clinical record is append-only.
- Every item that changes clinical behaviour updates the hazard log
  (`AS-1`).

---

## Handoff 2026-12-11

**Overnight loop, 2026-12-10 to 2026-12-11 (stopped 07:00 UTC; the deadline was 06:30, delayed by a usage limit).** Landed, one item a commit, with gates run before each push; CI on `main` passed at `507acfd01`. Pushed: NA-8, NA-6, NA-18, NA-17 (part), NA-16 (correction), HO-3, HO-5, HO-6 (part), HO-7 (note), CQ-42, CQ-52 (service on matcher 0.10.0), CQ-66, QI-3, QI-70 (and its fix: the interface's copy of the readiness table had been left behind, which turned CI red on `3f5b0d73b`), NA-5 (tutorials 3 to 6, each run as written), NA-20 (`scripts/check-tutorials.py`), CQ-68 (a patient or proxy link needs a reason saying how identity was checked: service and interface) and CQ-46 (`GET /api/patient-links/clashes`). **Committed after the last CI run and pushed with this handoff:** QI-47 (incident response runbook, and the security policy corrected about signed commits), LC-11 (part: a release by hand), CQ-68 (a `PUT` that widens access needs the reason too). Their CI has not been read.

**Decisions waiting for the maintainer:** CQ-69 (require signed commits on `main`, or say why not; 70 of 935 are not verifiably signed and `v0.2.0` is not a signed tag); CQ-52 (whether differing national number sets are a non-match or a review; the Clinical Safety Officer's); HO-7 (stay with ring or rework token signing); NA-17 (publish a practice advisory); LC-19; OQ-NA2 to OQ-NA6. No hazard's status was changed.

**Next, in order:** LC-25 (database tests that fail on an old local database: `http_roles`, `openapi_responses_roles`, `balp_claim`; until then run the full suite on a new database named `*_test`); LC-11 rest (run the image build, `smoke-image.sh` and the publish against a local registry; choose a second registry); NA-19 (an accessibility page in the application, in every locale); NA-16 (an SBOM for the image layers); NA-3 (the try-it run nightly, which could also run `check-tutorials.py --run`); CQ-47's rest (the browser case against a running API; the compare page); HO-6's rest; HO-1, HO-2, HO-9, HO-10, HO-11; then NA-10, NA-11 and the QI list.

**Not verified overnight:** the Mermaid diagram in the README was never rendered; `check-tutorials.py --run` passed once, on macOS, and is not in CI; full browser runs timed out now and then on unrelated tests while the machine's load was over 100, and were run again until they passed.

## Handoff 2026-12-10

**Later on 2026-12-10 (adoption pass).** Landed, one item a commit, on GitHub, GitLab and CodeFloe (Codeberg still refuses the key, HO-10): CQ-60 (`3f1471a07`, a lone combining mark is no name; in the matcher's source only), CQ-64 (`1daa63d56`, a birth year and month read at month precision), NA-1 and NA-2 (`ba8cf6e6f`: the sandbox loads with sign-in on, `scripts/try-it.sh`, `compose.dev.yaml`, two tutorials), and the research on what a buyer asks (`dc142d5dc`: plan.md §44, `spec/adoption`, NA-6 to NA-11, OQ-NA1 to OQ-NA3). **CI on `dc142d5dc` (run 48655606554): every job passed, the iOS job included (HO-11: green on `main` again; why it was cancelled before was not looked into); the run on `ba8cf6e6f` was cancelled by the push after it.** The public site's tutorial was corrected and published (site commit `d98f57e`, NA-4). **Decided by the maintainer 2026-12-10:** a deployer in the European Union is expected (OQ-NA1), so NA-7, NA-9, NA-8 and NA-6 are next. **Next:** NA-3, then CQ-61 to CQ-63, CQ-65 and the lists below. The section "Adoption 2026-12-10" at the end of this file has the detail.

**Work in progress, end of 2026-12-10 (latest).** The GitHub release v0.2.0 exists (run 48555245401 succeeded on the
moved tag `34ddb3c59`: image on GHCR, SBOMs and the conformance report attached), so CQ-57 is done. AR-1 landed in
`613d42f0f`. CI on it: every job passed except "iOS app (tests, Simulator build)", which was **cancelled** (run
48606258572), not failed; not yet looked into. `613d42f0f` is on GitHub, GitLab and CodeFloe; **Codeberg refused**
(`Permission denied (publickey)`: only the signing key was in the agent). The working tree still holds another
person's uncommitted changes, left alone: the UI `package.json` and `pnpm-lock.yaml` (dependency bumps) and the
matcher's `Cargo.lock`.

- [ ] **HO-10 (S) — Codeberg behind.** Load the key Codeberg accepts (`ssh-add`), then `git push origin main`.
  **Acceptance:** `git ls-remote` on the Codeberg push URL shows the head of `main`.
- [ ] **HO-11 (S) — The iOS job was cancelled on `613d42f0f`.** Read why (a timeout or a runner), re-run it.
  **Acceptance:** the iOS job green on `main`, or the cause recorded.
- [ ] **AR-2 (M) — Aggregate reporting, next slice.** Once OQ-AR1 is answered: the threshold and rounding set per
  deployment, the measures a real statutory return needs, chosen periods; hide the navigation link from roles that
  cannot use the page. **Acceptance:** per spec/access-control/aggregate-reporting.md, with H-093 updated.

- [x] **AR-1 (M) — An anonymous aggregates-only role.** **Done 2026-12-10, first slice:** role `aggregate-reporter`, purpose `reporting`, resource `Aggregates`; `GET /api/aggregates` with six whole-service counts, 1 to 10 suppressed and others rounded to 5; the `/aggregates` screen in the UI; H-093; OQ-AR1 open for the small-number rule per jurisdiction. **Not built:** breakdowns, chosen periods, exports, scheduled returns, a per-deployment threshold. See [spec/access-control/aggregate-reporting.md](spec/access-control/aggregate-reporting.md).

**Where things stand.** `main` holds the release commit `1dd0e3956`; on crates.io `electronic-patient-record` 0.2.0 and
`-domain` 0.3.0 were published 2026-12-10 (the matcher stays at 0.10.0; the service still builds matcher 0.9.0, CQ-52).
No git tag or GitHub release (CQ-57). CI on `b0afe8332` was green in every job, the new hybrid-only database step
included. Landed today: the nightly load run's hang on a closed HL7 connection (HO-1, status 13), Dependabot #25 taken
and closed (rustls 0.23.48; the test's TLS client off the deprecated `ring` provider), HO-4 (CI database allows only
`X25519MLKEM768`), HO-8 (crate pages), the release.

**Update pass (`update-prompt.md`) findings.** `docs/audits/` held only an empty `codex/` folder: nothing to assess,
the folder removed. Licence: no CC-BY-NC-SA-4.0 in use (only in old changelog lines). Postgres is 19 everywhere; no
`mimalloc`; Rust 1.100.1 is the current stable, MSRV 1.98 (N-2), profiles, Makefile and `bin/` scripts already as
asked; `cron` and `tarpaulin` absent. `chrono` remains only through `axum-test` → `expect-json` (a third-party
dev-dependency; nothing of ours to change). `ring` remains (HO-7). The merged `fold` worktree and branch were removed;
`cargo sweep` found nothing; old coverage and gate logs in the service folder and `push-pt.log` were deleted.
GitHub private vulnerability reporting is on. AGENTS and skill files are all under 9 KB.

**Next, in this order:**

- [ ] **HO-9 (S) — Dependabot #23 (`svelte-check` 4.7.9).** Not taken: the UI's `package.json` and `pnpm-lock.yaml` hold
  another person's uncommitted updates that include the same bump. **Next:** once they are committed or dropped, take or
  close #23. **Acceptance:** #23 closed with a reason.
- [ ] HO-1: watch the next scheduled run (the hang is fixed; the standard profile was not run locally).
- [ ] PR-6, then OF-3 once OQ-OF1 is answered, then the 2026-12-09 list below.
- [ ] PQ-7 and PQ-9 remain from the post-quantum page; PQ-5 does not count the outbound or database connections.

---

## Handoff 2026-12-09

**Where things stand.** `main` is at `65dbf83b7`, pushed. Landed today, one item a commit: `EPR_PUBLIC_BASE_URL` (absolute
FHIR URLs); the disclosure form's refused "not told" message (H-090); proxy wording on the patient's disclosures,
amendments and intro; FHIR `Device` read by id in R4 and R5 (OM-8); the HO-1 load-harness fix; export jobs (OF-4: queued,
AES-256-GCM sealed, expiring, audited); OQ-1, OQ-2, OQ-PR1 and OQ-OS7 decided; audit archiving after 12 months by
default (`never` turns it off). **CI on `65dbf83b7`: every job green except "iOS app (tests, Simulator build)", cancelled
three times with no step run** ("not acquired by Runner of type hosted": GitHub's macOS arm64 capacity, not our code).
The maintainer chose to try later: run `gh run rerun 48366373304 --failed` and watch it (one watcher, polling 90 s or more).
The iOS job runs at all because `scripts/load/*` falls into `scripts/ci-changes.sh`'s catch-all.

**Decisions waiting for the maintainer** (explained to them 2026-12-09):

- **OQ-OF1** (record holds; blocks OF-3): who places and lifts a hold, and does a hold stop archiving as well as disposal?
  Recommendation: a new `records-governance` role, never a clinician; a hold stops both, and the archive step skips held
  patients' rows. Explained; no answer yet.
- **CI filter:** send `scripts/load/` changes to the service jobs only, so a harness edit needs no macOS runner.
- **Exports (OF-4 follow-ons):** reading old files under a retired `EPR_EXPORT_KEY` after rotation (today they are
  unreadable until they expire, 24 hours at most); a UI screen; moving Bulk Data `$export` (IO-4) and the EHI export
  (IO-8) onto the jobs; the 200,000-row in-memory limit; OQ-DE (a second approver for bulk exports).
- **"Not told" option:** keep offering it to everyone (the server refuses non-treating staff) or ask the server first.
- **`EPR_PUBLIC_BASE_URL`:** should production refuse to start without it (today it warns)?
- **OQ-LC4:** may locally green commits be pushed in a batch, with CI checked on the last? Rapid pushes cancel runs.
- **OQ-2 nuance:** DCB0129 expects the manufacturer to have its own Clinical Safety Officer as well as each site's
  (DCB0160); "site configurable" covers only the second.

**Next, in this order:** PR-6 (`ETag` and `If-Match`, now decided yes); OF-3 once OQ-OF1 is answered; then the
2026-12-07 list below (HO-1 stays open until a scheduled nightly run passes).

**Working notes.** Database tests: a fresh database on the scratch Postgres 19 at `127.0.0.1:5561`
(`DROP`/`CREATE DATABASE epr_fresh_test`, the `_test` suffix is needed by the chaos tests), then
`DB_URL=postgres://loco:loco@127.0.0.1:5561/epr_fresh_test cargo test --test main -- --ignored --test-threads=1`
(305 pass); the reused `electronic_patient_record_test` has leftover rows that fail three unrelated tests. Never commit
`electronic-patient-record-matcher-with-rust/Cargo.lock`, `electronic-patient-record-ui-with-svelte/package.json` or
`pnpm-lock.yaml`: they hold another person's changes.

---

## Handoff 2026-12-07

**Where things stand.** `main` is on GitHub and GitLab at `e10aea84f` (which assessed the two Dec 7 Codex audits into `CQ-60`–`CQ-66` and `LC-20`–`LC-24` and removed the raw audit files); **Codeberg and CodeFloe are still at `04ef4a474`** because `git push origin main` stopped when Codeberg answered `Permission denied (publickey)` over SSH. On crates.io: `electronic-patient-record` 0.1.0
(first release), `-domain` 0.2.0 and `-matcher` 0.10.0, published 2026-12-07; **the service and the domain crate still
build matcher 0.9.0** (CQ-52). Nothing is deployed; there is no tag or GitHub release. `axa` is 0.25.0. Not for clinical
use.

**Next, in this order** (clinical fixes `CQ-60`–`CQ-65` first, then `CQ-66`, `LC-20`, `LC-21`, and `HO-1`–`HO-8`; root causes and implementation plans recorded below):

- [ ] **HO-1 (S) — The nightly CI run is green again.** **Fix landed 2026-12-09:** synthetic birth days are 13 to 28, so none has a day/month swap (the names were left as they are: with no swap to retrieve, they are not compared); the load smoke gate passed against a scratch Postgres 19 (20 seeded, 1,434 registrations, none refused; `hl7-update` failed 1 of 1,616, within its budget, not looked into). Open until a scheduled run passes. Failing since at least 2026-11-30: `scripts/gates/service-load-smoke.sh` stops while seeding, as a registration answers 409 `possible duplicate`, so the benchmarks after it never run. Push runs skip this job. Some earlier nights also failed `cargo deny`, `pnpm audit` and browser tests, not seen since 2026-12-05. **Root cause (proven by code inspection):** since `AG-12` (migration 46 + transposed-date retrieval in `patients_store::candidates_in`), `newPatient(stamp, n)` in `scripts/load/scenarios.mjs` creates `n = 3` (`1920-01-04`, via `hl7Register`) and `n = 84` (`1920-04-01`, `seed` index 16 of 20), whose transposed day/month retrieves `n = 3` (`by_swapped_date`), while the shared `"Load<stamp>"` prefix and `"G..."` given name score ~0.82 (`>= 0.75` `Review` threshold -> `409`). **Fix plan:** in `scripts/load/scenarios.mjs` (and `scripts/load/test_load.mjs` + `spec/performance-testing.md`), restrict synthetic days to `13..28` so no birth date has a valid day/month transposition (`transposed()` is always `None`), prime-step months and years, place `n`-derived distinct syllable letters immediately after `"Load"` (keeping `family.startsWith("Load")` for `test_load.mjs` and `?family=Load…` searches) with a letter-only stamp, use two distinct consonant-vowel given names (never placeholder words), and alternate `sex`; then verify `scripts/gates/docs-load-harness.sh` and `scripts/gates/service-load-smoke.sh` against a scratch Postgres 19 database before checking a scheduled CI run. **Acceptance:** a scheduled run passes.
- [ ] **HO-2 (S) — Open dependency updates.** Pull requests #24 (five cargo crates; its "API (fmt, clippy, database-free tests)" job fails, not looked into), #23 (`svelte-check`) and #21 (Rust 1.100.1 image). Also `pin-project-lite` 0.2.18 in the service's lock file has been yanked. A Gradle wrapper update branch has no pull request. **Next:** inspect PRs #24, #23, #21 and `origin/dependabot/gradle/.../gradle-wrapper-9.9.3` against the 2-day cooldown and `CQ-42` checksum rules, and update yanked `pin-project-lite` 0.2.18 in `electronic-patient-record-service-with-rust/Cargo.lock` to a non-yanked version outside the cooldown. **Acceptance:** each is taken or closed with a reason.
- [x] **HO-3 (S) — "As at a time" tests on PostgreSQL in Podman.** `entries_store::as_at_a_time_follows_the_merges_that_stood_then` (and once `a_write_in_progress_at_the_time_...`) fail against the container and pass on a native PostgreSQL 19 and in CI. **Root cause (proven by code inspection):** `electronic-patient-record-service-with-rust/tests/entries_store.rs` (lines 326, 384, 394, 515, 534) reads `jiff::Timestamp::now()` on the test host, whereas `recorded_at` is stamped by PostgreSQL's clock (`now()` / `clock_timestamp()`) inside the Podman VM; VM clock drift >= 40–500 ms shifts host `now()` outside the DB write interval. Note also that HTTP `AsAtQuery::instant` (`src/controllers/common.rs`) compares `?time=` against the API host clock while `recorded_at` uses the DB server clock. **Fix plan:** add `db_now(&db)` (`SELECT to_char(clock_timestamp() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"')` on a separate pool connection) in `tests/entries_store.rs`, record the API-vs-DB clock drift operational note in `spec/as-at/index.md` and `H-068`, and verify against both native Postgres 19 and `postgres:19-alpine` in Podman (`compose.test.yaml`). **Acceptance:** the cause is shown, and fixed or recorded. **Done 2026-12-10:** the seven host-clock reads in `tests/entries_store.rs` ask the database instead (`db_now`); the nine tests pass against `postgres:19-alpine` in Podman, five runs. The two clocks are recorded in `spec/as-at/index.md` and H-068. **Not done:** the failure was not reproduced that night (host and container agreed to within what could be measured, about 0.1 s give or take 0.2), so the cause stands on the code as read; native PostgreSQL 19 was not run; the service still judges "in the future" by its own clock (recorded, not changed).
- [x] **HO-4 (S) — A TLS database in CI (PQ-11).** **Done 2026-12-10:** `scripts/gates/service-pq-tls-db.sh`, in `--full` and CI's `api-db` job; it also checks that a client offering only `X25519` is refused, and a copy with `X25519` allowed failed it. Passed on GitHub's runner (run 48524717144). The post-quantum check was by hand. **Fix plan:** add `scripts/gates/service-pq-tls-db.sh` (wired into `scripts/ci-local.sh` `--full` and `.github/workflows/ci.yml` `api-db` so `scripts/check-gates.py` stays green) that generates a throwaway self-signed CA/cert, starts a throwaway PostgreSQL 19 with `ssl = on`, `ssl_min_protocol_version = 'TLSv1.3'`, `ssl_groups = 'X25519MLKEM768'`, and `hostssl all all 127.0.0.1/32 trust`, and runs `electronic-patient-record db migrate` over `sslmode=verify-ca`. **Acceptance:** a job connects the service to a PostgreSQL that allows only `X25519MLKEM768`.
- [x] **HO-5 (S) — Migration 54 on a database that holds outbox events.** Only run on empty outboxes. **Fix plan:** in `electronic-patient-record-service-with-rust/tests/outbox_store.rs`, follow the scratch-database `MIGRATOR` pattern of `tests/migration_relative_history.rs` (`m.version < 20_261_206_000_054`), insert pending and already-delivered `axa_outbox_events` on schema 53, apply migration 54 in a transaction, run `outbox::run`, and assert owed events are claimed (`sending_since`), delivered once, audited, cleared from `axa_outbox_owed`, and already-delivered events are not redelivered. **Acceptance:** upgraded with events owed, and they are delivered. **Done 2026-12-10:** `outbox_store::an_upgrade_with_events_owed_delivers_them_once_and_sends_no_delivered_event_again`: a scratch database on the schema before migration 54 holds one event owed and one delivered; migrations 54 onward run; the relay delivers the owed one once, audits it, and leaves the delivered one alone. **Not done:** the test was not seen failing (no fault was found, so there was none to remove); the delivered event's attempts were written by hand as the old relay wrote them, not by the old relay itself; events in the `claimed` or `failed` state at the upgrade, and a held event, are not covered.
- [ ] **HO-6 (S) — "Now" and no-zone cases not yet tested (CQ-48, H-087).** No browser test ticks "Now" for decision ability or a suspicion; no run of the real UI against a real service without a zone; a form re-sent after a lost answer in a later minute carries a new time under the old idempotency key, untried. **Defect found by code inspection:** `AskingNowSection.svelte` and `DecisionAbilitySection.svelte` recompute `thisMinute()` on every click when `atNow` is true, so if a `POST` succeeds (`201`) on the server and its reply is lost (`status === 0`), retrying in a later minute sends a different `at` under the old `idempotencyKey`, which `axa-idempotency` (`src/idempotency.rs`) rejects with `422` Problem JSON (no `body.errors`), leaving the form on `TEXT.error`. **Fix & test plan:** pin `nowSent` on the first send attempt for that `idempotencyKey` (clearing when `!atNow`, on validation `422` with `body?.errors`, or on `201` key rotation); add Playwright tests for `"Now"` on decision ability, raising/amending a suspicion, and lost-answer next-minute replay; and run the built UI against the real service + scratch Postgres 19 with `EPR_SITE_TIME_ZONE` unset. **Acceptance:** each is tested. **Part done 2026-12-10:** the defect is fixed (`SentNow` in `lib/idempotency.ts`, used by asking now, decision ability and disclosures: "Now" keeps the minute it was first sent at while the outcome is unknown); browser tests for the replay on asking now and for "Now" and the replay on decision ability failed or were new, and pass. **Still open:** a browser test that ticks "Now" when raising and when amending a suspicion (those are not keyed creates); the built UI against the real service with `EPR_SITE_TIME_ZONE` unset; the replay against the real idempotency layer; a form changed in another field after a lost answer is still refused with a general error. **More done 2026-12-10 (late):** browser tests tick "Now" when raising a suspicion, with a site zone and with none set (where nothing can be typed, and nothing is sent without it), and when correcting one: each sends the minute of sending. They were new and passed at once; no fault was found. **Still open now:** the built UI against the real service with `EPR_SITE_TIME_ZONE` unset; the replay against the real idempotency layer; a form changed in another field after a lost answer.
- [ ] **HO-7 (M) — `ring` out of the build.** Left through `authentication-verifier` (ours), `jsonwebtoken` 9 through `axum-keycloak-auth` (third party; Keycloak token signatures) and `rusty_paseto` (third party). **Next:** inspect `cargo tree -i ring` in `electronic-patient-record-service-with-rust` and check non-`ring` / `aws-lc-rs` paths across those three crates outside the 2-day cooldown or document blockers for a stay/migrate decision. **Acceptance:** `cargo tree -i ring` finds nothing, or a decision to stay. **Looked into 2026-12-10** (`cargo tree -i ring`, and each crate's dependencies as crates.io lists them): four paths remain. (1) `rustls` with its `ring` feature, asked for by `authentication-verifier` 0.9.4; **0.10.0 (published 2026-12-09) asks for `aws_lc_rs` and `prefer-post-quantum` instead**, and can be taken once it is two days old. (2) `jsonwebtoken` 9.3, which has no other backend; 10 and later have an `aws_lc_rs` feature (12.0.0 is current), but `axum-keycloak-auth` 0.8.4 (its latest) and `authentication-verifier` 0.10.0 both ask for `^9.3`. (3) `rusty_paseto` 0.10.1 (its latest) depends on `ring` directly, with no feature to leave it out. (4) `rustls-webpki` follows `rustls`. **So:** taking 0.10.0 removes path 1 only; `ring` leaves the build only when `axum-keycloak-auth` moves to `jsonwebtoken` 10 or later (or the Keycloak check is done without it) and PASETO is verified by another crate or dropped. **To decide (maintainer):** stay with `ring` for token signatures, which carry no record data, or do that work in `authentication-verifier`. Not verified by building against 0.10.0.
- [x] **HO-8 (S) — Crate pages.** **Done 2026-12-10:** the three manifests name `repository`, `homepage` (`https://electronic-patient-record.github.io`) and `documentation`; the service and matcher READMEs link with full URLs; `tests/crate_pages.rs` checks both. The matcher's take effect at its next release. The published manifests have no `repository`, `homepage` or `documentation`, and the READMEs' relative links do not resolve on crates.io. **Fix plan:** set `repository`, `homepage`, and `documentation` (`https://docs.rs/<crate>`) in the matcher, domain, and service `Cargo.toml` files, replace relative links in their three `README.md` files with full `https://github.com/electronic-patient-record/electronic-patient-record/blob/main/...` URLs, and add a census test in `electronic-patient-record-service-with-rust/tests/` checking published manifests and READMEs. **Acceptance:** set for the next release.

**Waiting for a person:** CQ-52 (the Clinical Safety Officer: is `{X,Y}` against `{X}` `NonMatch` or `Review`; then move the
service to the matcher), CQ-54 (does a section's 403 clear the chart), CQ-57 (the release workflow has never run on
GitHub), CQ-58 (a witnessed restore), OQ-TZ1 to OQ-TZ3 before XP-17, and the scores proposed for H-085 to H-087.

**Working notes.** Gates: `sh scripts/ci-local.sh --fast`. The maintainer's cargo settings hold back releases for two days;
an exception is theirs to approve and is recorded here. Branch `audit/gpt-6.2-astra-high-20261125` has one commit not on
`main`; the worktree `.claude/worktrees/fold` is behind `main` and has nothing of its own.

---

## M0 — Scaffold

- [x] **SF-1 (M) — Monorepo skeleton.** **Landed 2026-10-20.** `scripts/check-links.py` reports 0 broken links; `rust-toolchain.toml` equals the reference pin. **Not built:** `COMPARISONS.md`, `BENCHMARKS.md`, `llms.txt` (SF-8, AS-10). Description: Create
  `~/git/electronic-patient-record/electronic-patient-record` with the
  project-portfolio-management layout (plan.md §2.1):
  - root docs: `AGENTS.md`, `CLAUDE.md` containing `@AGENTS.md`, `README.md`, `index.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `GOVERNANCE.md`, `SECURITY.md`, `CODEOWNERS`, `CITATION.cff`, `AI_STATEMENT.md`, `RFC.md`, `NEWS.md`, `MAINTAINERS.md`
  - `LICENSE.md` plus `LICENSE/*.txt`
  - `rust-toolchain.toml` (1.99.1)
  - `.gitignore`, `.containerignore`, `lychee.toml`
  - `git init`

  **Acceptance:** `scripts/check-links.py` passes. `rust-toolchain.toml` matches the reference pin.
- [ ] **SF-2 (S) — Matcher crate.** **Partly landed 2026-10-20** (`src/{patient,national_number,normalize,engine}.rs`, 13 tests, fmt and clippy clean). **`benches/` landed 2026-11-15** (criterion 0.8: normalisation, identifiers, six comparison shapes, a register of 1 to 1,000 candidates; `matcher-bench` gate). **Not built:** `fuzz/`, `AGENTS.md`-level agent docs beyond the stub. Left open until those exist. Description:
  `electronic-patient-record-matcher-with-rust`:
  - lib `electronic_patient_record_matcher` plus a demo bin
  - dependencies limited to serde, strsim, unicode-normalization, thiserror and mimalloc
  - `deny.toml`, `benches/` (criterion), `fuzz/`, `spec/index.md`, `AGENTS.md`

  **Acceptance:** `cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test` is green.
- [x] **SF-3 (M) — Service crate.** **Landed 2026-10-20.** `cargo test --lib` 6 pass; `tests/audit_immutable.rs` 2 pass against Postgres 18; the release image built and `/_health` returned 200 under compose; with no keys the container exits 1 with "refusing to start"; with a key set, an unauthenticated call gets 401. **Not built:** everything past the guard and the compare endpoint (OpenAPI, rate limiting, CORS allow-list, Prometheus, OTLP). Description:
  `electronic-patient-record-service-with-rust`:
  - loco-rs 1.2 with `default-features = false` and no `auth` feature
  - ~~SeaORM 2.0, migration crate `electronic-patient-record-migration`~~ (removed: the service uses `sqlx` and `.sql` migrations, no ORM)
  - `/_health` and `/_ping`
  - `authentication-verifier` PASETO check, login required by default; refuses to start without keys or with login off in `production`
  - `compose.test.yaml` (Postgres 18), `Containerfile` (non-root)

  **Acceptance:** `cargo test --lib` is green. A DB-gated smoke test passes against Postgres. The container boots in compose and `/_health` returns 200.
- [ ] **SF-4 (M) — UI shell.** **Partly landed 2026-10-20**: kit 3 shell, locale-prefixed URLs for the ten locales, CSP and security headers, BFF proxy, `check` 0 errors and 0 warnings, 26 vitest, 7 Playwright with axe; the UI image builds and serves. **Not built:** Lily widgets and themes, the `DataTable` wrapper, `@sveltia/i18n` and any translation (English only, except the machine-written, unreviewed access-log filter form on `/my-record`, 2026-10-25), a session cookie and sign-in. Left open. Description: `electronic-patient-record-ui-with-svelte`:
  - SvelteKit with Svelte 5 runes, TypeScript strict, adapter-node
  - Lily widgets and themes, `@sveltia/i18n`, ten locales with `<language>-<region>` URL prefixes
  - BFF cookie session (the browser holds no token)
  - CSP that forbids inline style
  - `DataTable` wrapper, `container-server.mjs`, `Containerfile`

  **Acceptance:** `pnpm run check` reports 0 errors and 0 warnings. `npx vitest run` passes. Playwright with axe passes on the shell pages.
- [ ] **SF-5 (M) — CI and release.** **Partly landed 2026-10-20**: `ci.yml`, `release.yml` (adapted from the reference) and Dependabot are written and parse as YAML. **Not verified:** none of it has run on GitHub. There is no `chaos.yml` and no `zap` job. Left open. Description: Workflows `ci.yml` (jobs api, api-db,
  restore, matcher, deny, ui, docs, container, zap, fresh-clone, ci-ok),
  `release.yml` (tag must equal crate and UI versions; push to GHCR),
  `chaos.yml` (weekly), and Dependabot.
  **Acceptance:** all jobs are green on the scaffold. A tag mismatch fails the release.
- [x] **SF-6 (S) — Root compose.** **Landed 2026-10-20.** `podman compose up -d --build --wait` reached healthy with a key set; with no key the api container exits 1 with "refusing to start". **Not built:** the `dev-insecure` and `demo` profiles. Description: `compose.yaml` runs postgres, migrate and
  api, plus the `dev-insecure` and `demo` profiles, and is secure by default.
  **Acceptance:** `podman compose up -d --build --wait` reaches healthy. With no key set, the api refuses to start.
- [x] **SF-7 (M) — Spec chapters.** **Landed 2026-10-20** as drafts: chapters 01–18, eight cross-cutting indexes, `locales.md`, three subproject specs; the link checker passes. Chapter content describes targets and says what is built. **Not built:** per-chapter depth (FR acceptance detail, an endpoint inventory beyond M0). Description: Draft `spec/01-…18-` and the
  cross-cutting topic indexes listed in `spec/index.md`. Each subproject gets
  its own `spec/index.md`.
  **Acceptance:** every link in `spec/index.md` resolves (lychee).
- [x] **SF-8 (S) — Agent guidance.** **Partly landed 2026-10-20**: `agents/` (index, subprojects, spec-driven-development, models, matching, restful, fhir, testing) and `electronic-patient-record-skill/` (now a short user skill; the full user skill and the maintainer skill are in `skills/`, see WL-9). **Later landed:** `llms.txt`, `llms.json`, `scripts/generate-llms.py` (checked in the docs gate). **Checked 2026-12-02:** all eight `agents/` files, `electronic-patient-record-skill/SKILL.md`, `llms.txt`, `llms.json` and `scripts/generate-llms.py` exist; `generate-llms.py` run twice leaves no diff, and `--check` exits 0; `scripts/gates/docs-llms.sh` runs it and is called from `ci.yml` (committed) and `ci-local.sh`. **Not verified:** the CI `docs` job has not run on this. Description: `agents/` holds `index`,
  `spec-driven-development`, `testing`, `restful`, `models`, `matching`, and a
  new `fhir.md`. Add `electronic-patient-record-skill/SKILL.md`, `llms.txt`,
  `llms.json` and `scripts/generate-llms.py`.
  **Acceptance:** `python3 scripts/generate-llms.py` is idempotent, and the docs job checks it.
- [x] **SF-9 (S) — Status generator.** **Landed 2026-10-20.** `sh scripts/generate-status.sh` writes the block; `--check` exits 1 on a stale file (tried by hand). **Not verified:** the CI `docs` job has not run. Description: `scripts/generate-status.sh` writes
  `spec/14-implementation-status.md` from test counts.
  **Acceptance:** the docs job fails when the status file is stale.

## M1 — Identity and audit

- [ ] **ID-1 (L) — `Patient` type and matcher.** A thin identity record:
  - fields: names (with use and period), birth date, administrative sex, identifiers (system plus value; national health number, MRN, SSN-last-4 marked as weak), addresses, telecom and links
  - Fellegi-Sunter style weighted comparators: Jaro-Winkler for names, date transposition tolerance, address normalisation
  - NFKC folding that preserves diacritics
  - a verified national identifier acts as a deterministic key
  - every score carries a per-field breakdown

  **Acceptance:** deterministic (the same input always gives the same score, checked by a property test). A labelled corpus of 200 or more pairs, including twins, junior/senior, transposed dates and married-name change, reaches precision ≥ 0.99 at the auto-link threshold. Fuzz runs 10 minutes without a panic.
- [ ] **ID-2 (M) — national health number and identifier validation.**
  - national health number check digit (modulus 11)
  - identifier systems registry
  - US MRN per assigning authority

  **Acceptance:** valid and invalid national health numbers are accepted and refused in unit tests. An unknown system is kept but marked unverified.
- [x] **ID-3 (M) — Patient CRUD and search.** **Landed 2026-10-21, in part (native REST only).** `/api/patients` and
  `/fhir/R4/Patient`: create, read, update (versioned), search by name,
  birthdate, identifier and phonetic name; tantivy typeahead.
  **Acceptance:** search p95 ≤ 200 ms at 1M patients in the load test. Every call writes an audit row.
  **Built:** `POST/GET /api/patients`, `GET/PUT /api/patients/{id}` over append-only `patient_versions` (optimistic `expected_version`, 409 on a stale or racing write); search by family-name prefix, exact birth date and `system|value` identifier, at most 50 results, never "everyone"; national health number check digit and birth date validated (422); role gate plus the record-level `policy::evaluate` with a declared `X-Purpose-Of-Use` (default `operations`); every success and refusal audited, no demographics in the audit detail. **Run by hand** against Keycloak 26.3.0: receptionist creates (201), clinician reads, updates and searches, a stale update is 409, the patient role, the auditor and a research purpose are 403, DELETE is 403.
  **FHIR landed 2026-10-21:** `/fhir/R4/Patient` (read, search-type on family, birthdate and identifier, create, update with `If-Match`) and `/fhir/R4/metadata`, a thin layer over the same handlers so the role gate, relationship, consent, purpose and audit row are identical. **Not built:** FHIR history, conditional create, paging and date-search prefixes; phonetic search and tantivy typeahead; any load test, so the p95 target is **unmeasured** (search is a sequential scan over the current-version view, with no index); the unmatched-name edge cases of real names; a care-relationship lookup, so the patient and proxy roles cannot read even their own record; the write and its audit row are two transactions, so a crash between them leaves an unaudited write; 422 and 400 responses are not audited; `PUT` replaces the whole record (an omitted identifier is dropped from the new version, though the old version keeps it); UI pages landed with ID-7.
- [x] **ID-4 (M) — Duplicate prevention at registration.** **Landed 2026-10-21, API only.** Before a patient
  is created, matcher candidates above the review threshold are returned.
  Override requires a reason.
  **Acceptance:** creating a likely duplicate returns 409 with candidates and their breakdowns. An override with a reason creates the patient and an audit row. The UI shows the comparison side by side (landed with ID-7).
  **Met for the API** (by hand and in tests): 409 with each candidate's stored record, score, per-field breakdown and conflicts; a blank `override_reason` is still 409; a real one creates the patient, keeps the reason in the version history and audits the candidate ids (refusals are audited too, as the candidates are disclosed).
  **Not built:** candidate retrieval only considers patients sharing an identifier, a birth date or a family name (exact, case-insensitive), so a duplicate with a misspelt name, a different birth date and no shared identifier is **not found**; two simultaneous registrations of one person can both pass the check (no lock or unique constraint); an `auto_link` candidate is blocked the same way as a `review` one; no separate permission for overriding.
- [ ] **ID-5 (L) — Merge and unmerge.** **Partly landed 2026-10-21:** `POST /api/patients/{id}/merge` and `/unmerge` (`{id}` is the surviving record; body `{source, reason}`), `GET …/links`; a merge is an append-only **link** (`patient_link_versions`), so nothing is moved or rewritten and unmerge restores both records exactly. Rules: a reason is required; the matcher must not say non-match (two different verified national health numbers always refuse); the old record must not already be merged away and the survivor must not be; merges are serialised (no race, no cycle). Effects: the old record reads `replaced_by`, is left out of search and the duplicate check, and is read-only; the survivor's allergies include the old record's (each still naming its own patient); a consent refusal on either record applies to both; FHIR reads show `active:false` and `link` `replaced-by`/`replaces`; a care relationship does not carry over. New policy resource `PatientLink` (clinical-admin writes, clinician reads). 3 unit, 7 Postgres tests (including the property test: random sequences of adding allergies, merging and unmerging against a model, and unmerging everything restores every record; I broke the union and the reversal on purpose and the tests failed), 2 stubbed Playwright tests, 1 real-Keycloak test; hazard H-020. **Not built:** the review queue for the uncertain band; a second-person confirmation; photos, relationships and the no-known-allergies statement following a merge; clinical content other than allergies following a merge (nothing else exists yet); a merge screen that finds candidates (the page asks for an id). Left open. Original: Merge writes `Patient.link`
  (replaced-by / replaces), re-points references by provenance (it never
  rewrites history), and a review queue holds candidates in the uncertain band.
  Unmerge restores the original state exactly.
  **Acceptance:** after a merge and then an unmerge, every resource returns to its original patient (property test). Merge and unmerge each write provenance and audit. Merging two records with conflicting verified national identifiers is refused.
- [ ] **ID-6 (S) — FHIR `Patient/$match`.**
  **Acceptance:** returns a Bundle with a `search.score` and a match-grade extension. Results are ordered by score.
- [ ] **ID-7 (M) — Registration UI.** **Partly landed 2026-10-21**: `/patients` (search), `/patients/new` (register, with the ID-4 side-by-side duplicate view and a reasoned override) and `/patients/[id]` (view and version-checked edit); 13 new vitest, 10 stubbed Playwright tests with axe, and a real Keycloak and API end-to-end test. **Banner refresh landed 2026-10-21** (looks again when the tab is shown and once a minute while shown; never overwrites typing). **Banner landed 2026-10-21** on `/patients/[id]` and on each record in `/my-record`: name, birth date and age (years, months under two, "about" for a partial date, absent rather than guessed), sex, national health number as `943 476 5919`, one other identifier, "No photo held", and the allergy line (now real: see RC-5; it still reads **Not recorded in this system. This does not mean there are none.** when nothing is recorded) It shows the stored record, never the form. 5 vitest and 2 stubbed Playwright tests with axe; hazard H-016. **Photo landed 2026-10-21** (PNG or JPEG up to 512 KiB, type from the bytes, append-only versions, withdrawal is a version; shown in the banner; hazard H-017). **Not built:** a check that the photo is of this patient, a FHIR `Patient.photo` mapping, a run of the banner against the real Keycloak stack beyond the allergy and photo tests, banner on `/patients/new` and the compare page (no patient is on record there), pagination; pagination; editing a second name or address; the end-to-end run is not in CI. Left open. Description: `/patients/new`, `/patients`,
  `/patients/[id]` demographics with the persistent banner (photo, name, two
  identifiers, age, allergies status).
  **Acceptance:** Playwright plus axe pass. The banner is visible on every patient route (test).
- [ ] **AU-1 (L) — Audit writer.** **Partly landed 2026-10-20** (`src/audit.rs`; 6 unit tests, 7 Postgres tests in `tests/audit_chain.rs`): rows are hash-chained (keyed MAC when `EPR_INTEGRITY_MAC_KEY` is set), appended under an advisory lock, verified by `audit::verify`; `POST /api/patients/compare` is audited before it answers and fails closed. **Verify endpoint landed 2026-10-21** (`GET /api/audit/verify`, auditor only; 409 when broken; it audits itself; 2 more Postgres tests, 9 in all; run by hand against Keycloak: 401, clinician 403, auditor 200, then 409 naming row 1 after a tampered row). Route refusals and the patient, consent and verify routes are audited too. **Unheld key landed 2026-10-21:** rows made under a key this service does not hold answer 424 `key-not-held` with the causes, not 409 (idea 2 of the openEHR comparison). **Checkpoint landed 2026-10-21** (the answer carries `head`; `?checkpoint_id=&checkpoint_digest=` confirms it later, 409 if the row is missing or different; 1 more Postgres test, 10 in all). **Not built:** nothing publishes the head for the operator, so removal of the *newest* rows is detected only against a head someone stored outside the database; the "each controller has a test asserting an audit row" acceptance is only met by hand-run checks for the patient and consent controllers; 401, 400 and 422 responses are not audited; (a write and its audit row are now ONE transaction for patient, consent and relationship create/update, landed 2026-10-21; the other audit rows, reads and refusals, are still written on their own, which is deliberate: they have no write to be atomic with, and each is audited before its data leaves, with a 500 and no disclosure when the row cannot be written); BALP/FHIR `AuditEvent` output; refusing to start in production without a key. Left open. Original description: One AuditEvent per access, using the BALP
  shape: agent, patient, entity, action (C/R/U/D/E), outcome, purpose of
  use, network address, break-the-glass flag. Rows are append-only and
  hash-chained with `integrity-mac`.
  **Acceptance:** each controller has a test asserting an audit row. A verify endpoint detects a tampered row. Audit cannot be disabled by configuration.
- [x] **AU-2 (S) — Audit read API.** **Landed 2026-10-21:** `GET /api/audit` (filters `agent`, `patient`, `action`, `outcome`, `purpose`, `break_glass`, `from`, `to`, `before`; newest first, 50 a page, blank text criteria ignored) and `GET /fhir/R4/AuditEvent` (`agent`, `patient`, `action`, `outcome`, `date=ge..&date=lt..`, `_before`; BALP-shaped, `next` link), auditor role only; every search writes its own row naming the criteria used (not their values). Run against Keycloak: no token 401, clinician 403 and the refusal is in the trail, auditor 200 for both. **`le`/`gt` and export landed 2026-10-21:** all four date prefixes (a bare date covers its whole day, an instant is exact) and `GET /api/audit/export` (CSV or NDJSON, up to 10,000 rows with the digests, formula-safe CSV, itself audited, `x-next-before` for the next file). **Not built:** text search over `detail`, FHIR `read` of one AuditEvent, BALP/IHE profile conformance (the codes for purpose of use are local, not v3 ActReason). Original note: **Not built** (`GET /api/audit/verify` exists, see AU-1; the 403-is-audited half of the acceptance already holds for every route). `/api/audit` and
  `/fhir/R4/AuditEvent` search, auditor role only.
  **Acceptance:** a non-auditor gets 403, and the 403 is itself audited.

## M2 — Record core

- [ ] **RC-1 (L) — Resource store.** `resource_version` and
  `resource_current` tables (plan.md §6.2), append-only, holding
  `meta.versionId` and `lastUpdated`.
  **Acceptance:** update creates version n+1. The previous version stays readable via vread. There is no SQL path that deletes a version (enforced by a migration test and a DB trigger).
- [ ] **RC-2 (L) — Search parameter indexing.** **Note (2026-10-21, from CQ-9):** patient search by family name (prefix over the names array) and the duplicate check's family arm have no index, and the duplicate check scans because of it; decide the folded-name index here. Token, string, date,
  reference, quantity and URI index tables. Support `_id`, `_lastUpdated`,
  `patient`, `code`, `date`, `status`, `category`, `_include`, `_count`,
  `_sort`.
  **Acceptance:** search results match the HAPI FHIR server (used as an oracle in CI) on a shared fixture set.
- [ ] **RC-3 (M) — Provenance on every write.** Records the agent (human,
  device or AI), on-behalf-of, reason and activity.
  **Acceptance:** every write test asserts a Provenance. A write without an authenticated agent is refused.
- [ ] **RC-4 (M) — Entered-in-error and amendment.** **Amendment rules and store landed 2026-10-27 (`amendment.rs`, 8 tests; append-only `amendment_versions`, 2 Postgres tests; served by routes 2026-10-27 (`controllers/amendments.rs`, `tests/http_amendments.rs`, audit in the same transaction, hazard H-035 open).** The observation list carries the notice and the vitals section shows it, a clinician can decide a request and a patient can ask (vital signs and allergies), withdraw and disagree in the UI, and the allergy list carries the notice (2026-10-27), and so do the FHIR Observation and AllergyIntolerance searches (as `note`, with a coded extension beside the text from 2026-10-28; validator-checked). Run once against the real service with login off (clinician page only). **Not built:** a cross-patient alert, a proxy scope, a real-login run of the patient page; the acceptance is not met. Original: No delete endpoint for
  clinical data. `entered-in-error` hides the resource from default views but
  keeps it in history. Patient-requested amendment workflow (HIPAA §164.526):
  accept or deny, with a statement of disagreement.
  **Acceptance:** after entered-in-error the resource is absent from search and present in `_history`. The amendment outcome is visible to readers.
- [ ] **RC-5 (L) — Problems, allergies, medications, immunisations.** **Problems landed 2026-11-24, service only (EH-1).** **Allergies partly landed 2026-10-21** (the first clinical content, native REST only): append-only `allergy_versions` and `allergy_assertion_versions`; `GET`/`POST /api/patients/{id}/allergies`, `PUT …/allergies/{allergy_id}`, `PUT …/allergy-statement`; "no known allergies" is a recorded statement by a named author that cannot be made while an active allergy exists and is voided by anything recorded after it; a care relationship, purpose and consent apply; the banner and an allergy section on the patient page use one answer. 6 unit and 4 Postgres tests, 4 stubbed Playwright tests with axe, 1 real-Keycloak test; hazards H-018 and H-019. **Not built:** problems, medications, immunisations; the HAPI validation and UK Core or US Core profile check (so the acceptance on profiles is **not met**; **read-only FHIR `AllergyIntolerance` search by patient landed 2026-10-21**, hazard H-022: no read by id, no write); coded substances beyond a shape check; drug-class checks (OR-6); break-the-glass; a history screen; verification status (confirmed or not). Left open. Original:
  `Condition`, `AllergyIntolerance`, `MedicationStatement`/`MedicationRequest`
  and `Immunization`, coded (SNOMED, RxNorm/dm+d, CVX). "No known allergies"
  is an explicit assertion. Verification and clinical status are required.
  **Acceptance:** UK Core and US Core profile validation passes in CI (HAPI validator). An empty allergy list shows "not recorded", never "none".
- [ ] **RC-6 (M) — Vitals and observations.** `Observation` with LOINC codes,
  UCUM units, reference ranges and abnormal flags.
  **Acceptance:** a unit mismatch is refused 422. Flags are computed from ranges and covered by unit tests.
  **Landed 2026-10-26, service only:** the pure rules (`observations.rs`), then the append-only store, `GET`/`POST /api/patients/{id}/observations` and `PUT …/{observation_id}` with audit, consent, care relationship, entered-in-error and a 422 with `error_codes` (hazard H-034). 22 unit tests, 7 store tests, 1 HTTP roles test, 2 audit-failure route tests. The acceptance (a unit mismatch is refused 422; flags computed from ranges and unit-tested) is met for the service. **UI landed 2026-10-26 (list and record form on `/patients/[id]`; 21 vitest, 3 stubbed Playwright tests with axe, 1 real-Keycloak test; words in `spec/index.md`).** **Entered-in-error from the page landed 2026-10-26** (reason required, whole record sent with its version; 2 vitest, 1 stubbed Playwright test with axe). **History on the page landed 2026-10-27** (a History button per entry lists every version with its reason; 1 stubbed Playwright test with axe). **Correction from the page landed 2026-10-26** (loads the entry into the form, reason required, PUT with the version; the critical range is carried over; 1 stubbed Playwright test with axe). **Real-Keycloak run of correction and entered-in-error done by hand 2026-10-26 (not in CI).** **Version history endpoint landed 2026-10-26, service only** (`GET …/observations/{observation_id}/versions`; 1 store assertion block, 1 HTTP block covering roles, proxy and no-relationship refusals). **FHIR Observation landed 2026-10-27, read-only** (`interop::fhir_observation`, 7 unit tests; `GET /fhir/R4/Observation?patient=`, 1 unit test and an HTTP block; two shapes pass the HL7 validator against base R4). **Trend table landed 2026-10-27** (per-vital tables of every standing reading, newest first; 3 vitest, 1 stubbed Playwright test with axe). **Not built:** FHIR read by id, write, UK Core / US Core profiles, translations, a device feed, a trend chart, a proxy scope, units beyond the eight vitals, a check of the sender's range. Left open.
  **Carried from RC-9, decided 2026-10-26 (mine, not yet confirmed by the maintainer):** the measured time is stored as a UTC instant and the site's zone at recording is stored beside it (`site_zone`); the author's and the patient's zones are not recorded.
- [ ] **RC-7 (M) — Terminology service.** **Partly landed 2026-10-27 (library only):** the trait and the embedded fixture adapter (`terminology.rs`, 5 tests, no network); a call without a pinned version is refused on all four operations, so the acceptance is met for the fixture. **Not built:** the Snowstorm adapter, any caller, a route. Left open. Original: `TerminologyService` trait with
  `$lookup`, `$validate-code`, `$expand` and `$translate`. Two adapters:
  Snowstorm and an embedded fixture subset for tests.
  **Acceptance:** a code from an unpinned version is refused. Tests run with no network.
- [ ] **RC-8 (L) — Patient summary UI.** **First slice landed 2026-10-28:** `/patients/[id]/summary`, read-only, with the banner, allergies, the latest reading of each vital and a plain list of what is not built (4 vitest, 2 stubbed Playwright tests with axe; hazard H-034). **Not built:** problems, medications, immunisations, results, appointments, reconciliation, the performance and keyboard tests, so the acceptance is **not met**. Left open. Original:
  - `/patients/[id]/summary` showing problems, allergies, active medications, recent results, vitals trend and upcoming appointments
  - pages for problems, allergies, medications and immunisations, with add, edit and entered-in-error
  - medication reconciliation view

  **Acceptance:** chart open is p95 ≤ 1 s in a Playwright performance test on the seeded demo. axe passes. Keyboard-only operation is tested.
- [x] **RC-9 (S) — UTC and time zones.** **Closed 2026-10-26 with the recorded zone deferred to RC-6 (a scoping decision I made from my own recommendation, not yet confirmed by the maintainer: reopen if wrong).** **Partly landed 2026-10-25 (UI only):** the read-at clock names its zone; the access log's days and times, and its filter, use the patient's browser zone; `tests/unit/time-zones.test.ts` runs three zones and a New York DST change. **Site-clock times landed 2026-10-26:** break-glass start and expiry and the "no known allergies" time show on the site's clock with UTC beside them (`siteWhenText`; the reviews list now sends `site_time_zone`). **Deferred to RC-6:** the service stores no recorded zone (whose zone, the author's, the site's or the patient's, is undecided; it matters only when a clinician types a local time); (the HL7 feed queue's received time landed 2026-10-26 too); ~~age uses the UTC date~~ (decided and landed 2026-10-25: the banner's age is counted on the site's calendar day, `EPR_SITE_TIME_ZONE`, one zone per service).
  Store UTC, keep the recorded zone,
  and render in the user's zone.
  **Acceptance:** a time-zone test runs under three zones and around a DST transition.

## M3 — Security, access control, consent

- [x] **SE-1 (L) — Policy engine.** **Landed 2026-10-21, in part.** Combines RBAC roles (plan.md §6.3) with
  ABAC attributes (care team or legitimate relationship, encounter,
  location, purpose of use, security labels). It is evaluated in the service
  on every read and write.
  **Acceptance (met):** a policy matrix test covers each role × resource × label combination (`policy::tests::invariants_hold_across_the_whole_matrix`). The UI cannot bypass the engine because no endpoint skips it (`tests/route_census.rs`; the middleware refuses any route without a table entry).
  **Not built:** no handler calls the record-level `evaluate` yet (none reads a stored record); the care-relationship lookup landed afterwards (administrator-recorded only, see `relationships.rs`); no break-the-glass store or masking (SE-3, SE-4); no ABAC on location or encounter beyond a relationship value; the permission table, label lists and purpose rules are unreviewed by a clinical safety officer or privacy officer and need that before real use; authorization is off when login is off (development only); 401s are not audited.
- [ ] **SE-2 (M) — Consent.** **Partly landed 2026-10-21 (identity only, native REST).** `POST`/`GET /api/patients/{id}/consents` and `PUT …/{consent_id}`; append-only `consent_versions`; `consent.rs` reduces a patient's current active consents to the engine's consent value (deny wins, a permit must name every label so a general permit never unmasks `SUD`, unreadable denies); applied to identity reads (403, audited with consent ids), search (hidden results dropped) and the duplicate check (a candidate the registrar may not see is returned as `restricted`). 19 unit tests (each core rule fails under a mutation), 5 Postgres tests, and a by-hand run against Keycloak and the API as clinician, receptionist and clinical admin. **Not built, so the acceptance is NOT met:** "bulk export honours consent" (no export exists); any clinical record for a denial to hide (allergies now exist and consent applies to them; nothing else yet); the national data opt-out *service* (the local record exists, but `research` is permitted to no role, so it changes nothing today); the UI sending a purpose of use, so patients can use it; FHIR `Consent`; (**the consent and relationship page landed 2026-10-21**, see below); automated handler-level tests of the denial paths (the by-hand run is the only check of the controller wiring); an emergency override (today a refusal stands even in an emergency, which needs a privacy-officer decision). **Page landed 2026-10-21:** `/patients/[id]/access` lists and edits the care relationships and the consent of a patient: record or end a relationship, record a deny or permit (roles, purposes, kinds of record, labels, dates) or the local national data opt-out, withdraw or retract a consent; roles that may not are told so. 3 vitest, 2 stubbed Playwright tests with axe, and a real-Keycloak test (grant 200, deny 403, withdraw 200, end 403). **Not built for the page:** editing more than one provision at once, editing a consent in place (record a new one), a patient-facing version of the page (the patient role may manage their own consent through the API, but the page is not linked from `/my-record`), names for the people instead of token ids, a picker for people. Left open. Description: FHIR `Consent` (permit/deny provisions by
  actor, purpose, data class and period). National data opt-out for
  secondary use. 42 CFR Part 2 segmentation via the `SUD` label.
  **Acceptance:** a denied provision hides the data and audits the denial. Bulk export honours consent.
- [ ] **SE-3 (M) — Break-the-glass.** **Landed 2026-10-21 except the notification** (grant, 4 hours, reason, flagged audit rows, auditor review queue and UI; hazards H-008 and H-024; see CHANGELOG for what is not done: no real-time notification to a privacy officer, no alert or count in the UI, no masking). A mandatory reason, a time-boxed grant
  (default 4 hours), a real-time notification to the privacy officer, and a
  review queue.
  **Acceptance:** access without a relationship gets 403 with a BTG offer. After BTG, access is granted and the audit row carries the flag and reason. The grant expires on time.
- [ ] **SE-4 (M) — Sensitive record masking.** `R`/`V` confidentiality,
  `PSY`, `HIV`, `SUD` and `ETH` labels mask content and show "restricted
  information exists".
  **Acceptance:** the masked response contains no restricted data, checked by a JSON scan test. **In part 2026-11-25 (EH-8):** three lists, whole entries withheld, with that test; only the care team is told that anything is (OQ-PI5).
- [ ] **SE-5 (M) — Multi-tenancy.** `tenant_id` on every table, PostgreSQL
  RLS, per-tenant data-encryption keys.
  **Acceptance:** a cross-tenant read returns nothing even with a forged id (DB-level test with RLS on).
- [ ] **SE-6 (S) — Patient access log.** The patient sees who accessed their
  record and when (role and organisation; staff names per deployment policy).
  **Acceptance:** a portal test shows an access made by a clinician.
  **Partly landed 2026-10-21** (acceptance met): `GET /api/me/patients/{id}/access-log` (patient or proxy only, purpose
  `patient-access`, 50 per page, newest first) and a section on `/my-record`, read on request. Run against real Keycloak:
  a clinician's treatment view appears to the patient as "A member of staff viewed your identity record. Purpose:
  treatment." with no staff identifier in the page; the clinician cannot read the log (403, audited). **Role and organisation landed 2026-10-21:** every audit row
  written while handling a request carries `detail.actor` `{roles, organisations}` from the token, and the log shows
  "A member of staff (clinician, riverside) viewed your identity record." (older rows say only staff). **Filter and date range landed 2026-10-25:** `from`, `to`, `by`, `refused`, `purpose` on the API, and a form on `/my-record`. **Not built:**
  staff names by deployment policy (none are recorded), (an accounting-of-disclosures CSV landed 2026-10-25; no signed or formal report), any
  alert to the patient. Left open.
- [ ] **SE-7 (M) — Hardening.** Security headers, CSP, rate limiting,
  session timeout with re-auth for sensitive actions, encryption at rest
  documented, ZAP baseline in CI, cargo-deny, SBOM.
  **Acceptance:** the ZAP job has no high or medium findings. The SBOM check passes.

- [x] **SE-8 (M) — Keycloak token verification.** **Landed 2026-10-20.** The guard accepts Keycloak access tokens
  (`EPR_KEYCLOAK_*`), routes by token shape (`v4.` to PASETO, else Keycloak), and records the token `sub` as the audit
  agent. A development realm and compose profile run Keycloak 26.3.0 on the shared PostgreSQL under Podman.
  **Acceptance (met):** 8 DB-free tests with a local OIDC provider; by hand against the real Keycloak, a token gets 200 and no
  token, garbage and a PASETO-shaped token get 401; four bad configurations each refuse to start; `cargo deny` clean.
  **Not built:** roles are not consulted (SE-1); TLS or a Keycloak reachable from inside compose; brokering to Entra ID;
  testing beyond Keycloak 26.3.0 `start-dev`.

- [x] **SE-9 (L) — UI sign-in with Keycloak.** **Landed 2026-10-21.** Authorization code flow with PKCE through the `epr-web` client, in the UI's
  backend-for-frontend: the browser holds one opaque `httpOnly` session cookie, the server holds the tokens and sends the
  access token to the API, refresh and sign-out work, and an idle session ends.
  **Acceptance:** a Playwright run against a Keycloak container signs in, calls a protected API route, and signs out; a
  tampered or expired session is refused; no token is readable by page scripts.
  **Met by hand** (`playwright.keycloak.config.ts`: 5 passed, 1 skipped) except expiry, which is unit-tested with a stub provider.
  **Not built:** the end-to-end run in CI (a shared session store is OS-8); Keycloak-initiated logout; Entra ID;
  translated sign-in strings.

## M4 — Documentation

- [ ] **DO-1 (L) — Clinical notes.**
  - `Composition` and `DocumentReference`, problem-oriented templates (SOAP and specialty)
  - draft → signed; co-sign / attestation
  - signed notes accept only addenda

  **Acceptance:** editing a signed note gets 409 and an addendum is the only path. Co-sign is required for configured roles.
- [ ] **DO-2 (M) — Copy-forward provenance.** Text copied from a prior note
  is marked with its source in storage and visibly in the UI. A note's copied
  percentage is shown.
  **Acceptance:** copied text keeps a link to its source after save. The copied percentage is computed (unit test).
- [ ] **DO-3 (M) — Smart phrases.** User and shared macros. Each insertion is
  traceable.
  **Acceptance:** inserted text records which macro and version produced it.
- [ ] **DO-4 (L) — Structured forms.** FHIR `Questionnaire` and
  `QuestionnaireResponse` (SDC subset: enableWhen, calculated items),
  authored by clinical admins without code changes.
  **Acceptance:** a form round-trips. A calculated score matches published examples, for example PHQ-9.
- [ ] **DO-5 (M) — Flowsheets and NEWS2.** A vitals charting grid. NEWS2
  is computed with escalation guidance.
  **Acceptance:** NEWS2 matches the RCP reference cases. The hazard log has an entry for score miscalculation.
- [ ] **DO-6 (M) — AI-drafted content boundary.** Content from a SMART app
  such as an ambient scribe arrives as a draft, with Provenance naming the
  device or AI agent, and must be reviewed before signing.
  **Acceptance:** an AI-drafted note cannot be signed without an explicit review action. The provenance survives signing.

## M5 — Orders, results, decision support

- [ ] **OR-1 (L) — CPOE.** `ServiceRequest` (lab, imaging, referral,
  nursing) and `MedicationRequest`, with draft → signed → active → completed
  and cancelled. Identity re-confirmation is required when the user switched
  patients in the last N seconds.
  **Acceptance:** order sign is p95 ≤ 2 s. A wrong-patient guard test passes. Every state change carries provenance.
- [ ] **OR-2 (M) — Order sets.** Versioned, clinician-curated sets with
  defaults.
  **Acceptance:** applying a set creates draft orders and none is signed automatically.
- [ ] **OR-3 (L) — HL7 v2 inbound.** **Partly landed 2026-10-21 (library only):** `src/interop/hl7_adt.rs` reads ADT A01/A04/A08/A28/A31 into an identity record and builds `AA`/`AE`/`AR` acknowledgements; 9 unit tests. **MLLP listener landed 2026-10-21** (`src/mllp.rs`, `src/adt_feed.rs`, `operations/hl7/README.md`): off unless `EPR_MLLP_BIND` is set, loopback unless explicitly allowed, framing with size, connection and idle limits; a message is matched on its identifiers and creates, updates or changes nothing, is audited (configured agent, peer address, no content) in one transaction with the write, and is answered `AA`/`AE`/`AR`; a possible duplicate, a different birth date or national health number, and an ambiguous match are refused (`AE`). The integrator role may now create and update identity (policy). 8 + 7 unit tests, 4 TCP-and-Postgres tests (with a pool of one connection), and a by-hand run against the running service (created, unchanged, corrected, refused, unsupported, audited). Hazard H-021. **Work queue landed 2026-10-21** (`feed_refusals`, `/api/feed/refusals`, administrator only; a refused message is kept until a person closes it once with an outcome and a reason; hazard H-023; fuzz tests on the parser and framing). **Queue screen landed 2026-10-21** (`/admin/feed`; tested against the real stack). **Not built:** an alert for the queue and a count outside the admin pages (a refusal nobody opens is silent; the open count shows on the admin pages), re-apply, `A03`/`A40`, `PV1`, ORU, SIU, mapping to FHIR beyond the identity record, TLS and authentication, other character sets, a sample corpus of real messages (the parser acceptance is **not met**), a conformance run with a real sender. Left open. Original description: An MLLP listener plus a parser for
  ADT A01/A03/A04/A08/A40 and ORU R01, mapped to FHIR. Unmatched messages go
  to a work queue.
  **Acceptance:** the sample message corpus parses. A message for an unknown patient is queued, not dropped. The parser is fuzzed.
- [ ] **OR-4 (L) — Results inbox and closed loop.** **First slice landed 2026-11-09 (WL-1, H-050):** results as append-only versions with a version-named sign-off, through `/api/patients/{id}/results`, filed by a clinician by hand; see the service spec. **Not built:** everything below. Routing to the ordering
  clinician or the team. Abnormal results first. Bulk acknowledge of normal
  results. An unacknowledged abnormal result escalates after a configured
  time (SAFER guide: test results).
  **Acceptance:** an escalation test uses a fake clock. Acknowledgement is audited. A result whose order has no clinician goes to a fallback queue.
- [ ] **OR-5 (L) — CDS Hooks client.** `patient-view`, `order-select` and
  `order-sign` hooks with prefetch. Cards are tiered: interruptive only for
  high severity and actionable; others passive. Override reasons are
  captured.
  **Acceptance:** a stub CDS service returns cards that render at the right tier. Overrides are stored. A CDS timeout never blocks signing (fail open, recorded in the hazard log).
- [ ] **OR-6 (M) — Built-in safety checks.** Drug-allergy matching (class
  level, via terminology) and duplicate-order detection. The drug
  interaction knowledge base comes from an external CDS service only. Ship
  demo fixtures labelled "not for clinical use".
  **Acceptance:** an allergy to penicillin fires on an amoxicillin order. The fixture banner is present in the demo profile.
- [ ] **OR-7 (S) — Alert analytics.** Override rate per rule and alert
  volume per user per day.
  **Acceptance:** the dashboard numbers match seeded data.

## M6 — Interoperability and apps

- [ ] **IO-1 (M) — CapabilityStatement.** **Partly landed 2026-10-25:** `/fhir/R4/metadata` is built (hand-written) and a census test asserts the interactions it states equal the mounted routes. **Second slice 2026-10-25:** a test asserts the search parameters stated for Patient, AllergyIntolerance and AuditEvent are those the code reads, and found that FHIR AuditEvent search ignored `_id` and `_lastUpdated` (any `_` parameter) and so returned unfiltered events; now refused. **Third slice 2026-10-25:** resource types and interactions are now generated from the mounted routes. **Open:** (Patient and AllergyIntolerance search now refuse unknown parameters too, as AuditEvent does; FHIR allows ignoring them, but a dropped filter looks like a filtered list); `date` and version are hand-set.
  `/fhir/R4/metadata`, generated
  from the mounted routes.
  **Acceptance:** a census test asserts every FHIR route is listed and nothing extra is.
- [ ] **IO-2 (L) — SMART App Launch 2.2.**
  - `/.well-known/smart-configuration`
  - EHR launch and standalone launch, PKCE
  - granular scopes mapped to the policy engine
  - backend services (asymmetric client auth)

  **Acceptance:** the Inferno SMART tests pass in CI. A scope narrower than the policy wins.
- [ ] **IO-3 (L) — US Core and UK Core conformance.** Validate every
  stored and returned resource against the profiles.
  **Acceptance:** the Inferno (g)(10) test kit runs in CI and failures are listed in the status file (not hidden). The UK Core validator runs clean on the fixtures.
- [ ] **IO-4 (M) — Bulk Data `$export`.** Bulk Data Access 3.0.0 (OQ-OM5, decided 2026-12-08). Patient, Group and system level.
  NDJSON, asynchronous, honouring consent and labels.
  **Acceptance:** an export of the seeded demo matches the resource counts. Restricted data is excluded.
- [ ] **IO-5 (M) — IPS `$summary` and `$everything`.**
  **Acceptance:** the IPS document validates against the IPS IG. `$everything` is audited as an export.
- [ ] **IO-6 (M) — Subscriptions and webhooks.** R5-backport topic-based
  subscriptions with signed webhook delivery from the outbox.
  **Acceptance:** delivery retries with backoff. The signature is verified in the test.
- [ ] **IO-7 (S) — SQL-on-FHIR v2 views.** ViewDefinitions for the main
  analytics tables.
  **Acceptance:** the views run against the export and produce the expected columns.
- [ ] **IO-8 (M) — EHI export.** A full single-patient electronic health
  information export (ONC (b)(10) shape), downloadable by the patient.
  **Acceptance:** the export includes every resource type held for the patient (census test).

## M7 — Care coordination, scheduling, portal, downtime

- [ ] **CA-1 (L) — Encounters and ADT.** `Encounter` and `EpisodeOfCare`. **Pathway-first (2026-11-04, spec/05 §5.2.1):** encounters are events along a care pathway and `EpisodeOfCare` is administrative or derived; build CA-2's pathway model first, and no clinical rule may depend on an episode existing.
  Admit, transfer, discharge, bed board, discharge summary.
  **Boundary (PA-1, proposed):** the EPR owns the clinical encounter and a minimal bed board; administrative ADT arrives from a PAS when one is present.
  **Acceptance:** an ADT state machine test passes. The discharge summary pulls the active problems and medications.
- [ ] **CA-2 (M) — Care pathways, plans, goals, care teams, tasks.** **The organising unit of the record (2026-11-04, spec/05 §5.2.1, FR-8.8, FR-8.9):** the first view of a patient is their open pathways, each with an owner, a current step and a next step or the reason there is none; referrals, orders and appointments are steps. Open details: OQ-CP1 to OQ-CP4. Add the hazard row with the first code.
  **Acceptance:** a task assigned to a care team appears in each member's worklist.
- [ ] **CA-3 (M) — Referrals with closed loop.** **Third slice landed 2026-11-03:** the patient-page "Referrals" section (list, send form with an idempotency key, one button per event in the new `next` field the API returns), unit test that `next` is the state table, e2e test with axe. **Second slice landed 2026-11-03:** four routes under `/api/patients/{id}/referrals` (list, history, send, step) with the `Referral` policy resource, audit rows and OpenAPI entries; `tests/http_referrals.rs`; who is referrer or recipient is OQ-PC2, assumed. **Still not built:** a patient-facing view, translations, the redirect that creates a linked referral, the unmatched-outcome queue, FHIR `ServiceRequest`/`Task`, timeouts. **First slice landed 2026-11-02:** the append-only store only: migration 22 (`referral_versions`, `referral_current`, triggers refuse update, delete and truncate), `src/referrals_store.rs` (`request`, `advance` with a `Step`, `current`, `for_patient`, `history`) over the pure state table of PC-1, enforcing the sender's role, a note where the event needs one, a stale `expected_version` as a conflict and an existing patient; `tests/referrals_store.rs` (5, database-gated). **Not met:** no route, policy row, screen, FHIR mapping, audit row, worklist, timeouts (PC-3), unmatched-outcome queue (PC-2) or appointment detail; `Book` carries no date; nothing calls the store, so no referral can be made through the service. `ServiceRequest` plus
  `Task`, with status tracked until the outcome is received.
  **Boundary (PA-1, proposed):** the EPR owns the clinical request and its closed loop; referral administration and triage outcomes stay in a PAS, linked by external reference.
  **Acceptance:** a referral with no response after N days escalates (fake clock).
- [ ] **CA-4 (L) — Scheduling.** `Schedule`, `Slot` and `Appointment`.
  Templates, a waitlist and reminders by email.
  **Boundary (PA-1, proposed):** this shrinks to a scheduling port plus a minimal scheduler for use without a PAS. Waiting lists beyond a basic one, RTT clocks, reminder ladders and transport are not built here; a PAS owns them.
  **Acceptance:** double-booking is refused unless overbooking is configured. Reminder emails are sent in a test.
- [ ] **CA-5 (L) — Patient portal.**
  **Boundary (PA-1, proposed):** the portal owns clinical content and proxy access to the record; booking, rebooking and reply links belong to a PAS, and the portal reads appointments through the scheduling port.
  - `/portal`: results with configured release rules, letters, secure messaging, booking, questionnaires and record download
  - proxy access (parent/carer), with adolescent confidentiality rules

  **Acceptance:** a proxy cannot see data the policy marks adolescent-confidential. Results release follows the rule table.
- [ ] **CA-6 (M) — Inbox and worklists.** A team inbox with delegation and
  keyboard-first triage.
  **Acceptance:** keyboard-only triage of 10 items has a Playwright click/time budget.
- [ ] **CA-7 (M) — Downtime snapshot.** A per-location encrypted read-only
  export of active patients' summaries, medications, allergies and MAR, and
  a printable IPS.
  **Acceptance:** the snapshot opens with the service stopped. Its age is shown on every page.

## Assurance (spans all milestones)

- [ ] **AS-1 (M, then ongoing) — Clinical safety file (DCB0129).** A
  clinical risk management plan, a hazard log (`governance/clinical-safety/hazard-log.csv`)
  and a safety case report template. The CSO role is named (OQ-2).
  **Acceptance:** CI fails if a PR labelled `clinical-impact` does not touch the hazard log.
  **Partly landed 2026-10-21:** `governance/clinical-safety/hazard-log.csv` (15 hazards for what exists, 7 open, none
  accepted or closed), unsigned plan and safety-case templates, `scripts/check-hazard-log.py` (with 9 unit tests, in
  the docs job) and `scripts/check-clinical-impact.sh` plus a `hazard-log` job for `clinical-impact` PRs. **Not built:**
  a named CSO (OQ-2), any review of the ratings (the author's proposals, not validated), a safety case report. The
  workflow has never run on GitHub (no remote); the script was run locally. Left open.
- [ ] **AS-2 (M) — Governance pack.** DPIA, record of processing, personal
  data inventory, retention schedule (UK Records Management Code of Practice
  2023 and US ranges), DTAC 2026 checklist, accessibility statement, and a
  HIPAA Security Rule mapping (to the 2025 NPRM baseline, marked "not final").
  **Acceptance:** every document is linked from `governance/README.md`, and no document claims certification.
- [ ] **AS-13 (S) — Hazard closure needs evidence, on every push.** Per [`spec/hazard/index.md`](spec/hazard/index.md):
  `closed` needs `closed_on`, `closure_evidence` (paths that exist) and `closure_note`; reopening anyone may do, with a reason;
  the sign-off comparison also runs on pushes to `main`. **Not clinical** (a check on the log, no hazard changes).
  **Acceptance:** a unit test closes a hazard without evidence and fails, one with evidence by a listed reviewer passes,
  and a push that closes a hazard without a listed author fails in CI. Needs OQ-2 and, for the push guard, pull requests
  required on `main` (owner's setting).
- [ ] **AS-14 (M) — Signed hazard closure.** The commit that closes a hazard must carry a signature by a key listed for the
  CSO. **Not clinical.** **Acceptance:** an unsigned closing commit fails; a commit signed by an unlisted key fails.
- [ ] **AS-15 (M) — Closure evidence does not rot.** A closed hazard whose evidence path later disappears fails the
  check; each hazard may list watched code paths, and a change there asks for the CSO's review; a signed tag per release
  freezes the log. **Not clinical.** **Acceptance:** deleting a closed hazard's evidence file fails the docs job.
- [ ] **AS-16 (M) — ISO 14971 readiness.** Per the table in [`spec/hazard/index.md`](spec/hazard/index.md): risk acceptability
  criteria in the risk plan, an intended-use and foreseeable-misuse statement, `harm` and `control_type` (design,
  protective, information) columns in the hazard log, an overall residual-risk judgement, and a post-production feedback
  process. **Not clinical** until a module is declared a device; the CSO and the MHRA boundary decide that (OQ-2, AS-11).
  **Acceptance:** each row of the table is marked met, partial or not met with evidence; no document claims conformity.
- [ ] **AS-17 (M) — Hazard register in the product: only the CSO retires, with evidence.** **Landed 2026-10-28 in part:** the role, the append-only table, the rules, the routes (403 without the role even with login off, 422 without evidence, four eyes, reopen by any writer), audit rows with evidence hashes only, the inventory rows, the Keycloak role, hazard H-036, and tests (see the CHANGELOG). **Not met:** the acceptance line about the route census listing a `hazard:retire` permission for one role: retire is gated in the handler by the token's role, not by a separate permission in the table, because the table is per resource and action; no one holds the role (OQ-2); no UI screen; evidence is stored as a hash and reference only. Left open. Original: Per
  [`spec/hazard/index.md`](spec/hazard/index.md) "In the EPR system itself": a `clinical-safety-officer` role and a
  `hazard:retire` permission in the policy table; an append-only `hazard_events` table (trigger refuses update and delete);
  a retire route that answers 422 without evidence (kind, reference, time, SHA-256) and 403 to every other role; reopen open
  to any safety reader; every event audited; the table listed in the personal-data inventory. **Clinical-adjacent:** add a
  hazard row when it lands. **Acceptance:** tests show a clinician, a service identity and an agent are refused, a retire with
  no evidence is a 422, an UPDATE and a DELETE on the table fail, and the route census lists the permission for one role only.
  Needs OQ-2 and a decision on the two-registers question.
- [ ] **AS-18 (M) — Deployer baseline and the gate link.** The manufacturer's hazards ship as a baseline a deployer cannot
  retire, only mark "does not apply here" with evidence; a feature gate (PA-4) cannot reach `Show` while a linked hazard is
  open; a scheduled re-hash reopens a hazard whose evidence changed. **Clinical:** retiring can switch a feature on, so a
  hazard row and the CSO's review come first. **Acceptance:** a linked feature stays `Inert` with an open hazard and
  a test shows a changed evidence file reopens it.
- [ ] **AS-3 (S) — SAFER Guides mapping.** The eight 2025 guides mapped to
  features and gaps.
  **Acceptance:** each practice is marked met, partial or not met with evidence.
- [ ] **AS-4 (L) — Usability programme.**
  - a documented UCD process (NISTIR 7741 / ISO 9241-210)
  - formative testing from M2
  - summative NISTIR 7804 testing at M8 on the (g)(3) critical tasks with ≥ 10 users each, reported in NISTIR 7742 format

  **Acceptance:** the report exists and SUS is ≥ 75, or the shortfall and its remediation are recorded.
- [ ] **AS-5 (M) — Click and time budgets.** **Partly landed 2026-10-25:** `tests/e2e/budgets.spec.ts` and `budgets.json` budget the actions (clicks, text boxes, lists) for register a patient (6) and record an allergy (5), and fail above budget + 10%. **Open:** prescribe, acknowledge results and sign a note do not exist yet; no time budgets (stubbed API); the count is of the test's own steps, so it catches a task getting longer, not a shorter route nobody tried. Playwright budgets for critical
  tasks: register a patient, record an allergy, prescribe, acknowledge
  results, sign a note.
  **Acceptance:** CI fails when a budget regresses by more than 10%.
- [ ] **AS-6 (M) — Load and chaos tests.** `scripts/load-test.mjs` with
  1M patients and 50M resources, and `scripts/chaos-test.sh` (database and
  service faults).
  **Acceptance:** the plan.md §6.6 targets are met or the gap is recorded in `BENCHMARKS.md`.
- [ ] **AS-7 (M) — Backup, restore, recovery.** Scripts, a restore test in
  CI, the recovery objectives documented, a runbook, and downtime
  procedures.
  **Acceptance:** the restore job restores and verifies the audit hash chain.
- [ ] **AS-8 (M) — Demo dataset.** Fictitious patients (Synthea-style),
  seeded by `scripts/seed-demo.mjs`, and the compose `demo` profile.
  **Acceptance:** the demo contains no real identifiers. national health numbers come from the 999 test range only.
- [ ] **AS-9 (S) — Role-targeted documents.** `locales/en-gb-oxendict/for/`
  documents for the chief clinical information officer, Caldicott guardian,
  clinical safety officer, CIO, CISO and data protection officer.
  **Acceptance:** linked from `index.md`.
- [ ] **AS-10 (S) — Comparisons.** `COMPARISONS.md` against OpenEMR,
  OpenMRS, Medplum, HAPI FHIR and EHRbase, stating plainly where we are
  behind.
  **Acceptance:** each claim is sourced or marked unverified.
- [ ] **AS-11 (S) — Primary-source checks.** Resolve the plan.md §12 list.
  **Acceptance:** each item is confirmed, corrected or dropped, with a source link.

---

## Research 2026-10-21 — code quality and new capabilities

From [plan.md §14](plan.md#14-research-pass-2026-10-21-code-quality-and-new-capabilities). The code was read, not run,
except for `pnpm run check` and a throwaway matcher probe; each defect below must be reproduced by a failing test
before it is fixed. Items marked **clinical** change what a clinician sees or what the matcher decides: they need a
hazard-log row (AS-1) in the same commit. Keep each entry to description, acceptance and status; put history in
`CHANGELOG.md`. `scripts/generate-status.sh` counts the `CQ` prefix.

### Patient-safety defects (do first)

- [x] **CQ-1 (S) — Matcher symmetry.** **Landed 2026-10-21:** equal-length given names are averaged both ways and the lower kept; a regression test and a 122,500-pair grid test (not proptest: that is CQ-30), H-001 updated. **Clinical.** `given_similarity` (`src/engine.rs:309`) averages from `a` when both
  given-name lists have equal length, so `compare(a, b)` and `compare(b, a)` can reach different decisions.
  Score both directions and take the minimum (or a symmetric assignment).
  **Acceptance:** a proptest asserts `compare(a, b) == compare(b, a)` over generated patients with valid dates; the
  `["John","J"]` vs `["John","Smith"]` case is a named regression test.
- [x] **CQ-2 (S) — Placeholder national health numbers.** **Landed 2026-10-21** (repeated-digit numbers invalid; shared national health number with both names disagreeing goes to Review; 4 matcher tests; the service on matcher 0.2.0 refuses a placeholder at registration with its own message, 1 test; H-001). **Clinical.** `is_valid_national_number` (`src/national_number.rs:9`) accepts
  `0000000000`, `1111111111`, `9999999999` and other repeated-digit numbers. Reject them (and any configured
  placeholder list) as identifiers that can decide a link; add a conflict when a shared national health number comes with very
  different names. Keep the 999 test range valid for demo data (AS-8).
  **Acceptance:** two different people carrying `0000000000` and the same birth date are not AutoLinked (test).
- [x] **CQ-3 (S) — national health number plus different birth date.** **Landed 2026-10-21** in the matcher (threshold removed, 1 test over 4 dates, H-001); in the service from matcher 0.2.0. **Clinical.** `src/engine.rs:180` adds the birth-date
  conflict only when similarity is below 0.5; spec §4 says any two different full dates go to Review. Drop the
  threshold (or change the spec and record why).
  **Acceptance:** shared national health number with `1980-01-01` vs `1980-01-28` gives Review with a conflict (test).
- [x] **CQ-4 (S) — Birth-date typo rule and impossible dates.** **Landed 2026-10-21** in the matcher (digit-slip rule, calendar check, 2 tests, H-001); in the service from matcher 0.2.0. **Clinical.** Give typo credit only for a one-digit
  edit or an adjacent-digit or day/month swap (`src/engine.rs:350`); reject impossible dates such as `2020-02-31`
  (`src/normalize.rs:55`).
  **Acceptance:** 1950 vs 2010 scores as a mismatch; `2020-02-31` is absent with a reason; each branch has a test.
- [x] **CQ-5 (S) — Empty given name is absent, not zero.** **Landed 2026-10-21** in the matcher (1 test, H-001); in the service from matcher 0.2.0. **Clinical.** Filter tokens whose fold is empty in
  `given_similarity`, as `family_similarity` already does.
  **Acceptance:** given `["-"]` yields `None` for the given-name field (test).
- [x] **CQ-6 (S) — Wrong-patient display on navigation.** **Landed 2026-10-21** for `/patients/[id]` (state cleared on change, stale answers dropped, 2 Playwright tests, H-016). **Not built:** the same guard on `/patients/[id]/access` and `/my-record`. **Clinical.** `patients/[id]/+page.svelte:41` keeps the
  previous patient's banner and allergies until the next response arrives, and a late response can overwrite the
  current patient. Clear state when `id` changes and drop any response whose id is no longer current (as
  `PatientBanner` does for the photo); same for `reloadAllergies` and `look()`.
  **Acceptance:** a Playwright test with a delayed route for patient A, navigating to B, never shows A's name or
  allergies under B's URL.
- [x] **CQ-7 (M) — Duplicate-creation race.** **Landed 2026-10-21:** one registration lock for every patient creation (registration and HL7 ADT), check on the transaction; a Postgres race test, and the handler checked by hand under a one-connection pool (no handler-level test yet: CQ-16); H-002. **Clinical.** The duplicate check (`controllers/patients.rs:473`,
  `adt_feed.rs:272`) runs outside the creating transaction. Inside the transaction take
  `pg_advisory_xact_lock` per identifier (or per family name and birth date when there is none), re-run the
  candidate search on the transaction, then insert.
  **Acceptance:** a DB-gated test fires two concurrent creates for the same person and gets one record plus one
  duplicate warning.
- [x] **CQ-36 (S/M) — The duplicate check drops candidates past 200.** **Landed 2026-10-21** (ranked by evidence before the cut; `candidates_cut` in the 409, audit rows and the page; Postgres and Playwright tests; H-002). **Not covered:** a name-only or birth-date-only match can still be cut (RC-2). **Clinical.** `patients_store::candidates`
  takes `LIMIT 200` ordered by patient id. When more than 200 records share a birth date (a large population) or a
  family name, the real duplicate can be cut, and nothing says so (found by CQ-10's test). Rank the strongest evidence
  first (a shared identifier, then family name and birth date together), and say when the list was cut.
  **Acceptance:** with 250 records sharing a birth date, the one with the same identifier, or the same family name and
  birth date, is still a candidate (Postgres test); a cut list is flagged in the 409.
- [x] **CQ-37 (S) — A shared national health number links with nothing else present.** **Landed 2026-10-25 in the matcher; released as matcher 0.4.0 on 2026-10-26 and the service runs 0.4.0.** The decision (apply the missing-evidence guard on this path: absent given name, family name or birth date means Review) was the maintainer's, recorded in `spec/patient-identity/index.md`; `tests/properties.rs::a_shared_national_number_alone_goes_to_review` replaces the pinned-gap test; `tests/fields.rs` helper now gives names. The Clinical Safety Officer has not reviewed it. **Clinical.** Found by CQ-30. In `engine.rs` a shared valid national health number returns `AutoLink` with no names and no birth date on either record, and removing one side's *conflicting* birth date turns `Review` into `AutoLink`. Every other pair needs given name, family name and birth date present to auto-link (`AGENTS.md`: a missing field blocks an automatic link). H-001 lists that control without the exception. **Decide first (clinical safety officer):** keep the rule that the number decides, or apply the missing-evidence guard on this path too. **Acceptance:** the decision is in `spec/patient-identity`, H-001's controls say what is true, and `tests/properties.rs::a_shared_national_number_alone_auto_links_today` is changed to match. Nothing is changed in code by this item until the decision.
- [x] **CQ-39 (M) — Every write route refuses when its audit row cannot be written.** **Clinical** (an unaudited change to a record). **Landed 2026-10-24** (`tests/http_audit_refusal.rs` and `http_audit_refusal_roles.rs`: all 18 write routes answer 500, store nothing, then succeed once audit works; a census fails on a new write route). **Not done:** the response body and the failure counter are not asserted; the failure is a trigger, not a real storage fault. The rule is in `spec/audit/index.md` and NFR-7. Only patient create and update have a test (`tests/audit_chain.rs`, at store level). **Steps:** a test helper that makes the audit insert fail (the trigger used there), then one test per write route through the router: patient create and update, consent, relationship, allergy and the "no known allergies" statement, photo, merge and unmerge, break-the-glass grant, resolving a feed refusal, and an ADT-feed registration. A census test fails when a route in `routes::TABLE` that writes has no such test. **Acceptance:** with the audit insert failing, each write returns 500 and the stored data is unchanged (a read afterwards shows the old version); a new write route with no test fails the census.
- [ ] **CQ-38 (M) — Move the service and UI to `conflict_codes`.** **Mostly landed 2026-10-25:** matcher 0.3.0 is published and the service pins it; the 409 body already carries `conflict_codes` inside each candidate (the matcher's `MatchResult`); the compare and registration pages translate every code (`src/lib/conflicts.ts`, words in `src/lib/translations.ts`, ar, cy, de, es, fr, hi, zh, machine-written and unreviewed), tested for all nine codes in every locale and in the browser for de, ar and fr, with English as the fallback for an unknown code. **Merge refusals landed 2026-10-25:** a merge refused as not the same person is 422 with `conflict_codes` beside the English text (no link note is written for a refusal, so there was no stored English to change) and the merge section shows it translated. **Rule refusals landed 2026-10-26:** the other merge and unmerge refusals carry a `refusal` code (and `refusal_into`), translated in the merge section in all nine locales. **Open:** clinician review of the translations; the retest decision for H-001 against 0.4.0; the HL7 feed, photo and FHIR refusals and the other record types' validation messages are still English. **Registration refusals landed 2026-10-26:** a refused patient carries `error_codes`, translated on the registration and edit pages. **Clinical** (the words a clinician reads when two records may be one person). Follows CQ-19's tenth slice. The matcher now returns `conflict_codes` beside the English `conflicts`; the service pins matcher 0.2.0 and `links.rs` writes the English text into link notes, and the UI prints `conflicts` as received on `patients/compare` and `patients/new`, so reasons are English in every locale. **Steps:** release the matcher (0.3.0, with the CQ-19 changes and a decision on H-001's retest), bump the service, add `conflict_codes` to the 409 body and to the FHIR-free link note, and map each `code` to a translated message in the UI (machine-written until reviewed). Keep `conflicts` for one version for older clients. **Acceptance:** each of the nine codes has a UI test in two locales; the service test shows both fields in the 409; a code the UI does not know falls back to the English text, never to nothing.
- [x] **CQ-8 (S) — Background poll keeps the session alive.** **Landed 2026-10-21; real-Keycloak test landed 2026-10-26** (`tests/e2e-keycloak/signin.spec.ts`, run with `EPR_E2E_IDLE_SECONDS=140`: the warning shows, one press clears it, the API still answers 200; it does not wait for the session to end, which "an idle session ends" covers separately) (background marker honoured by hook and proxy, warning with Stay signed in, 6 unit tests, H-025).  The 60-second `look()` poll refreshes `lastSeen`
  (`src/lib/server/session.ts:72`), so the 15-minute idle timeout never fires on an open page. Mark background
  requests so the BFF does not count them as activity, and warn before the idle timeout.
  **Acceptance:** a unit test shows a background request does not extend the session; an e2e test sees the
  warning.

### Service

- [x] **CQ-9 (S/M) — Typed ids and indexes.** **Landed 2026-10-21:** 14 queries bind `$n::uuid` (`ids::uuid`, source census); migrations 11 and 12 turn the `*_current` views filtered off their key into anti-joins and index identifiers and birth date; equivalence and plan tests. **Moved to RC-2:** a folded family-name index for name search and the duplicate check. Parse ids to `Uuid` and bind `$1::uuid` instead of
  `patient_id::text = lower($1)` (11 queries). Add search indexes on identifiers, birth date and folded family name;
  review the `DISTINCT ON` `*_current` views.
  **Acceptance:** `EXPLAIN` of a patient read and a search uses an index (DB-gated test asserting no seq scan on a
  seeded table); a malformed id returns 404 without a query.
- [x] **CQ-10 (M) — Batch consent checks.** **Landed 2026-10-21** (`sources_of_many` and `active_with_merged`: two queries; equivalence test against the old method; not counted by a test). Replace the per-patient `links::sources_of` + `active_for` loop
  (`controllers/patients.rs:180`) with one query over `uuid[]`.
  **Acceptance:** a 50-result search issues a constant number of queries (counted in a DB-gated test), with the
  same verdicts as before.
- [x] **CQ-11 (M) — `ApiError` and a shared controller module.** **Landed 2026-10-22** (`api_error.rs`; `controllers/common.rs`; gate and 401 by path; error census; Postgres gate test). **Not done:** handlers on `?` (CQ-13). Move the 14 shared helpers out of
  `controllers/patients.rs` into `controllers/common.rs`; add an `ApiError` enum implementing `IntoResponse` so
  handlers use `?` and every body has one shape. Make the route gate's refusal path-aware (an `OperationOutcome`
  on `/fhir/R4`, JSON on `/api`, not `text/plain`).
  **Acceptance:** no handler builds `json!({"error": …})` by hand (grep census test); the FHIR 403 is an
  `OperationOutcome` (test).
- [x] **CQ-12 (M) — Store helpers and typed conflicts.** **Landed 2026-10-22** (`store.rs`: `pg`, `db_err` naming the store, `is_unique_violation`, `append_version`; race tests for patients and consents; census). **Not done:** `Db` keeps a string; race tested in 2 of 6 stores. One `append_version` helper for the six stores; keep the
  `DbErr` cause instead of `Db(String)`; detect version conflicts by `SqlErr::UniqueConstraintViolation`, not by
  matching `"_pkey"` in the message.
  **Acceptance:** a store test forces a conflict in each store and gets `Conflict`; the error log names the store.
- [x] **CQ-13 (L) — Typed service layer under JSON and FHIR.** **Landed 2026-10-23 for the handlers FHIR uses** (patient create, read, update, search; allergy list; census). **Not done:** the other handlers still build a `Response`. Split each handler into a service function returning
  `Result<Domain, ApiError>`, rendered by the JSON and FHIR controllers; remove `read_back`
  (`controllers/fhir.rs:69`) and its `unwrap_or_default` fallbacks. Depends on CQ-11 and CQ-16.
  **Acceptance:** `fhir.rs` no longer calls JSON handlers; FHIR tests unchanged and green.
- [x] **CQ-14 (S) — Fail loudly on bad input and export.** **Landed 2026-10-23** (see CHANGELOG). A malformed `AuditEvent` query (`fhir.rs:472`) returns
  400 `OperationOutcome`, not an unfiltered search; the NDJSON audit export (`controllers/audit.rs:269`) fails
  instead of dropping a row; invalid `EPR_PASETO_KEYS` JSON fails startup (`auth.rs:110`); document or separate the
  CSV formula guard so the exported value still matches its digest; `merged_into` past `MAX_DEPTH` is an error.
  **Acceptance:** one test per path.
- [x] **CQ-15 (S) — No delete path in down migrations.** **Landed 2026-10-23** (see CHANGELOG). `down()` drops clinical tables (patient, consent,
  relationship, allergy, photo, link, audit). Make it refuse for clinical tables, or allow it only in development
  behind an explicit check.
  **Acceptance:** a test runs `down` with a production environment and gets an error; the tables remain.
- [x] **CQ-16 (M/L) — Handler-level tests.** **Landed 2026-10-23; the untested remainder is listed in the service spec §2a.** **First slice landed 2026-10-23** (`tests/http_patients.rs`: duplicate 409 and four FHIR refusals, login off). **Second slice 2026-10-23** (`tests/http_roles.rs`: route gate, consent masking and break-glass with role tokens, login on). **Third slice 2026-10-23** (`tests/http_conflicts.rs`: 409 shapes for patient, allergy, allergy statement and photo; merge refusals are 422). **Fourth slice:** consent and relationship 409s, FHIR 404 and 400. DB-gated `tests/http_*.rs` that drive `controllers::all_routes()` with
  `loco_rs::testing` and PASETO test keys: consent masking of duplicate candidates, 409 shapes, the break-glass
  flag, FHIR mapping of refusals.
  **Acceptance:** each path listed as by-hand-only in `spec/index.md` has an automated test, or is listed as still
  untested.
- [x] **CQ-17 (M) — Observability.** **Landed 2026-10-23:** request id earlier the same day (in `detail.request_id`; `TraceLayer` was already loco's default), then `/metrics` with three counters (`src/metrics.rs`, `tests/metrics.rs`). **Not built:** no scrape config, dashboard or alert rule; counters are in memory with no labels and restart at zero; `/metrics` has no authentication (404 unless `EPR_METRICS` is on); no latency or request counters; the DB-gated suites were not run, and the env switch is tested through `metrics::enabled`, not through the live router. tower-http `TraceLayer`, `x-request-id` carried into the audit `detail`, and
  Prometheus counters for audit-append failures, unaudited refusals and refused feed messages.
  **Acceptance:** a test sees the request id in an audit row; `/metrics` exposes the counters.
- [ ] **CQ-18 (L) — Audit chain throughput.** One global advisory lock (`LOCK_KEY` at `audit.rs:23`, taken at `audit.rs:431`; line numbers as of 2026-10-30) is held until the outer
  commit, so audited requests run one at a time. Measure it (AS-6; first numbers in `BENCHMARKS.md`, 2026-10-30: 166 to 194 audited writes a second at 1, 8 and 32 clients, consistent with the lock but not proof; **2026-11-15:** `scripts/load/run-local.sh` samples `pg_stat_activity` during a run, and in the standard run 84 percent of busy-session samples waited on `Lock advisory`; a pool of 50 did no more work than 20. Still not run: the append taken out), then decide: a shorter critical section, or a
  chain per partition with a periodic anchor. Spec change first.
  **Acceptance:** the measured audited-write rate is recorded in `BENCHMARKS.md` with the decision.

### Matcher

- [ ] **CQ-19 (M/L) — Real-world names.** **Clinical.** **First slice landed 2026-10-23** (per-part family matching; the extra given name blocks AutoLink; `tests/names.rs`, 4; H-001; unreleased, not in the service). **`MatchConfig::validate()` landed** (second slice, `tests/config.rs`, 5). **Transliteration landed** (third slice, Latin only, `tests/transliteration.rs`, 5). **Swap detection landed** (fourth slice, `tests/swap.rs`, 5). **`\p{M}` fold landed** (fifth slice, `tests/marks.rs`, 5). **E.164 landed** (sixth slice, `tests/phone.rs`, 7). **Household evidence landed** (seventh slice, half weight, `tests/household.rs`, 5). **Nickname table landed** (eighth slice, 38 groups, `tests/nicknames.rs`, 4). **Phonetic signal landed** (ninth slice, Soundex, outside the score, `tests/phonetic.rs`, 6). **Enum codes landed** (tenth slice, `ConflictCode`, `tests/codes.rs`, 5). **All eleven rules have code and a named test. Open:** the acceptance's ID-1 labelled corpus (does not exist), the UI and service moving to the codes (CQ-38), and a matcher release; the box stays unticked.
  - Per-token family matching, so `Smith-Jones` does not match `Smithson`.
  - Stop the average over the shorter given-name list from auto-linking `John` with `John Paul` (a twins risk).
  - A nickname table.
  - A phonetic signal, kept separate from string similarity.
  - Transliteration (`Müller`/`Mueller`).
  - Given/family swap detection.
  - A `\p{M}`-aware fold, so Indic and Persian names are not split.
  - E.164 phone normalisation.
  - Shared phone or postcode counted as weak household evidence.
  - `enum` codes for fields and conflicts instead of English strings.
  - `MatchConfig::validate()`.

  **Acceptance:** each rule has a named test, and the ID-1 labelled corpus shows no increase in false AutoLinks.
- [ ] **CQ-30 (M) — Matcher test depth.** **Mutation run 2026-11-17 ([`docs/maintainability/mutation-testing.md`](docs/maintainability/mutation-testing.md)):** every matcher file, 36 missed of 348; pins for 31, five listed as not killable with reasons; not re-run to confirm. The service's run (12 hazard-weighted files, both crates) was interrupted and is still to do; `scripts/mutants.sh` and each crate's `.cargo/mutants.toml` run it. **Landed 2026-10-23 except the fuzz target** (`tests/properties.rs`, 6 tests; `tests/fields.rs`, 11; `cargo mutants` on `engine.rs` and `national_number.rs`: 147 caught, 5 unviable, none missed; see CHANGELOG). **Open:** the `cargo fuzz` target (SF-2) and mutants on the other matcher files. Hand-rolled generator, not proptest. proptest for symmetry, totality and "removing a field never raises the
  decision"; cargo-mutants on `engine.rs` and `national_number.rs`; a `cargo fuzz` target (closes part of SF-2).
  **Acceptance:** surviving mutants are fixed or listed with a reason.

### CI, release and documents

- [ ] **CQ-20 (S) — Run CI for the first time.** Add a remote, push, and get `ci-ok` green; confirm every action
  version exists (`checkout@v7`, `upload-artifact@v7`, `download-artifact@v8`, `attest-build-provenance@v4`).
  **Acceptance:** a green run linked from `CHANGELOG.md`; SF-5 and SF-9 updated.
- [x] **CQ-21 (S/M) — Hazard-log gate.** **Landed 2026-10-21** (label trigger; `--base/--author` sign-off check against a base-branch allow-list, empty until a CSO is named; no row removed; ISO dates; CODEOWNERS entry; 8 checker tests). **Not run on GitHub** (CQ-20). Add `types: [opened, synchronize, reopened, labeled, unlabeled]` to the
  `pull_request` trigger (ci.yml:9); fail a PR that moves a hazard to `accepted` or `closed` unless its author is on
  a Clinical Safety Officer allow-list; a CODEOWNERS entry for `governance/clinical-safety/`; validate ISO dates.
  **Acceptance:** fixture tests for `check-hazard-log.py` cover each rule.
- [ ] **CQ-22 (S/M) — Release the UI image.** `release.yml` builds and pushes only the API image; add the UI with
  provenance; set `org.opencontainers.image.source`.
  **Acceptance:** a dry-run release produces both images.
- [ ] **CQ-23 (M) — Supply chain.** Pin actions by SHA (Dependabot keeps them current), pin base images by digest,
  add Dependabot `docker` entries, pin one pnpm version for CI and the Containerfile; give each `deny.toml` ignore a
  crate, reason and re-check date, and set unknown sources to `deny`.
  **Acceptance:** a CI check fails on an unpinned `uses:` line.
- [x] **CQ-24 (S) — Test selection.** **Landed 2026-10-21** (`cargo test --workspace --locked`; `--ignored` over the workspace with `--no-fail-fast`; init SQL applied; both commands run locally). **Not run on GitHub** (CQ-20). The `api` job hard-codes `--test` names (ci.yml:63), so a new non-ignored test
  file runs nowhere; use `cargo test --workspace --locked` and keep the `--ignored` job. Apply `ci/postgres-init` in
  the CI Postgres.
  **Acceptance:** a new test file runs in CI without a workflow edit.
- [ ] **CQ-25 (M) — Missing gates.** Adds the gates that SF-5 and SE-7 call for. Each lands as its own job, and each job is a commit:
  - an MSRV check (`cargo +1.97 check`);
  - a ZAP baseline;
  - Trivy or Grype on the images;
  - an SBOM attestation and a cosign signature;
  - `pnpm audit` or OSV;
  - coverage reports (`cargo llvm-cov`, vitest);
  - a weekly cargo-mutants run on the matcher and the policy engine;
  - CodeQL and secret scanning.

  **Acceptance:** all eight jobs exist and are green.
- [ ] **CQ-26 (L) — Real-stack end-to-end.** A CI job runs compose with the Keycloak and UI profiles and a small
  Playwright suite that does not stub the API.
  - It covers sign-in, the BFF proxy, the CSP and one patient read.
  - Playwright uses `127.0.0.1`, sets `retries` so traces are captured, and uploads its report when a test fails.

  **Acceptance:** the job is green, and a deliberately broken proxy makes it fail.
- [ ] **CQ-27 (S/M) — Container and compose hardening.** Hardens the containers and compose services:
  - `read_only`, `cap_drop: [ALL]`, `no-new-privileges` and tmpfs for api, ui and migrate;
  - an explicit UID for the UI image;
  - the test Postgres and the API bound to `127.0.0.1`;
  - a health check without `curl` in the runtime image.

  **Acceptance:** the stack boots under compose with these settings, and `/_health` returns 200.
- [ ] **CQ-28 (S) — Stale documents.** **Landed 2026-10-23** (see CHANGELOG); **open until** a reviewer reads the files for contradictions. Brings these documents up to date:
  - the hand-written area table in `spec/14-implementation-status.md`: generate it or delete it;
  - the UI `AGENTS.md` ("patient pages not built");
  - the `compose.yaml` break-the-glass comment;
  - the `compose.test.yaml` `--test mod` instruction and its `mxi-` container names;
  - the per-crate changelogs, which release notes read and which stop at 0.1.0, or else point release notes at the root changelog;
  - the plan.md header ("no code exists").

  **Acceptance:** `check-links.py` passes and a reviewer finds no contradiction among the files listed.
- [ ] **CQ-29 (S) — Status generator and tasks hygiene.** **Generator part landed 2026-10-21** (`CQ` counted; an unknown prefix fails the generator). **Open:** trimming the long entries, each checked against its changelog entry so no "Not built" item is lost. Add `CQ` to the prefix loop in
  `scripts/generate-status.sh:72`; trim the long inline status logs in tasks.md (ID-3, ID-4, SE-2, OR-3 and others,
  up to 2,266 characters each) to a status line plus a CHANGELOG link; optionally warn on very long lines.
  **Acceptance:** `generate-status.sh --check` passes and counts CQ.

### UI

- [ ] **TH-1 (M) — Themes: light and dark pass, others by the user's choice.** **Landed in part 2026-11-15:** the dark theme is on (the scaffold had forced light), `--control-border` reaches 3:1 in both themes, the browser suite runs in light and dark (axe on every page in both), and a token contrast test. **The control landed too, 2026-11-15:** *Follow this device*, *Light*, *Dark* in the header, kept in the `epr-theme` cookie and set on `<html>` by the server. **2026-11-16:** the control is Lily's ThemePicker 0.4 (native select; the cookie value for following the device is `system`, the attribute `data-theme`). **2026-11-16:** the colour audit (every rule using the warning colours carries its meaning in words, kept by a unit test) and a forced-colours browser test. **2026-11-17:** zoom (320 px reflow) and WCAG text spacing tested; the header now wraps. **Not built:** any other theme, a test on a real Windows contrast theme. Left open. Required 2026-11-15; spec:
  [UI spec, themes](electronic-patient-record-ui-with-svelte/spec/index.md#themes-th-1), NFR-4. Hazard H-057.
  - Run the browser tests' axe check in both `colorScheme` light and dark (a second Playwright project, or a loop).
  - A unit test of every token pair in both passing themes against 1.4.3 and 1.4.11.
  - Fix `--border` (1.67:1 light, 2.02:1 dark) so input edges reach 3:1, or give inputs another visible edge.
  - A theme control on every page, drawn in a passing theme whatever is in force; light, dark and "follow the
    device"; the choice kept per user (cookie, not the server).
  - Non-passing themes, if any are added: labelled as not meeting the contrast checks; never a default; the banner,
    warning, allergy and critical flags and focus kept, and not by colour alone; `forced-colors` respected.

  **Acceptance:** axe passes on every page in light and dark; the token test passes; with a non-passing theme
  chosen, a browser test finds the control, the banner, the warning and an allergy flag, and the control passes
  axe's contrast rule.

- [x] **CQ-31 (S) — Proxy and session resilience.** **Landed 2026-10-23** (`proxy-handler.ts`, `auth.ts`, `forwarded-proto.ts`; 13 new unit tests; Playwright 43 pass). **Not done:** the real-Keycloak suite was not run; the handler test stubs `forwardedProto`, so the proxy-trust rule is tested on its helper, not through the handler; no retry in the browser on a 503. Adds `AbortSignal.timeout` to the upstream call
  (`api/proxy/[...path]/+server.ts:43`).
  - Transport errors map to 502 or 504 JSON.
  - A session is kept on a transient refresh failure (`auth.ts:156`); it is deleted only on `invalid_grant`.
  - The proxy forwards `Accepts-version`.
  - `X-Forwarded-Proto` is trusted only behind a configured proxy.

  **Acceptance:** each case has a unit test of the handler.
- [ ] **CQ-32 (M) — Decoded responses and one request core.** Merge `call` and `sendBytes` (`src/lib/api.ts`), decode
  each response against a schema instead of `as T`, and move the compare page onto it.
  - One `handle(res, {ok, conflict, invalid})` helper replaces the status chains repeated on each page.

  **Acceptance:** no `as T` on response bodies (grep census test); a malformed response shows an error, not a blank
  field.
- [x] **CQ-33 (S) — In-flight and accessibility states.** **All write buttons guarded and tested as of 2026-10-25** (search and compare are guarded, untested). **Partly landed 2026-10-25:** save, photo upload and withdraw on the patient page and merge/unmerge ignore a second click while one is in flight; loading text has `role="status"` and `aria-busy`; physical `left` in `app.css` is now logical; one e2e double-click test (save). **Second slice 2026-10-25:** the access page (relationship, consent), allergies, break-glass and the two admin pages use `Busy` (`src/lib/busy.svelte.ts`); one e2e test for relationship and consent. **Open:** ~~register and compare/search forms~~ (use `Busy` 2026-10-25; register test added, H-002 updated) (tests done 2026-10-25 for allergy, break-glass, review, merge, the admin feed page and photo upload), ~~and axe with `ar-001`~~ (done 2026-10-25: five pages, `dir="rtl"` asserted, axe clean). Disable save, upload and withdraw while busy; give the loading
  text `role="status"` and `aria-busy`; replace physical `left`/`right` CSS with logical properties for `dir="rtl"`.
  **Acceptance:** an e2e double-click test makes one request; axe passes with `ar-001`.
- [ ] **CQ-34 (M) — Translation readiness and local time.** **Clinical** (times). A message catalogue keyed by locale
  with ICU plurals and placeholders instead of `STRINGS` and `.replace`.
  - Times are shown with `Intl.DateTimeFormat` in local time, with the zone.
  - Error codes come from the API, not raw English.

  Translations stay marked machine-written.
  **Acceptance:** a summer timestamp shows BST in `en-GB` (test).
- [x] **CQ-40 (S, clinical, done 2026-12-02) — A cookie over plain HTTP is an explicit opt-in.** The UI sets a session cookie without `Secure` only when `EPR_ENVIRONMENT=local` and `EPR_ALLOW_INSECURE_COOKIE` is `1` or `true`; otherwise a non-HTTPS request sets none and says why (UI spec, Sign-in). **Acceptance:** the tests in the spec for each combination, the boot refusal, and H-025 reviewed in the same commit. **Built:** `insecureCookieOptIn` and `sessionCookieAllowed` (`src/lib/security-headers.ts`), read once in `src/lib/insecure-cookie.ts`; the boot refuses the opt-in outside `local`; login, callback, the hook and the proxy set or read no session cookie over plain HTTP without both settings. **Not done:** no compose file exists that sets EPR_PUBLIC_URL, so the "example compose file" test has nothing to check; the one-line boot log is the boot error only; no browser run against Keycloak.
- [ ] **CQ-41 (S) — The theme cookie is off by default.** `EPR_THEME_COOKIE` (`1` or `true`) turns the `epr-theme` cookie on; unset is off, and the privacy page lists the row only when it is on (UI spec, Theme; spec/12). **Acceptance:** the tests in the UI spec. The Lily update (`theme-picker` 0.6.0) was taken on its own on 2026-12-03 with the Dependabot updates: the app names the cookie, so the cookie still behaves as before. **Not started.**
- [x] **CQ-42 (S) — The Gradle wrapper checks what it downloads.** Add `distributionSha256Sum` to the Android app's `gradle-wrapper.properties` and move it with every Gradle update. **Acceptance:** a wrong sum fails the build. **Not started** (found 2026-12-03 taking Gradle 9.9.3). **Done 2026-12-11:** the sum for Gradle 9.9.3 is in the wrapper's properties, taken from gradle.org's `.sha256` file. With an empty Gradle home the wrapper downloaded, checked and ran; with a wrong sum (in a copy) it stopped with "Verification of Gradle distribution failed" and named the same actual sum. The test gate fails if the line is missing. **Not done:** the sum comes from the same host as the download, so it guards against a changed or damaged file, not against that host; whether Dependabot moves the sum with the URL was not checked; `gradle-wrapper.jar` itself is not checked against Gradle's published sum.
- [ ] **CQ-43 (S) — Look at the UI after the Lily theme updates.** Read the release notes and look at the main pages in light and dark, in a browser: themes 0.8.0 to 0.10.0, picker-bar 0.9.0 to 0.11.0 and theme-picker 0.5.0 to 0.6.0 were taken on 2026-12-03 on tests alone. **Acceptance:** a written note of what was looked at and any change. **Not started.**
- [ ] **CQ-44 (M, clinical) — Failure words that fit the action.** About thirty places show the general `error` sentence (UI spec, "A request that failed"). Decide where a page needs its own words, a patient search first; and have the translations of it read by a speaker. **Not started.**
- [ ] **CQ-45 (S) — Re-check the dependency holds.** RUSTSEC-2026-0620 is ignored in the service's `deny.toml` until 2027-03-01 (nightly-only backend; the maintainer has not confirmed the exception); `.github/dependabot.yml` holds the Android Gradle plugin to the Lily pin and `er7` to the version `hl7-2` uses. **Acceptance:** each is removed when upstream allows, or its reason re-written. **Not started.**
- [ ] **CQ-35 (M) — Component and server tests.** **In part 2026-11-05:** `hooks.server.ts` and the banner are tested, each failing under deliberate mutation; the proxy handler already was. **Open:** a component test for the patient page, and splitting the photo and edit form out of it. Component tests for the patient page and banner, plus tests for the
  proxy handler and `hooks.server.ts`; split the photo and edit form out of `[id]/+page.svelte`.
  **Acceptance:** each new test fails under a deliberate mutation of the code it covers.

### New capabilities

These are ranked in plan.md §14.3. Where a source is secondary only, the item says **[uncertain]**, and AS-11
confirms it before anything depends on it.

- [ ] **RC-10 (L) — Medication reconciliation.** **Clinical.** On admission, transfer and discharge, show the external
  list (GP Connect, IPS or CCD) beside the local one.
  - Each line is marked continue, stop or modify, with who decided, when and why (Provenance).
  - It follows England's DAPB4013 for the UK.
  - It depends on RC-5, CA-1 and RC-3.

  **Acceptance:** an e2e test reconciles a three-line list. Every decision is in the audit and in Provenance, and
  an unreconciled line blocks "complete".
- [ ] **AU-3 (M) — FHIR `AuditEvent` on IHE BALP.** `/fhir/R4/AuditEvent` read and search, profiled on BALP.
  **Acceptance:** responses validate against BALP profiles in CI.
- [ ] **ID-8 (M) — IHE PDQm and PIXm.** PDQm search and `$match`, and PIXm `$ihe-pix` over the matcher and the link
  table (ID-5, ID-6).
  **Acceptance:** the IHE Gazelle or Touchstone test scripts pass, or the gaps are listed.
- [ ] **SE-10 (S/M) — Passkeys and fast user switching.** A Keycloak WebAuthn policy for clinicians, with tap-to-unlock
  user switching on a shared workstation and an AAL mapping in the spec. NIST SP 800-63-4 wording is
  **[uncertain]**.
  **Acceptance:** a real-Keycloak test signs in with a virtual authenticator, and switching user ends the
  previous session.
- [ ] **DO-7 (M) — SDC adaptive forms.** `$populate` from the chart, `$extract` to Observations, and
  `$next-question`, on SDC STU4. This scopes DO-4.
  **Acceptance:** a form prefills from the record, and `$extract` writes Observations with Provenance.
- [ ] **DO-8 (M) — Ambient scribe governance.** **Clinical.** A capture-consent record, and a required review with the
  transcript beside the draft.
  - Every AI-drafted note carries agent Provenance, and a DCB0160 deployer template is included.
  - It builds on DO-6. The current England's national health body and MHRA guidance version is **[uncertain]**.

  **Acceptance:** a note drafted by an agent cannot be signed until its review is recorded (test).
- [ ] **SE-11 (M) — AI agent / MCP access boundary.** **Clinical.** Agents are their own principal type, with per-tool
  scopes.
  - Every call passes the policy engine, consent and audit.
  - A FHIR-scoped MCP server is read-only first.

  **Acceptance:** an agent without the scope gets 403 (audited), and an agent read is shown in the patient
  access log as an agent.
- [ ] **IO-9 (L) — England's national health APIs.** Split into one item per API before it is scheduled: PDS FHIR (with ID-2), GP
  Connect Access Record Structured (STU3 adapter), NRL and BaRS (with CA-3). Current NRL and BaRS versions are
  **[uncertain]**.
  **Acceptance:** each sub-item passes the national sandbox conformance tests.
- [ ] **IO-10 (M) — SMART Health Links and Cards.** The portal issues an encrypted link or QR code to the patient's IPS,
  and registration can scan one into the duplicate check (ID-4).
  **Acceptance:** a link round-trips, expires on time, and every access is audited.
- [ ] **IO-11 (S/M) — European Patient Summary.** Validate `$summary` against IPS 2.0 and HL7 Europe EPS, ahead of
  EHDS. Dates are **[uncertain]**.
  **Acceptance:** the validator passes in CI on demo patients.
- [ ] **SE-12 (S then M) — Post-quantum readiness.** A crypto inventory (audit MAC, PASETO, TLS, at-rest keys) and an
  algorithm identifier on every signed or MACed artefact, so it can be migrated later, following the NCSC 2028/2031/2035 timeline.
  **Acceptance:** the inventory is in `spec/`, and the audit chain verifies across an algorithm change in a test.
  **Researched 2026-11-25, built in part 2026-12-04:** [this project's page](spec/post-quantum-cryptography/project.md) has the order of work. The inventory is `governance/crypto-inventory.csv`; the HL7 listener and the key fetches use the hybrid. **Not built:** the test of the audit chain across an algorithm change (PQ-6), and the database connection (PQ-11).
- [x] **PQ-11 (M) — The database connection uses the hybrid key exchange.** **Done 2026-12-06:** `axa` 0.25 moves its own TLS and `sqlx`'s to `aws-lc-rs`; the service asks `sqlx` for `tls-rustls-aws-lc-rs`, and `deny.toml` refuses `sqlx`'s `ring` features. **Acceptance met by hand:** a PostgreSQL 19.0 that allowed only `X25519MLKEM768` was reached by the service's binary (`db migrate`); on `ring` it failed. **Not done:** no deployment measured. (The CI test with a TLS database landed 2026-12-10, HO-4.)
- [ ] **PQ-7 (S) — A token of ML-DSA-65 size passes the proxy, the UI and the service.** **Acceptance:** a test, or the limit that fails is named.
- [ ] **PQ-9 (M) — A migration plan for a deploying hospital.** What is theirs, what is ours, what to ask suppliers. **Acceptance:** read by a security officer.
- [ ] **RC-11 (M) — Patient-generated and device observations.** **Clinical.** Readings from the portal or a device
  gateway are tagged by source. They stay out of flowsheets and early-warning scores until a clinician accepts them.
  **Acceptance:** an unaccepted reading never changes NEWS2 (test).
- [ ] **AS-12 (S) — Accessibility conformance evidence.** A manual screen-reader audit (NVDA, VoiceOver), an ACR or
  VPAT, and the accessibility statement for the portal. The HHS Section 504 dates are **[uncertain]**.
  **Acceptance:** the report is in `governance/` with its remediation list.
- [ ] **OR-8 (L) — Electronic prior authorisation (US).** Da Vinci CRD through CDS Hooks `order-sign`, DTR on DO-7, and
  PAS submission. US only (OQ-4), and the dates are **[uncertain]**.
  **Acceptance:** the Da Vinci reference implementations accept a round trip.
- [ ] **IO-12 (M) — Single Patient Record feed (England).** Watch item until a specification exists, then an outbound
  feed through IO-4 and IO-6. Bill status is **[uncertain]**.
  **Acceptance:** an OQ entry records the decision. Build only once a specification is published.
- [ ] **IO-13 (L) — TEFCA via Facilitated FHIR (US).** Participant or subparticipant query for Treatment and IAS, using
  IO-2 with UDAP. The SOP text is **[uncertain]**.
  **Acceptance:** a connection test against a QHIN sandbox.
- [ ] **OR-9 (L) — UK EPS FHIR Prescribing (post-1.0).** Prescribe, cancel and sign through the EPS Prescribing API.
  It needs CIS2 high assurance. §7.2 keeps it out of 1.0.
  **Acceptance:** EPS sandbox conformance.
- [ ] **IO-14 (M) — Digital quality measures (post-1.0).** CQL on QI-Core, run over SQL-on-FHIR (IO-7) or Bulk
  export (IO-4) and never against the clinical database. The CMS dates are **[uncertain]**.
  **Acceptance:** one published dQM gives the expected counts on demo data.
- [ ] **CA-8 (M) — Offline-first entry spike.** A client outbox of append-only writes, merged with conflict review by
  Provenance. This resolves OQ-5.
  **Acceptance:** a written spike result, with a decision recorded in `spec/16-open-questions.md`.
- [ ] **RC-12 (M) — Genomics reporting (post-1.0).** FHIR Genomics Reporting STU3 results in the results inbox (OR-4).
  **Acceptance:** an example report renders, and its variants are searchable.
- [ ] **IO-15 (S) — FHIR R6 watch.** A spec note that keeps storage version-neutral, revisited when R6 is final.
  **Acceptance:** the note is in `spec/09-api-surface.md`, with a re-check date.

## Research 2026-10-23 — Manchester Triage System

Ranked in plan.md §15. Sources are abstracts and summaries only, so the items say **[uncertain]** where it matters.
Emergency triage is outside the 1.0 scope (§7.1) until OQ-T2 is decided. TR-1 and TR-2 come first, and nothing else
here is built before they are done. Every item below is **Clinical**: it changes who a clinician sees first.

- [ ] **TR-1 (S) — MTS licence and content policy.** **Partly done 2026-10-23:** licensing model and interim policy
  (framework only, no MTS content in the repo) are in plan.md §15.1.1. **Not done:** the licence terms were not found,
  nobody has asked Wiley or the group, there is no CI guard, and the task stays open until the human reply is
  recorded in OQ-T1. Find the Manchester Triage Group / Advanced Life Support Group
  licence terms. Decide whether flowcharts may be encoded, shipped or only loaded from a licensed pack.
  **Acceptance:** the decision is recorded as OQ-T1 in `spec/16-open-questions.md`. Until then no MTS flowchart text
  is in the repo, and a CI grep guard (or a documented review step) enforces it.
- [x] **TR-2 (S) — Scope decision for emergency triage.** **Landed 2026-10-23.** Post-1.0; pluggable pack, MTS only. **Not built:** any code; the decision is the user's reply in chat, not a maintainer review. Settle OQ-T2 and OQ-T4: in or out of 1.0, and one triage
  system or several.
  **Acceptance:** `spec/02-scope.md` and `spec/15-roadmap.md` state the decision, and plan.md §7 matches.
- [ ] **TR-3 (S/M) — Spec and domain model for triage.** **Partly done 2026-10-23:** `spec/triage/index.md` holds the model, rules and a FHIR mapping table. **Not done:** the UK Core and US Core profile pages were not opened, there is no worked example, and OQ-T3 stays open. A `spec/` page covering the flowchart, discriminator,
  category and time-target model, "not assessed" versus "absent", and the override event. It settles OQ-T3, the FHIR
  home of the category. Check UK Core and US Core first **[uncertain]**.
  **Acceptance:** spec page merged, with the FHIR mapping table and a worked example.
- [x] **TR-4 (S) — Hazard rows for triage.** **Landed 2026-10-23:** H-026 to H-032, all `open`, ratings proposed and unreviewed. **Not built:** every control they name; no evidence paths yet. Add rows to `governance/clinical-safety/hazard-log.csv` for: wrong
  flowchart, missed discriminator, under-triage of children and congenital heart disease, silent re-categorisation,
  stale pack version, clock failure, and a tool read as an autonomous triager. Status stays `open`; only the Clinical
  Safety Officer changes it.
  **Acceptance:** rows exist with causes, controls and the task that implements each control.
- [ ] **TR-5 (M) — Triage record.** Append-only triage assessments on an Encounter: pack and version, flowchart,
  discriminator that fired, category, assessor, time. A category change is a new row with a reason. Unassessed
  discriminators are stored as "not assessed" with a reason.
  **Acceptance:** tests show that nothing updates or deletes a triage, that a missing assessment never lowers the
  category, and that every read and write is audited.
- [ ] **TR-6 (M) — Triage pack loader.** A versioned, pluggable pack interface (flowcharts, discriminators,
  categories, target times) loaded from configuration, with MTS as the first pack if TR-1 allows. The repo ships a
  tiny synthetic test pack, clearly not MTS.
  **Acceptance:** an invalid or unsigned pack is refused loudly, and a triage stamps its pack version.
- [ ] **TR-7 (M/L) — Triage UI.** Pick a flowchart, walk the discriminators top-down, and show the suggested
  category for the nurse to confirm or override with a reason. Keyboard-first, and a suggestion is never saved
  without confirmation.
  **Acceptance:** a Playwright test completes a triage by keyboard within a click and time budget, and an axe check
  passes.
- [ ] **TR-8 (M) — Time targets and tracking board.** A clock per patient against the category target (0, 10, 60,
  120, 240 minutes **[uncertain: confirm in the book]**), a tracking board, and one breach signal per patient.
  **Acceptance:** a breach test with a fake clock, and an audit event when a target is missed.
- [ ] **TR-9 (M) — Vitals and early-warning prompts.** Show the latest vitals and NEWS2 (adults) or a paediatric
  score beside the category, and prompt when they point to a higher urgency than the category. A prompt only, never an
  automatic change. Depends on RC-6 and OR-3.
  **Acceptance:** a test with a deteriorating child shows the prompt, and the category does not change by itself.
- [ ] **TR-10 (M) — Triage accuracy audit.** A report comparing triage category with later outcome (admission,
  critical care, return within 72 hours) to find under-triage by group, run over the export path (IO-4) and never
  the clinical database.
  **Acceptance:** the report runs on demo data and lists its method and limits.
- [ ] **TR-11 (S/M) — Triage interoperability.** Expose the triage in FHIR per TR-3, in the CapabilityStatement and
  in the IPS or ED summary where the mapping allows, and add it to `$export`.
  **Acceptance:** a validator passes in CI and the interaction is pinned in `src/openapi.rs`.
- [ ] **TR-12 (S) — Triage test census.** Property tests over a synthetic pack (the first applicable discriminator
  always wins, ordering is stable, "not assessed" never lowers urgency), registered in the status census.
  **Acceptance:** tests are counted by `scripts/generate-status.sh` and the docs job passes.
- [ ] **TR-13 (S) — Triage localisation note.** Flowchart text is clinical content. Record that translations are
  machine-written until a speaker reviews them, and that clinical text is never machine-translated at runtime.
  **Acceptance:** the note is in `spec/locales.md`.


## Research 2026-10-23 — Wong-Baker FACES Pain Rating Scale

Ranked in plan.md §16. Sources are search summaries and a landing page only, so items say **[uncertain]** where it
matters. Every item is **Clinical**: it changes what a clinician sees when choosing analgesia. PN-1 and PN-2 come
first, and no face artwork enters the repo before PN-1 is done.

- [ ] **PN-1 (S) — FACES licence and content policy.** Read the Foundation's Terms of Use and licensing pages and
  decide who holds a licence and how the artwork is loaded (licensed pack, not in the repo).
  **Acceptance:** the decision is recorded as OQ-P1 in `spec/16-open-questions.md`. Until then no face image is in
  the repo, and a CI guard or documented review step enforces it.
- [ ] **PN-2 (S) — Pain instrument model.** A spec note for pain as an `Observation` that always carries its
  instrument (NRS 0-10, Wong-Baker FACES 0-10 in steps of 2, others later), verifies the LOINC codes (OQ-P2:
  72514-3 and 38221-8 **[uncertain]**), and lists the `dataAbsentReason`s (unable to self-report, declined, not
  asked, asleep).
  **Acceptance:** `spec/` page merged with the FHIR mapping and a worked example. Depends on RC-6.
- [ ] **PN-3 (M) — Pain observation validation.** Server rules: instrument required, value in range for the
  instrument (FACES only 0, 2, 4, 6, 8, 10), UCUM `{score}`, and no bare number.
  **Acceptance:** tests show a pain value without an instrument is refused 422, a FACES 5 is refused, and an absent
  score with a reason is stored as `null`, never 0.
- [ ] **PN-4 (M) — Pain entry in the UI (NRS first).** Accessible single-choice 0-10 entry with text labels, a
  keyboard path, a confirm step, and "unable to self-report" and "declined" as explicit choices.
  **Acceptance:** a Playwright test records a score by keyboard, an axe check passes, and no inline `style=""`.
- [ ] **PN-5 (S) — Hazard rows for pain.** Add rows to `governance/clinical-safety/hazard-log.csv` for: face score
  read as NRS, unassessed recorded as no pain, self-report scale used on a non-responsive patient, mis-tapped face,
  altered artwork, and reassessment not linked to the intervention. Status stays `open`.
  **Acceptance:** rows exist with causes, controls and the task that implements each control.
- [ ] **PN-6 (M) — FACES widget (only if PN-1 allows).** The six licensed, unmodified faces with numbers and text,
  loaded from a pack, with a checksum test on the asset.
  **Acceptance:** the widget stores instrument FACES with the chosen value, and the checksum test fails if the asset
  is altered.
- [ ] **PN-7 (S/M) — Pain trend by instrument.** Vitals trend (RC-8) shows pain as separate series per instrument,
  with gaps shown as gaps.
  **Acceptance:** a test with mixed NRS and FACES readings never draws one joined line.
- [ ] **PN-8 (S) — Reassessment link.** A post-intervention score references the earlier score and the intervention
  time (flowsheet row, DO-5).
  **Acceptance:** a test shows the link and that the earlier observation is unchanged (append-only).
- [ ] **PN-9 (S) — Triage and early-warning links.** TR-5/TR-6 read pain from this observation. TR-9 may prompt on a
  rising score, never change a category.
  **Acceptance:** a test shows the triage pain discriminator uses the observation, and a missing score never lowers
  the category.
- [ ] **PN-10 (S) — Observer-scale decision.** Settle OQ-P3 (FLACC, CPOT, PAINAD).
  **Acceptance:** the decision is in `spec/02-scope.md`; the instrument field already admits the answer.
- [ ] **PN-11 (S) — Pain localisation note.** Face labels and alt text are clinical content; translations stay
  machine-written until a speaker reviews them.
  **Acceptance:** the note is in `spec/locales.md`.

## Research 2026-10-23 — typical EPR modules

Ranked in plan.md §17. Sources are search summaries and a pasted module list, so items say **[uncertain]** where it
matters. Every item is **Clinical** unless it says otherwise. EM-1 decides what is in 1.0, M7 or post-1.0, and EM-16
adds the hazard rows before any module code is written.

- [ ] **EM-1 (S) — Module map and scope decisions.** **Not clinical.** **Proposal written 2026-10-24** (`spec/19-module-map.md`, OQ-M1 to OQ-M3 in `spec/16`; awaiting the maintainer, so the box stays unticked). A `spec/` page that lists each typical module
  group (plan.md §17.2) as in 1.0, M7 or post-1.0, with the task that covers it, and moves OQ-M1 to OQ-M3 into
  `spec/16-open-questions.md`.
  **Acceptance:** every module group has a row, `spec/02-scope.md` agrees with it, and the links check passes.
- [ ] **EM-2 (L) — eMAR: closed-loop medicines administration.** `MedicationAdministration` against an active
  `MedicationRequest`: due list, barcode scan of the patient wristband and the drug (or a manual override with a
  reason), the five rights shown, doses given, refused, delayed or omitted, with who and when (Provenance). Settles
  OQ-M3.
  **Acceptance:** a scan of the wrong patient or the wrong drug blocks the dose in a test, an override needs a reason
  and is audited, and an omitted dose is shown as omitted, never as given.
- [ ] **EM-3 (M) — Nursing assessments and risk tools.** Falls, pressure ulcer (Waterlow or Braden), nutrition (MUST),
  VTE and sepsis screen as questionnaires (DO-7) with scoring in code, an admission due time, a repeat schedule and an
  overdue list. A high score can add a care-plan prompt (CA-2), never an automatic order. Depends on OQ-M2 for licence.
  **Acceptance:** each tool has reference-case tests for its score bands, an overdue assessment shows on the ward list,
  and a missing item is "not assessed", never scored as zero.
- [ ] **EM-4 (M) — Fluid balance.** Intake and output charting per patient with running totals by period and a
  `dataAbsentReason` when not measured.
  **Acceptance:** totals match a seeded chart, a gap is a gap and not zero, and an entry is append-only with a
  correction trail.
- [ ] **EM-5 (M) — Bed flow.** Extends the CA-1 bed board with an occupancy summary, expected discharge date,
  isolation and cleaning status, and a capacity view per ward. Isolation shows on the bed and the patient banner.
  **Acceptance:** a test moves a patient through admit, transfer and discharge and the board follows. An
  isolation flag is not hidden by a filter.
- [ ] **EM-6 (M) — Specimen collection and labelling.** `Specimen` created at the bedside against an order, with a
  label printed after the patient is identified (wristband scan or two identifiers), and a collected-not-received
  list.
  **Acceptance:** a specimen cannot be labelled for a different patient than its order (test), and an unreceived
  specimen escalates after a configured time (fake clock).
- [ ] **EM-7 (M) — Imaging link.** `ImagingStudy` references and a launch-in-context link to an external viewer through
  DICOMweb or a vendor URL, with the radiology report in the results inbox (OR-4). No images are stored here.
  **Acceptance:** a stub viewer link opens for the right patient and study, and every launch is audited.
- [ ] **EM-8 (M) — Discharge summary and clinic letters.** A `Composition` for discharge summary and outpatient letter
  that pulls problems, medicines (with RC-10 reconciliation), allergies and follow-up, signed by a clinician and sent to
  the GP. The PRSB standard and its version are **[uncertain]**.
  **Acceptance:** an unsigned summary cannot be sent, the medicines match the reconciled list, and the document
  validates against its profile.
- [ ] **EM-9 (M) — Virtual consultations.** An `Appointment` with a virtual flag and a join link from an external
  video provider, with identity check and consent recorded. No video is hosted here.
  **Acceptance:** the portal shows the link only inside the booked window (fake clock), and the join is audited.
- [ ] **EM-10 (L) — Perioperative module (post-1.0).** WHO surgical checklist, anaesthetic record, implant log and
  theatre list, as append-only assessments on an `Encounter`.
  **Acceptance:** a spike result with a scope decision in `spec/02-scope.md`; nothing is built before EM-1 and OQ-6.
- [ ] **EM-11 (L) — Critical care and device feeds (post-1.0).** Bedside device data (HL7 v2 ORU or FHIR gateways) into
  `Observation`, quarantined by the RC-11 rule until accepted. This is medical-device territory (OQ-6).
  **Acceptance:** a spike result and a regulatory note; an unaccepted device value never changes NEWS2.
- [ ] **EM-12 (M) — ED board (post-1.0, with TR-*).** A tracking board of waiting patients with triage category,
  presenting complaint and wait clocks. It follows OQ-T2.
  **Acceptance:** the board shows "not triaged" as its own state, and a clock test with a fake clock passes.
- [ ] **EM-13 (M) — Handover list.** A ward or team list with NEWS2, outstanding tasks, pending results and a
  structured handover note (SBAR or I-PASS **[uncertain: which]**), that is read-only for what it quotes.
  **Acceptance:** a patient with an overdue task or a pending abnormal result cannot drop off the list, and a handover
  note is signed and dated.
- [ ] **EM-14 (S) — DCF and EMRAM mapping.** **Not clinical.** Map the Digital Capabilities Framework core
  requirements and the HIMSS EMRAM stages to our tasks, as buyer evidence. The DCF text needs a login **[uncertain]**.
  **Acceptance:** a table in `spec/` with a covered, partly covered or not covered column and no claim of compliance.
- [ ] **EM-15 (S) — Specialty modules watch (post-1.0).** **Not clinical.** A scope note on maternity, paediatrics,
  mental health and community care: what the data model already allows and what it would need.
  **Acceptance:** the note is in `spec/02-scope.md`, and no module code is added.
- [ ] **EM-16 (S) — Hazard rows for modules.** For each EM item EM-1 keeps in 1.0 or M7, add rows to
  `governance/clinical-safety/hazard-log.csv` (for example: wrong drug given, dose shown given when omitted, missed
  assessment, wrong-patient specimen, summary sent unsigned). Status stays `open`.
  **Acceptance:** each row has a cause, a control and the task that implements it.

## Research 2026-10-23 — the Patient Administration System (PAS)

Ranked in plan.md §18. Based on the PAS documents only, not its code or tests, so items say **[uncertain]** where it
matters. PA-1 and PA-2 come first, and nothing else here is built before them. Items are **Clinical** where they change
what a clinician or a carer sees.

- [ ] **PA-1 (S) — Boundary decision with the PAS.** **Proposed 2026-10-23, awaiting the maintainer** (option 2, a minimal scheduler behind a port; the split is in `spec/02-scope.md`, the question is OQ-PA1; CA-1, CA-3, CA-4 and CA-5 carry a note). **Open:** the maintainer's confirmation; the box stays unticked until then. **Not clinical.** Record whether the EPR defers to the PAS,
  keeps a minimal scheduler behind a port, or neither (plan.md §18.2), and shrink CA-1, CA-3, CA-4 and CA-5 to match.
  **Acceptance:** OQ-PA1 is decided in `spec/16-open-questions.md`, `spec/02-scope.md` agrees, and the CA items name
  what they no longer own.
- [ ] **PA-2 (M) — Identity link with the PAS.** A table that maps our patient id to the PAS `person_id`, and a rule
  that a merge or unmerge (ID-5) emits an event the PAS can act on. Settles OQ-PA2.
  **Acceptance:** a merge test emits exactly one event, an unmerge reverses the link, and an unlinked patient is shown as
  unlinked, never guessed.
- [x] **PA-3 (S) — Support-only guard test.** **Landed 2026-10-24** (`tests/support_only.rs`, 3 tests; NFR-12; one allow-list entry, `match_score`). **Not done:** it reads migration names only, so a score under another name, or one computed in code, passes. A schema guard that fails on a column named like `score`, `rank`,
  `deprioritise`, `suppress`, `withhold` or `overbook` unless it has a written reason, plus the rule in `spec/` that no
  score may reduce what a patient is offered. It is a tripwire, not proof, and the item says so.
  **Acceptance:** a test fails on a planted column, passes on the allow-list, and the allow-list entries have reasons.
- [ ] **PA-4 (M) — Gated features.** **First slice landed 2026-10-24** (`electronic-patient-record-domain/src/gate.rs`, the pure rule, 9 unit tests; nothing calls it). **Open:** an approvals store, a route to record and revoke an approval by a person with its audit row, the shadow-output record, and the first caller (DO-8 or SE-11). **Clinical.** A switch plus named approvers plus shadow mode for any feature that
  scores or drafts (DO-8, SE-11). Inert until all three. A CSO approval is recorded by a person, never by a script.
  **Acceptance:** with the switch on and no approval the feature does nothing, in shadow it records but shows nothing,
  and the approval is audited.
- [ ] **PA-5 (M) — Proxy authority with scopes.** **Clinical.** **Landed 2026-10-24:** `proxy.rs` (pure rule), terms stored in the proxy relationship (basis, scopes, expiry; ending is revocation), enforced on identity, allergies, photo, access log and "my record", audited with the relationship, and recorded from the access page. **Open:** adolescent confidentiality, a second approver, a proxy's use as its own kind of entry in the access log API (the UI words it as a proxy, 2026-10-25), expiry reminders, editing scopes in place, clinician review of the scopes and the term limit. Patient, proxy, relationship, basis, scopes, a named
  recorder, an expiry, and revocation, as the model for CA-5 proxy access and adolescent confidentiality.
  **Acceptance:** a proxy cannot read outside its scopes, an expired or revoked proxy is refused (fake clock), and every
  use is in the patient's access log.
- [ ] **PA-6 (M) — Reasonable adjustments and communication needs.** **Service and screens landed 2026-11-05** (rules, append-only store, routes, the banner, a section on the patient page, an overdue check shown, H-048; see `spec/reasonable-adjustments/index.md`). **Open:** PN-4 reading it, translated words, and nothing beside an appointment, because the record holds none. **Clinical.** A coded record with a review date
  (interpreter need, BSL, easy read, pictorial pain scale preferred), shown in the patient banner and read by PN-4. The
  code list's licence is **[uncertain]**.
  **Acceptance:** an overdue review shows, an adjustment is visible beside the appointment and the banner, and an
  adjustment is append-only with an end date, never deleted.
- [ ] **PA-7 (M) — Privacy-safe analytics rule.** **First slice landed 2026-10-24** (`electronic-patient-record-domain/src/privacy.rs`: small-cell and secondary suppression, and a per-window budget, pure; 11 unit tests; no caller yet). **Differencing check landed** (`would_difference`: nested populations on one measure, true totals; 7 more tests). **Open:** per-caller storage of past tables and budgets, two-way tables, and a test for each report (none exists yet). Small-cell suppression (k at least 5, secondary suppression), no
  identifiers, and a per-caller query budget for every aggregate: OR-7, TR-10, IO-7, IO-14. Document what it does not
  prevent (differencing).
  **Acceptance:** a cell under k is hidden, a pair of queries that would difference it out is refused or listed, and a
  test covers each report.
- [ ] **PA-8 (M) — Events from the PAS.** An idempotent, at-least-once consumer of PAS appointment, check-in and slot
  events that feeds worklists (CA-2, CA-6) and opens or updates an `Encounter` on arrival (CA-1). The EPR shows the age of
  what it displays.
  **Acceptance:** a duplicate event changes nothing, a cancelled appointment disappears from the worklist, and a stale
  feed is shown as stale.
- [x] **IO-16 (L) — Read-only FHIR R5 facade.** **Landed 2026-10-29 (H-037, `controllers/fhir_r5.rs`):** the five read routes, derived from the R4 handlers, loss or warning fails the response, one hand-mapped retyping (`reaction.manifestation`), `self` link on search sets, the HL7 validator accepts every converted body against 5.0.0 in CI. **Not done:** IO-17 (the differences were not read from the specification), AuditEvent, Consent and Provenance in R5, any R5 write, the `fhirVersion` rule on R4, a partner reading it. Original: Per [`spec/interoperability/index.md`](spec/interoperability/index.md) "FHIR R5":
  `/fhir/R5/metadata`, `Patient`, `AllergyIntolerance` and `Observation` reads, derived from the stored R4 resource with the
  `fhir` crate's `convert::between::<R4, R5>`; a loss report on a clinical resource fails the response; policy rows, audit
  and the amendment notice as for R4; `fhir` gets the `r5` feature. **Clinical-impact:** a hazard row first.
  **Acceptance:** the R5 validator accepts what each route returns; a planted lossy field makes the route fail rather than
  answer; the route and audit-failure censuses cover the new routes; the capability statement says base R5, no UK Core or
  US Core claim. Settles OQ-PA3 for the read side and unblocks PA-9.
- [ ] **IO-19 (M) — Equity audit: find UK and US assumptions in the core.** **Landed 2026-10-29 in part:** [`spec/equity-audit.md`](spec/equity-audit.md) lists 13 findings from a keyword search. **Not met:** not a census; no finding is fixed; the compliance and terminology rows were not re-read. Left open. Original: Per the equity rule in
  [`spec/02-scope.md`](spec/02-scope.md). Search the model, API, UI and specs for a country's assumption presented as a
  default (name shape, identifier, address, date, calendar, unit, script and direction, week, currency, consent and privacy
  rule, regulatory text) and list each with the countries it excludes and a proposed pack boundary. **Not clinical** to
  audit; fixing an identifier or name assumption may be **clinical** (wrong-patient risk), so those get a hazard row first (AS-1).
  **Acceptance:** a table in `spec/` of each finding, its file, who it excludes, and the planned fix or the reason to keep it.
- [ ] **IO-18 (L) — National FHIR profile packs, worldwide.** The mechanism is designed in `spec/interoperability/index.md` "Pack mechanism" (OS-10, proposed). Per [`spec/interoperability/index.md`](spec/interoperability/index.md)
  "National standards": a pack describes one country's core guide, terminologies, identifier systems and extensions; a
  deployment enables packs; `metadata` advertises only enabled, validated ones. Start by writing the pack format and
  moving the existing UK Core and US Core references into it, then survey which countries publish a FHIR core guide.
  **Clinical** (identifiers and codes decide which patient and which allergy a clinician sees): add a hazard row first (AS-1).
  **Acceptance:** two packs (UK Core, US Core) load from the same format; the HL7 validator passes each with a control that
  fails; a deployment with neither pack advertises base FHIR only; a survey table lists each country, its guide, its
  version and a link, with unverified rows marked.
- [ ] **IO-17 (S) — Check R5 against the specification.** **Landed 2026-10-29 in part:** the table now follows the HL7 R5 differences page for the six resources, `fhirVersion` is read (no status code for an unsupported version), and no UK Core or US Core R5 was found. **Not met:** Subscriptions is still `[uncertain]`; the page was read through a summariser, not line by line. Left open. Original: Read the R4 to R5 differences for Patient, AllergyIntolerance,
  Observation, AuditEvent, Consent and Provenance from the HL7 cross-version pages and fix the table in the spec; confirm
  whether UK Core or US Core has an R5 release; confirm the `fhirVersion` content-negotiation rule.
  **Acceptance:** every `[uncertain]` mark in that table is resolved with a link.
- [ ] **PA-9 (M) — FHIR version edge.** Decide R4 or R5 at the boundary (OQ-PA3) and build or request the edge: a
  mapping of `Appointment`, `Slot` and `Encounter`, or the PAS's own R4 endpoints (its NEW-1).
  **Acceptance:** a round trip of one appointment validates on both sides, and the unmapped fields are listed.
- [ ] **PA-10 (S) — Triage code reconciliation.** **Clinical.** Check the PAS's SNOMED CT UK acuity concepts (its
  FR-189) against a primary source, and reconcile with `spec/triage/index.md`, which found none. Settles OQ-PA4.
  **Acceptance:** a note in `spec/triage/` says which concepts exist, what they mean, and whether TR-3 uses them.
- [ ] **PA-11 (S) — Single-use link tokens.** **Library landed 2026-10-28, pure (`link_token.rs`, 7 tests, fake time):** token and hash, a link that works once, expiry refused at and after its time, and `view(&self)` that cannot change state. **Not built:** a table, an atomic spend, any caller, so the acceptance is met for the library only. Left open. Original: Opaque random ids, hashed at rest, expiring, with GET reading and POST
  acting, as the tested pattern for IO-10 and portal links.
  **Acceptance:** a token works once, an expired one is refused (fake clock), and a GET never changes state.
- [ ] **PA-12 (M) — Hostile-input sweep.** **Landed 2026-10-28 in part (`tests/chaos_api.rs`):** it found and fixed a real 500 (a NUL byte in a query). **Since:** CI pins `EPR_CHAOS_SEED=20261028`, and a planted panic (on any target containing `%2`) failed the sweep in 2 seconds; it was reverted. **2026-11-24:** the monkey's engine moved to `tests/chaos_support/`, and `tests/chaos_roles.rs` runs it with login on, each request carrying a token for one of the 17 roles, no token, or a garbage token (2,000 requests by default; 15,000 on three other seeds found nothing). **Not met:** the monkey never sends a literal `%`, so a panic keyed on `%25` went unseen; most answers as a role are 403, so the handlers behind the gate are reached less often than with login off; a planted panic in a handler a role can reach (`GET /api/me/patients`) failed the role sweep at once (reverted). Left open. Original: A seeded test that sends malformed and hostile input to every route in the
  census (CQ-16) and requires no panic, no 500 and no leak, on a throwaway database only.
  **Acceptance:** the sweep runs in CI with a fixed seed, and a planted panic fails it.
- [ ] **PA-13 (S) — Outbound choke point.** One gate that every outbound patient or clinician message passes, applying
  consent, opt-outs and quiet hours, with no clinical detail in channels that forbid it.
  **Acceptance:** a message to an opted-out patient is refused and audited, and a test finds no send path that
  bypasses the gate.
- [ ] **PA-14 (M) — Referral outcomes beyond accept and reject.** **Clinical.** Returned with advice, redirected to
  another service (with the new referral linked), and a named triager, in CA-3.
  **Acceptance:** a redirect creates a linked referral, a return carries the advice, and both are audited.
- [ ] **PA-15 (S) — Show PAS clinical-priority and follow-up dates.** **Clinical.** Display, never own: clinical
  priority with its review-by date and the follow-up target and any delay, read from the PAS.
  **Acceptance:** an overdue review-by date is shown, and an absent value is "not set", never a default priority.
- [ ] **PA-16 (S) — PIFU outcome.** **Clinical.** A clinician records patient-initiated follow-up at the end of a
  clinic encounter, which opens the episode in the PAS (an urgent pathway needs a named override there).
  **Acceptance:** the outcome is recorded with its reason, and a request after expiry is shown as expired.
- [ ] **PA-17 (S) — Ideas not taken, recorded.** **Not clinical.** A short `spec/` note listing group consultations,
  RAG tolerances, Welsh RTT rules and Welsh national patient app and PROMs feeds as not planned here, with the reason for each.
  **Acceptance:** the note is merged and the links check passes.

## Research 2026-10-24 — the emergency care system repository (ECS)

Ranked in plan.md §19. The source is a synthetic, model-written, US-flavoured demo, so every item must name a real UK
source before it enters `spec/`, and items say **[uncertain]** where it matters. Items are **Clinical** unless they say
otherwise. Nothing here is built.

- [ ] **EC-1 (S) — Status note on the ECS repository.** **Not clinical.** One paragraph in `spec/17-references.md`
  saying what `~/git/emergency-care-system` is (synthetic, model-written, ESI and US billing), that it is a source of
  scenario ideas only, and that none of its numbers or rules are used.
  **Acceptance:** the note is linked from plan.md §19 and the links check passes.
- [ ] **EC-2 (M) — Unknown-patient registration.** **First slice landed 2026-10-24** (matcher: a placeholder name is absent evidence; `tests/placeholders.rs`, 5; H-001; unreleased, not in the service). **Open:** the temporary record, the flag, the merge on identification, and OQ-E2. A temporary record with a placeholder id, an "identity not
  verified" flag, unverified fields (estimated age range, a name found on a card), and a task to identify. When the
  person is identified, the temporary record is merged into the real one through ID-5 with a reason, never linked
  automatically, and a conscious patient with an existing record never gets a second one. The matcher must treat a
  placeholder name or id as no evidence and refuse an automatic link on it (as for placeholder national health numbers, CQ-2).
  Settles OQ-E2.
  **Acceptance:** a test registers an unknown patient with only an estimate and gets a temporary record; a placeholder
  record never auto-links (matcher test); a merge on identification keeps every order and result and the audit
  trail; an unverified field is never shown as verified.
- [ ] **EC-3 (M) — Corrected and cancelled critical results.** A corrected or cancelled result cancels its critical
  alert, sends the correction to every recipient who saw the original, removes the flag from every display, and records
  the lab error. A critical result needs a named acknowledgement within a configured time, with escalation (fake
  clock). Check OR-4 and OR-5 first and amend them if they already cover part of this.
  **Acceptance:** a corrected value reaches every earlier recipient (test), the superseded value stays in history and
  is marked superseded, and an unacknowledged critical result escalates.
- [ ] **EC-4 (S) — Override and manual-entry acceptance for EM-2, OR-5 and RC-5.** An allergy or interaction override
  records the clinical rationale, the risk assessment, the monitoring plan and the alternatives reviewed, and tells the
  nurse. A manual drug entry after a failed barcode scan needs a second person and creates a pharmacy review item. A
  high-risk medicine needs an independent double check. Add these as acceptance lines on the items named.
  **Acceptance:** each of the three items carries the lines, and EM-2's tests include a failed scan.
- [ ] **EC-5 (L) — Resuscitation status and cardiac arrest call (post-1.0 for the call).** Two parts. First, a
  read-only resuscitation status (DNACPR or ReSPECT, its source and date) in the patient banner; the form is
  **[uncertain]** and OQ-E1 decides ownership. Second, a cardiac arrest call: activation, a timed event log kept by a
  named recorder, return of circulation, stop, a false alarm closed with a reason. Medicines given in the call go
  through EM-2 afterwards, not into free text.
  **Acceptance:** the banner shows the status with its date and says "not recorded" when absent, never "for
  resuscitation"; an event log entry is append-only with its time; a false alarm leaves a record.
- [ ] **EC-6 (M) — Capacity, self-discharge and left without being seen.** Record a capacity assessment (the Mental
  Capacity Act **[uncertain]**) with who assessed and a witness when a patient leaves against advice, with the safety
  advice given. A patient who leaves unseen is a recorded outcome with a follow-up task, distinct from a discharge.
  **Acceptance:** a self-discharge cannot be saved without a capacity entry, a left-unseen patient appears on a
  follow-up list, and neither is counted as a normal discharge.
- [ ] **EC-7 (S) — Time-critical flags, no auto-ordering.** A suspected stroke or heart attack shows a countdown
  beside the patient on the board. The countdown is display only. No rule here reorders a queue, assigns a provider, or
  moves someone ahead because of a status; a "VIP" or preference flag may not change order. A confidentiality flag
  (hide a name on a public board) is separate and allowed. Adds a line to NFR-12's list of examples.
  **Acceptance:** a test shows the queue order is unchanged by a countdown or a preference flag, and a hidden-name flag
  hides only the name.
- [ ] **EC-8 (S) — Reassessment due clock.** An hourly check marks patients whose next assessment is due, with a
  standard and an urgent state, and no alert for a patient not yet due. The intervals come from the triage pack
  (TR-*) and EM-3, not from this item.
  **Acceptance:** with a fake clock, a due patient is flagged, a not-due patient is not, and the list says "not
  assessed" for a patient never assessed.
- [ ] **EC-9 (L) — Major-incident mode (post-1.0, with EM-12).** Minimal registration with numbered ids, a tracking
  board, a family information list, surge areas and a stand-down, kept behind a flag. Decides OQ-E3.
  **Acceptance:** a spike result and a scope decision in `spec/02-scope.md`; nothing is built before EM-1.
- [ ] **EC-10 (M) — Drill mode and test-data separation.** **First slice landed 2026-10-24** (service only: `patient_versions.drill`, search and duplicate check apart, merge refused, FHIR tag; `tests/drill_records.rs`, 5, and an HTTP test; H-033). **UI banner landed 2026-10-24** (the patient banner shows "DRILL — NOT A REAL PATIENT" on the patient page and my-record; one e2e test). **Open:** a label on lists and the tab title, registering a drill record from the UI, exclusion from aggregates and exports (none exist yet), and who may create a drill record. Any drill or synthetic patient is flagged at creation,
  shows a banner "DRILL — NOT A REAL PATIENT" everywhere it appears, is excluded from real lists, metrics and exports
  by default, and can never be merged into a real record.
  **Acceptance:** a test merge of a drill record into a real one is refused, a drill record is absent from the
  default patient search and from an aggregate, and the banner is on every view that shows it.
- [ ] **EC-11 (M) — Emergency access review and outage access.** **Overdue flag landed 2026-10-24** (the review list and count say which grants waited past the limit; the admin page marks them; the limit is a guessed 72 hours). **Open:** the review form (necessity, minimum data, patient told), escalation, the compliance-list place, and the outage-access decision. After a break-glass access, a review task records the
  necessity, the minimum data used, whether the patient was told, and a quality outcome. For an authentication outage,
  prefer the read-only downtime snapshot (CA-7) to a login bypass; any time-limited emergency account needs a named
  approver, an expiry, read-only scope and live monitoring, and is a decision for the Clinical Safety Officer first.
  **Acceptance:** a break-glass access without a review after a configured time appears on the compliance list; no
  authentication bypass exists in code; the decision on emergency accounts is in `spec/16-open-questions.md`.
- [ ] **EC-12 (S) — Data-age banner.** **First slice landed 2026-10-24** (patient page and `/my-record`: last-read time and a may-not-be-current alert; `tests/unit/data-age.test.ts`, 5, and one e2e test; H-016). **Open:** the other pages, offline reading and sync priority (CA-7, CA-8). Every screen that may show cached or queued data shows the time it was last
  synced and says when it may not be current, and critical data syncs first on reconnection. Extends PA-1's rule and
  CA-7, CA-8.
  **Acceptance:** an offline test shows the last-sync time and the warning, and a critical item syncs before a routine
  one.
- [ ] **EC-13 (S) — Given/When/Then acceptance for clinical tasks.** **Not clinical.** A spike on writing acceptance
  for hazard-linked tasks as Gherkin files run by one runner, with the feature file winning over code. One feature set,
  not twelve ports.
  **Acceptance:** two tasks have feature files that run in CI, and the result says what the format cost and gave.

## Research 2026-10-30 — other open-source EPR and EHR systems

Ranked in plan.md §22; the evidence is [`spec/benchmark.md`](spec/benchmark.md) (twelve repositories, exact stars and
dates, every cell cited). Items are **Not clinical** unless they say otherwise. Nothing here is built.

- [x] **OS-1 (S) — Benchmark record.** **Landed 2026-10-30 in part:** `spec/benchmark.md` and `.sota/last-scan.json`
  (rubric version 1: 11 of 25 table-stakes met, 14 gaps). **Re-scored 2026-10-30** against the same rubric from repository evidence (the field was not re-fetched): see the "Since last scan" line in `spec/benchmark.md`; `.sota/` is committed (the record travels with the repo). **Open:** a re-scan that re-fetches the field once more OS items land.
  **Acceptance:** a second `.sota/last-scan.json` with a "since last scan" line in `spec/benchmark.md`.
- [ ] **OS-2 (M) — Rate limiting and sign-in lockout.** **Landed 2026-10-30 in part:** `src/rate_limit.rs` (per-subject fixed one-minute window in the process, defaults 1200 general and 120 for `POST /api/patients/compare`, settings `EPR_RATE_LIMIT_PER_MINUTE` and `EPR_RATE_LIMIT_COMPARE_PER_MINUTE`, 429 with `Retry-After`, first refusal per window audited, every refusal counted in `epr_rate_limited_total`), mounted in `app.rs` after authentication; 6 unit tests, `tests/http_rate_limit.rs` (3, plus 1 database-gated audit test), hazard H-039, OQ-OS1 assumed. **Lockout by client address landed 2026-11-09:** `src/lockout.rs`, `axa-ratelimit`'s `lock_out_failures` outside authentication, off unless `LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT` is set; an address answered that many 401s in 15 minutes is refused (429, first refusal audited with the address, `epr_lockouts_total`); 2 unit tests, `tests/http_lockout.rs` (3, plus 1 database-gated audit test); hazard H-049; off by default because behind the UI every user is one address unless `TRUSTED_PROXIES` lists the UI's server. **The UI's server sends the browser's address as `X-Forwarded-For` (2026-11-09)**, replacing any the browser sent. **`compose.yaml` trusts it (2026-11-09):** a fixed subnet `10.89.240.0/24`, the UI container at `10.89.240.250`, and the API's `TRUSTED_PROXIES` that one address; no other deployment lists it. **Not met:** Redis-backed or otherwise shared between replicas; a request limit keyed by client address; a sign-in lockout (sign-in is the identity provider's); each refusal audited (only the first per subject per window, so a flood is not a flood of writes); the clinician-rate replay is a unit test of the limiter, not a replay of `tests/budgets` through the running service; per-route limits other than compare; SE-7 does not cite it yet. **UI (same day):** the proxy passes the 429 and `Retry-After` on and `commonProblem(429)` shows "not carried out, nothing changed"; not driven to a 429 in a browser test. Left open. **Clinical** (a limit can refuse a clinician): hazard row first
  (AS-1), and OQ-OS1 decided. `src/rate_limit.rs` as a `tower` layer keyed by subject or client address, Redis-backed
  (the config already names `EPR_REDIS_URL`), mounted in `app.rs`; strict limits on sign-in and `$match`, generous
  per-subject limits elsewhere; 429 with `Retry-After`; each refusal audited. Removes the config comments that promise
  `src/rate_limit.rs` today. Pattern: Medplum `packages/server/src/ratelimit.ts`, Haste `crates/rate-limit`.
  **Acceptance:** `tests/http_rate_limit.rs` shows the limit trips, the header is set, the refusal is audited, and a
  clinician-rate replay of `tests/budgets` never trips; SE-7 cites it.
- [ ] **OS-3 (L) — Transactional outbox and a worker.** **Landed 2026-10-30 in part:** migration 17 (`outbox_events`, `outbox_attempts`, append-only triggers), `src/outbox.rs` (`enqueue` in the caller's transaction, `decide`, `run_once`, a `Sink` trait), `tests/outbox_store.rs` (6, database-gated), 4 unit tests, hazard H-038, personal-data inventory rows. **Moved to `axa-outbox` 0.2 on 2026-11-08:** migration 28 (insert-only `axa_outbox_*` record; migration 17's tables kept and closed to new rows), `enqueue` takes a transaction, the relay is `axa-outbox`'s with the service's `decide` (death hold, policy, consent) and `record` (audit in the outcome's transaction), a changed event is never sent, a failed event is released by a named person (`tests/outbox_store.rs`, 10). **Also landed:** `run_loop`, a `log` sink that logs only the id, kind and recipient, and the opt-in `EPR_OUTBOX_INTERVAL_SECS` setting wired in `app.rs` (test: the loop delivers by itself). **Not met:** no producer calls `enqueue`; no real sink (IO-6); no loco worker in `connect_workers` (loco's queue needs Redis, so the table is the queue); backoff is built (30 seconds, doubling, tested for the 1st to 4th wait; the cap is unreachable under `MAX_FAILURES` 5); the chaos sweep does not cover it; outcome counters `epr_outbox_{delivered,refused,failed}_total` exist but queue-depth and stuck gauges exist (`epr_outbox_pending`, `epr_outbox_stuck`) but no alert rule ships. Left open. Original: Migration `outbox_events` (append-only, `delivered_at`, triggers
  as on `audit_events`); `src/outbox.rs` `enqueue(txn, event)` called in the same transaction as the audit row; one
  loco worker registered in `connect_workers` that delivers and records delivery; the worker runs `policy::evaluate`
  and the consent check before any disclosure. Makes `spec/08` "events leave through an outbox" true and unblocks IO-6.
  Pattern: Haste `crates/worker/src/async_jobs` with `async_jobs.sql`; Medplum `packages/server/src/workers/`.
  **Acceptance:** an event enqueued in a transaction that rolls back is never delivered; one that commits is delivered
  once; delivery refused by policy is audited; the chaos sweep covers the worker.
- [ ] **OS-4 (S) — Coverage, SAST and dependency audit from CI.** **Landed 2026-10-30 in part (unrun on GitHub):** UI coverage (`vitest run --coverage` in the UI job, floors 90 percent of lines and 84 of branches over `src/lib`, measured 92.17 and 86.57); `ci.yml` jobs `coverage` (`cargo llvm-cov`, floors 95 percent of lines for the matcher and 50 for the service's database-free tests, lcov artefact), `codeql` (JavaScript and TypeScript) and `pnpm-audit` (high and above), all in `ci-ok`. The two coverage commands were run locally, and a floor of 99 fails as it should. **Not met:** Rust is added to the `codeql` job (a matrix with JavaScript and TypeScript, no build; unrun, and whether CodeQL parses this workspace's Rust 1.99 syntax and the loco macros is unknown); UI coverage excludes `.svelte` components and `src/routes`; the service figure leaves out the 112 database-gated tests, so it understates real coverage; no codecov upload or trend; the floors are measured numbers, not targets. Left open. Original: Extends CQ-25 with the field's shape: a `coverage`
  job (`cargo llvm-cov --workspace --lcov`, `vitest --coverage`) with a floor that cannot drop; `codeql.yml` for the UI
  now and for Rust when confirmed (OQ-OS3), semgrep meanwhile; `pnpm audit --audit-level high`. Pattern: Helios
  `ci.yml` `coverage`, OpenMRS `codeql-analysis.yml`, OpenEMR `semgrep.yml`.
  **Acceptance:** `ci-ok` needs the three jobs; the coverage floor is recorded in `agents/testing.md` with what it does
  not prove.
- [ ] **OS-5 (M) — Published performance numbers.** **More landed 2026-11-15:** the load harness `scripts/load/run.mjs` replaces `measure.mjs` ([performance testing](spec/performance-testing.md)): ten scenarios including a chart open (the chart page's 8 reads side by side) and FHIR read and search, closed and open loops, smoke, standard, stress and soak profiles, the NFR-2 budgets in `budgets.json`, `--baseline` regression, database waits sampled from `pg_stat_activity`; `run-local.sh` brings up a release build on a scratch database; 16 harness tests. A nightly `performance` CI job runs the load smoke and both benchmark suites as gates, and a standard run kept as an artefact (failures checked, latency not: a shared runner). A chart-open p95 is now in `BENCHMARKS.md`. **Still not met:** no regression gate on latency in CI (no fixed runner), the chart is thin, login off. Left open. **Landed 2026-10-30 in part:** `BENCHMARKS.md` and `scripts/load/measure.mjs` (Node, no dependencies; k6 is not installed here): audited writes, reads and searches at 1, 8 and 32 clients, one run on an Apple M4 Max. Audited writes stay at 166 to 194 a second at every concurrency, consistent with the audit lock of CQ-18. **Not met:** no CI job on `main`, no regression gate; the lock is a hypothesis (no wait events, no pool sweep, no run without the append); the 1 s chart-open and 200 ms typeahead targets are not measured because no chart and no typeahead index exist; one client on the same host, debug logging on, one 10 second run. Left open. Original: `scripts/load/audited-writes.js` (k6) and a read mix against
  compose; `BENCHMARKS.md` records machine, commit, numbers and the audit-lock finding; a CI job on pushes to `main`
  stores the result as an artefact. First half of AS-6; CQ-18 decides on it. Pattern: EHRbase `tests/perf/*.jmx` in
  every build, Helios `fhir-benchmark.yml`.
  **Acceptance:** `BENCHMARKS.md` exists with one audited-write rate and one chart-open p95, and `spec/07` NFR-2 cites it.
- [ ] **OS-6 (M) — Tracing and labelled metrics.** **Landed 2026-10-30 in part:** `metrics::duration_mw`, the outermost layer, records `epr_http_request_duration_seconds` (11 buckets from 5 ms to 10 s) labelled by method, matched route template and status, so refusals are timed too; a request matching no route is `unmatched`, and series are capped at 1000 with the rest folded into `overflow`. Tests: 3 unit tests (cumulative buckets, cap, escaping) and `tests/metrics.rs` through a real router (ids in paths never reach a label). `/_readiness` was already a database, queue and cache ping returning 503 (loco 1.2 `controller/monitoring.rs`), so nothing was built for it. **Not met:** no OTLP tracing: loco's logger sets up the subscriber itself, an exporter means replacing it, and what may leave the process is a privacy decision (OQ-OS4) not made here. The counters and histogram are not persisted and have no exemplars; the route label was not run against a live database this time. Left open. Original: `tracing-opentelemetry` with an OTLP exporter behind
  `EPR_OTLP_ENDPOINT`; a request-duration histogram labelled by route and status; the three counters kept; `/_readiness`
  checks the database. Pattern: Helios `crates/observability`, Medplum `packages/server/src/otel/`.
  **Acceptance:** a span per request with the request id; `tests/metrics.rs` sees the histogram; NFR-8 ticked for OTLP.
- [ ] **OS-7 (M) — OpenAPI with a freshness gate.** **Landed 2026-10-30 in part:** `src/openapi.rs` derives an OpenAPI 3.1 document from the served routes and the policy table (51 paths, 62 operations); served at `GET /api/openapi.json` (policy row: patient identity, read, as for `/fhir/R4/metadata`); committed as `openapi.json`; `tests/openapi_census.rs` (5 tests) fails when the copy is stale (checked by corrupting it), when a served route is missing (a planted route appears), on a version segment, and on duplicate operation ids; `EPR_BLESS=1` accepts a change. No `utoipa` and no new dependency. **Landed 2026-11-01:** the error bodies are described (`Error`, `ErrorList`, `OperationOutcome`) and every 401 and 403 references one; two unit tests. **Landed 2026-11-01 (second slice):** request and 200/201 schemas for `POST /api/patients` and `PUT /api/patients/{id}` (`Patient`, `Stored`, `CreatePatient`, `UpdatePatient`), checked by two unit tests against the real types; **third slice, same day:** their 409 (`DuplicateConflict`, `VersionConflict`) and 422 (`ErrorList`) responses. **Fourth slice, same day:** the 200 responses of `GET /api/patients/{id}` (`PatientView`) and `GET /api/patients` (`PatientSearchResults`, with its `family`, `birth_date`, `identifier` and `drill` query parameters). **Fifth slice, same day:** the allergy routes: `GET`/`POST /api/patients/{id}/allergies` and `PUT …/allergies/{allergy_id}` (`AllergyRecord`, `StoredAllergy`, `CreateAllergy`, `UpdateAllergy`, `AllergyList`), the enum words checked variant by variant against serde. **Sixth slice, same day:** the observation routes: `GET`/`POST …/observations`, `PUT …/observations/{observation_id}` and `GET …/versions` (`ObservationRecord`, `StoredObservation`, `CreateObservation`, `UpdateObservation`, `ObservationList`, `ObservationVersions`). **Seventh slice, same day:** the consent and relationship routes (list, create, update each; `ConsentRecord`, `RelationshipRecord` with the proxy terms, and their stored, create, update and list forms). **Correction and check, same day:** `tests/openapi_responses.rs` (database-gated) validates 15 real responses against the served schemas. It found that the request bodies and 201/200/409 responses of the observation, consent and relationship create and update routes were never in the document (a table row failed to apply silently), and two wrong schemas (the allergy summary has more keys than `state`; an observation version is a full observation plus `reason`). All fixed; a unit test now fails if a `Create…` or `Update…` schema is unused. **Eighth slice, same day:** the amendment routes (list, ask, step; `CreateAmendment`, `UpdateAmendment`, `AmendmentView`, `AmendmentList`), checked against four real responses (including a stale step) in `tests/openapi_responses.rs`, which found that `notice` is null after a withdrawal. **Ninth slice, same day:** `PUT …/allergy-statement` (`CreateAllergyStatement`, `AllergyStatement`; 200, 409, 422), checked against a real 200 and a real stale 409. **Tenth slice, same day:** the photo routes (`GET`, `PUT`, `POST …/withdraw`): image bodies (`image/png`, `image/jpeg`), the required `expected_version` and optional `reason` query parameters, `PhotoVersion`, and the 400, 404, 409 and 422 responses, checked against six real responses. **Eleventh slice, same day:** merge, unmerge and links (`LinkRequest`, `PatientLink`, `PatientLinkList`; 201, 200 and 422), checked against four real responses including a real merge of two records of one person and a refused self-merge. **Twelfth slice, same day, the first with login on:** the hazard register (`GET`/`POST /api/hazards`, `PUT /api/hazards/{hazard_id}`; `CreateHazard`, `UpdateHazard`, `Hazard`, `HazardEvidence`, `HazardControl`, `StoredHazard`, `HazardList`), checked by `tests/openapi_responses_roles.rs` (a separate test, because the token guard is configured once per process, using the test identity provider) against eight real responses including a refused retirement (403), a retirement by the Clinical Safety Officer, a stale step (409), a refused rating (422) and a missing token (401). The validator moved to `tests/openapi_support/mod.rs`, shared by both tests. **Thirteenth slice, same day:** the break-glass routes (`POST /api/patients/{id}/break-glass` with 201 and 200, `GET …/reviews`, `GET …/reviews/count`, `POST …/reviews/{id}` with 200 and 409; `OpenBreakGlass`, `ReviewBreakGlass`, `BreakGlassGrant`, `BreakGlassReview`, `BreakGlassList`, `BreakGlassCount`), checked against eight more real responses in `tests/openapi_responses_roles.rs` (16 in all), including a blank reason and note (422), a repeat open (200) and a second review (409). **Fourteenth slice, same day:** the audit routes (`GET /api/audit` with its eleven criteria, `GET /api/audit/export` as CSV or NDJSON with the `x-next-before` header, `GET /api/audit/verify` with its checkpoint; `AuditRow`, `AuditSearch`, `AuditHead`, `AuditVerified`, `AuditBroken`, `AuditUnchecked`), checked against eight more real responses in `tests/openapi_responses_roles.rs` (24 in all) and an exported NDJSON row. It found that a wrong-typed criterion (`outcome=notanumber`) is refused by the framework as plain text, not the JSON `Error` the handler sends for a bad date; the document now says both. Left as it is (changing it is a behaviour change): **a follow-up was to make the audit routes answer a malformed query with the JSON `Error`; done 2026-11-02 for `GET /api/audit` and `GET /api/audit/verify`**. **Fifteenth slice, same day:** the feed refusal routes (`GET /api/feed/refusals`, `…/count`, `…/{id}`, `POST …/{id}/resolve`; `FeedRefusal`, `FeedResolution`, `FeedRefusalList`, `FeedRefusalCount`, `ResolveFeedRefusal`), checked against six more real responses in `tests/openapi_responses_roles.rs` (30 in all): a refusal stored through the feed queue, listed, counted, read (with its message), closed, closed again (409) and refused a blank reason (422). **Sixteenth slice, same day:** the patient's own routes (`GET /api/me/patients`, `GET /api/me/patients/{id}/access-log` with its seven filters and CSV; `OwnRecord`, `OwnRecordList`, `AccessLogEntry`, `AccessLogPage`), checked against five more real responses in `tests/openapi_responses_roles.rs` (a proxy whose terms list identity and the access log: the list, the log, a filtered log, a bad filter 400, and a clinician refused 403), plus a real CSV header. **Seventeenth slice, same day:** `GET /metrics` (200 in the Prometheus text format with the content type it sends, 404 when off), the last route without a described response; a unit test compares the content type with `metrics::response`. **Not met:** the counter names are not in the document (they are in `spec/` and `tests/metrics.rs`), so no client can be generated; no per-operation responses beyond default, 401 and 403; the document is derived from the route table, so it cannot say what a handler really returns; the route is authenticated, so an unauthenticated integrator cannot fetch it. Left open. Original: `src/openapi.rs` (`utoipa`) served at `/api/openapi.json`; a
  census test that every route in `all_routes()` appears in it with its policy row; CI fails when a committed copy
  differs. Pattern: OpenEMR `.github/workflows/api-docs.yml`, Haste `crates/openapi-schema-generator`.
  **Acceptance:** the census passes; a planted route without a document entry fails it.
- [ ] **OS-8 (S) — Shared UI session store.** **Landed 2026-10-30 in part:** `SessionStore` now keeps the policy and delegates storage to a backend (`session-backends.ts`): memory (default, unchanged behaviour) or Redis via `EPR_SESSION_REDIS_URL` plus `EPR_SESSION_ENCRYPTION_KEY`, with records encrypted (AES-256-GCM, `session-crypto.ts`) under a hashed key, TTL expiry, `GETDEL` for single-use login attempts, a persisted token refresh, and a 503 that keeps the cookie when Redis is down. The store API is now async (callers and 13 tests converted). 17 new unit tests against a fake Redis (two replicas sharing a store), and an opt-in live test that passed against a real Redis 7 through node-redis. Lint, `check`, `check:tests`, 246 vitest and 85 Playwright pass. **Not met:** no run behind two real UI processes and a proxy (the acceptance asks for Playwright against two replicas); Redis sessions are not counted, so the 10,000 cap is memory-only; no key rotation (a new key signs everyone out); no `compose.yaml` wiring or deployment docs beyond the UI spec; the Redis must be treated as holding session secrets (encrypted, but its availability is now sign-in availability). Left open. Original: A `SessionStore` interface in `src/lib/session.ts` with the in-memory
  store and a Redis store selected by environment; two UI replicas behind one proxy share a sign-in. Pattern: OpenEMR
  `LockingRedisSessionHandler.php`, Helios `cluster-smoke.yml`.
  **Acceptance:** a Playwright run against two replicas keeps the session; `spec/07` NFR-3 ticked for the UI.
- [ ] **OS-9 (S) — Documentation census and the six stale statements.** **Landed 2026-10-30 in part:** `tests/doc_census.rs` (2 tests; run against the old files it failed on seven missing paths) and five of the six fixes (config comments, `policy.rs`, `auth.rs`, `SECURITY.md`, `deny.toml`). **Not met:** `spec/08` was re-read for "planned" and "built" claims on 2026-10-30 (diagram and closing sentence were stale and are fixed; the "every access is audited" claim is unverified: read on 2026-10-31, `authz::authorize_mw` audits only refusals, so a successful access is audited only where its handler appends a row, and `tests/audit_coverage.rs` (1, database-gated) now walks the patient-scoped `GET` routes in the policy table and fails if a successful read leaves no audit row: all 15 pass (a photo and an observation are created first); writes, the system-level reads and `/api/me` are not walked); the census reads only `config/*.yaml`, `deny.toml` and `SECURITY.md`, not `tasks.md` or `spec/` (they name planned files on purpose) and not doc comments in `src/`; it checks that a path exists, not that the description is true. Left open. Original: `tests/doc_census.rs`: every `src/*.rs` path
  named in `config/*.yaml`, `SECURITY.md`, `deny.toml`, `tasks.md` and `spec/` exists. Then fix: the config comments
  naming `rate_limit.rs`, `response_cache.rs`, `http_security.rs`; `policy.rs:12-13` ("nothing calls `evaluate`");
  `auth.rs:19` ("not built: consent, break-the-glass"); `SECURITY.md` (authorization and break-glass "not built", only
  compare audited, probes the only public paths while `/metrics` is public too); `deny.toml` header (`security.yml`);
  `spec/08` (tantivy, outbox, row-level security are planned, not built). Extends CQ-28.
  **Acceptance:** the census passes with zero exceptions and a planted missing path fails it.
- [ ] **OS-10 (M) — Pack mechanism, designed from working examples.** **Landed 2026-10-30 as a design (proposed, not built, not confirmed by the maintainer):** `spec/interoperability/index.md` "Pack mechanism (design, OS-10)" names the file format (TOML rules, CSV tables, one directory per pack), the load order (neutral core, enabled packs in order, a read-only override directory, environment), the four validation steps including the pack's own test vectors and the HL7 validator control, conflict handling (same key stops startup unless the deployer names the winner, recorded in a hashed effective rule set), what no pack may do, where matcher and service change, and a three-step first slice. OQ-OS5 and OQ-OS6 open. **Not met:** nothing is built; no prototype loader was written to test the design; the borrowed shapes were read from documentation, not code; the effective-rule-set hash on records needs a migration and a hazard row that do not exist. **First slice (a) landed 2026-10-30:** `packs/uk` and `packs/au`, `electronic-patient-record-domain/src/packs.rs`, `EPR_PACKS`, the three matching call sites use `packs::engine()`, `tests/packs.rs` (9), hazard H-040, OQ-OS5 and OQ-OS6 assumed from the recommendations. **Not met:** steps (b) and (c); the override directory; the hash on records; the neutral core (the matcher still defaults to 44); the HL7 validator step; a dry run over a labelled corpus; the pack was not enabled in a running service. Left open. Original: Design note in `spec/interoperability/index.md`
  for IO-18 and IO-19: packs are versioned data loaded idempotently (OpenMRS Initializer domains), each with a typed
  schema, defaults and validators (O3 `defineConfigSchema`), one `enabled` key per pack (HAPI starter), and a deployer
  overrides directories, never forks (Ozone child distro). **Clinical** when a pack changes identifiers or codes: the
  hazard row lands with IO-18.
  **Acceptance:** the note names the file format, the load order, the validator, and what happens when two packs
  conflict (the equity rule, item 4).
- [x] **OS-11 (S) — Secret scanning in CI.** **Landed 2026-10-30 (unrun on GitHub).** `ci.yml` job `secrets` (in `ci-ok`) runs gitleaks 8.30.1, downloaded and checked against a pinned SHA-256, over the full history with redacted output. A first local scan of 202 commits found 2 findings, both loco's scaffold `auth.jwt.secret` in the development and test configs from the first commit; the service builds loco without its `auth` feature and nothing in `src/` reads the block, so they are allow-listed by fingerprint with a reason in `.gitleaksignore` (not rotated, since they protect nothing, and they remain in history). Rescan: no leaks; a planted AWS-style key in a throwaway repo is caught. **Not verified:** the job has not run on GitHub; it scans git history, not ignored files or container layers; gitleaks finds patterns, not every secret; no pre-commit hook (Metriport runs one; ours could be added to `.githooks/pre-commit`); the two allow-listed values stay readable in history. Original: A `gitleaks` job over the full history, with an allow-list file that
  names each exception. Nobody in the field runs it in CI.
  **Acceptance:** a planted test key in a branch fails the job.
- [x] **OS-12 (S) — Expiring advisory ignores.** **Landed 2026-10-30.** `cargo deny` itself showed that 12 of the service's 13 ignores and all 11 of the matcher's were "advisory was not encountered" (the locked anyhow, quick-xml and crossbeam-epoch are patched; protobuf, async-std, paste, instant, proc-macro-error(2), fxhash and rustls-pemfile are not in the tree), so they were deleted, and the earlier claim that they were unfixable without a loco bump was wrong. One remains, RUSTSEC-2024-0449 (`unsafe-libyaml`, unmaintained, a normal dependency of loco's YAML config parsing), with a reason and `expires 2027-01-30`. `tests/advisory_expiry.rs` (3 tests) fails on a missing, past or far-future date in either `deny.toml`; `tests/doc_census.rs` now also reads the matcher's `deny.toml`, whose header still named a `security.yml` that does not exist (fixed). Full `cargo deny check` passes on both crates. **Not verified:** which code paths of `unsafe-libyaml` run; the test proves a date is written, not that its reason is right; the check uses the advisory database as of today, so a new advisory can still fail CI (as intended). Original: Each `RUSTSEC` ignore in both `deny.toml` files gets a reason and a
  `re-check by` date; a test fails when a date has passed.
  **Acceptance:** the test exists and the 13 current ignores carry dates.
- [ ] **OS-13 (M) — Audit retention and partitioning.** **Landed 2026-10-31 in part (maintainer chose "partitions and archive step"; the period is assumed, OQ-OS7):** migration 18 attaches the old table as the first monthly partition, `audit_ensure_partitions`, `audit_archive_before` with anchors, `src/audit_retention.rs` (maintenance loop, `EPR_AUDIT_ARCHIVE_AFTER_MONTHS`, 12 months by default since 2026-12-09, `never` for off), the chain check and append start from the newest anchor, `tests/audit_partitions.rs` (7, database-gated; migration 20 makes the months ahead again inside the archive step), hazard H-042 open. **Not met:** governance has not set a period; archived rows stay visible through the `audit_events_all` view (migration 19); `audit::verify_archive` checks an archived table against its anchor and `GET /api/audit/verify` calls it (not the maintenance loop); not run on a large table or across a real month change. Left open. Original: After the retention schedule sets periods (governance):
  monthly partitions of `audit_events`, a chain anchor per partition, and an archive step that moves, never deletes.
  Pattern: HAPI `server_jpa_partitioning/`, EHRbase `ehrbase.versioning.*.data-retention`. **Clinical** (an audit row
  a patient cannot see any more): hazard row first.
  **Acceptance:** `tests/audit_chain.rs` verifies across a partition boundary; no migration adds a delete.
- [x] **OS-14 (S) — Code of conduct.** `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1) linked from `CONTRIBUTING.md`.
  **Acceptance:** the links check passes.


## Research 2026-11-02 — Openfront Hospital

Ranked in plan.md §23. The source is the PAS repository's comparison, read second-hand (the repository itself was not
opened). Items are **Not clinical** unless they say otherwise.

- [ ] **OF-1 (M) — Idempotency key on creates.** **Landed 2026-11-02 in part (OQ-OF3 assumed; hazard H-043 open, not accepted):** `src/idempotency.rs` (middleware inside authorization, table `idempotency_keys` from migration 21, hourly purge), `Idempotency-Key` on every `POST` under `/api` and in the OpenAPI document, `tests/http_idempotency.rs` (database-gated: replay returns the same body and writes nothing and is audited; a different body 422; a bad key 400; a refusal releases the key; a pending key 409; an expired key writes again; no header changes nothing). **UI landed 2026-11-02:** the proxy forwards a well-formed key and returns `Idempotent-Replayed`; `call` takes `idempotencyKey`; patient registration, allergy, relationship and consent creates send one (a new key after each success). **Not met:** the other UI creates (break-glass review, feed resolution, amendment, observation) send none; no browser test sends a double click; `/fhir/` creates are not covered; the purge loop and a crash between the write and the stored answer are not tested; a 5xx after a successful write releases the key. **Per-subject separation landed 2026-11-02** (`tests/http_idempotency_roles.rs`, login on, two clinicians: one key writes twice, each retry replays its own answer, the replay's audit row names the replaying subject; the test fails when the middleware ignores the subject). Left open. **Clinical** (a duplicate allergy, consent or observation). Today a
  retried `POST` writes twice; updates are already safe (`expected_version`, 409 with `current_version`). A
  `Idempotency-Key` header on the create routes: the same key and the same body returns the stored answer with the
  original status; the same key with a different body is a 422; keys expire. Hazard row first.
  **Acceptance:** a test posts one allergy twice with one key and finds one record and two identical answers; a changed
  body is refused; an expired key writes again. **Not met until built.**
- [x] **OF-2 (S) — Every search and list is audited.** **Landed 2026-11-02 for the `Search` routes:** `tests/audit_search_coverage.rs` (database-gated) calls each `Search` route in `routes::TABLE` (the patient search on `/api` and FHIR R4 and R5, the audit search and FHIR `AuditEvent`, the feed refusals and break-glass reviews with their counts) and requires 200 and a new audit row; a `Search` route neither called nor exempted fails (checked by removing one). `/api/patients/compare` is exempt: it reads no stored record. **Not met:** the `Read` lists (`/api/hazards`, `/api/me/patients`) are not in this census, `$match` and the other FHIR searches (`AllergyIntolerance`, `Observation`) are covered by `tests/audit_coverage.rs` only through a `patient` search, and what a row's detail says is not checked here. Original plan: Patient search audits the criteria kinds, the result count and the
  count hidden by consent (`search_service`); `tests/audit_coverage.rs` walks the 15 patient-scoped reads. Extend the census to
  the FHIR searches, `$match`, `/api/patients/compare`, `/api/hazards` and the feed and break-glass lists, so a new list route fails
  without an audit row. **Not proposed:** a digest of the criteria (a hashed birth date is easy to reverse).
  **Acceptance:** the census fails when a list or search route is added without an audit row.
- [ ] **OF-3 (L) — Record hold and a retention decision record.** **Clinical** (what may be archived or disposed of).
  Append-only `record_holds` (placed, lifted, by whom, why) and `retention_decisions` (what, cutoff, by whom); the OS-13
  archive step skips a held patient; both audited; a role for governance only. Blocked on OQ-OF1. Hazard row first.
  **Acceptance:** a held patient's rows are not archived; lifting the hold is a new row, not an edit.
- [x] **OF-4 (M) — Expiring, encrypted export jobs.** **Landed 2026-12-09** (OQ-OF2 decided the same day: a large export is
  queued, encrypted, expires and is logged): `exports.rs`, migration 57, `POST /api/audit/exports`, `GET …/{id}` and
  `GET …/{id}/file`; AES-256-GCM under a key held outside the database, 24 hours by default, audited at request, creation
  or failure, every download and expiry; `http_exports` (DB, login on) and the audit-refusal census. **Not built:** a
  screen for it; other kinds (Bulk Data `$export`, IO-4, and the EHI export, IO-8, are to use it); key rotation (a file
  sealed under a key no longer set cannot be opened, and is lost until it expires); files of more than 200,000 rows, or
  written without holding the whole file in memory; a job interrupted mid-run is not retried and expires. The
  synchronous audit export is kept. Original: The audit export is synchronous and capped at 10000 rows with
  `x-next-before`. A job that writes an encrypted file, expires, and is audited at request, creation and download.
- [ ] **OF-5 (S) — Design notes for CA-1 and PA-8.** When the bed board (CA-1) is built: bed occupancy as append-only events,
  a reservation that expires, and the arrival queue arriving from the PAS check-in event (PA-8). Nothing is built here; the notes are
  the task. **Acceptance:** CA-1 and PA-8 each carry the note.
- [x] **OF-6 (S) — Schema map.** **Landed 2026-11-02:** `spec/schema-map.md`, generated by
  `scripts/generate-schema-map.py` from the `CREATE TABLE` statements in the migrations and checked by `--check` in the docs job.
  **Not met:** views and partitions are listed by name only; a column's meaning is not described (the migrations carry few comments);
  a table created by something other than a `CREATE TABLE` in a migration would be missed.
  **Acceptance:** adding a table without regenerating fails the docs job.
- [ ] **OF-7 (S) — Per-area flags and a first-admin bootstrap: not adopted.** Identity and roles are Keycloak's; the policy
  matrix separates areas by role; there are no local password accounts. Recorded so the question is not asked again. *(Recorded 2026-11-04 in `spec/02-scope.md`.)* Reopen if
  a deployment runs without Keycloak.


## Research 2026-11-02 — Care Coordination and 360 Referrals guide

Ranked in plan.md §24; the draft model is [`spec/interoperability/closed-loop-referral.md`](spec/interoperability/closed-loop-referral.md). The source is a one-author proof of concept that forbids clinical use, read in part (seven pages); every rule is **from the source and to be checked against IHE 360X**. Items are **Not clinical** unless they say otherwise. Nothing is built.

- [x] **PC-1 (S) — Referral state table.** **Landed 2026-11-02:** `electronic-patient-record-domain/src/referral.rs` (12 states, 13 events, `next`, 8 unit tests: every state and event pair against a second listing of the spec table, end states take nothing, only the recipient's confirmation reaches `cancelled`, every state reachable and none a dead end, the three provisional states, the stored words match serde). **Not met:** nothing calls it, there is no storage, route or UI; the table is a proposal from one unreviewed source and has not been checked against IHE 360X; it names the actor of each event but does not enforce it (the policy engine would); it has no timeouts (PC-3) or referral id (PC-2). Original: A pure function for the referral states and transitions in the draft spec (nine states, three provisional), one stored status, a refused transition returns a typed error. No database, no route. Extends CA-3.
  **Acceptance:** a table-driven test covers every listed transition and refuses every other pair; the three provisional states are marked in code and spec.
- [ ] **PC-2 (M) — Referral id on every message; unmatched outcomes.** **Worklist screen landed 2026-11-03:** `/referrals` ("Replies to referrals you sent", in the navigation; count on that page and the patient record), Mark as seen; unit and e2e tests. **Worklist backend landed 2026-11-03:** migration 24 (`referral_acknowledgements`, append-only), `src/referral_worklist.rs`, `GET /api/referrals/worklist` and `…/count`, `POST /api/referrals/{referral_id}/acknowledge`, resource `ReferralWorklist` (18th), tests; **no screen yet**, assumed OQ-PC5. **Screen landed 2026-11-03:** `/admin/referral-queue` (in the navigation, with the open count on admin pages): list, show the note and message, clear by dismissal or hand match, says when the list is cut short (PR-1); unit and e2e tests. **Still not met:** no count on the referrer's own worklist, no owner, no timeouts (PC-3). **Routes landed 2026-11-03:** `POST /api/referral-messages` (moves the referral or queues the message; 200 either way), `GET /api/referral-queue`, `…/count`, `…/{id}`, `POST …/{id}/clear`; resource `ReferralQueue` (integrator sends; clinical administrator reads and clears; OQ-PC4, assumed); audited; OpenAPI; `tests/http_referral_queue.rs`. **Still not met:** no screen, no worklist count for the referrer, no owner model, no timeouts (PC-3), no test that a referral body holds no flag detail. **Store landed 2026-11-03:** migration 23 (`referral_unmatched`, `referral_unmatched_clearances`, append-only), `src/referral_unmatched.rs` (`file`, `list_open`, `count_open`, `get`, `clear`), 4 database-gated tests (a known id moves the referral to `completed`; no id, unknown or mistyped id, an outcome after `cancelled`, a referrer step sent inbound, an unknown event and a missing note each queue with a reason and change nothing; a clearance is once and needs a reason; the triggers). **Still not met:** no route receives an inbound message, no policy row, audit row, screen or worklist count, so the acceptance line ("lands in the queue and is audited") is not yet true; no test yet that a referral body holds no flag detail. **Design and hazard landed 2026-11-02:** hazard **H-044** (open, severity 4, likelihood 3; not accepted) and the four-case design with the clearance queue in `spec/interoperability/closed-loop-referral.md`. **Not met:** no code, table, route, worklist or test: referral storage (CA-3) does not exist, so there is nothing to match an outcome to. **Clinical** (a lost outcome). The referral id is set once by the referrer and carried on every later message and outcome; an outcome whose id matches no referral goes to a queue a person must clear (the shape of the feed-refusal queue), never filed silently. A referral carries the reason and question and links to data; it does not copy a flag's detail.
  **Acceptance:** an outcome with an unknown id lands in the queue and is audited; one with a known id moves the referral to `completed`; a test finds no flag detail in a referral body. Hazard row first.
- [ ] **PC-3 (M) — Timeouts and escalation.** **First slice landed 2026-11-03:** `EPR_REFERRAL_TIMEOUTS` (per priority, no default, checked at start-up), `src/referral_timeouts.rs`; the sender's worklist lists a referral with no response or no outcome for longer than its period (`why`), names the priorities with no period (`untimed`), and the screen shows both; tests. **Still not met:** an appointment date that has passed (`Book` carries no date), reminders or escalation to anyone but the sender, a period per service type, a way to snooze. **Clinical.** On the referrer's worklist: no response after N days, accepted with no outcome after M days, an appointment date passed with no outcome. The periods are configuration with no default for an urgent referral (OQ-PC3). The source defines none of this.
  **Acceptance:** with a fake clock each case appears once the period passes and never before; an urgent referral with no configured period refuses to be sent.
- [ ] **PC-4 (S) — A cancellation is a request.** **Clinical** (a referral believed cancelled while the service still sees the patient). The referrer's cancel puts the referral in `cancel-requested`, shown as "cancellation requested" until the recipient confirms or reports an outcome instead. Hazard row first.
  **Acceptance:** the state table refuses `cancelled` without a confirmation; the UI text for `cancel-requested` never says "cancelled".
- [ ] **PC-5 (S) — Decision: one order-and-report workflow.** Settle whether OR-1/OR-4 (lab and imaging), CA-3 (referral) and EM-2 (medicines) share one `ServiceRequest` plus `Task` plus `basedOn` pattern. Recommendation: yes for the link and the status words, no shared code until two of them are scheduled. **Acceptance:** a note in `spec/` and in each of the three tasks.
- [ ] **PC-6 (M) — Shared care plan part ownership.** **Clinical.** In CA-2, each activity of a care plan has an owning contributor; only the owner changes it, and a write on a stale version is refused (`expected_version`, already the rule everywhere else). **Acceptance:** a second contributor's change to another's activity is refused; a stale write is a 409.
- [ ] **PC-7 (M) — Patient flags that point to a plan.** **Clinical, the most sensitive item here.** Design only: a flag of four kinds (plan pointer, status, risk, need with content), not a `Condition`; the plan stays with its owner; reading a flag is audited and notifies the owner through the outbox; R4's missing `Flag` to `CarePlan` link needs an extension that the source leaves "To confirm". Reuses PA-6 for reasonable adjustments. The national schemes (CP-IS and others) are pack content. **Acceptance:** a design note with a hazard row and the Clinical Safety Officer's questions; no code.
- [ ] **PC-8 (S) — Design note: hospital at home.** An inpatient-class encounter at the patient's home with a step-up or step-down route, daily monitoring with escalation thresholds in the care plan, and the limit "not where face-to-face care is required". Blocked on OQ-PC1; for CA-1 and CA-2. **Acceptance:** the note is in CA-1.
- [ ] **PC-9 (S) — Outcome documents.** Shape CA-1's discharge summary and CA-3's outcome toward HL7 Europe's Hospital Discharge Report, noting the guide's own gaps (emergency and mental-health discharge do not fit; an outpatient letter is unsettled). **Acceptance:** a note in CA-1 and CA-3.


## Research 2026-11-03 — the patient-administration-system repository

Ranked in plan.md §25. Each item was checked against this repository's code; a check that was not made is said so. Nothing here is built.

- [x] **PR-1 (S) — A list that is cut says so.** *(Built 2026-11-03, without the count wording: the screens say the list is cut, not "of N".)* **Clinical** (H-044: an oldest-first queue hides the newest entry). The feed-refusal list, the
  break-glass review list and the referral queue list return the oldest 50 with a `limit` and no flag. Fetch `limit + 1` rows, answer
  `more: true` when there were more, keep `limit`, and have the three screens say "showing 50 of N" using the count route; the feed screen
  already warns, the break-glass review screen does not, and the referral queue has no screen. Add the field, do not rename one.
  **Acceptance:** a test with 51 open entries in each queue sees `more: true` and 50 rows; a test with 50 sees `more: false`; the
  break-glass screen has an e2e test of the message. Hazard row H-044 updated in the same commit.
- [x] **PR-2 (S) — A control names its test.** *(First slice 2026-11-04: the `path::test_name` form is checked and `--report` lists the rest. **Second slice 2026-11-25:** every hazard that is not `open` names its tests, 34 of 69 name at least one, and the check fails when one that is not open names none. 35 open hazards name none, which `--report` lists. **Third slice 2026-11-25:** `--touched` lists the hazards whose evidence a change touches, in the summary of the pull request's sign-off job; not yet run on a pull request.)* In `governance/clinical-safety/hazard-log.csv`, a control may name `file::test_name`;
  `scripts/check-hazard-log.py` fails when the file or the function does not exist. First as a report listing every hazard with no named
  test, then as a failure for hazards marked mitigated. A change to a file a hazard names lists that hazard in the pull request (a hint for
  the Clinical Safety Officer, not a decision). **Acceptance:** renaming a named test fails the check; the report lists the rest.
- [x] **PR-3 (S) — Stored words checked against the database.** *(First slice 2026-11-04. **Done 2026-11-25:** `tests/stored_words.rs` reads every list the database enforces, 33 of them, and each is compared with the code's words, or listed with the reason it is not: five, axa's own tables, a number, and a table nothing writes. A list nobody listed fails, and an enum spelled out there stops compiling when a variant is added.)* A database-gated test reads each `CHECK (… IN (…))` list from the catalogue
  and compares it with the code's list: referral states, queue kinds and clearances, and the existing allergy, observation and amendment
  states. **Acceptance:** adding a word to `State` without the migration fails the test, and the reverse.
- [x] **PR-4 (S) — One replica runs a background job.** *(Built 2026-11-04; checked first, see CHANGELOG.)* First **check** whether two replicas running `audit_retention::run_loop` at once make
  or archive a partition twice or fail harmlessly (not checked). Then, if it matters, take a transaction-scoped advisory lock per job
  name. **Acceptance:** a test runs the job body twice at once and sees one effect and no error.
- [x] **PR-5 (M) — A controllable clock.** *(Slices 2026-11-04: `Clock`, `SystemClock`, `FixedClock` and idempotency expiry; then the referral timeouts. **Done 2026-11-25:** break-glass expiry and review-overdue take a time in tests and the database's own in the service, so that replicas agree.)* `Clock` and `FixedClock` in the service, used by idempotency expiry, break-glass expiry and
  referral timeouts. **Do with PC-3.** **Acceptance:** the idempotency 24-hour expiry is tested by moving the clock, not a row.
- [ ] **PR-6 (M) — `ETag` and `If-Match` on REST.** OQ-PR1 decided 2026-12-09: yes. Additive: a REST `GET` of a versioned record sends its version
  as `ETag`; a write may send `If-Match` and a mismatch is the same 409 as a stale `expected_version`. **Acceptance:** the decision in
  `spec/16-open-questions.md`; if yes, a test per versioned route.
- [x] **PR-7 (S each) — Four governance documents.** *(Built 2026-11-04 as drafts, each saying what it has not checked.)* `governance/data-flow.md` (who sends what to whom, from the routes and the feed),
  `governance/mfa-plan.md` (what Keycloak enforces and what is left to the deployment), `governance/production-readiness.md` (a checklist
  that ticks only with evidence) and `governance/national-assumptions.md` (a pass over code and spec for rules that belong to one country,
  against the equity rule in `spec/02-scope.md`). Documents only; none is a claim that anything is done. **Acceptance:** each exists, is
  linked from `spec/index.md`, and says plainly what it has not checked.
- [x] **PR-8 (S) — Not adopted: a weekly mutation run and the PAS-scope features.** Recorded so the question is not asked again.
- [x] **PR-9 (S, clinical) — The path to production.** *(Built 2026-11-13, H-056.)* The maintainer asked for wording about readiness for production to point to one page that says what production means and gives an honest list. `/<locale>/path-to-production` shows each line of `governance/production-readiness.md` (now titled "Path to production") with a disabled Lily slider at a 0 to 100 estimate, the estimate as text and why; the checklist gains the Estimate column; the "Not for clinical use" warning on every page is unchanged and links to the page. **Not done:** no person has checked an estimate (they are an AI coding assistant's judgement on 2026-11-13); nothing updates them when the code changes; the other "NOT FOR CLINICAL USE" notices in documents keep their words and do not link here. **Acceptance:** a unit test fails when the page and the checklist differ; a browser test finds one slider per line with axe clean.

## Research 2026-11-04 — local CI/CD

Ranked in plan.md §26. Nothing here is built; no tool was installed or run. Each item names what it was checked against.

- [x] **LC-1 (S) — Measure the baseline.** *(Built 2026-11-04: `scripts/ci-baseline.py`; the table is in `spec/local-ci.md`. Failure causes inferred from step names, logs not read; queue time not measured.)* From `gh run list` and `gh run view`, a table for the last 30 days: job minutes and wall time per job, the share of runs cancelled by a newer push, and each failure sorted as ours or the platform's. **Acceptance:** the table is in `spec/local-ci.md`, with the method, before any other LC item changes a workflow.
- [x] **LC-2 (S) — One command for the gates.** *(Built 2026-11-05: `scripts/ci-local.sh`. A broken unit test exits 1 and shows FAIL; `--full` passed all 22 gates on the author's Mac. The gate list is not all of CI: `spec/local-ci.md` says which jobs stay on GitHub.)* `scripts/ci-local.sh --fast` (fmt, clippy, database-free tests, UI lint and check) and `--full` (adds the database tests, UI browser tests, docs generators, the FHIR validator, the container build). Prints a table of gate, result and seconds; exits non-zero on any failure; never skips a gate silently. **Acceptance:** `--full` on a clean tree matches a green CI run's gate list, and a deliberately broken test turns it red.
- [x] **LC-3 (M) — One definition per gate.** **Done 2026-11-15:** 30 gate scripts in `scripts/gates/`, each called by `ci.yml` and `ci-local.sh`; `scripts/check-gates.py` fails on an inline `run:` gate; three steps listed with reasons (setup, and two CI-only compose checks). Move each inline `run:` block of `ci.yml` into `scripts/gates/<name>.sh`, called by both the workflow and `ci-local.sh`. Gate by gate; CodeQL, cargo-deny and gitleaks stay GitHub-only and are listed as such. **Acceptance:** a check fails when `ci.yml` has a `run:` gate that no script holds.
- [x] **LC-4 (S) — A scratch database per local run.** *(Built 2026-11-13: `scripts/scratch-db.sh`, used by `ci-local.sh --full`, tested by `scripts/test_scratch_db.sh` here and in CI's `api-db` job. Not done: a run killed with `kill -9` leaves its database; logs, `target/`, the Playwright port and the image tags are still shared; see `spec/local-ci.md`.)* `ci-local.sh` creates a database for the run, runs the migrations, points `DATABASE_URL` at it and drops it after. **Acceptance:** two runs at once do not disturb each other, and a leftover row in the shared test database cannot fail a run.
- [x] **LC-5 (S) — A pre-push hook.** **Done 2026-11-14:** built as asked, with `EPR_CI_ONLY` in `ci-local.sh` and `scripts/test_pre_push.sh`; a badly formatted Rust file stopped the push; 107 s warm with every project, measured and written in `spec/local-ci.md`. `.githooks/pre-push` runs `--fast` for the projects whose files changed since the remote branch; `scripts/install-hooks.sh` installs it. **Acceptance:** a badly formatted Rust file is stopped before the push; `--no-verify` skips it; the tier takes under a few minutes (measured, written down).
- [x] **LC-6 (S) — A signed local gate record.** **Done 2026-11-15:** `scripts/gate-record.sh`, written by `--full` and checked by `--verify <commit>`; on `d520ab6` 28 gates passed and the record verified; not safety evidence (OQ-LC3 unanswered). See `spec/local-ci.md`. After `--full` on a **clean** tree, write `target/ci-local/<sha>.json` (commit, tool versions, host arch, gates, results, seconds) and sign it with the author's ssh key. A dirty tree refuses to write one. **Acceptance:** `--verify <sha>` checks the signature; the record says "self-attested, not a hosted build" in its own text. **Clinical safety note:** not evidence for the hazard log until OQ-LC3 is answered.
- [x] **LC-7 (S) — Trim what GitHub runs.** **Done 2026-11-15:** path filters by `scripts/ci-changes.sh` against the last green commit, with a census test; a nightly run does everything. Not done as written: the container build and CodeQL still run on every push that needs them, because every commit here lands on `main` directly. A documents-only push took 0.6 job-minutes and was green with `ci-ok`; about 6.8 job-minutes a push saved on average (16% of LC-1's median). See `spec/local-ci.md`. Path filters so a documentation-only commit skips the Rust, UI and container jobs; the container build and CodeQL on `main` and a nightly schedule rather than every push. Keep `ci-ok` and the clean-room jobs. **Acceptance:** a docs-only push is green with the heavy jobs skipped; `ci-ok` is still the single required check; the minutes saved are measured against LC-1.
- [x] **LC-8 (S) — Speed spike.** **Done 2026-11-15:** cargo-nextest adopted (CI's API job, and `ci-local.sh` when installed), about 25 s faster warm in CI on the same 553 tests; mold not adopted (no faster); sccache not tried (CI already caches dependencies). The API image (679 s) is what is left: LC-14. Tables in `spec/local-ci.md`. `cargo build --timings`, then `cargo nextest`, `sccache` and a faster linker, one at a time, on the service and the matcher, here and in CI. **Acceptance:** a table of seconds before and after; each tool adopted only if it measured faster on this repository and passes the same tests.
- [x] **LC-18 (S, done 2026-12-03) — Locale directories and sitemaps.** The directory segments under `locales/<locale>/` translated in each language and script (the 49 non-English locales; the three English ones keep their own), `locales/sitemap.xml` as an index of the locales, hreflang alternates in each locale's sitemap, built by `scripts/generate-locale-sitemaps.py` and checked by the gate `docs-locale-sitemaps`; `spec/locale/index.md`. **Acceptance:** `--check` fails on a stale sitemap, a missing or unequal `.locale-peer-id` and an English segment in a non-English locale. **Not done:** speaker review of any word; the github.io site's checks (spec/locale/index.md).
- [ ] **LC-19 (S) — Decide whether `ci-local.sh --fast` runs the browser tests.** It does not, and `main` was red from 2026-12-02 to 2026-12-03 on 16 browser tests nobody saw; adding them slows the pre-push hook by a minute or two. The maintainer decides. **Acceptance:** the gate added, or the reason it is not written in `spec/local-ci.md`, with how CI is looked at after a push. **Not started.**
- [ ] **LC-14 (M) — The API image without a cold release build on every push.** It takes 679 s of a code push's ~10 min (LC-8). Options: a dependency layer (cargo-chef or a stub `main`) cached in a registry, or the binary built on the runner with `rust-cache` and copied into the image. **Acceptance:** the image's binary is still built from the commit in a pinned toolchain, `release.yml` unchanged or its change explained, and the CI job's time measured before and after.
- [x] **LC-16 (M) — A domain crate.** **Done 2026-11-17 (the maintainer asked for it):** `electronic-patient-record-service-with-rust/electronic-patient-record-domain`, a workspace member with 26 modules of rules (policy, role views, consent, permission, privacy, proxy, referral, pathways, suspicion, the PAS mapping, observations, results, adjustments, amendments, death, dates, assessments, the watch list, hazard rules, link tokens, clock, site, ids, page, packs, gate) and no database, web or runtime dependency; the service re-exports each under its old path; `valid_birth_date` and the referral `Priority` moved into it; shared dependency versions in `[workspace.dependencies]`; the gates, the image, the census tests (which now walk both crates) and the docs follow. **Not done:** `interop`, `audit`, `metrics` and the store-side halves stay in the service; no check that the domain crate never gains a database or web dependency beyond `AGENTS.md`'s rule; not published.
- [ ] **LC-15 (M) — One integration test program.** **Partly done 2026-11-17:** `tests/main.rs` holds 40 of the 79 files as modules (the files stay where they are, so every path to them holds), with `autotests = false` and the other 39 as `[[test]]` entries: the 30 that set the auth settings in the process environment, those with process-wide state (metrics, lockout, rate limit, the MLLP feed, the outbox), those with helper submodules, and those a script or document runs by name. `tests/test_targets.rs` fails when a file is in neither list. 84 test programs became 45; the same tests run (587 passed and 194 database tests left out without a database, one more than before: the census). **Not done:** the 39 (the auth tests need an injectable configuration, not the environment, to share a process); the rebuild after an edit was not measured again. Each of the service's ~80 files in `tests/` is its own program, rebuilt and linked against the library after every edit: about 44 s each, most of an edit's 240 s and 3,560 CPU-seconds (measured 2026-11-17, `spec/local-ci.md`). Fold them into `tests/integration/main.rs` with one module per file, as the Cargo book and matklad's "Delete Cargo Integration Tests" advise. **Acceptance:** the same tests pass (same count, same ignored database tests), the census tests that read `tests/` still find every file, the rebuild after a one-file edit is measured before and after on the same machine.
- [ ] **LC-9 (S) — `act` spike.** Run the matcher, docs and hazard-log jobs with `act` against the Podman socket; try the `api-db` job with its `services: postgres`. **Acceptance:** what ran, what failed and why, written in `spec/local-ci.md`; adopt only if the database job runs.
- [ ] **LC-10 (M, after OQ-LC2) — Forgejo spike.** Forgejo and a Forgejo Runner under rootless Podman, a push mirror to or from GitHub, `ci.yml` ported to `.forgejo/workflows` for three jobs. **Acceptance:** a comparison of time, differences met and what the runner can reach on the host; a recommendation to adopt or drop.
- [ ] **LC-11 (S) — If GitHub is down.** Document how to build and publish a release by hand (what `release.yml` does, step by step), add a second remote of the source, and say who may do it. **Acceptance:** a runbook in `operations/`, and a dry run of the build steps recorded. **Part done 2026-12-11:** [`operations/release/by-hand.md`](operations/release/by-hand.md) follows `release.yml` job by job, says who may do it (the maintainer only), where the source is (GitLab, CodeFloe; Codeberg is behind, HO-10) and that a hand-made image has no provenance attestation. Dry run recorded on the page: versions, notes, tags, `require-ci-ok`, `cargo deny` and two of three SBOMs ran. **Still open:** the conformance report, the two-platform image build, `smoke-image.sh`, the publish by digest and the tags have not been run by hand (the machine was at load 150 and has no `skopeo`); no second registry is chosen for when `ghcr.io` is down; the tag `v0.2.0` is not signed (CQ-69).
- [x] **LC-12 (S) — A preflight.** **Done 2026-11-15:** `scripts/preflight.sh`, run by `ci-local.sh --full` (exit 3); also checks the VM's memory and disk, which failed runs on 2026-11-13 and 2026-11-14; each condition broken on purpose in `scripts/test_preflight.sh`. See `spec/local-ci.md`. Before a local run: the Podman VM clock against the host's (AGENTS.md), Postgres and Redis ports, `PW_PORT` free, the validator jar present. **Acceptance:** each condition, when broken on purpose, stops the run with a message that names the fix.
- [ ] **LC-13 (S) — Not adopted: a self-hosted GitHub runner on the public repository.** Recorded so the question is not asked again: GitHub says such runners "should almost never be used for public repositories"; a runner still needs GitHub to dispatch jobs (the 19 to 20 July 2026 incident); the postponed per-minute fee has no new date. Reopen if the repository becomes private. **Acceptance:** the paragraph is in `spec/local-ci.md`.
- [x] **LC-17 (S, done 2026-12-02) — A scan for private identifiers, before each commit.** A public repository holds no private identifiers (spec/local-ci.md, "A scan for private identifiers"). `scripts/check-private-identifiers.sh`, `governance/private-identifiers.txt` and an allow list with reasons; run by the pre-commit hook on the staged diff, by `ci-local.sh --fast` as `docs-private-identifiers`, and by a CI job that `ci-ok` needs. **Acceptance:** a test file seeded with a listed pattern fails the staged scan, the gate and the CI job; a line in the allow list with no reason fails; the tree passes or each finding is fixed or listed. **Done:** all of it except history and names nobody listed (see spec/local-ci.md).

## Research 2026-11-04 — mobile, care settings, specialty views, pathway design, private analysis

Ranked in plan.md §27. Nothing here is built. Specs: `spec/mobile-viewability.md`, `spec/care-settings.md`, `spec/pathway-design.md`, `spec/privacy-analytics.md`.

- [x] **XP-1 (S) — Mobile audit.** Add Playwright projects for a phone and a small iPhone; run `axe` and a no-horizontal-scroll check at 320 CSS px on the banner, patient list, record page and referral screens; write down what breaks. **Acceptance:** a list of failing screens with the reason; the new projects are not made required until XP-2 passes. **Done 2026-11-25:** [what breaks](spec/mobile-viewability.md); the worst is the banner, which takes most of a phone's screen (H-070).
- [ ] **XP-2 (M) — Reflow the core screens.** Banner, patient list (tables become stacked rows), record page, referral and worklist screens. **Acceptance:** the XP-1 checks pass at 320 px; the banner shows name, date of birth and identifier whole; targets meet WCAG 2.5.8. **Landed 2026-11-25 in part:** tables are cards, the message wraps, links have their 24 px, and every place where a test runs axe is also checked at 320 px, in CI. **Left:** selects are 23 px in WebKit; the two phone projects are not in CI; a real phone.
- [x] **XP-3 (S, clinical) — Small-screen safety.** A hazard row (identity or allergy hidden on a small screen) and a written rule for what the banner and allergies show at 320 px. **Acceptance:** the row exists, status open; a test fails when the banner truncates identity at 320 px. **Done 2026-11-25, unreviewed:** H-070 (open), [the rule](spec/mobile-viewability.md), and a test at three small sizes with an ordinary and a crowded record; a strip stays in place of the banner. OQ-XP2.
- [ ] **XP-4 (S) — Poor signal design note.** Downtime snapshot read and queued writes with idempotency keys; settle OQ-5 and OQ-MV1 or record why not. **Acceptance:** a note in `spec/mobile-viewability.md`.
- [x] **XP-5 (S) — Acute-only assumptions.** Read the spec and the code for a bed, an admission, discharge as the end of care, or a building assumed; list each with where. **Acceptance:** the list in `spec/care-settings.md`, no code changed. **Done 2026-11-25:** [section 5](spec/care-settings.md); ten places in the code and five pages. The one that can say something untrue about a patient is `no-show` (XP-15).
- [ ] **XP-6 (M, after CA-1, CA-2, OQ-ST1) — Setting profiles.** Acute, community and mental health choose the work-unit view (bed board or caseload), default screens and forms on one record. **Acceptance:** a test shows one patient seen through two profiles with the same data; no profile hides the banner, allergies or alerts.
- [ ] **XP-7 (S) — Legal status as a pack.** What a mental-health legal-status record needs (status, authority, dates, restrictions, who is told), with no country's law in the core. **Acceptance:** a design note and OQ-ST2 answered or carried.
- [ ] **XP-8 (S, post-1.0) — Homomorphic-encryption spike.** On synthetic data only, with OpenFHE or Microsoft SEAL: an encrypted count and mean across two simulated sites; measure time and size against plaintext and against differential privacy. **Acceptance:** a table and a recommendation to adopt or drop; no real data.
- [ ] **XP-9 (S) — Secondary-use export design.** Purpose of use, minimum cell size, key custody, and the data protection officer's question (OQ-HE1). **Acceptance:** a note in `spec/privacy-analytics.md`.
- [ ] **XP-10 (S) — Specialty-pack design.** What a pack holds (value sets, widgets, forms, registry mapping, thresholds with review status, pathway templates); the rule that a view adds and never hides. **Acceptance:** the section in `spec/care-settings.md` agreed, OQ-SP1 answered or carried.
- [ ] **XP-11 (M, with a renal clinician) — Renal view.** On synthetic data: dated kidney-function trend, dialysis session records with several values per session, a registry mapping. **Acceptance:** a renal clinician names what the summary leads with and signs the pack's review status; without one this item does not start.
- [ ] **XP-12 (M, after CA-2, OQ-CP3) — Pathway template model.** Versioned, immutable templates as `PlanDefinition`; applying one makes a patient's `CarePlan`; moving a patient to a newer version is explicit and audited. **Acceptance:** a test publishes version 2 and leaves a patient on version 1 until migrated.
- [ ] **XP-13 (L, after XP-12, OQ-PD1) — Clinician pathway editor.** A constrained visual editor in clinical language; draft, review (a different named reviewer), publish; a simulation on synthetic patients that finds an unowned step or a loop with no timer. **Acceptance:** a clinician builds and publishes a three-step pathway without help in a usability session; a template with an unowned step cannot be published.
- [ ] **XP-14 (S) — Pathway analytics.** Time in each step, open loops and skipped steps from data that exists (referrals first). **Acceptance:** a report on synthetic data; output rules (minimum cell size) applied.
- [ ] **XP-15 (S, clinical, needs a decision) — A missed appointment says why.** Today a referral's `no-show` is "Missed the appointment" with no reason, so a person who was not escorted, not brought or not told is recorded as having missed it (CF-2 point 3; XP-5). **Decided 2026-11-25 (OQ-XP1):** many reasons, a list for each tenant that may be long; one is required and may be "Unknown". **Acceptance:** "not brought" and "did not come" are apart in the store, the screen, the ten locales and the task event; an old `no-show` reads as reason not recorded, never as the patient's choice; a hazard row. **Landed 2026-11-25, unreviewed** (H-071, open): required, `unknown` always offered, the built-in list or a deployment's own (`EPR_MISSED_REASONS_FILE`, up to 500); the screen; a message gives `unknown`; seen by the care team and the patient, and not by a proxy or in an emergency with no relationship. **Left:** the reason in the task event (it is sensitive, so not without a decision), the built-in words in the other locales, a review of the list.
- [ ] **XP-16 (M, clinical) — A place many people share is not evidence about one person.** After OQ-AG8. A site keeps a list of postcodes and telephone numbers of places (a prison, a barracks, a hostel, a care home); the matcher counts them for nothing and says so in the field's note. Measured 2026-11-25. **Acceptance:** `tests/shared_place.rs` shows the same decision with and without a listed place; a telephone or postcode not on the list counts as before; nothing is guessed from how many share it. **Not started**: a rule of a published crate.
- [ ] **XP-17 (L, clinical, after OQ-TZ1 to OQ-TZ3) — More than one time zone (NFR-13).** Zones for places, people and work, as in [time zones](spec/time-zones.md). **Acceptance:** tests with an organisation in two zones, and a clinician and a patient in different ones: each typed time is the intended instant and says its zone; each calendar rule uses the decided zone, across a date line and a clock change.
- [x] **XP-18 (S, clinical) — One zone for typed times.** Vital signs read a typed time in the site's zone; asking now, decision ability, refusal withdrawal and point of suspicion read it in the browser's. **Acceptance:** every form says which zone it reads, and a browser test with the two zones different shows the instant sent. **Landed 2026-12-05:** all read the site's zone and name it, as vital signs did; browser tests with the device in Auckland and the site in New York. What a reader in another zone should type is OQ-TZ2 (XP-17).

## Research 2026-11-04 — comparisons with other EPRs

Ranked in plan.md §28. Nothing here is built. Specs: `spec/<vendor>/index.md`, twelve pages.

- [ ] **VC-1 (S, clinical) — Close every sent item.** Extend the closed-loop referral model to discharge and transfer messages, so a non-delivery becomes a visible queue item (Dedalus, EMIS). **Acceptance:** a design in `spec/interoperability/closed-loop-referral.md`.
- [ ] **VC-2 (S, clinical) — No silent destination.** A property test: an order or referral to a service with no owner appears in a queue a named role reads (Oracle Cerner). **Acceptance:** the test exists, with the first order or referral route that can reach one.
- [ ] **VC-3 (S) — A checkable capability statement.** Generate the FHIR conformance page and a table of who may read what from the code (Epic, Altera, Dedalus, System C). **Acceptance:** a generated page, checked for freshness in the docs job.
- [ ] **VC-4 (S, clinical) — Degraded mode.** What a clinician sees when the service is slow or unreachable, with the questions the OIG raised about outages. **Acceptance:** a section in `spec/07`, tied to OQ-5.
- [ ] **VC-5 (S) — A go-live note.** A staged plan, a known-defects list shared before go-live, migration reconciliation, emergency-department peak load as a requirement, and a planned slow start. **Acceptance:** a note in `spec/15-roadmap.md` and an NFR entry.
- [ ] **VC-6 (S, clinical) — A preference holds on every path.** A test that a changed preference is honoured by the FHIR facade, HL7 and exports (the 2018 SystmOne opt-out error). **Acceptance:** a census-style test naming each outbound route.
- [ ] **VC-7 (S) — A budget for generated work.** Each automatic worklist item names its reader and owner (the in-basket pattern). **Acceptance:** a rule in `spec/pathway-design.md`.
- [ ] **VC-8 (M) — Sharing in two directions.** Offer and accept per organisation, each with a recorded basis, on top of consent and care relationships (TPP). **Acceptance:** a design note in `spec/access-control/`.
- [ ] **VC-9 (S) — Field conditions in the mobile spec.** Wi-Fi blackspots, out-of-hours support, nurse-on-phone tasks first and a sync target as acceptance criteria. **Acceptance:** added to `spec/mobile-viewability.md`.
- [ ] **VC-10 (S, clinical) — Machine-written text.** A distinct provenance state with human sign-off, and each sentence linked to its source, before any ambient or summary feature. **Acceptance:** a rule in `spec/05`, with a hazard before any build.
- [ ] **VC-11 (S) — The smallest deployment.** One-node profile with costs, and a public sandbox on synthetic patients. **Acceptance:** a note in `spec/02-scope.md`.
- [ ] **VC-12 (S, clinical) — Discharge from a team is not the end.** A rule that closing one team's work does not close the pathway, and an "open to another team" signal in the banner (Access Rio). **Acceptance:** added to `spec/pathway-design.md`.

## Research 2026-11-04 — safety measures, maternity, manual steps, data, productivity, training

Ranked in plan.md §29. Nothing here is built. Specs: `spec/clinical-safety/measurement.md`, `spec/maternity/`, `spec/manual-steps/`, `spec/data-exchange/`, `spec/data-quality/`, `spec/productivity-measurement/`, `spec/training/`, `spec/training-overlay/`.

- [x] **SM-1 (S) — A measure per hazard.** **Done 2026-11-25, without the column:** the registry names the hazards, so that they are in one place. `--report` lists 30 hazards with no measure. Asked for: add a `measure` column to the hazard log and a report of hazards without one. **Acceptance:** `scripts/check-hazard-log.py --report` lists them; no hazard status changes.
- [x] **SM-2 (S) — A measures registry.** **Done 2026-11-25:** [measures](spec/clinical-safety/measures.md), 17, none computed whole and none reviewed. One entry per measure: definition, numerator, denominator, owner, review cadence, the hazards it serves. **Acceptance:** a page under `spec/clinical-safety/`.
- [ ] **SM-3 (M, clinical) — Identity measures.** Queue age, merge and unmerge rate, duplicates, computed from what exists. **Acceptance:** a report on synthetic data, "no data" shown as such.
- [ ] **SM-4 (M, clinical) — An unsafe case pack.** Fixed wrong-patient, allergy and lost-referral scenarios run in CI and at each deployment, with a stored score. **Acceptance:** the pack runs in CI.
- [ ] **SM-5 (S) — A planted failure per measure.** Break the control and show that the measure moves. **Acceptance:** one test per computed measure.
- [ ] **MT-1 (S, decision) — Build or integrate maternity.** Settle OQ-MT1. **Acceptance:** a recorded decision, with a clinician.
- [ ] **MT-2 (S, clinical) — The birth event.** A birth creates a new baby `Patient` and a mother-baby relationship that matcher and merge refuse to treat as identity; a temporary identifier with a reason; a separate proxy and consent set. **Acceptance:** a design in `spec/maternity/index.md`.
- [ ] **MT-3 (S, clinical) — Birth census.** No two records from one birth event can merge; twins are never auto-linked. **Acceptance:** a test, with the first birth route.
- [ ] **MT-4 (M, with a midwife) — A maternity pathway template.** For `spec/pathway-design.md`; clinical content as proposals. **Acceptance:** a midwife and an obstetrician have reviewed it, and the review is recorded.
- [ ] **DX-1 (S) — The import run.** Id, source system, checksum, mapping version, operator, counts in, out and refused, status; every imported version points to its run. **Acceptance:** a design in `spec/data-exchange/index.md`.
- [ ] **DX-2 (M, clinical) — Dry run and reconciliation.** Match and map, write nothing, keep the report. **Acceptance:** a synthetic import whose report accounts for every row.
- [ ] **DX-3 (M) — `$export`.** System and patient level, asynchronous NDJSON, Provenance included; declared in `metadata` only once a validator passes. **Acceptance:** the validator run is recorded.
- [ ] **DX-4 (S) — A rule catalogue.** One row per rule: id, field, Kahn category, entry or batch, severity, owner, test. **Acceptance:** a catalogue in `spec/data-quality/`.
- [ ] **DX-5 (M) — A data dictionary with a census.** Generated from the schema, extended by hand; a new clinical field with no dictionary row or rule fails. **Acceptance:** the census test.
- [ ] **DX-6 (M, clinical) — A duplicate sweep.** The matcher at batch scale, pairs above a threshold listed for a steward, reversed merges counted. **Acceptance:** a report on synthetic data.
- [ ] **DX-7 (S) — A data-quality issue register.** Append-only, with severity, owner, status, hazard link and resolution. **Acceptance:** a design note.
- [ ] **DX-8 (S, clinical) — How a value got here.** `reported_by`, `transcribed_from` and `occurred_at` on every clinical version, `null` with a reason, never defaulted; decide before more clinical tables exist. **Acceptance:** a rule in `spec/05`.
- [ ] **DX-9 (M, clinical) — Back-keying.** A downtime screen that asks for the event time first and will not default it to now. **Acceptance:** a test that it refuses.
- [ ] **DX-10 (M, clinical) — A downtime extract.** A read-only, printable ward or clinic extract on a schedule. **Acceptance:** a hazard row and a drill record.
- [ ] **PM-1 (S) — A measurement protocol.** Definitions pinned from Sinsky et al., normalised per 8 scheduled hours. **Acceptance:** a page in `spec/productivity-measurement/`; OQ-PM1 answered.
- [ ] **PM-2 (M) — Team-level time measures.** From the audit stream, with a minimum cell size and a plain statement of what they cannot show. **Acceptance:** a report on synthetic data; no staff-level output.
- [ ] **PM-3 (M) — Timed critical tasks.** Scripts on synthetic patients each release, shared with training. **Acceptance:** a series across two releases.
- [ ] **PM-4 (S) — A roll-out record.** Order of phases, hold points, go or no-go answers, decision-maker. **Acceptance:** a template in the clinical safety file.
- [ ] **PM-5 (M) — Paired measures.** A dashboard that cannot show a speed measure without its paired safety measure. **Acceptance:** a test of that refusal.
- [ ] **TO-1 (S, clinical) — Training mode cannot be mistaken.** `EPR_ENVIRONMENT` with no default, synthetic marks, a persistent banner, a separate realm, nothing sent outward. **Acceptance:** tests that the service refuses to start without the setting and that training mode reaches no outbound path; a hazard row.
- [ ] **TO-2 (S) — Synthetic training data.** Seed and reset, documented generator, no real person's data. **Acceptance:** a reset command.
- [ ] **TO-3 (M, clinical) — The overlay and one scenario.** Scenario format, the overlay component, "register a patient"; it never covers the banner, an allergy or an alert. **Acceptance:** a test that those stay visible with the overlay open.
- [ ] **TO-4 (S) — Checks and progress.** Each step checked, progress recorded. **Acceptance:** a scenario that fails on a wrong step.
- [ ] **TO-5 (M, with a trainer) — More scenarios.** **Acceptance:** a trainer's review is recorded.
- [ ] **TO-6 (M) — Just-in-time help.** Later, in production, with the same text as the documentation. **Acceptance:** one source for both.
- [ ] **TO-7 (S) — A role-to-task matrix.** One per setting, from which lessons are listed. **Acceptance:** a matrix in `spec/training/`.
- [ ] **TO-8 (S, clinical) — A downtime drill pack.** With the downtime extract and paper forms. **Acceptance:** one recorded drill.
- [ ] **TO-9 (S) — Release notes for trainers.** What changed, per role, so material does not go stale. **Acceptance:** added to the release checklist.

## Research 2026-11-04 — system quality attributes

Ranked in plan.md §30. Nothing here is built. Pages: `docs/<attribute>/index.md`.

- [x] **QA-1 (S) — Requirement-to-test trace.** A table generated from FR ids, extending `scripts/generate-status.sh`. **Acceptance:** generated and checked in the docs job; untraced rows shown. **Done 2026-11-25:** [the trace](spec/requirements-trace.md), by a script of its own in the docs-status gate; 27 of 55 requirements name a test.
- [ ] **QA-2 (S) — Mutation runs on the safety code.** **In part 2026-11-25:** policy, consent, masking and labelling: 321 mutants, 14 missed, all 14 since caught ([results](docs/maintainability/mutation-testing.md)). **The audit half 2026-11-25:** `authz.rs` and `audit.rs`: 186 mutants, 20 missed, tests for 19, 5 confirmed caught before a reboot stopped the second run. **Left:** confirm the rest; per release after that. Consent, policy and audit refusal, by hand, per release, survivors recorded (extends CQ-30; the weekly run stays declined, PR-8). **Acceptance:** a first recorded run.
- [ ] **QA-3 (S) — Scheduled audit verification.** Run `GET /api/audit/verify` daily, alert on 409 or 424, record the result. **Acceptance:** a runbook and a planted failure.
- [ ] **QA-4 (S) — Draft retention periods.** Per class from England's health Records Management Code, labelled unreviewed, as a starting point for a controller; no period is set today. **Acceptance:** draft figures in `governance/retention-schedule.md`, each marked unreviewed.
- [x] **QA-5 (S) — No identifiers in logs.** A test that no identifier appears in `tracing` output on the main routes. **Acceptance:** the test. **Done 2026-11-25:** `tests/http_log_privacy.rs`, every level, 21 requests, the record's own id looked for too; found nothing. Not the failure paths, background tasks or a proxy's access log.
- [ ] **QA-6 (S) — A low-resource profile.** One core, 2 GiB, 3G latency as a named test target, from the equity rule. **Acceptance:** a measured run recorded in `BENCHMARKS.md`.
- [x] **QA-7 (S) — OpenAPI breaking-change check.** Add it to the OS-7 freshness gate. **Acceptance:** a planted break fails. **Done 2026-11-25:** `tests/openapi_breaks.rs`; `EPR_BLESS=1` refuses a break, `EPR_BLESS=break` accepts one that is meant.
- [x] **QA-8 (S) — Build on the minimum Rust version.** **Done 2026-11-17:** `scripts/gates/rust-msrv.sh` runs `cargo +<rust-version> check --locked --all-targets` for each crate, reading the version from its `Cargo.toml` and installing the toolchain when missing; CI's `msrv` job and `ci-local.sh --full`. Passes here on 1.97 (matcher) and 1.98 (service); the service on 1.97 is refused (axa 0.17 needs 1.98). **Not done:** a check, not tests, on the old toolchains; clippy and fmt stay on the pin. **Acceptance:** a CI job on 1.98 for the service (axa 0.17 needs it) and 1.97 for the matcher.
- [ ] **QA-9 (M) — ASVS table with evidence.** Level chosen with a reason; each row linked to evidence, no compliance claimed. **Acceptance:** a table under `docs/security/`.
- [x] **QA-10 (S) — A threat model per data flow.** STRIDE, one short entry per row in `governance/data-flow.md`. **Acceptance:** the entries exist. **Done 2026-11-21:** twelve rows (five in, six out, one at rest); a reading of the design, not a test.
- [ ] **QA-11 (S, decision) — The audit chain's witness.** Decide whether to publish the chain head externally, and whether a keyed MAC is enough. **Acceptance:** a recorded decision.
- [ ] **QA-12 (S, decision) — Tenancy before more tables.** Is one deployment one tenant for 1.0? Retrofitting `tenant_id` on append-only tables is costly (SE-5). **Acceptance:** a recorded decision.

## Research 2026-11-04 — roles, protected information, care homes, virtual wards

Ranked in plan.md §31. Nothing here is built. Specs: `spec/access-control/roles-and-assignments.md`, `spec/access-control/protected-information.md`, `spec/care-homes/`, `spec/virtual-ward/`, `spec/step-down-facility/`.

- [x] **PI-1 (S, clinical, before SE-4) — Fix the `ETH` label.** **Landed 2026-11-04:** the maintainer decided there is no ethnicity label (OQ-PI1). `Label::SubstanceAbuse` carries `ETH` with the same roles as `SUD`; tests pin each code to its HL7 meaning and hold the two substance labels together. H-045 is `controlled-unreviewed`; only the Clinical Safety Officer may go further.
- [ ] **PI-2 (S, clinical) — Extend the labels.** A value set pinned to one HL7 release, with who sees each as local policy. **Acceptance:** a design in `spec/access-control/`; clinical review recorded.
- [ ] **PI-3 (M, clinical) — Sensitive by default.** A coded list in a pack, plus a steward's lift process: who may add, who may lift, a reason, a reviewer who is not the subject. **Acceptance:** a design; absent evidence never counts as not sensitive.
- [ ] **PI-4 (M, clinical, after legal and lived-experience review) — Protected identity.** Suppress former names in search, banner, letters and exports; history readable only by a named role, with a reason, and audited. **Acceptance:** reviews recorded before any code.
- [ ] **PI-5 (M, clinical, after PI-4) — A deliberate break in the matcher.** A "do not link" pair that the matcher honours and does not reveal, and a patient-approved way to carry safety facts across. **Acceptance:** a spec change to the matcher; tests.
- [ ] **PI-6 (M, clinical) — Alias and no-information patients.** True identity kept; a display name; silence in the directory; the banner always says it is an alias. **Acceptance:** a design and a hazard row.
- [x] **PI-7 (S, clinical) — A route census.** Every output route must state its label behaviour, or a test fails. **Acceptance:** the census, with the routes that exist now. **Landed 2026-11-05:** `tests/label_census.rs`. It states the gap: no route applies a label, because no record carries one and nothing acts on `Mask`.
- [ ] **PI-8 (M, clinical) — Hidden information and proxy limits.** A class whose existence is not shown; dated proxies with hidden-from lists; a parent's access narrowing as a child grows; a coercion flag. **Acceptance:** a design shared with [maternity](spec/maternity/index.md).
- [x] **PI-9 (S, decision) — What break-glass shows of a labelled record.** **Done 2026-11-25:** everything, with a reason and a review (the maintainer, OQ-PI2); the policy tests changed to match. Not settled with clinicians.
- [ ] **PI-10 (S, clinical) — A grant says whether a life or a limb is at risk.** **Landed 2026-11-26 with RF-6:** the grant and its review hold the threat, how soon, whether the patient can be asked and what they said (`emergency.rs`, migration `20261126000049`, the form and the review screen, H-079). **Left:** a test for each row of the table waits for OQ-PI8, because what a grant lifts does not depend on the answers yet. FR-4.6: such an emergency overrides normal access restrictions; today the reason is free text and nothing asks. After OQ-PI8. **Acceptance:** the grant and its review hold it; a test for each row of the table in `spec/access-control/index.md`.
- [ ] **RA-1 (M) — Role assignment record.** User, role, organisation, sponsor, start, end, reason, ended-by; append-only. **Acceptance:** `policy::Subject` built from live assignments.
- [ ] **RA-2 (M, clinical) — Sub-roles.** A second tier under the 11 families; add privacy officer, system administrator and label steward. **Acceptance:** the role matrix test extended; clinical review recorded.
- [ ] **RA-3 (M) — Teams.** Ward, service and pathway; a relationship derived from membership, with an end date. **Acceptance:** a design; OQ answered on whether membership alone is a relationship.
- [ ] **RA-4 (S) — Cover.** A cover assignment with a mandatory end date and a distinct audit marker. **Acceptance:** a test.
- [ ] **RA-5 (S) — Recertification.** A report of old assignments by owner, with confirm or end recorded. **Acceptance:** the report on synthetic data.
- [ ] **RA-6 (M) — Privacy monitoring.** Scheduled reports: same surname or address, volume, after leave, repeated break-glass reasons; a recorded outcome. **Acceptance:** planted cases are found.
- [ ] **RA-7 (S) — Separation of duties.** Conflict rules between roles, and a student or locum role with co-sign and expiry. **Acceptance:** added to the role matrix test.
- [ ] **HM-1 (S) — An organisation holds the relationship.** Test `CareRelationship` against a care home: staff inherit by rota and purpose. **Acceptance:** a list of what it lacks.
- [ ] **HM-2 (M, clinical) — A discharge-to-care-home handover.** Medicines changed, stopped, new, with reasons; allergies, capacity and attorney, ReSPECT, a named owner. **Acceptance:** a design, after medications are built.
- [ ] **HM-3 (S) — A minimum data set from MODS.** Map, do not invent; list what is missing. **Acceptance:** the mapping, reviewed with an assured supplier.
- [ ] **HM-4 (S) — A typed, dated proxy.** Attorney, relative, advocate, each with authority, start, end and hidden-from flags (with PI-8). **Acceptance:** a design.
- [ ] **HM-5 (M, clinical) — Observations in from a home.** Source, observer, time, unit and a "last recorded" age; any score is an optional reviewed pack. **Acceptance:** a design and a hazard row.
- [ ] **VW-1 (M, clinical) — One discharge workflow.** A pathway template shared across destinations; the destination changes the criteria, not the shape (CA-1, CA-3, PA-14). **Acceptance:** a design.
- [ ] **VW-2 (S, clinical) — Blocked until accepted.** A visible override with a reason, audited; `arrived` as a step, with "accepted but not arrived" on the referrer's worklist. **Acceptance:** tests, with a hazard row.
- [ ] **VW-3 (S, clinical) — Who is responsible.** Owner team, named clinician, out-of-hours route, and since when, on the first view of a pathway. **Acceptance:** shown at 320 px.
- [ ] **VW-4 (M, clinical) — A monitoring plan.** Measure, frequency, threshold, reason, who reads it and when; remote readings with source and device, and missing shown as missing. **Acceptance:** a design and a hazard row.
- [ ] **VW-5 (S, clinical) — A structured handover built from the record.** Previewed, each missing item shown as "missing", never blank. **Acceptance:** a design, mapping to PRSB later.
- [ ] **VW-6 (S) — Destination data.** Cover, exclusions, return route and capacity for the picker, starting with a manual figure; read the virtual wards data set DAPB4073. **Acceptance:** a design.

## Research 2026-11-04 — bereavement, suicide watch, survivor grief, trauma treatment

Ranked in plan.md §32. Most of this is not built. None was to be built before clinicians and people with lived experience had shaped it; TT-1, BV-1, BV-2, BV-3 and SW-1 were built at the maintainer's direction first, and no such person has reviewed them yet. Specs: `spec/bereavement/`, `spec/survivor-grief/`, `spec/suicide-watch/`, `spec/trauma-treatment/`.

- [x] **BV-1 (M, clinical) — Death assertions.** Any report holds outbound contact until a person confirms it (OQ-BV1, decided). An append-only store with evidence, source and status, not a column on identity; a read model gives one banner answer; settle whether the matcher's `Patient` carries a date. **In part, 2026-11-05:** the [spec](spec/bereavement/death-assertion.md), the rules and read model in `death.rs` with the table test, and the append-only store in `death_store.rs`. The four routes in `controllers/deaths.rs` with the roles decided as OQ-BV2. The banner and a "Reports of death" section on the patient page. `Patient.death_date` as weak match evidence in the matcher (OQ-BV3, decided), not yet released. Still to do: release the matcher, then have the service fill that field from a standing assertion, and refuse it from a client. **Acceptance:** a spec, then a table test; H-046 updated.
- [x] **BV-2 (S, clinical) — Read a death from the feed.** Read PID-29 and PID-30; say when a death could not be applied, rather than answer as if all was well; map FHIR `deceased[x]`. **Done 2026-11-05, unreviewed:** a message reporting a death stores a report through `death_store` and is answered `AA`, as [the spec](spec/bereavement/death-assertion.md#reports-from-a-feed) sets out; FHIR sends a confirmed death as `deceased[x]` and an unconfirmed report as a tag. A FHIR write does not report a death: it is refused and pointed at the report route, because a report needs an author and a reason and a `Patient` write has neither. An `A03` discharge is refused and says so, but records nothing. **Acceptance:** a test with a death message; H-046 updated, status set only by the Clinical Safety Officer.
- [x] **BV-3 (S, clinical) — A route census for the living.** Every outbound route has a test that an active death assertion stops it. **Acceptance:** the census, with the routes that exist now. **Landed 2026-11-05, unreviewed:** the outbox runner, the one way out, holds an event while an assertion stands, and `tests/outbound_census.rs` fails on a new way out. Every event is held, including any that should reach someone after a death (see [the spec](spec/bereavement/death-assertion.md#the-hold)).
- [ ] **BV-4 (M, clinical) — An effects ledger.** Each automatic effect records its assertion, so that a withdrawn death lists what to restore. **Acceptance:** a wrong-patient test.
- [x] **SE-30 (S) — Four safety officer roles.** Medical Devices, Medication and Patient Safety Officer and Medical Incident Officer. **Done 2026-11-06, unreviewed:** they read the hazard register and raise a hazard, and see no clinical content; [what was found](spec/access-control/roles-and-assignments.md#safety-officers). Not built: anything for them to work in, such as incident or device reports. **Acceptance:** the roles in the policy table and Keycloak, a test that they reach nothing else.
- [x] **BV-9 (S, clinical) — Tell staff a report has arrived.** Clinicians, nurses and administrators are alerted, and the on-duty clinician is accountable (OQ-BV4). **Done 2026-11-06, unreviewed:** the `on-duty-clinician` role, `/api/death-reports` and its count, the `/death-reports` page and the count in the navigation. Not built: a record of who took a report on; a push; a time limit. Not this service's: the rota, which belongs to workforce planning management (decided 2026-11-06), so the service cannot say who holds the role. **Acceptance:** a route and a screen, a test of who sees it, H-046 updated.
- [ ] **BV-5 (S, clinical) — End the proxy at death.** A separate person-acting-after-death relationship, with basis, scope and end date. **Acceptance:** a test that a proxy stops. **In part, 2026-11-05, unreviewed:** a proxy and the patient's own login stop once a death is confirmed, not at a report (decided by the maintainer), and a withdrawal restores them, tested on the record, the access log and "my record". Still to do: the after-death relationship, which waits on a lawyer, and what a proxy is told.
- [ ] **BV-6 (S) — After-death wishes.** In the person's words, surviving merges, including a section 4(3) note. **Acceptance:** a design; legal review recorded.
- [ ] **BV-7 (M, clinical) — What is still owed.** A pathway outcome of "patient died", a referral event, and a worklist with a named owner for pending results. **Acceptance:** a design, with the referral table test.
- [x] **BV-8 (S) — Death scenarios in the synthetic data.** Expected, sudden, coroner, wrong patient, withdrawn, baby, twin. **Acceptance:** the scenarios exist; no jokes in test data.
- [x] **SG-1 (S, clinical) — Three step types.** Information given, signposted, referred, each saying plainly what it will not tell you. **Acceptance:** added to `spec/pathway-design.md`.
- [x] **SG-2 (S, clinical) — Do not build.** Record the refusals: a family view, a household view, a list of people bereaved by suicide, an automatic referral, an anniversary mailing, a grief risk score. **Acceptance:** a rule in the specification and a date-derived-message route test.
- [x] **SG-3 (S) — Consent for contact.** Who, how, when, how often, withdrawn when; separate from access consent. **Acceptance:** a design.
- [x] **SG-4 (S) — A directory pack.** Services with owner, area, languages, last checked, and referral or self-referral; a stale entry shows as stale. **Acceptance:** a design; no phone number in core code.
- [ ] **SG-5 (M, with people who have been bereaved) — Co-design.** A panel before any screen, with people paid and protected. **Acceptance:** a recorded plan; OQ-PI6 answered.
- [x] **SW-1 (S, clinical) — No risk score in the core.** **Landed 2026-11-04:** `tests/risk_field_census.rs` reads the service, migrations, matcher and UI, and fails on a score-shaped field; a pack declares an exception in `DECLARED` (none today). It matches shapes, so FHIR allergy criticality is untouched.
- [x] **SW-2 (S, clinical) — Show both clocks.** **Landed 2026-11-05: the display, and a bound decided by the maintainer: a reading more than 7 days old needs a reason, and one before birth is refused.** When it happened and when it was written, on every observation screen; late entries say so; bound `effective_at`. Do not claim this detects a false entry. **Acceptance:** a UI test; the summary page changed.
- [ ] **SW-3 (M, clinical) — An observation order and holder ledger.** Setting-neutral, with three-state checks: seen, not seen with a reason, no holder. The chart never interpolates. **Acceptance:** a design, shaped by observers.
- [ ] **SW-4 (M, clinical) — A safety plan the person owns.** Versioned, printable, with a recipient list the person controls; settle what break-glass shows with OQ-PI2. **Acceptance:** a design, with people with lived experience.
- [ ] **SW-5 (S, clinical) — Follow-up as a pathway step.** An owner and a loop-back, reusing the referral pattern. **Acceptance:** added to `spec/pathway-design.md`.
- [x] **SW-6 (S) — Reason-neutral lists.** "Enhanced care" and a level, not why; add a support worker role with RA-2. **Acceptance:** a design.
- [x] **SW-7 (S, clinical) — Preserve after an event.** A hold on records tied to a learning response, including the audit archive. **Acceptance:** a design; the archive's lack of a hold addressed.
- [x] **TT-1 (S, clinical) — A temporary identity state.** Set by a person, always shown, honoured by the matcher as absent evidence; change the matcher spec first. **Done 2026-11-05:** matcher 0.6.0 in the service, the OpenAPI field, a checkbox at registration and on edit, the banner, a mark in patient search, a FHIR `meta.tag`, and a reason needed to end it. Not built: the alert's name format through a pack, and carrying the state to another hospital (TT-4). **Acceptance:** a test with a safe-format name and an estimated date proves no auto-link and a clear banner; H-047 updated.
- [ ] **TT-2 (M, clinical) — Bulk arrival.** One action, with a drill mode on synthetic data, and an expected-arrival record that becomes real by a person's link. **Acceptance:** a design.
- [ ] **TT-3 (M, clinical, after legal and survivor review) — Two layers of trauma history.** A summary the person approves, and a restricted narrative. **Acceptance:** reviews recorded before any code.
- [ ] **TT-4 (M, clinical, after legal review) — A therapy note class.** A narrow audience, with a written summary as the only crossing; `SDV`, `VIO` and `PSYTHPN` with PI-2. **Acceptance:** OQ-TT1 answered.
- [ ] **TT-5 (S) — A disclosure request record.** Release named items only, with third-party marks. **Acceptance:** a design; legal review recorded.
- [ ] **TT-6 (S, clinical) — Trauma pathway templates.** Rehabilitation prescription as a document, and psychological review as a default step, offered and declinable. **Acceptance:** clinician review recorded.
- [ ] **TT-7 (S) — A registry extract as a test.** NMTR, NTDS and the bi-national dataset test whether the core holds the right facts. **Acceptance:** a gap list.

## Research 2026-11-05 — the patient administration system's modules

Ranked in plan.md §33. PA-6 was built from this pass. These were each checked against this repository as the plan says; none is built.

- [x] **PX-1 (M, clinical) — A patient's own needs.** See and correct them on "my record", and a proxy scope for them. **Acceptance:** a patient reads and asks to change their own; a proxy sees them only with the scope; a test of each.
- [x] **PX-2 (S, clinical) — Reviews that are overdue.** Across patients, oldest first, and a list that is cut says so (PR-1). **Done 2026-11-06, unreviewed:** the on-duty clinician owns it (OQ-PX2): `/api/overdue-reviews` and its count, and the `/overdue-reviews` page, with a report of a death marked. Not built: a count in the navigation, a push, a record of who took a check on. **Acceptance:** a route and a screen; a test with one overdue and one in time; who owns the list is decided.
- [x] **PX-3 (S) — An adjustment as a FHIR `Flag`.** R4 and R5, with this project's code system, and no national code until its licence is checked. **Acceptance:** the FHIR validator passes on an active and an ended one.
- [x] **PX-4 (M) — An `AuditEvent` claims BALP only when it meets it.** A check per event, and a row that cannot meet the profile is still exported, without the claim. First needs the server agent, the interaction subtype and the entity role, and the BALP package in the validator run. **Acceptance:** a test per constraint. **Done 2026-11-07, for the patient record only:** `fhir_audit::violations`, one test per constraint, and the HL7 validator with `ihe.iti.balp` 1.1.4. A read, registration or update of the patient record claims; a search never can, because the query is not held; a row about any other record does not, because it holds no id. See `spec/audit/index.md`.
- [x] **PX-5 (S) — Health says what is down.** The database and each configured dependency, with one answer reused for 5 seconds. **Acceptance:** a stopped dependency shows as degraded; many calls make one check. **Done 2026-11-07, on a route of its own:** `GET /_dependencies` (`src/dependencies.rs`), not `/_health`, which the container restarts on, nor `/_readiness`, which a load balancer acts on, so a stopped key service reports and takes nothing out of service. A key service is asked by a TCP connection only.
- [x] **PX-6 (S) — Not adopted: PAS-scope features.** Recorded in plan.md §33, so the question is not asked again.

## Research 2026-11-09 — Welsh national health systems

Ranked in plan.md §34; sources in [`spec/wales/index.md`](spec/wales/index.md). None is built.

- [x] **WL-1 (S, clinical) — A sign-off names the result version.** **Done 2026-11-09, as OR-4's first slice (H-050):** results with append-only versions and sign-offs (`electronic-patient-record-domain/src/results.rs`, `results_store.rs`, `controllers/results.rs`, migration `20261109000029_results.sql`), policy resource `DiagnosticReport`; a sign-off names its version, a change after it reads `changed-since-sign-off` with both versions, a stale sign-off is 409. `tests/http_results.rs`. Not built: a screen, a feed, routing, escalation (OR-4). Extends OR-4: an acknowledgement records the result and its version; a corrected or amended result reopens it and shows it as changed since sign-off. **Acceptance:** a test signs off version 1, files version 2, and finds it open with both shown.
- [x] **WL-2 (S, clinical) — A patient's choice follows the person.** **Done 2026-11-09:** the merge rule already applied a merged-in refusal (`consent_verdicts`, deny outranks permit); now the refusal's audit row names the merged-in record (`consent_from_merged`), and `tests/http_roles.rs` covers it end to end through the router with login on. There is no registered-site field here: consent is held against the patient, never a site, so a change of site cannot lose it. Not built: a test of an unmerge putting the refusal back on its own record only (the store test covers the lookup). An objection or consent held under SE-2 survives a merge of two records (the stricter wins) and a change of registered site. **Acceptance:** a merge test where one record objects and the other does not: the merged record objects, and the audit says why.
- [x] **WL-3 (M, clinical) — Assessment forms as versioned standards.** **Done 2026-11-09 as the mechanism only (H-052):** forms as data (`electronic-patient-record-domain/src/assessment_forms.toml`, read by `assessments.rs`), each version with an approver and day or shown as a draft; `assessment_versions` keeps the form version on every row; `GET`/`POST /api/patients/{id}/assessments` show each assessment under its own version (`tests/http_assessments.rs`). The one form is a project-written example: OQ-M2 and OQ-WL2 still stand before any real tool. Not built: correction, a screen, a score. Each form (EM-3) has a version, a named clinical approver and a date; each completed assessment keeps the version it was made on and shows it; a new version never rewrites old answers. First needs OQ-M2 and OQ-WL2. **Acceptance:** two versions of one form, answers under each, both shown with their version.
- [x] **WL-4 (M, clinical) — Permission at the point of care.** **Done 2026-11-09 in the service (H-008):** `X-Permission-Basis` (`asked-agreed` or `could-not-ask:<coded reason>`) on every audit row of the request; with `EPR_REQUIRE_PERMISSION_BASIS` on, a staff clinical read without one is refused and audited (`tests/http_permission_basis.rs`). Not built: the UI asking for and sending it, the basis in the patient's access log. A view of a shared summary records its basis: asked and agreed, or could not ask with a clinical reason; absent is `null` with a reason, never agreement. Beside SE-2 and break-the-glass, after SE-4. **Acceptance:** a view without a basis is refused where the setting requires one; each basis is audited.
- [x] **WL-5 (S) — Write-back and reconciliation, in the spec.** **Done 2026-11-09 (spec only):** a section in `spec/data-exchange/index.md`: for data held in two places, name the system of record, the direction, what is written back, what counts as arrived (the receiver filed it), the report of what failed to arrive, and the manual fallback; five rules (one path out through the outbox, sent is not done, a copy keeps its source, unknown is not zero, the report is kept). Immunisations as the example; nothing built. For data held in two places (immunisations with the GP record first), name the direction of flow, what is written back, and a report of what failed to arrive. Spec only until RC-5 builds immunisations. **Acceptance:** a section in `spec/data-exchange/index.md`.
- [x] **WL-6 (S, clinical) — Watch lists with a reason.** **Done 2026-11-09 (H-055):** `electronic-patient-record-domain/src/watch_list.rs`, `watch_list_store.rs`, `controllers/watch_list.rs`, migration `20261109000034_watch_lists.sql`; policy resources `WatchList` (clinical) and `OwnWatchList` (pointers only). `GET`/`POST /api/patients/{id}/watch-list`, `PUT …/{entry_id}` (the owner ends it, with a reason), `GET /api/watch-list` (one's own active entries, no reason). An entry lapses after its last day. `tests/http_watch_list.rs`. Not built: a team list or hand-over, telling the owner of a lapse, a screen. A clinician adds a patient with a required reason and an optional end date; ended entries stay in the history. **Acceptance:** an entry without a reason is refused; an ended one leaves the list and stays audited. **Patient-page section landed 2026-11-10** (`WatchListSection.svelte`: list, add with a reason, end with a reason; says it routes nothing); **Own list page landed 2026-11-10** (`/watch-list`), with lapsed entries listed until ended. The owner is shown as a token subject.
- [x] **WL-7 (M) — A narrower view by role.** **Done 2026-11-09 in the service (H-005):** `electronic-patient-record-domain/src/role_views.toml` (data, read into the build by `role_views.rs`); a `vaccinator` reads identity, allergies and medicines only, on REST and FHIR (`tests/http_role_views.rs`). Done before PI-1 and RA-1 at the maintainer's request; a view does not yet interact with labels (PI) or assignments (RA). Not built: the realm role, a UI label, immunisation records. A role sees a named subset of the record (for example medicines and allergies), as data, not code. After PI-1 and RA-1. **Acceptance:** a test that the role reads its subset and nothing else, on REST and FHIR.
- [x] **WL-8 (M) — Welsh before a Welsh deployment.** **Done 2026-11-09, machine-written and unreviewed (H-051):** `TEXT` reads the current locale's table (`src/lib/i18n.ts`, per request on the server); `src/lib/strings.cy.ts` has every key, typed so a missing one fails `check`; every `cy-001` page says in Welsh and English that the words are machine-written, with a link to English; `REVIEW` and the translation register say unreviewed; `matcher/tests/welsh.rs` (7) shows diacritics, `ap`/`ab`/`ferch` and double-barrelled names match, and that anglicised forms (ap Rhys and Price) and address lines are gaps. Not done: a Welsh speaker's review, the API's English problem text, a locale picker. Clinician-facing strings in `cy-001`, marked machine-written until a Welsh speaker reviews them (AGENTS.md); Welsh names and addresses checked in the matcher. Wales is a target (OQ-WL1, 2026-11-09). **Acceptance:** every key has a Welsh string, and a reviewer is named before any is called reviewed.
- [ ] **WL-9 (M) — A Wales FHIR pack.** **Checked 2026-11-09, blocked on OQ-WL3:** `fhir.r4.wales` 2.7.0 (STU2, R4, on UK Core STU2 2.0.2) states no licence anywhere found; details in `spec/wales/index.md`. Nothing fetched into the repository or validated. The FHIR Standards Wales guide (R4, from UK Core) as an IO-18 pack, after checking its version and licence. Wales is a target (OQ-WL1, 2026-11-09). **Acceptance:** the validator passes the R4 facade's resources against the pack, or each failure is listed.
- [x] **WL-10 (S) — Device readings, validated, in the spec.** **Done 2026-11-09 (spec only):** `spec/device-readings/index.md`, the start of the EM-11 design: a device reading keeps its device, gateway and capture time; it is shown apart and counts toward no score or alert until a clinician validates it (singly or a set over a period) or rejects it with a reason; the device's value is never edited. Names what `Observation` lacks for it today. For EM-11: a device reading keeps its device and capture time and does not count toward a score until a clinician validates it. **Acceptance:** a paragraph in the EM-11 design.
- [x] **WL-11 (S) — "Live" per site.** **Done 2026-11-09 (spec only):** a section in `governance/production-readiness.md`: one row per site and function, with its state, since, who, settings, evidence and what is not used there; no row means not in use; the generated status is not this report. No deployment exists to fill it. A deployment's report lists the functions in use at each site, not one word. **Acceptance:** a section in `governance/production-readiness.md`.
- [x] **WL-12 (S) — Not adopted: already held.** An exit path, one instance, downtime, monitored audit and honest reporting are recorded in plan.md §34.2, so the question is not asked again.

## Requirement 2026-11-09 — suspicion along a referral

The maintainer's requirement: a PAS must track suspicion during referrals, cancer the worked example, with sleep apnoea, diabetes, heart failure, Parkinson's disease and dementia the same shape. Design in [`spec/referral-suspicion/index.md`](spec/referral-suspicion/index.md); the boundary row in [`spec/02-scope.md`](spec/02-scope.md). RS-6 (the pathway catalogue), RS-1 (the stored suspicion), RS-2 (it survives a redirect) and RS-3 (it ends only by an outcome) and RS-4 (no untold suspicion in a message, at the outbox gate) are built; RS-5 is not.

- [x] **RS-1 (M, clinical) — A suspicion on a referral.** **Done 2026-11-09 (H-054):** `electronic-patient-record-domain/src/suspicion.rs`, `suspicions_store.rs`, `controllers/suspicions.rs`, migration `20261109000031_referral_suspicions.sql`; `GET`/`POST`/`PUT /api/patients/{id}/referrals/{referral_id}/suspicion`, authorised as `Condition`; each suspicion is made under a pathway (RS-6) and every version shows its plan (priority, due days). `tests/http_suspicions.rs`. Not built: a screen, the referral list carrying it, a patient view (refused until RS-4), SNOMED codes checked. The suspected condition (coded where licensed, and the referrer's words), the point of suspicion, who, the grounds (a criterion, a result, a judgement) and what the patient was told; append-only, corrected only by amendment with a reason. **Acceptance:** a referral carries one; a change is a new version; a correction without a reason is refused; a hazard row first.
- [x] **RS-2 (S, clinical) — It survives triage, redirection and rebooking.** **Done 2026-11-09 (H-054):** triage and rebooking keep the referral id, so the suspicion is untouched; a referral sent with `replaces` (a redirected referral of the same patient, replaced once) gets the old one's current suspicion as its version 1 in the same transaction, with `carried_from` and the same point of suspicion, and a referral-sent clock counts from the first referral (migration `20261109000032_suspicion_carried_from.sql`). `tests/http_suspicions.rs`. Not built: a replacement that does not name what it replaces starts empty; the UI does not offer it. The suspicion and its point of suspicion stay the same when the referral changes. **Acceptance:** a redirected referral keeps both, in a test.
- [x] **RS-3 (M, clinical) — It ends only by an outcome.** **Done 2026-11-09 (H-054):** `POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome` `{outcome, expected_version}` (migration `20261109000033_suspicion_outcomes.sql`, append-only): confirmed with the diagnosis, ruled out with who and on what, withdrawn with a reason; once, and then no amendment. A referral that has ended with its suspicion open is on the referrer's worklist (`open-suspicion`) until the outcome, and acknowledging the referral does not remove it; a no-show and a decline leave the suspicion open. `tests/http_suspicions.rs`. Not built: correcting an outcome, the list for a recipient or team, a screen. Confirmed (with the diagnosis), ruled out (who, on what) or withdrawn (with a reason). A referral closed or cancelled while its suspicion is open goes on the referrer's list; a missed test or appointment never rules it out. **Acceptance:** a closed referral with an open suspicion is listed; each outcome is audited.
- [x] **RS-4 (S, clinical) — Messages do not name an untold suspicion.** **Done 2026-11-09 at the outbox gate (H-054):** the outbox (`src/outbox.rs`) is the one outbound path, and `decide` now refuses an event that sets `names_suspicion_of` to a patient or proxy unless that referral's current suspicion says `told` (`suspicion-not-told`), checked when it is sent (`tests/outbox_store.rs`). Not built: PA-13's opt-outs and quiet hours; no letter, portal or text sender exists; nothing detects a payload naming the condition without the field. A letter, portal message or outbound message names the suspected condition only where the record says the patient was told. **Acceptance:** a test of both cases at the outbound choke point (PA-13).
- [ ] **RS-5 (M) — The PAS side, as an interface.** **Proposed 2026-11-09, not agreed:** the field mapping to the PAS's existing suspicion API (its spec 20) and five gaps (no EPR subtype, no link between the two referral ids, `confirmed` against `treatment_started`, `withdrawn` with no PAS stop, England's referral-sent clock) are in `spec/referral-suspicion/index.md`, sent to the PAS session, whose answers (an `epr` referral source with the EPR id as `external_ref`, a `subtype_scheme`, a `withdrawn` stop, nothing sent on `confirmed`, corrections as `entered_in_error` and re-record for now) are recorded there and await the PAS maintainer. **Subtype landed 2026-11-10:** an optional `subtype` `{scheme, code}` on the suspicion, from the pathway version's own list (`suspected-cancer-wales` v2 requires the Welsh primary cancer site; `dementia` v2 takes the type), copied from the PAS's profiles; nothing checks the copies against the PAS. **Agreed 2026-11-10:** the PAS's maintainer agreed the four PAS changes (an `epr` source, `subtype_scheme`, a `withdrawn` stop, an amend route with If-Match), built on the PAS side as its WPAS-9; the shapes are in the spec, not yet checked here. **Mapping and contract test landed 2026-11-10:** `electronic-patient-record-domain/src/pas_suspicion.rs` (pure) and `tests/pas_contract.rs`, against the PAS's schemas copied from its commit `b64b7e2`; the PAS side runs its own tests on the same schemas. Next on the EPR side: the sender (an outbox sink reading the live profile, the `epr` referral, `If-Match`, the PAS ids kept) and people's names. The suspicion's id and the fields the PAS needs, read and written through the port, with the clock owned by the PAS and shown here (PA-15); a FHIR `Condition` (`provisional`) linked from the `ServiceRequest` once the mapping is checked. Agree the fields with the PAS repository. **Acceptance:** a contract test both sides run.
- [x] **RS-6 (M, clinical) — Pathways as configurable data.** **Done 2026-11-09 (H-053):** `electronic-patient-record-domain/src/suspicion_pathways.toml`, read by `electronic-patient-record-domain/src/pathways.rs`: per condition, versioned, the clock start, priority and target days, or bands (heart failure by NT-proBNP), factors that raise the priority (sleep apnoea), the person's agreement (dementia), an instruction (Parkinson's), and why there is no target where there is none; every built-in pathway is a draft. `plan` gives the priority and each target's due day. Attached to a suspicion by RS-1. **Site days landed 2026-11-10:** due days are counted in `EPR_SITE_TIME_ZONE`'s days, named in the plan. Not built: a screen, clock pauses. The maintainer's requirement: generalise cancer's suspicion, target dates and appointment priority to configurable conditions. **Acceptance:** seven pathways parse; a test per rule (band, factor, agreement, same-day, Wales dates); a bad catalogue is refused.
- [x] **RS-7 (S, clinical) — An outcome recorded in error.** **Done 2026-11-10 (H-054):** migration `20261110000035_suspicion_outcome_errors.sql` (outcomes numbered by `seq`, an append-only `referral_suspicion_outcome_errors`, view `referral_suspicion_outcome_current`); `POST /api/patients/{id}/referrals/{referral_id}/suspicion/outcome/entered-in-error {seq, reason}` reopens the suspicion, which may be amended and ended anew; the first outcome and the reason stay in the history (`outcomes_in_error`). Not built: a second person's confirmation, a narrower role than any treating clinician, undoing a PAS stop (held for a person). **Acceptance:** marked with a reason, reopened, on the worklist again, amended and ended anew, the first outcome kept (`tests/http_suspicions.rs`).
- [ ] **RS-8 (M, clinical) — Suspicion screens.** **Read-only slice landed 2026-11-10:** each referral on `/patients/[id]` shows its suspicion (`SuspicionView.svelte`, `lib/suspicions.ts`): the not-told warning, the draft pathway note, subtype by name, priority, point of suspicion, due days in the site's days with overdue, the outcome or that it is open, and outcomes entered in error; 3 vitest, 1 stubbed Playwright test with axe; Welsh machine-written, unreviewed. **Raise form landed 2026-11-10** (`SuspicionRaise.svelte`, `buildSuspicion`; the read now carries the newest pathways; nothing a clinician must decide is preselected). **End and correct forms landed 2026-11-10** (`SuspicionEnd.svelte`, `buildOutcome`). **Correct form landed 2026-11-10** (`SuspicionAmend.svelte`: told, point, instruction, with a reason). **Real-stack run 2026-11-10:** `tests/e2e-keycloak/signin.spec.ts` records, corrects (told), ends (ruled out) and reopens a suspicion through the page against the real API and Keycloak, and reads the history back (passed locally; not in CI). **Not built:** correcting the other fields on a screen; a picker for a band's result; the version history. **Acceptance:** a clinician can raise, amend, end and correct a suspicion on screen, each tested with axe and against the real stack.

## Dependency 2026-11-10 — axa 0.11

The axa maintainers' session reported axa 0.11.0 published (tag v0.11.0, axa main `b45b27c`): breaking, with some
changes in behaviour and no compile error. Their upgrade guide is `help/upgrading-to-0.11/index.md` in the axa
repository. The maintainer scheduled it on 2026-11-10.

- [x] **AX-11 (M) — Upgrade to axa 0.11.** **Done 2026-11-10:** axa 0.11.0 and axa-test 0.2.0; the code compiled unchanged; the probe paths and `DB_URL` are moved everywhere outside the history; the OpenAPI document changes only the three probe paths; all gates green locally. Read the axa upgrade guide first. **Settings renamed (the new binary reads
  none of the old names):** `DATABASE_URL` to `DB_URL` (production refuses to start without it; 74 files here name the
  old one), `AXA_TEST_DATABASE_URL` to `AXA_TEST_DB_URL`, `HTTP_CSP` to `HTTP_CONTENT_SECURITY_POLICY`,
  `BODY_LIMIT_BYTES` to `HTTP_REQUEST_BODY_LIMIT_BYTE_COUNT`, `HEADER_READ_TIMEOUT_SECONDS` to
  `HTTP_REQUEST_HEADER_READ_TIMEOUT_SECONDS`; `LOCO_ENV` is no longer read (`APP_ENV`). **Health paths:** `/_ping` and
  `/_health` become `/_health/live`, `/_readiness` becomes `/_health/ready`, and `/_health/startup` is new; the old
  paths answer 404, so the compose healthchecks, the Containerfile, CI, the UI proxy and the readiness and route
  census tests move in the same commit. **Code:** `middleware::body_limit(bytes)` becomes `body_limit(route, bytes)`;
  `axa-problem-details-for-http-apis` is `axa-problem` again; the SeaORM changes do not apply, as this service uses
  `sqlx` only. **Silent changes to check
  with tests:** a database outage answers 503 with `Retry-After` instead of 500 (the audit fail-closed tests and the
  UI's `commonProblem`); new cross-origin and permissions-policy headers; responses that set a cookie become
  `no-store` and are not compressed; a 401 carries `WWW-Authenticate: Bearer`. **Crates:** axa 0.11.0, axa-test 0.2.0,
  axa-problem 0.2.0, axa-paseto-auth 0.6.0, axa-keycloak-auth 0.4.0, axa-request-rate-limit 0.3.0,
  axa-idempotency-key 0.2.2, axa-accepts-version-negotiation 0.2.1, axa-prometheus-metrics 0.1.1, and the others
  this service uses. **Acceptance:** every gate green, the OpenAPI document unchanged or its change explained, the
  deployment docs naming the new settings and paths, and a CHANGELOG entry listing the behaviour changes.

## Dependency 2026-11-10 — axa 0.12

The axa maintainers' session reported axa 0.12.0 published (tag v0.12.0, axa commit `b84f140`). For a Postgres
service it is renaming only. Upgrade guide: `help/upgrading-to-0.12/index.md` in the axa repository. Not started:
the maintainer scheduled it on 2026-11-10.

- [x] **AX-12 (S) — Upgrade to axa 0.12.** **Done 2026-11-10:** renamed as below; the OpenAPI document is unchanged; the gates are green locally. The `sqlx` feature becomes `postgres-sqlx` (`Cargo.toml`), the module
  `axa::sqlx` becomes `axa::postgres_sqlx` (three uses: `src/app.rs`, `src/pool.rs`, `src/store.rs`), and `axa-test`
  0.2 becomes 0.3. The crate `axa-sqlx` is now `axa-postgres-sqlx` 0.1.3, pulled in by the feature; the old names
  have final deprecation versions. The SeaORM, Diesel and Toasty renames and the new MySQL features do not apply.
  **Acceptance:** every gate green, the OpenAPI document unchanged, and a CHANGELOG entry.

## Dependency 2026-11-14 — axa 0.13

axa 0.13.0 and axa-test 0.4.0 were published on 2026-11-14. Upgrade guide: `help/upgrading-to-0.13/index.md` in the
axa crate. This service builds none of the structs that gained fields by hand, so it upgrades by changing the version.

- [x] **AX-13 (S) — Upgrade to axa 0.13.** **Done 2026-11-14:** `axa` 0.13 and `axa-test` 0.4 in `Cargo.toml`; the
  lockfile moves `axa-postgres-sqlx` 0.1.3 to 0.2.0 and adds no crate; no source change. Behaviour that changes with no
  compile error: the standard stack refuses a browser's cross-site write (`403`, `cross_site_write_refused` or
  `origin_mismatch`), decodes a compressed request body, gives a rejected JSON body's problem a JSON Pointer, names each
  Postgres connection (`application_name`), and refuses to boot with both `DB_URL` and `DB_URL_FILE` set. The UI's
  proxy forwards neither `origin`, `sec-fetch-site` nor `content-encoding`, so its calls pass the guard unchanged, and
  this service has no `form_post` route to list in `cross_site_paths`. Not adopted: `config::Settings`, the tenancy
  pieces, `Checks::migrations`, `axa_test::postgres::TestDatabase`, uploads, webhooks and the outbound client; each is a
  candidate task of its own. **Acceptance:** every gate green, the OpenAPI document unchanged, and a CHANGELOG entry.

## Research 2026-11-16 — HL7 v2 feed hardening, from an integration hub rewritten in Rust (IH)

Ranked in plan.md §36; spec [`spec/interoperability/hl7-v2-feed-hardening.md`](spec/interoperability/hl7-v2-feed-hardening.md).
Specs only: nothing here is built. Each refines OR-3 unless it says otherwise; each clinical task adds its hazard rows
with its first code. Open questions OQ-IH1 to OQ-IH6.

- [x] **IH-1 (S/M, clinical) — A kept refusal is not sent again.** **Done 2026-11-17:** `AR` with `adt_feed::KEPT_NOTE` once kept; `AE` when nothing was kept; `EPR_MLLP_KEPT_ANSWER=AE` per deployment (a type not handled stays `AR`); `feed_queue::record` returns an open entry for a resend (agent, control id, text) under an advisory lock, migration 37 indexes it; the stale comment fixed; H-021 and H-023 updated. **Not done:** a setting per sender (one per listener, until IH-6); not tried with a real sender. Once a refusal is stored in `feed_refusals`, answer
  so the sender does not resend: `AR` with `MSA-3` saying it was kept for review, or a per-sender choice (OQ-IH1); `AE`
  only when a resend can help (the database unavailable, the refusal not stored). A resend of a queued message (same
  sender, MSH-10 and text digest) adds no row and gets the same answer. Fix the stale "work queue not built" comment in
  `src/adt_feed.rs`. Hazards H-021 and H-023 updated. **Acceptance:** a test sends one refused message three times and
  finds one queue row and three identical answers; a test with the database down gets `AE`.
- [x] **IH-2 (S) — Acknowledgement hygiene.** **Done 2026-11-17:** the builder already copied MSH-11 and escaped `MSA-3`; now MSH-11 defaults to `P`, `MSA-3` is one line capped at 199 characters (OQ-IH5 open), an unreadable MSH frame gets a hand-built, escaped `AE` with its MSH-10 and the connection stays open, and `EPR_MLLP_PROCESSING_ID` refuses another processing id (kept, `AR`). **Not done:** golden ACK files for the sample corpus (IH-11). MSH-11 copied into the ACK; a processing id that does not match the
  deployment's refused `AR` and kept; `MSA-3` one line, escaped and capped (OQ-IH5); an HL7-shaped frame that does not
  parse answered `AE` echoing MSH-10 when readable. First read what `hl7::v2::builder::acknowledge` already does.
  **Acceptance:** golden ACKs for a `P`, a `T` and an unparsable message.
- [x] **IH-3 (S, privacy) — MSH-10 kept only as a keyed digest.** **Done 2026-11-17:** `adt_feed::control_digest` (`audit::Chain::fingerprint`, domain `feed-control-id`, the integrity key's subkey; unkeyed SHA-256 without a key) replaces MSH-10 before anything is written, so the audit row, `feed_refusals.control_id` (the same column: no migration; older rows keep the plain id, append-only), the version reason and the log line carry the fingerprint; the ACK still echoes the sender's id. A test sends an id ending in a national number and finds it only in the stored message. **Not done:** fingerprints change when the active key changes (a resend across a key change is kept again); the admin screen shows the fingerprint, not the id. In the audit row, `feed_refusals.control_id` (a
  migration adds the digest column; the old values stay, append-only) and every log line; the plain value only in the
  stored message. The key's rotation keeps old digests joinable (OQ-IH2). Personal-data inventory updated.
  **Acceptance:** a census test finds no plain MSH-10 in an audit row or log line after a run of the sample messages.
- [x] **IH-4 (S/M) — No message value anywhere but the stored message.** **Done 2026-11-17:** the marker test found the HL7 dictionary's findings and the PID-7 and PID-8 warnings quoting the value (they went nowhere but a count, but carried it); `hl7_adt::withhold_values` and fixed wording now keep the path and reason only, and unreadable text gets the fixed `NOT_HL7`. `interop::redact::er7` (deny by default, MSH-8 and MSH-10 masked) shapes the one log line that describes a frame. Tests: the marker through every PID field and MSH-7, MSH-8 and EVN (no database), and end to end through audit rows, the queue's columns, version reasons, metrics and captured log lines (Postgres); the redactor over 20,000 random texts (never panics, stable, no marker). **Not done:** a `cargo fuzz` target (the fuzzing is the in-test generator, as for the rest of the feed); log lines outside the feed not audited. A marker test through every field and every
  refusal path checks logs, errors, metrics, `MSA-3` and audit rows; errors carry a path and a reason, never a value. A
  deny-by-default ER7 redactor (segment ids and MSH-2 to 7 and 9 to 12 kept, populated fields masked, empty fields kept,
  non-ER7 masked whole), fuzzed for "the marker never survives" and "never panics". Refines CQ-30.
- [x] **IH-5 (M, clinical) — A late message does not undo a newer one.** **Done 2026-11-17:** `hl7_adt::message_time` (EVN-2, else MSH-7), append-only `feed_message_times` (migration 38), the check under a lock per feed and patient inside the change's transaction, `OUT_OF_ORDER` kept and answered `AR`; no time applies with `message_time_known: false` in the audit row; hazard H-058. Queued as kind `conflict` with the out-of-order reason rather than a new kind. **Not done:** OQ-IH3 unanswered (refuse, as built, or apply field by field); a sender that changes its time-zone convention can make a real update look older. Per patient and sender, keep the message time of
  the last applied update (MSH-7, or EVN-2); an older update is queued as `out-of-order` and answered as IH-1; no usable
  time applies as now with a warning (OQ-IH3). New hazard row. **Acceptance:** an A08 sent after a newer A08 changes
  nothing and is queued.
- [x] **IH-6 (M) — Per-sender rules.** **Done 2026-11-17, per listener:** `adt_feed::SenderRules` from `EPR_MLLP_SENDING_APPLICATIONS`, `EPR_MLLP_VERSIONS`, `EPR_MLLP_EVENTS`, checked at start; outside them is kept and `AR`. **Client certificate names done 2026-11-17:** `EPR_MLLP_TLS_CLIENT_NAMES` (needs the client CA) requires the sender's certificate to be valid for one listed name (`mllp::certificate_name`, webpki on the subject alternative names; `rustls-webpki` was already in the tree) and records the name it matched on every audit row as `peer_certificate`; valid for none closes before anything is read. **Not done:** several senders on one listener, each with its own agent, answer setting and rules (one listener is one sender today); the name is in the audit row's detail, not the agent, and not on the work queue entry. Each configured sender: MSH-3 and MSH-4, MSH-12, allowed trigger events; anything
  else `AR` and kept. The audit agent stays configured. **Acceptance:** a message from an unlisted application is
  refused and kept.
- [x] **IH-7 (S) — Shutdown drains the listener.** **Done 2026-11-17:** `mllp::serve_until` with a stop signal, `Running`/`keep`/`stop_kept` as for the outbox, stopped by `run` after the HTTP server; `STOP_WAIT` 10 s. **Test made certain 2026-11-17:** the test holds the message mid-transaction (a lock on `audit_events`), sends the stop only once Postgres shows the feed waiting on it, then releases it and requires `AA` and the change; aborting connections at stop fails it. **Not done:** no test of a message still unfinished after `STOP_WAIT`. Stop accepting, finish what was read (commit and answer), close the
  pool, within a bound. **Acceptance:** a test stops the service with a message in flight and gets either `AA` with the
  change committed, or no answer and no change.
- [x] **IH-8 (M, clinical) — Feed health and alarms.** **Done 2026-11-17 (service):** `feed_health.rs` (windows, thresholds from `EPR_FEED_SILENCE_MINUTES`, `EPR_FEED_REFUSALS_WARNING`, `EPR_FEED_REFUSALS_CRITICAL`; `unknown`/`healthy`/`warning`/`critical`), a loop every minute while listening, append-only `feed_alarm_states` (migration 39), the gauge `epr_feed_health{sender}` and `GET /api/feed/health`; H-023 updated. **UI done 2026-11-17:** the health on `/admin/feed`, in words. **Not done:** open refusals or health outside the admin pages; a notifier (a deployer alerts on the log line or gauge); thresholds are placeholders (OQ-IH4). Per sender: no message in a window, refusals in a window, with
  windows for day, evening and weekend in the site's time zone; no data is `unknown`; alarm state stored across a
  restart; open refusals shown outside the admin pages. Thresholds by the deployer (OQ-IH4). Closes OR-3's "an alert
  for the queue". Hazard H-023 updated.
- [x] **IH-9 (S) — Feed counters by sender.** **Done 2026-11-17:** `epr_feed_messages_total{sender,event,answer}` (`metrics::feed_message`; the event clamped to the handled triggers or `other`, the answer to `AA`/`AE`/`AR`/`none`; 200 series, then `overflow`), counted for every message the feed answers or closes on. The name is called `epr_feed_messages_total` for both refused and accepted; the IH spec's separate `epr_feed_refused_total` was not added, since `answer` already splits them and `epr_feed_refused_messages_total` exists. **Not done:** the outbox sink rules (a note for OS-3). `epr_feed_messages_total` and `epr_feed_refused_total` labelled `sender`,
  `event` and `answer` only; names frozen once published. Note for OS-3: an outbox sink completes only on a positive
  answer, makes a permanent refusal final (ids only), backs off a temporary one, refreshes a token once on 401, honours a
  capped `Retry-After` on 429, and sends `Idempotency-Key`.
- [x] **IH-10 (M) — TLS on MLLP.** **Done 2026-11-17:** `mllp::tls_config` (rustls 0.23 with ring chosen explicitly, `rustls-pki-types` PEM; no new crate), `EPR_MLLP_TLS_CERT_FILE` and `EPR_MLLP_TLS_KEY_FILE`, optional `EPR_MLLP_TLS_CLIENT_CA_FILE` for client certificates; TLS only once on; every unusable file stops the start; H-021 updated. Tests make their certificates with `openssl` at run time (no key committed). **Not done:** reload of a renewed certificate (needs a restart); the client certificate's name is checked and audited since IH-6's second slice, but is not the audit agent. rustls only; a missing, empty or unusable bundle, certificate or key stops the start;
  never downgraded. Refines OR-3's TLS item.
- [x] **IH-11 (M) — Tools for integrators.** **Dry run done 2026-11-17:** `POST /api/feed/dry-run` (`adt_feed::dry_run`, the real path rolled back, nothing kept or counted). **Earlier the same day:** ten synthetic samples in `operations/hl7/samples/` (each handled event for one patient, a death, a training message, a type not handled, no PID, a bad national number); `tests/hl7_samples.rs` compares the reader's acknowledgement for each with a golden file (`EPR_BLESS=1` only for a meant change); `tests/mllp_feed.rs` sends the set through the feed; `scripts/hl7/send.mjs`, a sender with placeholders, counts and TLS, tested in the `docs-load-harness` gate. OR-3's "the sample message corpus parses" holds for this set. **Not done:** samples from a real sender; a screen for the dry run. A dry run in a rolled-back transaction, audited, administrator only; a test
  sender for the MLLP port with varying fields; golden ACKs for the sample messages, never re-captured to pass.
- [x] **IH-12 (S, documentation, clinical process) — Going live with a feed.** **Done 2026-11-17:** [`operations/hl7/going-live.md`](operations/hl7/going-live.md): the sample and replay, the safety rules proven on it, the settings, the register of differences with blank sign-off columns, one feed at a time with the old route kept, the watch table and when to go back, and a record per feed. **Not done:** never used; no person has reviewed it. In `operations/hl7/`: replay and compare
  on a test deployment, one feed at a time, a held business day, the old route kept, refusals as a stop signal, and a
  register of intended differences with decision, who and when blank until a named person signs. Refines PR-9's path
  to production.

## Research 2026-11-17 — Tellescope, a patient-engagement and workflow platform (TL)

From [`spec/lessons/tellescope/index.md`](spec/lessons/tellescope/index.md) and `plan.md` §37. Public vendor material
only; nothing here was taken from its code. Open questions OQ-TL1 (who approves a task rule) and OQ-TL2 (jurisdiction).

- [x] **TL-1 (S/M) — Scoped integration tokens.** **Done 2026-11-18; signing in landed the same day:** `Bearer epr_...` acts as `token:<name>` with the integrator role and only its scopes, checked in the policy (`Subject::scopes`, `gate` and `evaluate`), one 401 for every refusal. **Not verified:** expiry over HTTP (the crate's check is unit-tested; a token cannot be issued already expired). **Tokens and their management built 2026-11-18** (the maintainer approved `axa-api-tokens` 0.1.0 inside its cooldown): migration 41, `api_tokens_store.rs`, `controllers/api_tokens.rs`, `tests/http_api_tokens.rs`: issued once and kept as a hash, named and never reused, scopes only from what the integrator role holds, 1 to 365 days, revocation final, only the description changes, the clinical administrator's (assumed, OQ-TL4), audited without the token. **Not built:** a screen; an expiry warning; the feed's administration and an export are not scopes, since the integrator role cannot do them. A system authenticates with a named token (axa 0.16's `api_tokens`:
  kept as a SHA-256 hash, scopes, expiry, revocation), not a person's sign-in; the token's name is the audit agent; one
  scope per job (the feed's administration, an export). As Tellescope's keys (§38): the token is shown once at creation
  and never again; only an administrator sets scopes; a list shows metadata only; any administrator may revoke any
  token; only the description can change. **Acceptance:** a token reaches only its scope (403 elsewhere), an expired or
  revoked one is refused, the audit row names it, creation, change and revocation are audited, and no token is stored or
  returned in clear.
- [ ] **TL-2 (M, clinical) — A patient timeline.** `GET /api/patients/{id}/timeline`: one paged, read-only list over the
  append-only versions (observations, results, allergies, referrals, adjustments, amendments, deaths), newest first,
  each item with kind, author, time and a link to the record; consent and role views applied per item, as each record's
  own read applies them; audited as one read. No new store. **Acceptance:** an item hidden by consent or a role view is
  absent with nothing saying what it was; the timeline and the separate reads agree; a hazard row.
- [ ] **TL-3 (M, clinical) — Task rules.** **Rules and store built 2026-11-17** (`task_rules.rs` and `task_rules.toml` in the domain crate, `tasks_store.rs`, migration 40, `tests/tasks_store.rs`, H-059; spec `spec/clinical-workflows/task-rules.md`), with TL-4's reminder decisions and TL-14's all-or-nothing writes and duplicate refusal. **Results raise their events 2026-11-18:** filing a result raises `result-filed` and a new sign-off `result-signed-off`, in the route's transaction (`tasks_store::raise`, cancel then make); the site's holidays are `EPR_SITE_HOLIDAYS`, checked at start-up with the built-in rules. **Observations too, 2026-11-18:** `observation-out-of-range` on a new observation, or a version out of range where the last was not, and `observation-entered-in-error` with the facts as they were. **Referrals too, 2026-11-18:** `referral-stepped` (state, priority) on a request and each step, `referral-closed` (state) at an end; through the routes and the inbound referral feed alike. **Routes, 2026-11-18:** `GET /api/tasks?team=`, `POST /api/tasks/{task_id}/close`, `POST /api/tasks/dry-run` (resource `Tasks`; a team is a role, assumed, OQ-TL3; the service starts only if every built-in rule's team is a role); `tests/http_tasks.rs`. **Reminder sender, 2026-11-18:** `task_reminders.rs`, every `EPR_TASK_REMINDER_MINUTES` (off unless set, warned at start-up), each reminder decided once; the list shows `reminded_on`. **A result's later versions, 2026-11-18:** `result-entered-in-error` (new event) cancels what the result made; an amended or corrected version newly abnormal raises `result-filed`; the built-in draft is cancelled by both sign-off and entered in error. **A site's rules file, 2026-11-18:** `EPR_TASK_RULES_FILE` replaces the built-in drafts, checked the same way at start-up. **Screen, 2026-11-18:** `/tasks` in the UI (team chosen from the staff roles, due and overdue on the site's day, reminded, link to the record, close with a reason). **Built; not ticked:** the acceptance needs OQ-TL1 (who approves a rule) answered before any rule is live, and OQ-TL3 (is a team a role) is assumed. Versioned rules held as data, like the suspicion pathways: an event (a result
  filed, a referral step, an observation out of range, an adjustment due) and conditions create a task for a team, due
  after a number of working days on the site's calendar and time zone, with reminders. A rule creates tasks only: it
  never messages a patient, never changes the record. A dry run shows what a rule would create. Builds on CA-6 and PC-3.
  **Acceptance:** a rule that names anything but a task is refused when loaded; weekends and site holidays move due
  dates; every task says which rule and version made it; a hazard row; OQ-TL1 answered before any rule is live.
- [ ] **TL-4 (S, clinical) — Cancel conditions and skip-if-passed.** Every scheduled reminder (TL-3's, the referral
  timeouts') can carry conditions that cancel it and a rule for a reminder whose time passed while the service was down;
  a cancelled one records why and by whom (a person or a rule: Tellescope's `cancelReason` and `cancelledBy`). **Acceptance:** after a simulated downtime, reminders
  whose reason has gone are cancelled with a reason, the rest fire once; nothing is deleted.
- [ ] **TL-5 (M) — A changes feed for integrators.** `?since=<cursor>` over each append-only table's versions, in commit
  order, with the same consent, role and audit rules as a read. **Acceptance:** a consumer that stops and resumes from
  its cursor misses and repeats nothing; a version hidden from the caller is skipped without a hint.
- [ ] **TL-6 (S) — Signed deliveries, and no silent writes.** Extends IO-6: each subscription has a secret and every
  delivery is signed (HMAC-SHA-256 over the body and a time); no request can ask that a clinical write raise no event.
  **Acceptance:** a tampered or replayed delivery fails the receiver's check in a test; the route census finds no
  suppression flag.
- [ ] **TL-7 (M) — One-time booking links.** For CA-4: a link to book one appointment type, single use and expiring, on
  the rules `link_token.rs` already enforces. **Acceptance:** a used or expired link is refused; the booking is audited
  under the link, not a person.
- [ ] **TL-8 (M, clinical) — AI summary boundary.** For DO-6: a summary shows, for every sentence, the record items it was
  drawn from, is labelled a draft, and is filed only by a person who has read it. **Acceptance:** a sentence with no
  source is refused; a filed summary names who filed it; a hazard row.
- [x] **TL-9 (S) — A documented sandbox.** **Done 2026-11-18:** `operations/sandbox/dataset.json` (24 patients, `Sandbox` family names, 999-range national numbers that pass modulus 11, observations and allergies) and `node scripts/sandbox/load.mjs --yes-this-is-a-sandbox` (through the API, re-runnable, refuses without the flag or with data that is not plainly synthetic); tested in `docs-load-harness` and once against a real service. A synthetic dataset and a script that loads it into a fresh deployment, for
  integrators and training, with no real person in it. **Acceptance:** one command makes a usable sandbox; the data
  passes the identifier and name checks for synthetic data.
- [x] **TL-10 (S, decision, clinical) — Access by licensed jurisdiction.** **Decided 2026-11-17 by the maintainer: yes**, a target deployment needs it (OQ-TL2 answered); building it is TL-15. Decide (OQ-TL2) whether any target deployment
  must limit a clinician to patients in the jurisdictions where they are licensed, as US telehealth can require.
  **Acceptance:** a recorded decision; if yes, a policy rule and its tests in a later task.
- [ ] **TL-15 (M, clinical) — Access limited by licensed jurisdiction.** TL-10 decided yes. A clinician holds a list
  of jurisdictions they are licensed in (from the identity provider's token or a site registry: to decide), a patient
  has a jurisdiction where care is delivered (their address's region, or the encounter's location: to decide), and the
  policy refuses a clinical read or write across them, except break-the-glass, which records it. Off unless a
  deployment turns it on; a pack names the jurisdiction scheme (US states, other regions). **Acceptance:** a licensed
  clinician reads, an unlicensed one is refused with an audited reason, break-the-glass works and is flagged, a patient
  with no jurisdiction is refused rather than allowed when the rule is on, and a hazard row.
- [x] **TL-11 (S) — Write-only secrets.** **Done 2026-11-19:** `tests/openapi_census.rs` refuses a secret-named field (a whole word: secret, password, passphrase, token, hash, salt, credential, key) in any response schema, `$ref`s followed, except `IssuedToken.token`, and a planted one is caught; `POST /api/tokens` no longer takes an `Idempotency-Key` (`idempotency::SHOWN_ONCE`): before, a keyed issue kept the token in clear in `axa_idempotency` for a day and a retry replayed it. `tests/http_api_tokens.rs` checks the list, describe, revoke and a keyed retry carry no token and the idempotency store holds none. **Not verified:** logs (no test reads them; the token routes log only a token's id). Any secret the service stores (a subscription's signing secret, an
  integration token) is shown once when made and never returned by any read, export or log. **Acceptance:** a census
  over the OpenAPI document finds no secret-named field in any response schema; a test reads every route that lists one
  and finds no secret.
- [ ] **TL-12 (S/M, clinical) — AI governance.** For DO-6 and TL-8: an AI configuration names its approvers, is off
  until approved, has a spending cap, and keeps versions as other records do; each call records model, version, token
  counts, latency and cost, never its content in a log. **Acceptance:** an unapproved or over-cap configuration is
  refused; the cost record exists for every call in a test.
- [x] **TL-13 (S, clinical) — Explicit updates and stated list limits.** **Done 2026-11-19:** every OpenAPI array schema has `maxItems` (a field's smaller domain maximum, otherwise 1,000), with a census and a planted omission; `list_limits` refuses a JSON request recursively before its handler when any array exceeds 1,000, as 422 naming the dotted field and the limit, with tests at and over the boundary. Updates remain whole versions; there is no PATCH, and the census requires a future one to state `absent` keeps, `null` clears and arrays never append implicitly. H-060. Updates stay whole new versions; if a PATCH is
  ever added, an absent field and `null` differ (axa's `Patch<T>`) and nothing appends implicitly. Every list in the
  OpenAPI document states a maximum. **Acceptance:** a census fails on a list schema without `maxItems`; a request over
  the limit is a 422 naming the field.
- [x] **TL-14 (S, clinical) — All-or-nothing task rules, no duplicates.** **Done 2026-11-18:** tasks are written in the writer's transaction (`tasks_store::raise`), and `tests/tasks_store.rs::a_failure_in_a_rules_second_action_leaves_no_first_task_and_no_result` forces the second of two rules to fail: neither task nor the result is kept, and with the fault gone the same write makes both; a duplicate rule fails the load naming both (`task_rules` tests). For TL-3: a rule's actions are written in
  one transaction with their audit rows, or none are; a rule with the same event, conditions and action as another is
  refused when rules load. **Acceptance:** a failure in the second action leaves no first task; a duplicate fails the
  load naming both rules.

- [ ] **QA-17 (L, in progress) — Arithmetic that cannot panic or wrap (`spec/rust-checked-arithmetic/index.md`, `RCA-*`).** Opened 2026-11-22. The maintainer's spec is the rule (checked operations; `unwrap_or` only with a declared fallback; no `saturating_*`, `wrapping_*`, `sum`, `as`); `spec/arithmetic-figures/index.md` declares each fallback (`ARITH-n`). Convert a module at a time and deny `arithmetic_side_effects` in it (RCA-ENF-3). **Done 2026-11-22:** the `saturating_*` and `sum()` sites in production code (`clock::days`, `pathways::plan`, `privacy::suppress`, `policy::masked`); date arithmetic through `clock::{days, add_days, sub_days}`; `Request::due` and `overdue` return `Option`. **Measured 2026-11-22 (service and domain, RCA-ENF-1 lints, warnings):** 94 `arithmetic_side_effects`, 43 `default_numeric_fallback`, 16 `integer_division`, 13 `string_slice`, 4 `as_conversions`, 3 `cast_possible_wrap`, 2 `modulo_arithmetic`, 1 `float_arithmetic`; most in `mllp.rs` (24), `interop/hl7_adt.rs` (16), `task_rules.rs` (13), `consent.rs` (10), `audit.rs`, `allergies.rs` (9 each), `pg_time.rs` (8), `relationships.rs` (7). **Done 2026-11-22 (second pass):** `overflow-checks = true` in the release profile of the service and the matcher (RCA-ENF-4); RCA-ENF-2 `disallowed-methods` and `disallowed-types` in the service's `clippy.toml` (all but `unwrap_or_default`); the gate `service-checked-arithmetic` (`scripts/check-checked-arithmetic.py`, RCA-ENF-5 and 7, with a shrinking list of known hits); `EPR_BREAK_GLASS_REVIEW_HOURS` and `EPR_OBSERVATION_LATE_DAYS` fail start-up when set wrongly instead of using the default (RCA-IN-4). **Production code of the service workspace now passes the arithmetic, conversion and `allow_attributes` lints of RCA-ENF-1 (2026-11-23), enforced by the gate `service-clippy-arithmetic` on `--lib --bins`; not by `[workspace.lints]`, since `--all-targets` would apply them to tests, which may use plain operators (RCA-SCOPE-4) and clippy cannot allow these lints in tests only. About 820 hits remain in tests and benchmarks; the matcher crate is not covered. `float_arithmetic` is left off, as the spec says for crates allowed floats (the histogram sum is checked finite).** **Module `interop/hl7_adt.rs` (service) denies them too: no slicing or `+`/`*` in the offset and birth-date readers.** **Module `mllp.rs` (service) denies them too: `hl7_timestamp` uses `jiff` and returns `None` for a time it cannot hold (the hand-written calendar is gone), the listener's clock is `Option` and an unreadable clock closes the connection unanswered, `take_frame` adds with `checked_add`, and `frame` no longer pre-sizes by `len + 3`.** **Module `metrics.rs` (service) denies them too; a count that overflows `u64` makes `/metrics` answer 500 naming the metric (decided 2026-11-22; no fallback declared).** **Modules `api_tokens_store.rs`, `photos_store.rs` and `task_reminders.rs` (service) deny them too: a stored token time before 1970 is an error (it was the epoch), the token expiry is a checked sum, and the reminder counts are checked.** **Modules `pg_time.rs` and `relationships.rs` (service) deny them too: `to_pg_micros` returns an error instead of moving an out-of-range time to `i64::MIN` or `MAX`, and the relationship append uses `next_version`.** **Module `audit.rs` (service) denies them too: the verification counters use a checked `bump` and an overflow is an error, an anchor whose first id is 0 or less is reported broken, and the instant check uses `get(..10)`.** **Module `allergies.rs` (service) denies them too, with `store::next_version` (a checked next version) for the version append; the same helper is used by `patients_store`, `consents_store`, `links`, `tasks_store`, `referrals_store`, `watch_list_store`, `death_store` and `suspicions_store` (those modules do not yet deny the lints).** **Module `consent.rs` (domain) denies the same lints too (its hand-written `days_from_civil` is replaced by `jiff` civil-day counting).** **Module `task_rules.rs` (domain) denies `arithmetic_side_effects`, `default_numeric_fallback`, `integer_division`, `modulo_arithmetic`, `as_conversions`, `string_slice` from 2026-11-22 (RCA-ENF-3); the other modules are not yet.** **Not done:** the other sites; (`Option::unwrap_or_default` is now banned in the service's `clippy.toml`; its 51 sites each say the empty value, and the two `mllp.rs` slice reads that could only fail by a broken invariant now return an error. Checked 2026-11-23: a FHIR patient whose `name`, `address` or `given` has the wrong shape is already refused by the typed parse (test added); `er7`'s `query` fails only for a malformed path, never for an absent field, and every path in `hl7_adt.rs` is ours, so `get` cannot hide sender data); **the matcher crate production code passes the same lints (2026-11-23), gate `matcher-clippy-arithmetic`, and has a `clippy.toml` (sums are folds, `total`, checked finite when the weights are validated; counts are `count`, with no `as`)**; the known hits in the grep gate (`permission::required`, `authz`); edge-value tests for the converted functions beyond `clock`. **Acceptance:** the lints of RCA-ENF-1 are denied for production code of every crate and the gate passes (the service and the matcher: done for `--lib`; the matcher's tests and benchmarks are not linted for arithmetic).
- [ ] **QA-16 (L) — Boot tests from given settings, with no process environment (axa 0.21, TST-11).** Opened 2026-11-21.
  `App` implements `TestApp::boot_test_with(lookup)`, and the 32 test files that call `std::env::set_var` (126 calls, one
  process per file today, each with an `unsafe` block) pass their settings to `axa_test::request_with` instead, so the
  files can share one test program (LC-15) and run in parallel. **Needs first:** the 23 `std::env::var` reads in `src/`
  (audit keys, auth, rate limit, outbox, lockout, referral timeouts and the rest) read through one lookup carried in the
  context, and the existing `from_lookup` constructors (`feed_health`, `mllp`) are the pattern. **Acceptance:** no test
  sets process environment; a setting a test names reaches every reader (a test that names one and sees it ignored fails);
  `boot_test_with` refusing a service that reads the process environment stays true. **Not started.**
  **Finding 2026-11-22 (read the code, changed none):** the 23 reads are the smaller part. Eleven settings land in
  process-wide `OnceLock`s that the first boot fills and later boots cannot change: `auth` (verifier, Keycloak,
  `REQUIRE_AUTH`, token pool), `audit` (the chain and the server address), `referral_timeouts`, `tasks_store`
  (site rules), `feed_health` and `adt_feed`. A lookup passed to `boot_test_with` would be ignored by every boot after
  the first in a program, which is exactly the failure the acceptance forbids, and it is why 43 `[[test]]` entries
  exist. So the work has three stages, each its own commit: (1) route every read through one `Settings` lookup
  (mechanical, no behaviour change); (2) move each `OnceLock` into the app's context or a shared store keyed by it,
  which changes the signatures of the auth and audit calls made from middleware that holds no context (the real
  cost); (3) implement `boot_test_with` and move the 32 test files over. Stage 1 alone does not make one test
  program possible.
  **Stage 2 progress 2026-11-23:** in `Runtime` now: the audit chain and server address, `referral_timeouts`, the site
  task rules (`tasks_store::rules()` returns `Rules`, the site's or the catalogue, not a `&'static`), the listener's
  feed identity and the feed health feed (`Running::start` and `feed_health::run_loop` take the runtime, since a
  spawned task has no task-local). **Still process-wide:** `auth` (verifier, Keycloak, `REQUIRE_AUTH`, token pool), and
  the domain crate's `site::ZONE`, `site::HOLIDAYS` and `permission::REQUIRED`: the domain has no `Runtime`, so each
  needs the value passed in or a trait. `tests/http_feed_health.rs` is still its own `[[test]]`.

## Dependency 2026-11-17 — axa 0.19

axa 0.18.0 (2026-11-17 11:42 UTC) and 0.19.0 (14:35 UTC) and axa-test 0.9.0 and 0.10.0 are inside the two-day
cooldown, which cargo 1.100 now enforces (`registry.global-min-publish-age` in the maintainer's own cargo settings);
**the maintainer approved the exception on 2026-11-17.** The update was resolved with the minimum lifted for that one
command (`--config 'registry.global-min-publish-age="0 days"'`); the settings are unchanged. Upgrade guides:
`help/upgrading-to-0.18/index.md` and `help/upgrading-to-0.19/index.md` in the axa crate.

- [x] **AX-17 (S) — Upgrade to axa 0.19.** **Done 2026-11-17:** `axa` 0.19 and `axa-test` 0.10; no code change. The
  lockfile moves `axa-postgres-job-queue` to 0.6.0 and adds jiff 1.0 (with `jiff-core`, `jiff-sqlx`, `jiff-static`),
  which axa's queue now uses in place of chrono; croner and sqlx's `chrono` feature are gone. 0.18's changes are to
  axa's HTTP client, which the service does not use. **jiff 1.0 the same day:** the maintainer approved `jiff-tzdb` 1.0
  inside its cooldown, and the service and the domain crate moved to jiff 1.0 (`to_zoned` is now
  `to_zoned_datetime`). **Not done:** jiff 0.2 stays in the tree through `serde_with` (used by `fhir` and
  `axum-keycloak-auth`); `pg_time.rs` could give way to `jiff-sqlx`.

## Dependency 2026-11-27 — axa 0.24.1

axa 0.24.1 and axa-test 0.15.1 (both 2026-11-27) are inside the two-day cooldown; **the maintainer approved the exception
on 2026-11-27.**

- [x] **AX-19 (S) — Upgrade to axa 0.24.1.** **Done 2026-11-27:** `axa` 0.24.1 and `axa-test` 0.15.1 (0.15 is the one for
  axa 0.24); only those two lock entries moved. `App::run` uses the new `Cli::environment`, `axa::cli::answer` and
  `Cli::config` in place of the dispatch written by hand. **Not taken:** `Tasks::run_or_list`, as the service registers no
  tasks; `Settings::retired` and `refuse`, as the service renames no setting.

## Dependency 2026-11-17 — axa 0.20

axa 0.20.0 and axa-test 0.11.0 (both 2026-11-17) are inside the two-day cooldown; **the maintainer approved the
exception on 2026-11-17**, and the update was resolved with the minimum lifted for that one command, as for AX-17.
Upgrade guide: `help/upgrading-to-0.20/index.md` in the axa crate.

- [x] **AX-18 (S) — Upgrade to axa 0.20.** **Done 2026-11-17:** `axa` 0.20 and `axa-test` 0.11; no code change. The one
  breaking change makes Zstd compression an opt-in `zstd` feature; the service neither takes nor sends Zstd, so it is
  left off, and the lockfile drops `zstd`, `zstd-safe`, `zstd-sys` (a C library) and `jobserver`. A request body in
  Zstd is now a 415 and a caller asking only for Zstd gets an uncompressed answer; gzip, Brotli and deflate are
  unchanged.

## Quality 2026-11-17 — criterion benchmarks for the domain, tarpaulin for coverage

The maintainer asked for benchmarking with `criterion` and coverage with `tarpaulin`. Both crates already benchmarked
with criterion 0.8.2 (the latest); coverage used `cargo-llvm-cov`.

- [x] **QA-13 (S) — Domain benchmarks.** **Done 2026-11-17:** `electronic-patient-record-domain/benches/domain.rs`
  (criterion, a workspace dev dependency): the policy, consent and observation benchmarks moved from the service's
  `benches/service.rs`, so changing one rebuilds only the domain crate, and new ones for the task rules (TL-3): the file
  checked with 1, 10 and 50 rules, `plan` (the dry run) over 1, 10 and 50, 60 working days across a holiday season, a
  late reminder's decision. The `service-bench` gate runs both. **Not done:** no quiet-machine measurement (one run at a
  load average of 37); checking 50 rules takes about 15 times as long as 10, since the duplicate check (TL-14) compares
  every pair; fine at tens of rules read once, to revisit if a site file grows to hundreds.
- [x] **QA-14 (S) — Coverage with cargo-llvm-cov (cargo-tarpaulin 2026-11-17 to 2026-11-29).** **Moved back to `cargo llvm-cov` 2026-11-29:** both gates run `cargo llvm-cov --locked --lcov --output-path lcov.info --fail-under-lines N` (matcher 95: 98.98 measured; service 50, `--workspace --lib`: 55.74 measured), CI installs `cargo-llvm-cov` with the `llvm-tools` component. The text below records the tarpaulin period. **Done 2026-11-17:** `coverage-matcher` and `coverage-service` run
  `cargo tarpaulin --engine llvm` in their own target directory, and CI installs `cargo-tarpaulin` in place of
  `cargo-llvm-cov` and `llvm-tools`. Floors re-set with the reason in each script: the matcher 95 (97.52 measured on CI), the
  service 36 (37.71 measured; 50 under llvm-cov). The service's figure is lower because tarpaulin leaves the tests' own
  lines out; with `--include-tests` it is 55.90, in line with llvm-cov's 53.44 on CI. CI's figures match this machine's
  (the service's exactly). **Not done:** no branch coverage (tarpaulin has none on the LLVM engine).
- [ ] **QA-15 (L, in progress) — Raise honest source-line coverage above 95%.** Requested 2026-11-19. Coverage must
  measure production source, not count test code or remove reachable code from the denominator. The matcher already
  meets the target (97.52% under the existing tarpaulin gate). The service's database-free tarpaulin baseline after
  TL-13 was 37.53% (6,070/16,173); it omits the extensive database and HTTP suites, so it is not a repository-wide
  measure. A full LLVM run exposed and fixed two suite-isolation defects in commit `1278d0a`: the dependency endpoint's
  process-wide five-second cache could cross test applications, and an audit-leak assertion could mistake digits in a
  random UUID for a disclosed clinical value. The three readiness tests and the suspicion HTTP test pass after those
  fixes. **Measurement WIP:** `kache` reused linked coverage binaries with two source-path spellings, so preliminary
  figures were rejected rather than reported as coverage; the 14.9 GiB generated LLVM target was cleaned to force a
  complete uncached relink. Five MLLP TLS cases cannot run under LLVM instrumentation because instrumented `ring`
  rejects the generated EC keys; they pass in the normal suite and must remain there. An isolated PostgreSQL 18
  container was started for the clean rerun, but host PostgreSQL clients then stopped returning while other coverage
  builds were active, so no authoritative post-fix percentage was produced. **Next:** rerun from the clean target with
  `RUSTC_WRAPPER` and `CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER` unset, all database tests on a fresh database, the five
  TLS cases excluded from instrumentation only; canonicalise duplicate paths if any remain, exclude `tests/` and
  inline `#[cfg(test)]` items, rank uncovered product lines, then add behaviour-focused tests until every project is
  above 95%. Raise the committed CI floors only after the same commands pass locally and on CI. **Not done / not
  verified:** the service and UI are not yet proved above 95%; no coverage-increasing test has landed yet; branch
  coverage remains outside QA-14's LLVM-engine measure. **2026-11-21 measurement:** the complete service run (all tests, ignored ones included, fresh database) gave 95.12 percent of lines (23,787 of 25,008) and, after more tests the same day, 95.79 (23,976 of 25,029), counting inline test code; the rest is mostly error branches that need an injected fault; the matcher is 98.43 (tarpaulin) and the UI `src/lib` lines 97.63 (see CHANGELOG). Largest remaining service gaps: `app.rs`, `mllp.rs`, `adt_feed.rs`, `audit.rs`, `controllers/fhir.rs`, `controllers/feed.rs`. **Earlier note:** **Stopped 2026-11-20 at the maintainer's request:** the
  worktree and the absent `target/llvm-cov-target` confirmed the uncached rebuild still has a clean start;
  `pg_isready` accepted `127.0.0.1:5543`, but bounded `psql` queries still did not return. A fresh isolated PostgreSQL
  18 container was started for another attempt, then removed before any coverage command ran. No source, test or
  coverage result changed in this final attempt.
  **2026-11-24 measurement (two passes, private target dir, TLS and Java-validator cases skipped):** service 95.75 percent of lines (25,647 of 26,786), so the service is above the 95 percent target; the matcher was 97.5 or more. The 1,139 lines left are mostly branches that need a failed write or a failed audit (`fhir.rs` 65, `adt_feed.rs` 53, `app.rs` 48, `audit.rs` 44, `mllp.rs` 39 and TLS handshake paths). Added this round: a sweep of every route with the pool closed (found and fixed five routes that answered 500 instead of 503), a sweep with an unknown purpose, the real `start` command, and settings-error tests. **Not done:** the UI and the mobile apps were not measured here; the CI floors were not raised; 100 percent is not reached or promised.

## Dependency 2026-11-17 — picomatch ReDoS, no fix

GHSA-fc5q-39xc-vjpf (high): `picomatch` up to 4.0.7, the latest, is open to ReDoS through repeated extglobs, and no
patched version exists. The UI's `pnpm audit --audit-level high` failed CI on it from 20c9ddb on. It reaches the UI only
through Vite (`vite`, and `tinyglobby` > `fdir`), matching the project's own globs at build and dev time;
`pnpm audit --prod` finds nothing. **The maintainer chose an ignore with a reason on 2026-11-17.**

- [ ] **DEP-2 (S) — Drop the picomatch audit ignore.** Ignored in the UI's `pnpm-workspace.yaml`
  (`auditConfig.ignoreGhsas`) with the reason and a review date of **2027-02-17**. **Acceptance:** `picomatch` 4.0.8 or
  later in the lockfile, or the review date reached and the decision made again; the ignore removed and the audit green.
  **Not done:** nothing fails when the review date passes (unlike `tests/advisory_expiry.rs` for `deny.toml`).

## Dependency 2026-11-17 — chrono is unmaintained

RUSTSEC-2026-0543 (chrono) and RUSTSEC-2026-0555 (chrono-tz), published 2026-11-17: unmaintained, no vulnerability,
no fixed version; the advisory suggests `jiff` or `time`. `cargo deny` failed CI on them. They are ignored in the
service's `deny.toml` until **2027-02-17** (`tests/advisory_expiry.rs` fails after that).

- [ ] **DEP-1 (M) — Move off chrono.** **The service's part done 2026-11-17 (the maintainer asked for jiff):** the service uses jiff 0.2 (already in the tree, with its bundled zone database) and depends on neither chrono nor chrono-tz; `clock.rs` keeps chrono's exact formats (and serde for the stored and answered fields), and the strictness of its RFC 3339 parse and of zone names; `pg_time.rs` binds jiff times to Postgres in its binary encoding, so no SQL changed; chrono-tz and its ignore are gone. **axa 0.19 (2026-11-17)** dropped chrono from everything the service builds; it is left only in the tests (axa-test's axum-test, through expect-json). **Still open:** RUSTSEC-2026-0543's ignore stays until that drops it, since `cargo deny` checks dev-dependencies too. Original: chrono is in the tree through the service (51 files under `src` and `tests`,
  the site time zone through chrono-tz, sqlx's `chrono` feature for every timestamp column), and through axa, sqlx and
  `croner` (axa's job queue). The service's own part can move to `jiff` (with `jiff-tz` for the site time zone) or
  `time`, with sqlx's matching feature; the rest waits on axa and croner. **Acceptance:** before 2027-02-17, either
  chrono is gone from `cargo tree` and both ignores are deleted, or the expiry is renewed in a commit that says what
  upstream still holds it.

## Dependency 2026-11-17 — axa 0.17

axa 0.16.0 (2026-11-16 16:06 UTC), 0.16.1 and 0.17.0 (2026-11-17 07:16 UTC) and axa-test 0.8.0 (2026-11-17 07:17 UTC)
are inside the two-day cooldown (`registry.global-min-publish-age` in the maintainer's own cargo settings); **the
maintainer approved skipping the cooldown on 2026-11-17.** Upgrade guides: `help/upgrading-to-0.16/index.md` and
`help/upgrading-to-0.17/index.md` in the axa crate.

- [x] **AX-16 (S) — Upgrade to axa 0.17.** **Done 2026-11-17:** `axa` 0.17 and `axa-test` 0.8; the service's
  `rust-version` is 1.98, which axa 0.17 needs (the matcher stays 1.97). The new `health` command is answered by
  `axa::cli::health` before anything connects. The lockfile moves `axa-idempotency-key` to 0.2.3,
  `axa-postgres-job-queue` to 0.5.1, `axa-postgres-sqlx` to 0.2.1, `axa-request-rate-limit` to 0.3.3, and adds `ppp`
  (PROXY protocol) and `thiserror` 1. Behaviour now in force: a trailing slash on a mounted path is a `308`; a
  Keycloak refusal says only `invalid token`; an empty public prefix opens nothing (the service's public paths are a
  fixed list, so nothing changes). Not adopted: `INTERNAL_PORT`, `PROXY_PROTOCOL_FROM`, `Patch`, `Form`, operator
  guards, API tokens, a shared rate limit, Tokio metrics, background migrations, `axa-test`'s OpenAPI conformance
  check; the image's health check still uses its own probe. **Acceptance:** every gate green, the OpenAPI document
  unchanged, and a CHANGELOG entry.

## Dependency 2026-11-16 — axa 0.15

axa 0.15.0 and axa-test 0.6.0 were published on 2026-11-16 at 15:00 UTC, inside the two-day cooldown
(`registry.global-min-publish-age` in the maintainer's own cargo settings); **the maintainer asked for 0.15.0 by name
on 2026-11-16**, which is taken as approving the exception. Upgrade guide: `help/upgrading-to-0.15/index.md` in the
axa crate.

- [x] **AX-15 (S) — Upgrade to axa 0.15.** **Done 2026-11-16:** `axa` 0.15 and `axa-test` 0.6 in `Cargo.toml`; the
  lockfile moves `axa-postgres-job-queue` 0.3.0 to 0.4.0 and adds `croner` 4 (cron patterns) with its build
  dependencies (`derive_builder`, `darling`, `strum`, `fnv`). No code change and no migration: 0.15's schema change is
  to the job queue's tables (`unique_key`, the `axa_queue_unique` index, `axa_schedule.cron`), and this service never
  connects the job queue (it is compiled in only because the `outbox` feature enables `queue`). Not adopted: unique
  jobs, cron schedules, `mail`, `storage`. **Acceptance:** every gate green, the OpenAPI document unchanged, and a
  CHANGELOG entry.

## Dependency 2026-11-15 — axa 0.14

axa 0.14.0 and axa-test 0.5.0 were published on 2026-11-15 at 11:29 UTC, inside the two-day cooldown
(`registry.global-min-publish-age` in the maintainer's own cargo settings); **the maintainer approved the exception on
2026-11-15.** Upgrade guide: `help/upgrading-to-0.14/index.md` in the axa crate.

- [x] **AX-14 (S) — Upgrade to axa 0.14.** **Done 2026-11-15:** `axa` 0.14 and `axa-test` 0.5 in `Cargo.toml`; the
  lockfile moves `axa-transactional-outbox` 0.3.0 to 0.4.0, `axa-postgres-job-queue` 0.2.0 to 0.3.0 and
  `axa-cursor-pagination` 0.1.1 to 0.1.2, and adds no crate. The outbox now writes a `tenant`: `outbox::enqueue`
  builds its `Event` with `tenant: None` (one site, SE-5 not built), and migration 36 adds axa's four new setup
  statements (two nullable columns, the tenant form of the fingerprint, the owed trigger), since the service uses
  `Outbox::connect_existing`, which refuses tables without them; `outbox::tests` now reads both outbox migrations.
  The two columns are in the personal-data inventory (category none, always empty). Not adopted: the tenant pieces
  (rate limit per tenant, tenant on the request span, suspended tenants, tenant-bound cursors), the webhook
  extractor. **Acceptance:** every gate green, the OpenAPI document unchanged, and a CHANGELOG entry.

## Research 2026-11-14 — clinical modules, patient portal, analytics, population health and research data

Ranked in plan.md §35. Specs only: nothing here is built, no clinician, pharmacist or data protection officer has reviewed it, and each clinical task adds its hazard rows with its first code. Each task names the existing task it refines.

### Inpatient and ambulatory workflows, and scheduling (IW, SC)

Spec: [`spec/clinical-workflows/`](spec/clinical-workflows/index.md), [`spec/scheduling/`](spec/scheduling/index.md).

- [ ] **IW-1 (M, clinical) — Encounter and location store.** Append-only `encounter_versions` and `encounter_location_versions`, and `locations` (site, ward, bed, bed status); a pure state table for admit, transfer and discharge and their cancels; routes under `/api/patients/{id}/encounters` and `/api/wards/{id}/patients`; policy resource `Encounter`, audit in the same transaction; hazard rows with the code. Refines CA-1. **Acceptance:** the state-table test covers every event from every state; triggers refuse update, delete and truncate; a second patient in an occupied bed is refused; a cancel is a new row; ending an encounter changes no pathway; an encounter works with no `EpisodeOfCare`.
- [ ] **IW-2 (S, clinical) — Responsible team on acceptance.** A recorded responsible team and clinician, changed only by acceptance from the receiving team. Refines CA-1 and CA-2. **Acceptance:** after a transfer request with no acceptance the sending team is still responsible; the care-relationship access check is unchanged.
- [ ] **IW-3 (M, clinical) — Handover list and I-PASS note.** Ward or team list from IW-1; a signed note on I-PASS headings quoting observations and results read-only with their times; the receiver acknowledges by name. Refines EM-13 and CA-6. **Acceptance:** a patient with an overdue task, a pending abnormal result or an unacknowledged note stays on the list (fake clock); a signed note takes only addenda.
- [ ] **IW-4 (M, clinical) — Follow-up actions as tracked steps.** Requested actions in a discharge summary or clinic letter are structured items with an owner and a due window, each making a booking request (SC-2). Refines EM-8 and CA-2. **Acceptance:** free-text-only follow-up is flagged "not tracked"; a step unbooked past its window stays on the owner's worklist until booked or closed with a named person's reason.
- [ ] **IW-5 (S, clinical) — Results after discharge are owned.** Refines OR-4 and EM-8. **Acceptance:** a result filed after the encounter ends goes to the named ordering or owning clinician's worklist, not only the ward's.
- [ ] **IW-6 (M, clinical) — Bed board.** Beds by ward with status, isolation, expected date of discharge with its history, an outlier flag, a decided-to-admit list with time since decision, and occupancy. Refines EM-5. **Acceptance:** isolation shows under every filter; the board follows admit, transfer and discharge; no occupancy threshold colour unless configured.
- [ ] **IW-7 (S, clinical) — Clinic outcome is mandatory.** Refines CA-1. **Acceptance:** an ambulatory encounter cannot close without an outcome; a missing outcome is listed, never defaulted to "discharged".
- [ ] **IW-8 (S) — Read ADT A02, A03, A11, A12 and A13.** Drive IW-1 when a PAS is present. Refines OR-3. **Acceptance:** each message maps to an IW-1 event; unknown locations get `AE` with a reason.
- [ ] **SC-1 (M, clinical) — Appointment store and state table.** Append-only schedule, slot and appointment versions on the FHIR statuses; a reason and who cancelled required for cancelled and no-show. Refines CA-4. **Acceptance:** double booking refused; overbooking only where configured, with a reason, audited; final states stay final; triggers refuse update and delete.
- [ ] **SC-2 (M, clinical) — Follow-up-due list and booking.** A follow-up-due worklist and booking from it, linked to the request. Refines CA-4 and CA-6. **Acceptance:** an item past its window appears (fake clock); a provider cancellation restores the original due date and priority.
- [ ] **SC-3 (S, clinical) — DNA and "was not brought".** Refines CA-4. **Acceptance:** a no-show stays on the clinic worklist until a clinician records the next step; no automatic discharge after N DNAs; "was not brought" offered for under-18s where the deployment's policy says so.
- [ ] **SC-4 (M) — Clinic templates.** Sessions, slot types and recurrence, with a preview. Refines CA-4. **Acceptance:** a template change never removes or moves a booked slot, and affected bookings are listed.
- [ ] **SC-5 (M, clinical) — Reminders with delivery status.** Refines CA-4. **Acceptance:** a reminder email is sent in a test; each send has a status and a failed send shows on the clinic list; content holds no diagnosis beyond configuration; a patient with no contact detail is listed.
- [ ] **SC-6 (M) — Scheduling port.** On IHE `$find`/`$book`, with the minimal scheduler as one implementation and SIU inbound as another. Refines PA-1 and CA-5. **Acceptance:** the same contract tests pass against both; a PAS-sourced appointment shows its last-read time and is marked stale past the limit.
- [ ] **SC-7 (S, clinical) — No-show prediction guard.** **Acceptance:** prediction-driven overbooking is off by default; when on, waiting time by equity group is reported.

### Clinical documentation and order entry (CN, OE)

Spec: [`spec/clinical-documentation/`](spec/clinical-documentation/index.md), [`spec/order-entry/`](spec/order-entry/index.md).

- [ ] **CN-1 (M, clinical) — Progress notes, first slice.** `note_versions` and `note_current`, append-only by trigger, policy resource `Composition`; routes to list, draft, edit a draft with `expected_version`, sign `{version}`, add an addendum and mark entered-in-error `{reason}`; a Notes section on the patient page. Refines DO-1. **Acceptance:** editing a signed note is 409; an addendum is a new signed note; signing a stale version is 409 with the current one; entered-in-error is final; every route is audited without note text (census test); the hazard row lands in the same commit.
- [ ] **CN-2 (M, clinical) — Block provenance and copied share.** Each block has a kind (`typed`, `copied`, `imported`, `template`, `ai-drafted`) and a source reference. Refines DO-2. **Acceptance:** a copied block keeps its source note and version; the copied share is unit-tested; unknown sources report `null` with `source-unknown`.
- [ ] **CN-3 (S, clinical) — Co-signature.** Note types per role configured to need co-signature. Refines DO-1. **Acceptance:** an uncosigned note shows "awaiting co-signature"; the author cannot co-sign; the co-signer signs the same version.
- [ ] **CN-4 (M, clinical) — Note templates as packs.** Id, version, approver and day, like assessment forms; a note records its template version. Refines DO-1 and DO-3. **Acceptance:** a bad catalogue is refused at build; a draft template is marked as a draft.
- [ ] **CN-5 (M, clinical) — AI-drafted content boundary.** Refines DO-6. **Acceptance:** a note with an unreviewed `ai-drafted` block cannot be signed; provenance names the tool and version and survives signing and amendment.
- [ ] **CN-6 (L, clinical) — Discharge summary on the PRSB headings.** Refines EM-8; depends on RC-10. **Acceptance:** not sent unsigned or with medicines not reconciled; an amendment notifies every receiver.
- [ ] **CN-7 (S, clinical) — Clinic letter to the patient.** Refines EM-8. **Acceptance:** addressee and copies recorded; a letter amended after sending is resent marked as replacing the earlier one.
- [ ] **OE-1 (L, clinical) — Lab orders, first slice.** `order_versions` and `order_current`, append-only, policy resource `ServiceRequest`; drafts grouped by requisition; sign names the versions and the patient; revoke and entered-in-error. Refines OR-1. **Acceptance:** the state table refuses illegal transitions; a signed order is never edited (a change is a replacement); sign p95 at most 2 s; every state change audited; the hazard row lands in the same commit.
- [ ] **OE-2 (S, clinical) — Wrong-patient guard and measure.** Identity re-entry after a patient switch within N seconds; retract-and-reorder count from stored data. Refines OR-1 and OR-7. **Acceptance:** a fake-clock test refuses a sign without re-entry; the seeded count matches.
- [ ] **OE-3 (M, clinical) — Results linked to their order.** Optional order id on result versions (an added column); routing to the orderer, then the team, then a fallback queue; the step closes only on sign-off. Refines OR-4. **Acceptance:** a result for an order with no current clinician lands in the fallback queue; the order completes only after sign-off.
- [ ] **OE-4 (M, clinical) — Order catalogue and order sets as data.** Refines OR-2. **Acceptance:** applying a set creates drafts only; each order records its catalogue entry and set versions.
- [ ] **OE-5 (M, clinical) — Built-in allergy and duplicate checks at order-select.** Refines OR-6. **Acceptance:** a penicillin allergy fires on an amoxicillin order (terminology fixture); a test with no configured duplicate window does not claim to be checked.
- [ ] **OE-6 (L, clinical) — CDS Hooks order-select and order-sign client with stored feedback.** Refines OR-5. **Acceptance:** cards render at their tier; overrides stored with their reason; on a timeout the sign proceeds and records "external checks not run: timeout".
- [ ] **OE-7 (L, clinical) — Lab order message out and result in.** OML^O21 or ORM^O01 out, ORU^R01 in, placer and filler numbers; a cancel is a request until the filler confirms. Refines OR-3. **Acceptance:** a sample corpus round-trips; an unmatched ORU is queued, never dropped.
- [ ] **OE-8 (L, clinical) — Inpatient medication orders.** After EM-2 and RC-10; see MA-1. Refines OR-1. **Acceptance:** written with a pharmacist; not started before OE-1 to OE-5.

### Nursing flowsheets and medication administration (NF, MA)

Spec: [`spec/nursing-flowsheets/`](spec/nursing-flowsheets/index.md), [`spec/medication-administration/`](spec/medication-administration/index.md).

- [ ] **NF-1 (S, clinical) — Observation kinds NEWS2 needs.** Level of consciousness (ACVPU, with new confusion and "novelty unknown") and inspired oxygen (air or oxygen, device, flow) as observation kinds, and the absent reason "unable to obtain despite equipment". Refines RC-6 and DO-5. **Acceptance:** each kind is stored, versioned and exported in FHIR; a blank needs a reason; unknown-novelty confusion is its own value.
- [ ] **NF-2 (M, clinical) — NEWS2 score, pure.** Components, total, `complete`, `missing`, band and rule version from the standing measurements, no I/O. Refines DO-5. **Acceptance:** reference cases cover every band edge, both scales and each single-parameter 3; a missing parameter gives `complete: false` and never 0; no score under 16 or in pregnancy; the hazard rows land in the same commit.
- [ ] **NF-3 (M, clinical) — Monitoring plan and Scale 2 decision.** Append-only plan with frequency, the Scale 2 decision (author, reason, confirmed hypercapnia) and individual thresholds with a review date. Refines DO-5. **Acceptance:** Scale 2 is never used without a recorded decision; a plan past its review date is listed.
- [ ] **NF-4 (M, clinical) — Escalation record.** Who raised it, the responder role, the time and the response; open until answered; may be raised on concern with no score. Refines DO-5 and EM-13. **Acceptance:** an unanswered escalation stays on the ward list (fake clock); a concern-only escalation is accepted.
- [ ] **NF-5 (M, clinical) — Flowsheet grid, read-only.** 24 hours of observations with the score row, "incomplete" in words and the scale named. Refines DO-5. **Acceptance:** stubbed Playwright with axe; a missing cell shows its reason.
- [ ] **NF-6 (M, clinical) — Fluid balance.** As EM-4. **Acceptance:** a gap is "not recorded"; a total over a gap is labelled partial; totals match a seeded chart.
- [ ] **NF-7 (M, clinical) — Assessment scoring and due times.** Scores for licensed tools once OQ-M2 and OQ-WL2 are answered; admission due time; repeat on interval or trigger. Refines EM-3 and WL-3. **Acceptance:** a blank item is "not assessed" and the total is labelled incomplete; an overdue assessment shows on the ward list.
- [ ] **NF-8 (M, clinical) — Ward list.** Latest NEWS2, trend, incomplete marker, observations overdue, open escalations. Refines EM-13. **Acceptance:** a patient with an open escalation or an overdue set cannot drop off the list.
- [ ] **NF-9 (S, clinical) — Device readings excluded from the score.** Implements WL-10 in the score. Refines EM-11. **Acceptance:** an unvalidated reading never changes NEWS2.
- [ ] **MA-1 (L, clinical) — Medication orders.** Append-only `MedicationRequest`: coded medicine, dose, route, timing, PRN reason and 24-hour maximum, time-critical flag, verified or unverified. Refines EM-2, RC-5 and OR-1. **Acceptance:** an unverified order is labelled everywhere; a stop is a new version with a reason.
- [ ] **MA-2 (M, clinical) — Dose states, pure.** With a fake clock each dose has one state: due, overdue-not-recorded, given, not-given(reason), stopped or prn-available. Refines EM-2. **Acceptance:** a property test shows no event sequence makes a not-done dose read as given; a time-critical dose goes overdue at its own window.
- [ ] **MA-3 (L, clinical) — Record an administration.** Given or not given with a coded reason, time, giver and scan flags; a second administration of the same dose is refused; append-only. Refines EM-2. **Acceptance:** EM-2's acceptance; the hazard rows land in the same commit.
- [ ] **MA-4 (M, clinical) — PRN maximum and controlled-drug witness.** **Acceptance:** a dose over the 24-hour maximum is blocked without an override reason; a witness who is the giver is refused.
- [ ] **MA-5 (L, clinical) — Bedside scanning.** GS1 wristband and medicine scans (GTIN, batch, expiry), typed fallback, closed-list reasons; settles OQ-M3. **Acceptance:** a wrong wristband blocks the chart; an expired batch blocks the dose; the non-scan rate is reportable per ward.
- [ ] **MA-6 (M, clinical) — Omitted and delayed dose report.** By ward and medicine, time-critical first. **Acceptance:** a seeded set gives the expected counts; "not recorded" is reported apart from "not given".
- [ ] **MA-7 (M, clinical) — Read-only drug chart screen.** **Acceptance:** stubbed Playwright with axe; each state in words.
- [ ] **MA-8 (M, clinical, post-1.0) — Infusions and pumps.** Refines EM-11. **Acceptance:** a spike and a regulatory note (OQ-6).

### Patient portal: results, messages, booking, bills and sharing (PP)

Spec: [`spec/patient-portal/`](spec/patient-portal/index.md).

- [ ] **PP-1 (M, clinical) — Result release rules.** A deployment pack table maps each kind of result (and label) to `immediate`, `after-sign-off`, `after-delay(N days)` or `never-online`, with the source of each row. A result with no rule is held, with a reason, and goes on a staff worklist. A US pack refuses a blanket hold; a single hold needs a named clinician, a reason and an end date. Refines OR-4 and CA-5. **Acceptance:** fake-clock tests release `after-delay` on time; a result with no rule is held and listed; the US pack checker refuses a blanket hold.
- [ ] **PP-2 (M, clinical) — Patient results view.** `/my-record` lists released results: status, version, sign-off in words, the range or "No reference range was sent", and "withdrawn on DATE" for entered-in-error. Every view is audited under `patient-access`. Refines CA-5 and OR-4. **Acceptance:** an unsigned result shows "not yet reviewed"; an unreleased result is absent and a 403 is audited; axe passes.
- [ ] **PP-3 (M, clinical) — Proxy scopes and adolescent confidentiality.** Scopes `results`, `messages`, `appointments`, `billing` and `share`. At the pack's review age a parental proxy's scopes are cut to the reduced set and a review task is raised. Items labelled `adolescent-confidential` are never shown, counted, messaged or shared to a proxy. A proxy view always says it does not show everything. Refines PA-5 and CA-5. **Acceptance:** CA-5's acceptance; a fake-clock birthday test cuts scopes; a JSON scan finds no confidential item in a proxy response.
- [ ] **PP-4 (L, clinical) — Patient messaging to a team.** Append-only `Communication` from a patient or proxy to a team with a current care relationship, into the CA-6 inbox. Every compose screen shows a configured, non-blank emergency text and reply time. Unacted messages escalate. No edit or delete. Refines CA-5 and CA-6. **Acceptance:** fake-clock escalation; a message to a team without a relationship is refused; a compose screen without the emergency text fails a test.
- [ ] **PP-5 (S, clinical) — Appointments read through the port.** Read-only list with an "as of" time; a failed read says it could not load, never "none"; reasonable adjustments shown beside each. Refines CA-4, CA-5 and PA-1. **Acceptance:** a stub port's failure shows the error text; adjustments show beside the appointment.
- [ ] **PP-6 (M, clinical) — Record shares.** A share has a scope, a recipient type and a required end, is recorded as a consent, checked at each read and logged on each use; a code is voided after N failed checks. Refines SE-2, SE-6 and IO-2. **Acceptance:** an expired or ended share is refused (fake clock); each read appears in the access log with the share id.
- [ ] **PP-7 (M) — IPS download for the patient.** From `/my-record`. Refines IO-5 and IO-8. **Acceptance:** the IPS validates against the IG; the download is in the access log.
- [ ] **PP-8 (S) — Billing boundary.** Billing is a separate system; the portal offers a configured link, hidden when unset; the EPR stores no price, balance or card data. Refines CA-5 and spec/02. **Acceptance:** with no billing configuration the section is absent (not "0 owed"); a census finds no payment field in migrations.
- [ ] **PP-9 (S, clinical) — Portal hazards.** Add the page's hazards PP-H1 to PP-H10 to the hazard log with the first code. Refines AS-1. **Acceptance:** rows exist with status open.
- [ ] **PP-10 (M) — Portal equity measure.** Use, offer and reply times by age, sex, ethnicity and deprivation band where recorded; unrecorded is null with a reason. **Acceptance:** the report runs on demo data; missing groups show null with a reason.

### Analytics model: operational reports and ad hoc exploration (AN)

Spec: [`spec/analytics/`](spec/analytics/index.md).

- [ ] **AN-1 (S) — Analytics architecture decision.** A reporting database plus an exploration environment; no analyst on the primary or a standby; no write-back; settle OQ-AN1 and OQ-AN2. **Acceptance:** `spec/analytics/index.md` marked decided; a note in `spec/08-architecture.md`.
- [ ] **AN-2 (M, clinical) — Reporting database, first slice.** A second PostgreSQL 19 in the test compose file, subscribed to an insert-only publication of the referral and result tables. **Acceptance:** a test fails on a publication of all tables or one that publishes update, delete or truncate; synthetic rows appear on the subscriber.
- [ ] **AN-3 (S, clinical) — Slot safety.** Set `max_slot_wal_keep_size` and `idle_replication_slot_timeout`; alert on lag. **Acceptance:** with the subscriber stopped the primary keeps accepting writes; a deployment check refuses default values while an analytics slot exists.
- [ ] **AN-4 (S) — Metric registry format.** One file per metric with every field above. **Acceptance:** the runner refuses an entry missing a field; two entries exist (referral acknowledgement time, unsigned results by age band).
- [ ] **AN-5 (M, clinical) — Report runner with disclosure and freshness.** **Acceptance:** tests tell withheld 1 to 9 from a true 0 from null with a reason; totals are withheld when they would reveal a cell; every output carries its data-as-of time, metric version and threshold; no number when freshness is unknown.
- [ ] **AN-6 (S) — Analyst roles and purpose of use.** Roles report-viewer, analyst-operational, analyst-project, output-checker and metric-owner; a purpose per session; row security forced. **Acceptance:** a session without a purpose is refused and logged; no analyst role owns, is superuser or bypasses row security.
- [ ] **AN-7 (M) — Exploration copy.** After IO-4, IO-7 and SE-4: export, views to Parquet, per-project keyed pseudonyms, label and consent exclusion, DuckDB. **Acceptance:** a seeded labelled row and a seeded objection are absent; two projects' pseudonyms for one patient differ; the copy run writes one audit row.
- [ ] **AN-8 (M) — Airlock and output checking.** **Acceptance:** an output cannot be released by its author; the release log is complete for a synthetic project.
- [ ] **AN-9 (S) — Copy completeness check.** **Acceptance:** a row removed from the copy is reported as a gap.
- [ ] **AN-10 (S) — Country-pack metric definitions.** Bed census, waiting-time clock rules and a local disclosure threshold as pack data. **Acceptance:** one pack example; in the core, bed occupancy returns null with "no bed or stay data".

### Population health: care management, risk, outreach and quality measures (PH)

Spec: [`spec/population-health/`](spec/population-health/index.md).

- [ ] **PH-1 (S, clinical) — Population-health rules into the spec.** Adopt the page's rules R-1 to R-20 into functional requirements, and add its hazards to the log with the first code. **Acceptance:** the rules are cited by FR numbers; OQ-PH1 to OQ-PH6 are in spec/16.
- [ ] **PH-2 (M, clinical) — Registry definition and run.** A versioned definition (draft, review, approve), stored as a Group with `actual=false` plus a rule; a run writes a dated member list with the rule each member met and lists "cannot tell" with the missing field; reads under `operations`. **Acceptance:** two versions of one definition each show their own run; a record missing a needed field is "cannot tell", never left out.
- [ ] **PH-3 (M, clinical) — Gaps-in-care report.** One project-written example protocol (marked as not a clinical standard) over assessments or referrals, returning open, closed and prospective gaps in the DEQM shape. **Acceptance:** synthetic patients give the expected gaps; a gap with a sent letter and no care stays open.
- [ ] **PH-4 (S, clinical) — Outreach list filter.** Removes patients with a death report, an opt-out, a channel refusal, a denying consent, an untold suspicion or a recent contact, and counts each removal with its reason; sends nothing. **Acceptance:** each excluded case is removed and counted; an opt-out recorded a minute before a build removes the patient.
- [ ] **PH-5 (S, clinical) — Outreach outcome record.** Reached-booked, reached-declined (in the patient's words), not-reached (reason), opted-out (applied at once). **Acceptance:** "not reached" never supports a documented exclusion; an opt-out removes queued unsent messages.
- [ ] **PH-6 (M, clinical) — Score pack mechanism.** A score declared in the SW-1 census with a model card (predictive-source attributes, TRIPOD+AI items, outcome label, licence, approver and date); output shows model, version, inputs and missing inputs as unknown; "incomplete" is never ranked low. **Acceptance:** a record with every input missing is not ranked at the bottom; a pack whose outcome label is cost is refused for care priority.
- [ ] **PH-7 (M, clinical) — Fairness report.** Every registry, score and measure report split by recorded groups with the missing-data rate, through PA-7. **Acceptance:** a report on synthetic data with a suppressed small cell.
- [ ] **PH-8 (L, clinical) — Care management caseload.** Enrolment opens a pathway step owned by the care manager; admissions and discharges reach the owner's worklist; leaving needs a named next owner. Depends on CA-2 and CA-6. **Acceptance:** a discharge appears on the owner's list; closing with no next owner is refused.
- [ ] **PH-9 (M) — Attribution import (Da Vinci ATR).** Kept as the payer's statement. **Acceptance:** an attributed patient with no care relationship is refused on read.
- [ ] **PH-10 (S) — Licence census for measures and scores.** **Acceptance:** a pack with no licence fails a test; HEDIS content is refused.

### De-identified research dataset (RD)

Spec: [`spec/research-dataset/`](spec/research-dataset/index.md).

- [ ] **RD-1 (S) — The opt-out covers every secondary purpose.** The local national data opt-out refuses `research` and any planning or operations request that is not individual care; this may need a distinct planning purpose code. Refines SE-2. **Acceptance:** a test finds the opt-out refusing a planning extract and still allowing treatment.
- [ ] **RD-2 (S) — Research extract design note.** Minimum cell size, k, the date-shift method, excluded labels and linkage-key custody, each naming who decided it. Refines XP-9. **Acceptance:** a section in `spec/privacy-analytics.md`.
- [ ] **RD-3 (M) — Extract job on synthetic data.** A service identity reads under `research`, honours opt-out and organisation participation, writes OMOP person, observation period, allergy and measurement tables with identifiers removed and dates shifted, and audits each run. Depends on IO-4 and IO-7. **Acceptance:** tests for the page's rules; nothing leaves the deployment.
- [ ] **RD-4 (S) — Suppressed aggregate query.** Counts with null-with-reason suppression and suppression of totals. **Acceptance:** tests for cohorts of 0, 1 and k-1; a differencing attempt fails.
- [ ] **RD-5 (S) — The personal-data inventory gains a research-release class.** **Acceptance:** the inventory test fails when a column has no release class.
- [ ] **RD-6 (M) — Linkage-token specification.** Normalisation, field combinations, the two-key scheme and linkage-error reporting; no shared key made. **Acceptance:** a spec, and a test that a token made without the key matches nothing.
- [ ] **RD-7 (S) — Governance pack.** Data access committee terms, project register, output-checking checklist and a patient notice. **Acceptance:** documents under `governance/`, marked unreviewed.

## Native mobile apps (MP)

Spec: [`spec/mobile-apps/`](spec/mobile-apps/index.md); plan.md §39. Subprojects `electronic-patient-record-mobile-app-with-swift` and `electronic-patient-record-mobile-app-with-kotlin`.

- [x] **MP-1 (S) — Shared contract.** `spec/mobile-apps/index.md`, the two subprojects' `AGENTS.md` and `spec/index.md`, tasks and hazard H-061. **Acceptance:** linked from the root `AGENTS.md`, `spec/index.md` and `llms.txt`.
- [x] **MP-2 (M) — Scaffolds that build and test.** Each app: a core with `ApiRequest`, `Patient` decoding and `Banner` text, each tested; one screen from Lily components; the gates in `spec/mobile-apps/index.md` §8. **Acceptance:** `swift test` and the simulator build pass; `./gradlew :core:test :app:testDebugUnitTest :app:assembleDebug` passes.
- [ ] **MP-3 (S) — Lily as a versioned dependency.** Replace the pinned clone (`scripts/fetch-lily.sh`) by the published SwiftPM package and Maven Central artefacts once Lily publishes them. **Acceptance:** no `vendor/` path in either build.
- [x] **MP-4 (S) — CI for the apps.** `scripts/ci-changes.sh` gains `swift` and `kotlin`; jobs on a `macos` runner and on `ubuntu-latest`; `ci-local.sh` gains the projects `swift` and `kotlin`. **Acceptance:** a change only to one app runs only that app's job, and `scripts/test_ci_changes.sh` covers it.
- [ ] **MP-5 (M, clinical) — Sign-in.** Authorization code with PKCE through the system browser; Keycloak clients `epr-ios` and `epr-android`; refresh token in the Keychain or Keystore; sign-out ends the Keycloak session. Settle OQ-MP2. **Acceptance:** an end-to-end test against the realm in `operations/keycloak`; a test that no token reaches a log, a file outside the secure store or a crash report.
- [ ] **MP-6 (S, clinical, partly done 2026-12-02) — Idle lock and snapshot cover.** **Done:** the idle and absolute limits as a tested pure rule in both cores (`IdleLock`). A remembered lock on top of it (`LockSession`: a lock stays until `unlock`, a sign-out stays for good). **Not done:** the timer, the lock screen, biometrics, the snapshot cover, the Device ownership controls, every UI test and every real-device test. The rules in §3 items 5 and 6. **Acceptance:** core tests for the limits; a UI test that the switcher snapshot shows no record. Also the controls of `spec/mobile-apps` §6 Device ownership rules 2 to 4 (device lock required, app-level wipe on sign-out, idle sign-out and a refused refresh, nothing in a backup or the sandbox's reach, and record text never copied: selection, clipboard, share and drag off, with a UI test on each platform that a long press offers no copy), because a bring-your-own device has no other control; tested on a real iPhone, iPad, Android phone and Android tablet before any real record is shown.
- [ ] **MP-7 (M, clinical, partly done 2026-12-02) — Patient search and banner.** **Done:** the search request and the next-page link as tested pure builders in both cores (`PatientSearch`), and the reading of the answer into a list or a named refusal (`SearchOutcome`). **Not done:** the search screen, the call (the six shared words for the refusals, the search error among them, are in 52 locales, unreviewed), the banner at the largest text size and every UI and real-device test. `GET /api/patients` with the same three searches as the web UI; the banner never truncates at the largest text size on the smallest phone. **Acceptance:** UI tests at the largest Dynamic Type and font scale on the smallest supported screen.
- [ ] **MP-8 (M, clinical) — Read-only patient record.** Allergies, alerts and vital signs, read-only, with counts never hidden (§3 item 3). **Acceptance:** the same synthetic patient shows the same facts as the web UI, checked by a shared fixture.
- [x] **MP-9 (S, done 2026-12-02) — Words and locales.** A typed table per app with the UI's keys where the meaning is the same; a census test that the key sets agree. **Acceptance:** the census fails when a key is missing; Welsh marked unreviewed. **Done:** both apps hold typed tables in 52 locales (WL-9); `scripts/check-mobile-words.py` is the census (tried by breaking a key, an English value and a locale). **Not done:** no screen shows that a translation is unreviewed (the notice is in the source and the specs only); only 11 of 13 keys are shared with the UI; no speaker has reviewed any table.
- [ ] **MP-10 (M) — Accessibility audit.** VoiceOver, TalkBack, Switch Control and Access, largest text, 44 pt and 48 dp targets, by test and by hand on a real device. **Acceptance:** a written result per screen.
- [ ] **MP-11 (S, partly done 2026-11-23) — Threat model for a lost or shared device.** Settle OQ-MP1 and OQ-MP3 with the MFA plan and data flow. **Acceptance:** sections in `governance/mfa-plan.md` and `governance/data-flow.md`; H-061 updated. **Done:** both sections written (DRAFT) and H-061's controls, evidence and residual updated; status left `open`. **Not done:** OQ-MP1 was answered 2026-11-23 (both managed and bring-your-own, phones and tablets; spec §6); OQ-MP3 (distribution) is still the maintainer's to answer; the sections give the consequence of each answer and the spec's recommendation, they do not choose. No security engineer or Clinical Safety Officer has reviewed it.
- [ ] **MP-12 (L) — Release builds, signing and distribution.** After OQ-MP3. **Acceptance:** a signed build installed through the chosen channel on one managed device of each platform.
- [ ] **MP-13 (L, clinical) — Patient app: health records, read-only (`spec/mobile-apps` §11).** Results (with the release rules), allergies and the allergy statement; medicines and messages when their routes exist. **Needs first:** a patient client in Keycloak, the `patient-access` purpose on the routes the app calls, a patient route for results and allergies (the built ones are staff routes), a medicines list and a message route (neither exists), and OQ-MP6. **Acceptance:** core tests for the release text ("not reviewed", "no range sent", "not available"); a screen test per state; no record text in a notification; synthetic data only. **Not started.**
- [ ] **MP-14 (L, clinical) — Patient app: appointments and referrals.** View the patient's referral state and dates; view, and then cancel, an appointment through the booking system. **Needs first:** an appointment route and a port to a PAS (PA-1; neither exists), and the confirmation and cannot-cancel rules of §11 rule 5. **Acceptance:** a cancel shows the date, time, place and clinician and is never shown as done when it failed; no estimated wait. **Not started.**
- [ ] **MP-15 (M) — Patient app: services and preferences.** Guidance, organ donation decision and blood donation registration as links to or writes to the services the deployment names (OQ-MP7). **Acceptance:** an unreachable register is said, a decision that was not sent is not shown as recorded; no copy of the decision is authoritative. **Not started.**
- [ ] **MP-16 (L, clinical) — Patient app: repeat prescription requests.** Request and track a repeat prescription (§11 rule 4). **Needs first:** a prescribing or medication-request route and a prescriber's approval flow (nothing exists), a hazard review by the Clinical Safety Officer, and a decision on controlled drugs. **Acceptance:** a request is a request until approved; no free-text medicine, no dose change; no duplicate on a double tap. **Not started.**
- [ ] **MP-17 (L, clinical) — PROMs through a third-party provider (`spec/mobile-apps` §12 item 1).** Eligible patients complete a health assessment (Promptly Health is the named example). **Needs first:** OQ-MP8, a DPIA entry, a processor contract, a data-flow row, a service route that decides eligibility and receives the result into `assessments_store` (the app never talks to the provider directly), and a clinician's view of the score. **Acceptance:** a score is shown as a measure, never a diagnosis; the patient is told who receives the answers. **Not started.**
- [ ] **MP-18 (M) — Privacy-preserving usage monitoring (§12 rule 1).** Allow-listed screen events, a random install id reset on sign-out, no identifier or value, off until a DPIA covers it, with a switch. **Acceptance:** a test lists the allowed events and fails on any other; a test that no event carries a patient, user or record value; small counts are not reported; the DPIA and the record of processing updated. **Not started.**
- [ ] **MP-19 (S) — Onboarding that says what the app can do (§12 rule 2).** Built from the features enabled for the deployment and user; skippable; ten locales; the emergency line. **Acceptance:** a test that every onboarding line maps to an enabled feature; none makes a clinical claim. **Not started.**
- [ ] **MP-20 (M, clinical) — Notifications for appointments and waiting lists (§12 rule 3).** Content-free pushes through APNs and FCM, honouring the communications preferences. **Needs first:** MP-29, a PAS or waiting-list source (PA-1, PA-15). **Acceptance:** a test that the payload holds no record text, name, organisation or appointment detail; the app never promises delivery. **Not started.**
- [ ] **MP-21 (M, explore) — Vaccination appointments (§12 item 5).** Find the source (an immunisation register or the PAS) and write what the app may show and notify. **Acceptance:** a note in the patient portal spec; an appointment is never shown as a vaccination record. **Not started.**
- [ ] **MP-22 (M, clinical) — A clearer test results screen (§12 rule 4).** The layout order, flags in words, no trend or traffic light. **Acceptance:** screen tests at the largest text size; a read by a clinician and by patients before release. **Not started.**
- [ ] **MP-23 (M, clinical) — Hospital-requested (secondary care) results (§12 rule 4).** The view says who requested a result and which organisation, and whose review is pending. **Needs first:** the release rule per source in the patient portal spec; hospital results through the results feed. **Acceptance:** a result's source is always shown; the release rule is per source. **Not started.**
- [ ] **MP-24 (L, clinical) — Authorised access, a trial (§12 rule 5).** Request in the app, grant outside it. **Needs first:** OQ-MP9, an identity-assurance decision, a notification to the subject, a safety case for the trial. **Acceptance:** the subject can see and end an authorisation; a refused request says "not granted" and no more. **Not started.**
- [ ] **MP-25 (M, clinical) — Preferred pharmacy (§12 rule 6).** Show, nominate and change. **Needs first:** a pharmacy directory and MP-16's route to the prescribing system. **Acceptance:** a confirmation names the pharmacy; a change that did not arrive is not shown as made. **Not started.**
- [ ] **MP-26 (M, clinical) — Prescription barcode (§12 rule 7).** On demand after unlock, in memory, hidden after a short time. **Needs first:** MP-16. **Acceptance:** not stored, shared or copied; not in the switcher snapshot. **Not started.**
- [ ] **MP-27 (M, clinical) — Prescription status (§12 item 11).** **Needs first:** MP-16 and a status feed. **Acceptance:** unknown reads "status not available"; each status shows when it was last updated; no estimate. **Not started.**
- [ ] **MP-28 (M, explore) — Personal details across systems (§12 rule 8).** A change is a request until verified. **Acceptance:** a feasibility note: which fields, who verifies, which systems receive it, and the matching risk. No build. **Not started.**
- [ ] **MP-29 (M) — Communications preferences (§12 rule 9).** A per-channel and per-kind record in the service, with push off by default. **Needs first:** a service route and table. **Acceptance:** a turned-off kind sends nothing; a required message says it cannot be turned off and why. **Not started.**
- [ ] **MP-30 (L, clinical) — Staff: view and sign off test results (`spec/mobile-apps` §13 rule 2).** The result list, the result and the sign-off, using the built routes. **Needs first:** MP-5 (sign-in), MP-6 (the lock and the step-up), MP-7 (the banner), OQ-MP12. **Acceptance:** core tests that a sign-off sends the shown version and that a changed version signs nothing; a UI test that a failed request is never shown as signed, that there is no batch and no swipe, and that the banner is whole at the largest text size; no offline queue. **Not started.**
- [ ] **MP-31 (M, clinical) — Staff: warnings and adverse reactions (§13 rule 1).** Allergies, the allergy statement, adverse reactions and warnings, read-only, with counts. **Needs first:** OQ-MP10, an alerts or warnings route in the service. **Acceptance:** the same synthetic patient shows the same facts as the web UI (shared fixture) and no fewer kinds than the desktop list; "not checked" is not "none". Extends MP-8. **Not started.**
- [ ] **MP-32 (L, clinical) — Staff: tasks, create, edit and share (§13 rules 3, 4).** My team's tasks and close are built; create, edit and share are not. **Needs first:** a manual task route, a sharing model and OQ-MP11. **Acceptance:** an edit is a new version; the patient is confirmed before saving; sharing shows who can see it; a task is closed only after the service answers. **Not started.**
- [ ] **MP-33 (L, clinical) — Staff: notes, add, edit and share (§13 rules 3, 4).** **Needs first:** a notes route and its entity spec (who may write, what a note is, how it differs from an amendment), and "patients you look after" (§13 rule 5). **Acceptance:** append-only versions; drafts in memory only; no copy out; a shared note shows its readers. **Not started.**

## Customer feedback 2026-11-24 — condition-specific groups, custodial and military health, multi-system genetic conditions (CF)

Three requests from a customer, written as backlog. **No spec text beyond [care settings](spec/care-settings.md) §4 exists, no code is written, and no clinician, prison or military health service, or patient group has been consulted.** Each task starts by finding what the customer needs and which sources apply; none claims a clinical rule.

- [ ] **CF-1 (M, explore, clinical) — Condition-specific social groups (a monthly cancer support community volunteer group).** Find out what the customer records: membership, a volunteer role, a meeting series, attendance. **Questions first:** is a group part of a patient's record at all, or does the service only refer to it (a social-prescribing link)? Who may see that a patient belongs to a cancer support group, since that discloses a diagnosis? Volunteers are not staff: what may they see? **Acceptance:** a short spec with the data kept, who sees it, and the consent; membership is never shown to a person without the patient's choice; a test that a volunteer's role grants no clinical read. **Spec drafted** in [support groups](spec/support-groups/index.md) (2026-11-24): a referral record, not a membership, by default; five questions for the customer (OQ-CF1 to OQ-CF5). **Not built; needs the customer's answers.**
- [ ] **CF-2 (L, explore, clinical) — Prison health (custodial care).** The setting profile of [care settings](spec/care-settings.md) §2 rule 1, plus what custody changes: who holds consent and confidentiality, movement between establishments, release and continuity of care into the community, and records requested by security staff. **Needs first:** the customer's country and its statute; the equity rule makes the legal frame a pack. **Acceptance:** a spec with a setting profile and a pack boundary, an open-questions entry per legal point, and a note that no pack ships in the core. **Spec drafted** in [custodial health](spec/custodial-health/index.md) (2026-11-24): a custodial profile, nine things custody changes, six questions for the customer (OQ-CH1 to OQ-CH6). **Not built; needs the customer's answers.**
- [ ] **CF-3 (L, explore, clinical) — Military health.** The same profile approach: deployment and operational records, a record that follows a person through service and into veteran care, and information-sharing with commanders. **Needs first:** the customer's country, service and the statute. **Acceptance:** as CF-2; the two share one design of a custodial-or-service profile where the sources allow, and say where they differ. **Spec drafted** in [military health](spec/military-health/index.md) (2026-11-25): a service profile, thirteen things service changes, a table of what it shares with custody, eight questions for the customer (OQ-MF1 to OQ-MF8). **Not built; needs the customer's answers.**
- [ ] **CF-4 (L, explore, clinical) — Complex genetic conditions that affect several organs and body systems (for example brain-lung-thyroid syndrome).** Today the record is organised by pathway and encounter. A condition with one cause and many organ teams needs: one problem with several specialty views ([care settings](spec/care-settings.md) §3), a care plan shared across teams, relative history and familial results (see the bereavement spec on genetic findings), and a coded diagnosis from a genetic source. **Needs first:** a clinical geneticist; the condition's coding in the terminology the deployment uses (not looked up). **Acceptance:** a spec with a worked example written with a clinician, and no clinical content from this project's own reading. **Two building blocks landed 2026-11-24** (service only, unreviewed): a problem may name another as its cause (EH-1), and relative history (EH-3). **Spec drafted** in [multi-system conditions](spec/multi-system-conditions/index.md) (2026-11-25), with no clinical content, and the problem list groups problems by their recorded cause. The shared care plan, the specialty views and the worked example (a clinician's) are **not started**; OQ-GC1 to OQ-GC6.

## Research 2026-11-24 — openEHR and `openehr-rust` (EH)

From [`spec/lessons/openehr-rust`](spec/lessons/openehr-rust/index.md) and plan.md §40: customers want more EHR capabilities. EH-1 to EH-3 were built the same day, in the service only.

- [ ] **EH-1 (L, clinical) — Problem list.** **Landed 2026-11-24, service only, unreviewed** ([spec](spec/problem-list/index.md), H-066): certainty required and apart from status, partial dates, a cause that never loops, a reason for every change, an empty list never "none"; append-only, five routes, no view for a patient or proxy. **Acceptance:** a clinician and the Clinical Safety Officer have read the rules, and a user can reach it (EH-15). **Left open.** Part of RC-5.
- [ ] **EH-2 (M, clinical) — Reads as at a time.** **Landed 2026-11-24, service only** ([spec](spec/as-at/index.md), H-068) for allergies, problems and relative history, following the merges that stood then. **Acceptance:** every versioned clinical record has one, and a screen that cannot be taken for the current record. **Left open.**
- [ ] **EH-3 (M, clinical) — Relative history (inherited and shared risk).** **Landed 2026-11-24, service only, unreviewed** ([spec](spec/relative-history/index.md), H-067), and reshaped the same day as the maintainer asked: the genetic link (with its side), the gestational link and the shared environment are asked apart and never guessed; a relative with no genetic link is never counted as inherited risk; a relative is never named; its own policy resource. Renamed so that the guard against the word "family" stands with no exception (OQ-EH5, answered). **Acceptance:** a clinical geneticist has read the rules and the list of links; EH-15. **Left open.** For CF-4.
- [x] **EH-4 (M, clinical) — One state machine for orders and what is done about them.** From openEHR's instruction and action states, before OE or MA is built. **Acceptance:** a spec and a pure state table with a test for every transition; the order's own words are kept and never generated; an action on a finished order is refused or flagged. **Done 2026-11-25, unreviewed:** [the table](spec/order-entry/state-table.md) and `order.rs` (11 tests); nothing calls it. What the orderer wants and what was done move apart; a fact is never refused and is flagged. OQ-OX1 to OQ-OX4.
- [ ] **EH-5 (M) — A set of changes under one audit row (contribution).** **Acceptance:** several versions and one audit row commit together or not at all, with a test that fails each part. **Not started.**
- [ ] **EH-6 (M, clinical) — A record closed to writing and open to reading.** For death, transfer and opt-out, as two separate flags. **Acceptance:** a closed record refuses each write with its reason and still answers each read; closing and opening are audited; who may do so is decided (it touches the death rules). **Not started.**
- [ ] **EH-7 (M, clinical) — Four kinds of absence.** No information, unknown, masked and not applicable, wherever a value may be absent. **Acceptance:** the four survive store, API and FHIR; no test or screen turns one into another. **Not started.**
- [ ] **EH-8 (L, clinical) — Masking that counts.** The design for SE-4: replace, keep the answer valid, say how much was hidden and never what, fail closed. **Acceptance:** SE-4's, with the label census turned from a list of gaps into tests. **First slice 2026-11-25:** the rules as a pure library (`masking.rs`, 6 tests) and [the design](spec/access-control/masking.md); nothing calls it. **Second slice 2026-11-25:** OQ-PI2, OQ-PI5 and OQ-PI7 answered and in the libraries (`labelling.rs` beside it). **Third slice 2026-11-25:** labels stored and masking wired for problems, relative history and typing, and each of their rows in the census is a test. **Next:** a screen; allergies, observations and results; custody (CF-2, CF-3).
- [ ] **EH-9 (S) — Version lifecycle for drafts.** Incomplete, complete, abandoned. **Acceptance:** with CN-1: no list or summary shows an incomplete version as the record. **Not started.**
- [ ] **EH-10 (M, clinical) — What was on the screen when it was signed.** **Acceptance:** a sign-off keeps the rendering it was made from, or a spec note says why it cannot. **Not started.**
- [ ] **EH-11 (M) — Where an entry came from.** The sending system, its id and the original content, for an entry that arrives from elsewhere. **Acceptance:** an imported entry is distinguishable in every read, and importing it again makes no second one. **Not started.**
- [ ] **EH-12 (S) — Participants and the care setting of an event.** With CA-1. **Acceptance:** who took part, in what function and how (in person, by telephone), and the setting, on an encounter. **Not started.**
- [ ] **EH-13 (S, explore) — Archetypes: watch.** **Acceptance:** a note, when `openehr-rust` reads whole archetypes and templates, on whether a form pack could be made from one. **Not started.**
- [ ] **EH-14 (M, explore) — A one-way openEHR export.** Only for a deployment that needs it. **Acceptance:** a mapping spec for problems, allergies and observations that names every loss. **Not started.**
- [ ] **EH-15 (L, clinical) — Screens and FHIR for EH-1 to EH-3.** The patient page and summary, ten locales, axe and keyboard tests; FHIR `Condition` and `FamilyMemberHistory` read; as-at reads for the other records. **Acceptance:** certainty is always shown with a problem; a relative's condition cannot be read as the patient's; an as-at page cannot be taken for the current record; FHIR validates in CI. **Not started.**
- [x] **EH-16 (S) — Refusals in the audit trail.** **Done 2026-11-24.** Fourteen controllers beside the allergy routes recorded the store's own words for a refusal (adjustments, amendments, consents, deaths, hazards, links, observations, patients, photos, referral queue, referral worklist, referrals, relationships, results; the first count, ten, was short). All now record `StoreError::refusal_kind()`, and `tests/audit_words.rs` refuses the words in a controller. **Not done:** whether any of the fourteen had quoted content was not worked out one by one; rows already written keep their words; the feed, MLLP and store modules are outside the census.
- [ ] **EH-17 (M, clinical) — The patient's own exposures.** Smoke, lead, asbestos, infection, at home or at work: what, when, how sure, and who said so, on the patient's record, so that a shared environment need not copy a relative's health facts. **Acceptance:** a spec with the kinds and codes checked by a clinician; no score; a relative is not mentioned. **Not started.**

## Audit 2026-11-25 — clinical and engineering audit (AG)

From an audit of `main` at `576eca7f` that the maintainer supplied, by another model. It was never in this repository; read again whole on 2026-11-25, its last items moved here (AG-14 to AG-16), and deleted from the maintainer's checkout at their word. Findings 1 to 6 are its "first engineering increment". Each was reproduced by a failing test before it was fixed.

- [ ] **AG-1 (L, clinical) — A critical correction reopens review (finding 1).** **Landed 2026-11-25, service:** the obligation names a result version; a signature meets only the version it named; `critical` and `after_sign_off` are facts; one open task, no duplicate on replay; a signature racing a correction. **Not built:** an accountable and a covering recipient, acknowledgement apart from action and from telling the patient, an acknowledgement time that expires to a backup, results after discharge (OR-4, IW-5); every built-in rule is still a draft, so a running service makes no task. **Acceptance:** the audit's case through a shift handover, with delivery to the backup witnessed. **Left open**, OQ-AG1.
- [ ] **AG-2 (M, clinical) — An empty range is never normal, and a crossed critical limit is said (finding 2).** **Landed 2026-11-25, service:** a boundless range is kept as absent and read as not assessed through API, task facts and FHIR, and an old record that has one can still be corrected or retracted; a crossed critical limit flags with no reference range; a change from high to critically high raises the event. **Acceptance:** a clinical owner agrees the critical-only rule (OQ-AG2) and reviews the plausibility bounds (H-034). **Left open.**
- [ ] **AG-3 (L, clinical) — A code that was never checked does not leave beside the words (finding 3).** **Landed 2026-11-25, service:** the R4 export (and R5 from it) withholds every recorded allergy code, with a note that says so; the audit's mismatch is kept as a negative test against the terminology fixture; the fixtures that paired penicillin, and the author's own of 2026-11-24 that paired asthma, with the code for myocardial infarction are gone; **a receiver can ask for the allergies and vital signs entered in error alone** (`verification-status`, `status`), each saying only that it is withdrawn. **Not built:** telling a receiver that does not ask; a positive case with a pharmacist-reviewed substance, a pinned edition and an allergen value set (RC-7); who supplied the history and when it was checked, whether it could be ascertained, the manifestations and severity of the reaction apart from the danger of a future exposure, and the confirmed history at reconciliation and discharge (RC-5, RC-10). **Acceptance:** the audit's, with a pharmacist and a receiving system. **Left open**, OQ-AG3.
- [x] **AG-4 (M, clinical) — Correcting a vital sign does not move its time (finding 4).** **Done 2026-11-25, UI.** The instant is kept exactly unless the time is edited; a skipped time is refused and a repeated one asks which, by offset; a new entry's default time is unambiguous. Both autumn instants, the spring gap, an ordinary instant with a fraction, a half-hour change and New York are tested; e2e with axe. **Not done:** the save, reread, trend and FHIR chain was not run end to end against a real service; the mobile apps were not looked at; the Welsh words are machine-written; instants moved by earlier corrections are not found or repaired.
- [ ] **AG-5 (M, clinical) — The summary never says stored information does not exist (finding 5).** **Landed 2026-11-25, UI:** two lists, what the system can hold and the summary does not show, and what it has no place for, each held to the service's route table by a test. **Not built:** the sections themselves and a route to the source, since no screen shows a problem or a result (EH-15, OR-4); the five states (loading, unavailable, restricted, empty, confirmed absence) for them; a run as an entitled clinician and a restricted reader and during a failure; a check of the words with users, Welsh speakers included. **Left open.**
- [ ] **AG-6 (M, clinical) — A merged chart's log does not depend on what sorts first (finding 6).** **Landed 2026-11-25, service:** every list, history and change on a merged chart is audited as the chart that was opened (allergies, observations, amendments, results, problems, relative history, adjustments, assessments, deaths, links), and names the contributing records in `detail.records`. Both sort orders, an empty list, an unmerge and the patient-facing log are tested. **Not done:** what a patient or proxy sees after a mistaken merge is reversed (OQ-AG6); referrals, suspicions, the watch list and the photo already used the requested chart or one record; earlier rows are not repaired (append-only). **Acceptance:** the privacy lead's decision. **Left open.**
- [ ] **AG-7 (S, clinical) — An as-at answer is called a reconstruction, and what was served is kept.** **Landed 2026-11-25 in part, service:** each answer carries `basis` and `left_out`; a concurrent correction and a pending amendment are tested. **Not done:** keeping the version ids and read time actually served (EH-10), because it puts every entry of every list into an audit row and audit writes already wait on one lock (OQ-AG7); a screen. **Left open.**
- [ ] **AG-8 (M) — Identity: measure candidate recall.** **Landed 2026-11-25 in part** ([measured](spec/patient-identity/candidate-recall.md)): 19 synthetic kinds of duplicate, 9 retrieved, and of the 10 missed the matcher would have sent 8 to a person (16, 3 and 2 after AG-12); a common name of 300 people; five pairs of two people, one of which the matcher would link automatically. Pinned as tests. **Not done:** adjudicated cases, denominators and how often each kind happens, which need a registration lead and a site; review workload. **Left open.** ID-1.
- [ ] **AG-9 (M) — Governance documents catch up.** **Landed 2026-11-25 in part:** the hazard counts are generated (`check-hazard-log.py --counts`, in the status block) and no document keeps one by hand; the risk plan no longer says there is no clinical content; nine hazards touched since 2026-11-24 name their tests (16 of 69 do). **Not done:** a named Clinical Safety Officer, an intended use for one site and workflow, and a safety case, which are the maintainer's; 35 open hazards name no test (PR-2). **Left open.**
- [ ] **AG-10 (M) — A downtime and restore exercise, and headroom at the advisory lock.** AS-7, CA-7, PC-3 and the benchmark's 84% of busy sessions waiting on a lock. **Not started**; needs a site.
- [ ] **AG-11 (L) — One result, end to end, with synthetic patients.** The audit's first clinical simulation: filing, correction, handover, escalation and telling the patient, with a patient identity ambiguity and a system interruption in it; missed or duplicate obligations, time to acknowledgement and who acted are recorded. **Needs first:** AG-1's unbuilt parts and clinicians. **Not started.**
- [ ] **AG-14 (L, clinical) — The first longitudinal summary supports a handover.** Source, last confirmation, discrepancies, responsible reviewer and handover action for medicines and allergies, before prescribing or administration (RC-8, RC-10). Pharmacy, nursing, a patient representative and the receiving clinician. **Acceptance:** in a synthetic admission, transfer and discharge, staff tell a reported medicine from a verified order and an administered dose; an unresolved discrepancy reaches a named person; a patient or carer finds whom to ask for a correction. **Not started**; needs clinicians.
- [ ] **AG-15 (L, clinical) — Privacy, language and accessibility, seen in use.** The DPIA waits for the controller, the Welsh wording for a speaker, and the mobile clients show sample banners. **Acceptance:** clinicians and patients who use the language and the assistive technology identify the patient, understand an uncertain allergy, find an urgent correction and recover from an interruption, by keyboard, screen reader and enlarged text; task errors and changes are recorded; proxy expiry and revocation are checked on every surface; each language review has a date and a name. **Not started**; needs people.
- [ ] **AG-16 (M) — A partner, and latency as deployed.** The published load figures were taken with sign-in off, and the HL7 go-live method is unused. **Acceptance:** authenticated chart-open and write latency at a shift change, audit waits included, against a delay agreed with users; retries, acknowledgements, corrections, consent changes and unmatched messages with a partner's test environment. **Not started**; needs a partner. With AG-10.

## Audit 2026-11-18 — generic quality improvements (QI)

From an audit by another model, `docs/audits/mistral-medium-3-5-high/index.md`, moved here whole on 2026-11-25 and deleted there (it is in git history, `a9c39633`). Its figures ("video increases engagement by 40%") have no source and were not kept. **Its own ids are in brackets**; two of its groups share a prefix with other tasks here (CQ, DX). The state after each was checked against the repository on 2026-11-25, by reading and not by running. It put first: DOC-001, CQ-001, SEC-001, TEST-006, PROMO-001. A ticked one was there before. **None is clinical, and none is more urgent than a clinical finding.** An outward one (a listing, an account, a call, a service) is the maintainer's.

- [ ] **QI-1 (M) — Create `GETTING-STARTED.md` with 15-minute quickstart (DOC-001).** Why: New contributors don't know where to begin; README is dense. **State:** `CONTRIBUTING.md` and the README only. **Acceptance:** 80% of new issues reference this instead of README.
- [ ] **QI-2 (M) — Add architecture decision records (ADRs) (DOC-002).** Why: Project lacks rationale for key choices (why Rust, why FHIR R4, why axa). **State:** reasons are in `plan.md` and the changelog, not as decision records. **Acceptance:** `spec/adrs/` directory with 10+ ADRs covering major decisions.
- [x] **QI-3 (S) — Create interactive architecture diagram (DOC-003).** Why: Current `08-architecture.md` is text-heavy; visual helps onboarding. **State:** no diagram in the README. **Acceptance:** Mermaid diagram in README that renders on GitHub. **Done 2026-12-11:** "How the parts fit" in the README, a Mermaid flowchart from `spec/08-architecture.md`: solid for what is built, dashed for what is planned. **Not done:** it is not interactive, and it was not looked at as GitHub renders it (the syntax was not run through Mermaid here); someone should look once.
- [ ] **QI-4 (S) — Add "Good First Issue" labels and curated list (DOC-004).** Why: `tasks.md` has 1910 lines but no beginner-friendly entry points. **State:** the GitHub label exists; no list. A clinical task is not a first task. **Acceptance:** 20+ issues tagged `good-first-issue` with clear instructions.
- [ ] **QI-5 (M) — Create contribution tutorial video (5-10 min) (DOC-005).** Why: the audit gives a figure with no source. **State:** needs a person; nothing started. **Acceptance:** YouTube link in CONTRIBUTING.md with >1K views in 3 months.
- [ ] **QI-6 (S) — Add translation guide (DOC-006).** Why: Project supports 10 locales but no translation process. **State:** `governance/translation-review.md` keeps what a speaker has reviewed; no guide. An outside service is the maintainer's choice. **Acceptance:** `CONTRIBUTING.md#translations` with Crowdin/POEditor setup.
- [ ] **QI-7 (M) — Create glossary popups (DOC-007).** Why: `04-glossary.md` exists but terms aren't linked in docs. **State:** `spec/04-glossary.md` only. **Acceptance:** Hover tooltips on all glossary terms across spec/.
- [ ] **QI-8 (M) — Add API exploration guide (DOC-008).** Why: No guide for exploring the FHIR/REST API. **State:** the service gives `/api/openapi.json`; no guide. **Acceptance:** `docs/api-exploration.md` with curl examples, Postman collection.
- [ ] **QI-9 (S) — Publish project on awesome-selfhosted (PROMO-001).** Why: Lists 1000+ self-hosted tools; missing this project. **State:** outward: the maintainer's. "Not for clinical use" has to be in any listing. **Acceptance:** PR merged to awesome-selfhosted repo.
- [ ] **QI-10 (S) — Create GitHub Discussions templates (PROMO-002).** Why: No structured way to ask questions. **State:** GitHub Discussions are off (read 2026-11-25); the maintainer's. **Acceptance:** 5 templates: Q&A, Ideas, Show & Tell, etc..
- [ ] **QI-11 (S) — Add project to FHIR community registries (PROMO-003).** Why: FHIR has community implementation guides. **State:** outward: the maintainer's. **Acceptance:** Listed on fhir.org/implementations.
- [ ] **QI-12 (M) — Create monthly community call (PROMO-004).** Why: Builds engagement; Epic, Cerner do this. **State:** needs people. **Acceptance:** 10+ attendees within 3 months.
- [ ] **QI-13 (M) — Write blog post: "Why we chose FHIR R4" (PROMO-005).** Why: Educational content attracts contributors. **State:** needs an author. **Acceptance:** Published on Dev.to/Hashnode with 500+ views.
- [ ] **QI-14 (S) — Create social media presence (PROMO-006).** Why: Twitter/X, LinkedIn, Mastodon for updates. **State:** outward: the maintainer's. **Acceptance:** 3 accounts with automated release announcements.
- [ ] **QI-15 (S) — Add OpenSSF Scorecard badge (PROMO-007).** Why: Shows project health to potential adopters. **State:** not run. **Acceptance:** Scorecard running, badge in README.
- [ ] **QI-16 (L) — Create demo instance (read-only) (PROMO-008).** Why: People can try without installing. **State:** `operations/sandbox` has a synthetic data set; no instance. Synthetic patients only. **Acceptance:** `demo.electronic-patient-record.com` with sample data.
- [ ] **QI-17 (M) — Create FHIR R4 learning path (UPSKILL-001).** Why: Many contributors won't know FHIR. **State:** nothing. **Acceptance:** `docs/learning/fhir.md` with resources, exercises.
- [ ] **QI-18 (M) — Add Rust for Healthcare developers guide (UPSKILL-002).** Why: Healthcare domain has unique Rust patterns. **State:** nothing. **Acceptance:** `docs/learning/rust-healthcare.md`.
- [ ] **QI-19 (M) — Create clinical safety training (UPSKILL-003).** Why: Required for contributors touching clinical logic. **State:** `spec/training`, TO-1 to TO-9: a design; needs a trainer and a CSO. **Acceptance:** `docs/training/clinical-safety.md` with quiz.
- [ ] **QI-20 (M) — Add testing workshop (UPSKILL-004).** Why: Complex testing strategy needs explanation. **State:** `spec/11-testing-strategy.md` only. **Acceptance:** `docs/testing-workshop/` with hands-on examples.
- [ ] **QI-21 (M) — Create architecture kata (UPSKILL-005).** Why: Help contributors understand the design. **State:** nothing. **Acceptance:** `docs/architecture-kata/` with step-by-step.
- [ ] **QI-22 (S) — Add code review checklist (UPSKILL-006).** Why: Maintain consistency across contributions. **State:** `CONTRIBUTING.md` has a Review section; no checklist. **Acceptance:** `CONTRIBUTING.md#review-checklist`.
- [ ] **QI-23 (M) — Create style guides (UPSKILL-007).** Why: Rust, TypeScript, Markdown consistency. **State:** format and lint are gates; no guide. **Acceptance:** `STYLE.md` with linting rules, examples.
- [ ] **QI-24 (M) — Add pair programming sessions (UPSKILL-008).** Why: Weekly sessions for complex tasks. **State:** needs people. **Acceptance:** 5+ sessions with recorded outcomes.
- [ ] **QI-25 (M) — Implement mutation testing for domain crate (CQ-001).** Why: Current coverage is good but mutation testing finds untouched logic. **State:** **in part**: `scripts/mutants.sh`; the four files that decide who sees what have none left (QA-2). Not the whole crate. **Acceptance:** `scripts/mutants.sh` passes with <5% survivors.
- [ ] **QI-26 (M) — Add property-based testing (CQ-002).** Why: Critical for patient matching logic. **State:** no property-testing library; the matcher's tests are by case. **Acceptance:** `proptest` or `quickcheck` for matcher crate.
- [ ] **QI-27 (S) — Create dependency upgrade policy (CQ-003).** Why: Currently ad-hoc; need systematic approach. **State:** **in part**: `docs/security/policy.md`, dependencies and the cooldown. **Acceptance:** `DEPENDENCY-POLICY.md` with upgrade schedule.
- [ ] **QI-28 (M) — Implement automated dependency updates (CQ-004).** Why: Dependabot is off; manual updates are error-prone. **State:** **in part**: `.github/dependabot.yml`, weekly; GitHub's security updates are off. **Acceptance:** Dependabot configured, PRs auto-generated.
- [ ] **QI-29 (M) — Add fuzz testing for HL7 parser (CQ-005).** Why: HL7 parsing is complex and security-sensitive. **State:** nothing. **Acceptance:** `fuzz/` directory with targets for HL7, FHIR.
- [ ] **QI-30 (S) — Create code ownership (CODEOWNERS) (CQ-006).** Why: Clear ownership speeds up reviews. **State:** nothing; one maintainer. **Acceptance:** `.github/CODEOWNERS` with team assignments.
- [ ] **QI-31 (M) — Implement feature flags (CQ-007).** Why: Allow safe deployment of experimental features. **State:** nothing. Two settings of one feature double what is tested: the maintainer's choice. **Acceptance:** `EPR_FEATURE_*` env vars for all new features.
- [ ] **QI-32 (M) — Add performance regression tests (CQ-008).** Why: CI should catch performance regressions. **State:** **in part**: nightly benchmarks and `scripts/load/budgets.json`; no comparison that fails. **Acceptance:** Benchmark comparison in CI fails on regression.
- [ ] **QI-33 (M) — Implement contract testing (TEST-001).** Why: Ensure service-matcher/UI contracts don't break. **State:** **in part**: `openapi_census`, `openapi_breaks` and real answers checked against the schemas; no consumer contract. **Acceptance:** Pact or similar for API contracts.
- [ ] **QI-34 (L) — Add end-to-end FHIR conformance tests (TEST-002).** Why: Need to validate against FHIR standard. **State:** **in part**: the official FHIR validator is a gate; Inferno and Touchstone are not run. **Acceptance:** Inferno/Touchstone tests passing.
- [ ] **QI-35 (M) — Create synthetic patient data generator (TEST-003).** Why: Testing needs realistic but fake data. **State:** **in part**: `operations/sandbox/dataset.json`; no generator (TO-2). **Acceptance:** `scripts/generate-test-patients.sh`.
- [ ] **QI-36 (M) — Add chaos engineering tests (TEST-004).** Why: Validate resilience under failure. **State:** **in part**: `tests/chaos_api.rs` and `chaos_roles.rs` in CI; no fault in the infrastructure. **Acceptance:** Chaos Mesh/Gremlin scenarios in CI.
- [ ] **QI-37 (M) — Implement visual regression testing (TEST-005).** Why: UI changes need visual review. **State:** nothing. **Acceptance:** Percy/Chromatic integration.
- [x] **QI-38 (M) — Add accessibility testing to CI (TEST-006).** Why: WCAG compliance is critical for healthcare. **There:** axe runs inside the Playwright tests, with a small-screen and reflow check; whether it is every page was not counted again. **Acceptance:** `axe-core` in Playwright tests, all pages pass.
- [ ] **QI-39 (S) — Create database migration tests (TEST-007).** Why: Migration errors can break production. **State:** **in part**: migration tests. **Conflicts with a rule**: migrations have no down file, so that the clinical record is not rolled back (`spec/10-persistence.md`). "Reversible" is not to be built. **Acceptance:** Test that all migrations are reversible.
- [x] **QI-40 (M) — Add load testing to CI (TEST-008).** Why: Performance must be validated continuously. **There:** `scripts/load` with budgets; smoke and benchmarks are gates, the measured run is nightly. **Acceptance:** k6/locust tests with performance budgets.
- [ ] **QI-41 (S) — Enable GitHub secret scanning (SEC-001).** Why: Prevent accidental credential commits. **State:** GitHub's secret scanning is off (read 2026-11-25): a setting, the maintainer's. gitleaks runs over the whole history in CI. **Acceptance:** Secret scanning enabled in repo settings.
- [x] **QI-42 (M) — Implement SAST in CI (SEC-002).** Why: Static analysis for security vulnerabilities. **There:** CodeQL in `ci.yml`. **Acceptance:** Semgrep/CodeQL running in CI.
- [x] **QI-43 (S) — Add dependency vulnerability scanning (SEC-003).** Why: `cargo-audit` should run automatically. **There:** `cargo deny` in `ci.yml`, with advisories. **Acceptance:** `cargo-audit` in CI, fails on vulnerabilities.
- [ ] **QI-44 (S) — Create security review checklist (SEC-004).** Why: Manual review for critical changes. **State:** `docs/security/policy.md`; no checklist. **Acceptance:** `SECURITY-REVIEW.md` with checklist.
- [x] **QI-45 (M) — Implement audit log verification (SEC-005).** Why: Ensure audit logs are tamper-proof. **There:** chain tests in CI; a scheduled check is QA-3. **Acceptance:** Hash chain verification in CI.
- [ ] **QI-46 (S) — Add security headers scan (SEC-006).** Why: Validate HTTP security headers. **State:** headers are tested (`tests/axa_defaults.rs`); no outside scanner. **Acceptance:** OWASP ZAP or similar in CI.
- [x] **QI-47 (M) — Create incident response runbook (SEC-007).** Why: Prepare for security incidents. **State:** `SECURITY.md` says how to report; no runbook. **Acceptance:** `INCIDENT-RESPONSE.md` with playbooks. **Done 2026-12-11:** [`operations/security/incident-response.md`](operations/security/incident-response.md), five playbooks for an incident in the project (a committed secret, the maintainer's account or key, a dependency, a release that is not what its tag says, a vulnerability being exploited), with what a deployer is told. In `operations/` beside the release runbook, not at the root. **Not done:** never followed, no exercise; no deputy; the attestation and yank commands were not tried (no release by the current workflow).
- [x] **QI-48 (M) — Implement SBOM generation (SEC-008).** Why: Software Bill of Materials for compliance. **There:** CycloneDX lists in `release.yml`. **Acceptance:** SPDX/ CycloneDX SBOM generated on release.
- [ ] **QI-49 (M) — Add distributed tracing (OBS-001).** Why: Debug complex requests across services. **State:** **in part**: OS-6; no traces. **Acceptance:** OpenTelemetry traces for all requests.
- [ ] **QI-50 (M) — Implement structured logging (OBS-002).** Why: JSON logs for easier parsing. **State:** not checked what the production log format is. **Acceptance:** All logs in JSON format with request IDs.
- [x] **QI-51 (S) — Add health check endpoints (OBS-003).** Why: Standardize health checks. **There:** `/_health/live` and `/_health/ready`. **Acceptance:** `/health`, `/ready`, `/live` endpoints.
- [ ] **QI-52 (M) — Create monitoring dashboards (OBS-004).** Why: Visualize system health. **State:** nothing. **Acceptance:** Grafana dashboards for key metrics.
- [ ] **QI-53 (M) — Add alerting rules (OBS-005).** Why: Proactive notification of issues. **State:** nothing; QA-3 asks for one. **Acceptance:** Prometheus alert rules for critical metrics.
- [ ] **QI-54 (M) — Implement error tracking (OBS-006).** Why: Aggregate and analyze errors. **State:** nothing. An outside service must not receive patient data. **Acceptance:** Sentry/Error tracking integration.
- [ ] **QI-55 (M) — Add business metrics (OBS-007).** Why: Track clinical workflow metrics. **State:** 17 safety measures are proposed (`spec/clinical-safety/measures.md`); none is computed whole. **Acceptance:** Metrics for patient records, encounters, etc..
- [ ] **QI-56 (S) — Create log retention policy (OBS-008).** Why: Define how long logs are kept. **State:** `governance/retention-schedule.md` has no periods (QA-4). **Acceptance:** `LOG-RETENTION.md` with policy.
- [ ] **QI-57 (L) — Optimize patient matching (PERF-001).** Why: Matcher is core; needs to be fast. **State:** **in part**: `BENCHMARKS.md` and a nightly benchmark; this target was not checked. **Acceptance:** Benchmark: <100ms for 1000 patient match.
- [ ] **QI-58 (M) — Add database query optimization (PERF-002).** Why: N+1 queries, missing indexes. **State:** **in part**: measured under load; audit writes wait on one lock (AG-10). **Acceptance:** All critical queries <100ms.
- [ ] **QI-59 (M) — Implement caching layer (PERF-003).** Why: Reduce database load. **State:** nothing. A cached record can be stale or shown after a refusal: needs a hazard first, and the maintainer. **Acceptance:** Redis cache for frequent queries.
- [ ] **QI-60 (S) — Add connection pooling (PERF-004).** Why: Improve database connection handling. **State:** **in part**: pools of 5, 20 and 50 measured (`scripts/load/results-2026-11-15`); none chosen for a site. **Acceptance:** Connection pool configured and tuned.
- [x] **QI-61 (S) — Create performance budget (PERF-005).** Why: Define acceptable performance limits. **There:** `scripts/load/budgets.json`, `spec/07-non-functional-requirements.md`. **Acceptance:** `PERFORMANCE-BUDGET.md` with limits.
- [ ] **QI-62 (M) — Implement auto-scaling tests (PERF-006).** Why: Validate horizontal scaling. **State:** nothing. **Acceptance:** Tests for scaling to 10x load.
- [ ] **QI-63 (S) — Add database indexing guide (PERF-007).** Why: Help contributors write efficient queries. **State:** `tests/current_views.rs` holds the plans; no guide. **Acceptance:** `docs/database-indexing.md`.
- [ ] **QI-64 (M) — Optimize FHIR search (PERF-008).** Why: FHIR search can be slow. **State:** not measured on its own. **Acceptance:** All FHIR searches <500ms.
- [ ] **QI-65 (M) — Create local development guide (INFRA-001).** Why: Setup is complex; need clear instructions. **State:** **in part**: `CONTRIBUTING.md`, `spec/local-ci.md`. **Acceptance:** `LOCAL-DEV.md` with all setup steps.
- [ ] **QI-66 (M) — Implement container image optimization (INFRA-002).** Why: Current images may be too large. **State:** **in part**: the images are built in stages; sizes not measured. **Acceptance:** Multi-stage builds, <500MB images.
- [ ] **QI-67 (M) — Add infrastructure as code (INFRA-003).** Why: Manual setup is error-prone. **State:** nothing. **Acceptance:** Terraform/Pulumi for deployment.
- [ ] **QI-68 (M) — Create staging environment (INFRA-004).** Why: Test changes before production. **State:** nothing. **Acceptance:** Staging env matching production.
- [ ] **QI-69 (M) — Implement blue-green deployments (INFRA-005).** Why: Zero-downtime deployments. **State:** nothing. An older build refuses a newer database (H-074), so both cannot serve across a migration. **Acceptance:** Blue-green deployment working.
- [x] **QI-70 (S) — Add rollback procedures (INFRA-006).** Why: Quick recovery from bad deployments. **State:** **Conflicts with a rule**: a release with a migration is fixed forward (H-074). A runbook that says so is wanted. **Acceptance:** Rollback scripts and documentation. **Done 2026-12-11, as the rule allows:** [`operations/release/bad-release.md`](operations/release/bad-release.md): with no migration, go back by digest; with one, fix forward, or start the older build knowingly with `EPR_START_ON_NEWER_DATABASE`, or restore and lose what was recorded since. No rollback script, on purpose. **Not done:** never followed or drilled; no on-call exists.
- [ ] **QI-71 (M) — Create backup strategy (INFRA-007).** Why: Data loss prevention. **State:** nothing (AS-7). **Acceptance:** Backup scripts, retention policy.
- [ ] **QI-72 (M) — Implement disaster recovery plan (INFRA-008).** Why: Prepare for major outages. **State:** nothing (AS-7, AG-10). **Acceptance:** DR runbook and tests.
- [ ] **QI-73 (M) — Create VS Code dev container (DX-001).** Why: Consistent development environment. **State:** nothing. **Acceptance:** `.devcontainer/` with all dependencies.
- [x] **QI-74 (S) — Add Git hooks for pre-commit (DX-002).** Why: Catch issues before they're committed. **There:** `.githooks`, by `scripts/install-hooks.sh`. **Acceptance:** Husky/pre-commit hooks for linting, tests.
- [ ] **QI-75 (S) — Implement IDE configuration (DX-003).** Why: Consistent editor settings. **State:** nothing. **Acceptance:** `.vscode/`, `.idea/` configurations.
- [ ] **QI-76 (S) — Create debug configurations (DX-004).** Why: Easier debugging for contributors. **State:** nothing. **Acceptance:** Launch configurations for service, UI.
- [ ] **QI-77 (M) — Add API client generation (DX-005).** Why: Auto-generate clients from OpenAPI. **State:** nothing; `openapi.json` is committed. **Acceptance:** OpenAPI generator for TypeScript, Rust.
- [ ] **QI-78 (M) — Create coding standards guide (DX-006).** Why: Consistency across codebase. **State:** nothing as one page; see UPSKILL-007. **Acceptance:** `STANDARDS.md` with examples.
- [ ] **QI-79 (M) — Implement automated code reviews (DX-007).** Why: Bot reviews for common issues. **State:** nothing. **Acceptance:** Review bot commenting on PRs.
- [ ] **QI-80 (S) — Add documentation preview (DX-008).** Why: Preview docs before merging. **State:** nothing. **Acceptance:** Docs site deployed on PRs.

## Research 2026-11-25 — refusing treatment (RF) and refusing disclosure (DR)

Ranked in plan.md §42. Specs: [treatment](spec/patient-refusal-of-consent/index.md), [by place](spec/patient-refusal-of-consent/countries.md), [disclosure](spec/patient-refusal-of-disclosure-of-records/index.md). **Decided 2026-11-25 by the maintainer: build everything now, England and Wales first (OQ-RF8), an advance decision is shown through a refusal of disclosure and the patient is told (OQ-RF2), and OQ-PI2 and OQ-PI5 become settings (OQ-DR1).** The recommendation had been foundations only. **So screens may exist before a lawyer or clinician has seen them, and each says "unreviewed" until a pack names its reviewers.**

- [ ] **RF-1 (S, decision, clinical) — Who signs, and which place first.** A lawyer, a clinician and the Clinical Safety Officer by name for one place; OQ-RF1, OQ-RF7, OQ-RF8, OQ-RF9, OQ-PI8. **Acceptance:** recorded decisions.
- [x] **RF-2 (S, clinical) — Say which refusal.** **Done 2026-11-26:** the glossary has both; the API census (`openapi::tests::the_api_says_which_refusal_and_never_a_refusal_of_consent`) and the screen census (`tests/unit/i18n.test.ts`, English and Welsh) refuse the words that could mean either; the emergency screen says "a refusal of disclosure"; the spec pages say which. **Not changed:** the folder `patient-refusal-of-consent` keeps its name so that links hold, and the hazard log's H-006 title ("consent refusal") is left for the Clinical Safety Officer. "Refusal of treatment" and "refusal of disclosure" in the glossary, the API descriptions and each screen that says consent. **Acceptance:** a census of the words.
- [ ] **RF-3 (M, clinical) — The rules file and its loader.** **First slice 2026-11-25:** `refusal_rules.rs` in the domain crate and the author's pack for England and Wales, unreviewed; nothing reads it yet. **Loader landed 2026-11-28:** `refusal_pack.rs`, `EPR_REFUSAL_RULES_FILE` read and checked at start (a pack that does not load stops the start with why; no file is no rule); the asking-now list shows the pack in force with its place, day and review, and each record's `pack_gaps`, on the screen too. **Left:** nothing else reads the pack (a withdrawal is never ended by one; ages, the emergency rows); the rule in force is shown only beside asking now. `EPR_REFUSAL_RULES_FILE`, closed lists, a source for every setting, a reviewer and a date; a contradiction, an unknown value or a missing source stops the start; no file is no rule. **Acceptance:** each fault in the spec's table refused by a test; the invariants cannot be set; the rule in force is shown with its place, date and reviewer.
- [ ] **RF-4 (M, clinical) — A refusal of treatment, as a pure library.** **Landed 2026-11-25:** `treatment_refusal.rs`; nothing stores one yet. **Left:** a clinician's review of the fields. The fields and states of the spec, what its form still lacks, and no function that answers "may I treat?". **Acceptance:** the spec's cases as tests; "not known" never decides.
- [ ] **RF-5 (M, clinical) — Its store and API.** **Landed 2026-11-26, service only:** `treatment_refusal_versions`, `/api/patients/{id}/treatment-refusals`, `refusals_seen` on merge and unmerge, hazards H-075 to H-078 (open); **left:** a temporary identity is a flag and a count and not yet kept in a list of its own; no rule pack is read, so a withdrawal is only ever stored as doubted; no patient access; no UI. Append-only; a merge and an unmerge stop for each; a temporary identity is kept apart; a withdrawal that was heard. **Acceptance:** a test for each candidate hazard that can have one; hazard rows with the first code.
- [x] **RF-6 (S, clinical) — Break-glass asks whether they can be asked, and what is at stake.** **Done 2026-11-26** with PI-10: each answer is required and `not-known` is one; the grant and the review hold them; nothing is worked out. The answers decide nothing yet (OQ-PI8). With PI-10. Each answer is required and is somebody's word. **Acceptance:** the grant and its review hold them; nothing is worked out from a diagnosis, an age or a word.
- [ ] **RF-7 (M, clinical) — The emergency sheet and the banner words.** **Banner line landed 2026-11-27, unreviewed:** the patient banner (and the summary page's) names each refusal that stands or is doubted in the record's words, marks doubted, may-be-another-person's and on-a-merged-record, says "none recorded here. This does not mean there are none.", is louder for a list that could not be read than for an empty one, and keeps a refusal or an unreadable list in the small-screen strip; a role that may not read refusals sees no line (H-076). **Emergency sheet landed 2026-11-27, unreviewed:** `/patients/{id}/emergency`, one link from the record: whose record, then each refusal in large type (what is refused and accepted, when, even if life is at risk, who said it, made and last confirmed, its form and where the paper is, any doubt and any withdrawal heard), the same states as the banner, and a print layout. **Recording form landed 2026-11-27, unreviewed:** on the patient page for a role that may read refusals: the person's words first, every yes-or-no with not known, one button that marks each unanswered question not known (the kind is never guessed), the unanswered named before anything is sent, the API's reasons shown. **Changes landed 2026-11-27, unreviewed:** each refusal on record can be doubted, have a withdrawal that was heard recorded (who, how, when; kept as doubted, as no rule in force ends a refusal), or be marked entered in error, each as a new version with why, from the version on screen (a 409 reloads); a doubted one with no withdrawal heard can stand again, with why. A refusal coming to be doubted raises `treatment-refusal-doubted`, and a draft task rule (`doubted-refusal-review`) gives a clinician a task, cancelled when it stands again, is withdrawn or is entered in error (2026-11-27; no task until the rule is approved). **Left:** asking one thing at a time, finishing later; the downtime extract (offline), the timing with clinicians, a screen reader and 400% checked by a person, each language by a speaker, whom to call (needs the pack's contacts). Found in seconds, printable, in the downtime extract; unreadable louder than empty. **Acceptance:** timed with clinicians; screen reader, 400%, each language by a speaker.
- [ ] **RF-8 (M, clinical) — Whether a person can decide this, now.** **First slice 2026-11-26, library only:** `decision_ability.rs` in the domain crate: one judgement about one decision, with no score and no verdict; the four cases as tests; `gaps` says what is not recorded, `disputed` when two people's latest views differ, `age_minutes` for the screen. **Store and API landed 2026-11-26:** `decision_ability_versions`, `/api/patients/{id}/decision-ability` (record, list with age, gaps and disputes) and `…/{judgement_id}/entered-in-error` (clinician only), H-080. **Screen landed 2026-11-27, unreviewed:** on the patient page, each judgement with its age, its gaps in the page's words and a dispute between two people; a form that names the unanswered; entered in error with why. **Left:** a clinician's review of the fields; how old is too old. Its own record with no score: conscious, communicates, decides, help given, about what, by whom; shown with its age, never copied forward. **Acceptance:** the fluctuating, intubated, interpreted and disputed cases.
- [ ] **RF-9 (M, clinical) — Who speaks.** **Library landed 2026-11-26:** `who_speaks.rs`: attorney, guardian or deputy, court, each parent apart, a relative with no power, nobody; the paper seen (original, copy, register) or not, by whom; views one per decision. `summarise` keeps a power not seen apart as claimed; `powers_disagree` counts only powers seen; a relative's word is shown and takes no side; "nobody" beside a speaker is a contradiction. Both acceptance cases are tests. **Store and API landed 2026-11-27:** `speaker_versions`, `/api/patients/{id}/speakers` (record, list with a summary of powers seen, claimed, without power and where powers disagree) and `PUT …/{speaker_id}` (a new version; entered in error a clinician's act, with a reason), H-083. **Screen landed 2026-11-27, unreviewed:** on the patient page, each entry with a power seen apart from one claimed, a relative as a source, where powers that were seen disagree and where nobody is recorded beside a speaker; a form that asks for the paper and names the unanswered; entered in error with why. **Left:** what a power covers is words, not checked against the decision; a place's order of who may speak. Attorney, guardian, parents apart, court, relative with no power, nobody; paper seen or not. **Acceptance:** two parents who disagree are two entries; a power not seen is not a power.
- [ ] **RF-10 (S, clinical) — Asking now, and leaving against advice.** **Library landed 2026-11-26:** `asking_now.rs`: one shape for a refusal now and for leaving against advice (offered; risks, benefits and alternatives explained, in which language and with whose help; refused; accepted; told they may change their mind; in private or with whom; written, signed, witnessed); `pack_gaps` against the pack's `refusal-record`, whose words now include `described`, `benefits-explained`, `alternatives-explained`, `may-change-mind` and `in-private`; the US rule's items and a place's own as tests. **Store and API landed 2026-11-27:** `asking_now_versions`, `/api/patients/{id}/asking-now` (record, list with `left_against_advice`) and `…/{record_id}/entered-in-error` (clinician only), H-081. **Screen landed 2026-11-27, unreviewed:** on the patient page, the list (with how many say the person left against advice) and a form that asks every yes-or-no with not known and names the unanswered; entered in error with why. **Pack gaps landed 2026-11-28:** each record says what the place's pack asks for and it does not show as done, and with no pack nothing is said. **Left:** EC-6's self-discharge flow. One record shape with EC-6: offered, explained, refused, accepted, may change their mind, in private or with whom. **Acceptance:** the US rule's items and a place's own are covered by the pack.
- [ ] **RF-11 (M, clinical) — The interruption on an order.** Once, never a block, the answer kept. **Needs first:** orders. **Acceptance:** rates of each answer are measurable.
- [ ] **RF-12 (L, with people) — Consult before a build.** Those OQ-RF6 names. **Acceptance:** a dated record of who, and what changed.

- [ ] **DR-1 (S, decision) — Do OQ-PI2 and OQ-PI5 become settings?** And OQ-DR2 to OQ-DR8. **Acceptance:** recorded decisions; a data protection officer by name.
- [x] **DR-2 (S) — A refusal on today's consent says whether it holds in an emergency, and whether it was made in private.** **Done 2026-11-26, service only:** `in_emergency` (`holds`, `does-not-hold`, `not-said`) and `in_private` (`yes`, `no`, `not-said`) on `ConsentRecord`, refused on a record that refuses nothing; an old body reads `not-said`; the verdict is unchanged. **Not done:** the UI neither asks nor shows them. Optional fields, no change in effect. **Acceptance:** old records read as "not said"; nothing decides on it yet.
- [ ] **DR-3 (M) — The disclosure rules file and its loader.** **Landed 2026-11-26 in part:** `disclosure_rules.rs` and `disclosure_pack.rs`; `EPR_DISCLOSURE_RULES_FILE` read at start; four contradictions refused (the spec's two, and two more of the author's: no emergency with emergency settings; `opt-in` with `duty`); `Pack::version`. **Left:** the spec's `linked`, `decline`, `compelled`, `secondary`, `young`, `death`, `categories` and `residency` are not keys yet (they need structure, not a word); nothing records the version with a decision, because nothing decides on the pack; no pack ships for a place. `EPR_DISCLOSURE_RULES_FILE`, with RF-3's head and checks. **Acceptance:** each contradiction in the spec refused; a past decision names the version that stood.
- [ ] **DR-4 (M, clinical) — Refuse a person, a unit, an organisation, an entry, a visit.** **Acceptance:** the one refused is not told; nothing shown to them differs; the only one on duty is a named case.
- [ ] **DR-5 (M, clinical) — What the reader is told, by setting.** None, existence or count. **Acceptance:** with none, the answer, its size and its time do not depend on what is hidden, as far as a test can show.
- [ ] **DR-6 (M, clinical) — What is linked is hidden together.** Result, order, medicine, letter, appointment, message, search, count, suggestion, printout. **Acceptance:** the label census, extended to refusals.
- [ ] **DR-7 (M, clinical) — The emergency, by setting.** Whether it beats a refusal, who, again sign-in, hours, notice; a patient may close it. With RF-6. **Acceptance:** one test for each place's row that a pack would use.
- [ ] **DR-8 (M, clinical) — Young people and parents.** Ages and kinds by pack; a birthday, a merge and a new proxy never show what was hidden. **Acceptance:** tests at each edge; separated parents; a child in care.
- [ ] **DR-9 (M) — What a refusal does not stop.** **Compelled disclosures stored 2026-12-08 with OM-4** (`compelled` on a disclosure, with whether the patient was told or why not); the place's list told before choosing is not built. The place's list, told before choosing; compelled disclosures as their own record, with whether the patient was told or why not. **Acceptance:** none is automatic.
- [ ] **DR-10 (S) — A declined refusal.** **Library landed 2026-11-26:** `declined_refusal.rs`: who, the ground (law, risk to another, cannot be done safely) with words, when and how the patient was told, how to complain; `may_decline` is false with no pack, under `binds` set or by default, and for a strength it cannot read. **Store and API landed 2026-11-27:** `declined_refusal_versions` (with `consent_id` and `pack_version`), `/api/patients/{id}/declined-refusals` and `…/{decline_id}/entered-in-error` (clinical administrator), the patient reads their own, H-082. **Left:** the screen that tells the patient; a notice; what a declined refusal changes (it still withholds). Who, why, told when, how to complain. Only where the pack's model allows it. **Acceptance:** impossible under `binds`.
- [ ] **DR-11 (M) — It travels.** Referral, transfer, FHIR `Consent`, export, change of provider, death. **Acceptance:** a receiver that cannot honour it is said to the patient.
- [ ] **DR-12 (L, with people) — Consult before a build.** Those OQ-DR8 names. **Acceptance:** a dated record of who, and what changed.

## Customer request 2026-11-24 — information for matching donors (DM)

[Spec](spec/donor-matching/index.md). The record keeps what laboratories report and never matches.

- [ ] **DM-1 (M, clinical) — Compatibility typing reports.** **Landed 2026-11-25, service only, unreviewed** (H-069): ABO, RhD, HLA, red cell and HLA antibodies and CMV, each with its laboratory, sample and collection time; agreement of separately collected samples, never a group; no donor, recipient, crossmatch or match, held by a test; a clinician keeps, a nurse reads, nobody else. **Acceptance:** a transfusion and a histocompatibility scientist have read the rules; OQ-DM1 answered. **Left open.**
- [ ] **DM-2 (L, clinical) — Reports from the laboratory, not typed.** **Needs first:** OQ-DM3, OR-3. **Acceptance:** a report arrives with its sample and cannot be changed by hand; a typed one is told apart from it; codes checked against a pinned edition. **Not started.**
- [ ] **DM-3 (M, clinical) — A screen, and special transfusion requirements.** **Needs first:** DM-1's reviews. **Acceptance:** `disagree` cannot be missed; nothing on it can be read as the group to issue; reactions and special requirements have a place. **Not started.**
- [ ] **DM-4 (S, explore) — Donation itself.** A patient's decision to donate belongs to a national register (`spec/mobile-apps` §11, BV-14). **Acceptance:** a note on what, if anything, the record shows, and how it cannot go stale. **Not started.**
- [ ] **DM-5 (S, explore) — Liver, heart, lung, cornea and tissue.** Not researched. **Acceptance:** what each needs, sourced. **Not started.**
- [ ] **AG-12 (M, clinical) — Retrieve the duplicates the matcher would have found.** **Two slices landed 2026-11-25** (migrations 45 and 46): a national number however it was spaced; a family name without case, accents, spaces, hyphens and apostrophes, or one part of a double one; names the other way round; a birth date with its day and month the other way round. 9 of 19 kinds became 16, and the query became faster. **Left:** a name that sounds alike and a birth year alone, which widen the list much more; how many more registrations are held for a person (a site's names). **Acceptance:** each is measured on the load data; the list is still strongest first.
- [x] **AG-13 (S, clinical) — The matcher must not offer an automatic link for twins one letter apart.** **Needs first:** OQ-AG8. **Acceptance:** `KNOWN_WRONG` is empty, and no pair in `tests/shared_place.rs` is `A` without an identifier; the matcher's spec and changelog say what changed; the screen does not call a decision that nobody acts on an automatic link. **The rule is built 2026-11-25** in matcher 0.9.0 (OQ-AG8 answered: no), with a property test under every threshold at its lowest. **Done 2026-11-25:** 0.9.0 is published and the service uses it (both approved by the maintainer, the second as an exception to the two-day cooldown); `KNOWN_WRONG` is gone, no row of `tests/shared_place.rs` is `A`, and the screens say "Very alike. A person must decide". No clinician has reviewed the rule.

## Audit 2026-12-03 — patient identity, chart editing, search; and production readiness

Two audits by other models, `docs/audits/codex-2026-12-03.md` (revision `0b3b417a1`) and `docs/audits/gpt-6-2-astra-high.md` (revision `e4853853`), assessed against `35fe81f52` on 2026-12-04, moved here and deleted (both are in git history, `d4171e8bc`). The second file was only a summary of a seven-task report that was never committed; for CQ-55 to CQ-58 it gave one phrase each, and what they say below was found by reading the code. **Everything here was established by reading**, except that the identifier conversion in CQ-47 was run. No finding was reproduced against a running service. Hazard ids are the ones each touches; no hazard row is changed until its fix lands.

**Advice.** Stay on synthetic data. Do the clinical ones in this order: CQ-46 and CQ-52 (two controls the hazard log claims and the running service does not have), CQ-47, CQ-48, CQ-53, then CQ-55, CQ-56, CQ-50, CQ-51 (CQ-51's refusal gap first), CQ-49, CQ-54, CQ-57. CQ-58 and CQ-59 can go beside them.

- [x] **CQ-46 (M, clinical, H-020, H-001, H-075, H-041) — A chain of merges cannot join conflicting national numbers (codex 1).** `links::merge` judges only the two records named, so A(number X) into B(none) into C(number Y) is accepted, although H-020's controls say two different verified numbers always refuse. Under the merge lock, judge every record linked to the source against every record linked to the target, and refuse on `DifferentNationalNumbers` or `DifferentIhis` only (refusing every `NonMatch` would block a change of name). Also refuse, in `patients_store::update`, a new number that conflicts with a merged source: the audit did not say this. Find groups that already conflict and report them; do not unmerge by itself. **Acceptance:** the second merge is 422 `different_national_numbers` with the numbered record on either side; the first link stays; the same number spaced differently is accepted; the update is refused. **Landed 2026-12-04:** the merge and the edit refuse (`links.rs`), an HL7 update is kept for a person; reproduced first by three failing database tests. **Left:** finding groups already joined; the case through the HTTP API (tested at the store and the feed). **Done 2026-12-11:** `GET /api/patient-links/clashes` lists the groups that already clash, for a clinical administrator, as record ids and codes (`tests/links_store.rs`, with a group planted as one joined before the check); the chain and the joining edit are tested through the HTTP API (`tests/http_conflicts.rs`). **Not done:** no screen shows the report and nothing runs it on a schedule; it was not run on a database of real size (each group is read record by record under the merge lock); the HTTP tests passed at the first run.
- [ ] **CQ-47 (M, clinical, H-001, H-020, H-016, H-012; a new hazard) — An edit keeps identifiers its author did not change (codex 2).** The edit form reads the first national number and writes it over every one (`patient.ts`), so a postcode-only save turns `[X, mrn, Y]` into `[X, mrn, X]`; blanking the field removes all of them. Leave identifiers as they were unless the field changed; with several different numbers, show them and ask which to correct. The banner, emergency page, search list and my-record show only the first: decide what they say. **The HL7 feed does the same** (`adt_feed.rs` compares only the first and overwrites by system): fix it with this. **Acceptance:** browser to API read, a postcode-only edit keeps both in order; a single-number correction works; an incoming `[X, Y]` onto `[X]` does not silently replace X. **Landed 2026-12-04 (H-085, open):** the form, the displays and the feed; reproduced first by failing unit tests on both sides. **Left:** the browser case against a running API (it is stubbed); the compare page shows the first number only; records already changed are not searched for.
- [x] **CQ-48 (S, clinical, H-034, H-016, H-020) — Saving identity keeps the site time zone, photo and merged records on the open chart (codex 3).** PUT answers with less than GET and the page replaces the chart with it, so times fall back to UTC (09:30 in New York would be sent as 09:30Z). Merge the answer into what is shown, then read again for the view fields; type the two answers apart; the same-version look also copies `replaces` and `site_time_zone`. Make the e2e PUT stub answer as the service does. **Decide:** should a missing zone block time entry instead of meaning UTC? **Acceptance:** after a save at a New York site the photo, merge control and zone remain, and 09:30 on a December date submits `14:30Z`. **Landed 2026-12-04:** reproduced first by a failing browser test. **Decided 2026-12-05 by the maintainer: block.** **Landed 2026-12-05:** the read says `site_time_zone_set`; with it false or absent no time can be typed, stored instants are kept on correction; every time entry offers "Now", saved as the UTC instant (the maintainer's decisions); browser, unit and service tests. The browser tests use a stubbed API.
- [x] **CQ-49 (S, clinical, H-002, H-006) — Search offers the next page when the first is empty (codex 4).** `noResults` only when there is no next link; the continuation button outside the non-empty branch. The wording stays neutral about consent. The mobile apps need the same rule when they search (MP-7). **Acceptance:** an empty page with a next link shows the button and no "No patient matches."; the next page shows the patient; a last empty page shows the message. **Landed 2026-12-05** for the web UI. **Left:** the mobile apps (MP-7).
- [x] **CQ-50 (S, clinical, H-020, H-008) — A merge that could not be read is refused (codex 6).** The reader stops past 16 links and the writer does not look. Refuse inside the transaction when the deepest path would pass 16 (`chain_too_long`, with UI words); `tests/links_store.rs` asserts today that the 17th merge succeeds and must change. The same read error also breaks the write guard, `death_store` and `adjustments_store`. Find chains already too long (unmerge still works on them). **Acceptance:** the 16th succeeds, the 17th is refused with nothing appended, also from a deep branch; every record still reads. **Landed 2026-12-05.** **Left:** finding chains already too long.
- [x] **CQ-51 (M, clinical, H-020, H-075) — Undo is offered only for a link that exists (codex 5).** With A into B into C the chart offers to undo "A into C", which is 422. Return the group's direct links and offer one action each, naming both records. **First**, a gap the audit did not report: `unseen_on_unmerge` looks at refusals on the immediate target only, so separating A from B while B is under C does not ask about refusals recorded on C. **Acceptance:** each offered action succeeds and separates the groups it names; a refusal on C stops the A-from-B unmerge until looked at. **Landed 2026-12-05:** the refusal gap reproduced first. **Left:** records are named by id, not by person; an unmerge deeper in a chain does not stop for anything other than refusals of treatment recorded higher up (allergies and other entries written since may be the other person's too, as before).
- [ ] **CQ-52 (S, clinical, H-001, H-020) — The service runs the matcher fix for conflicting numbers and years (astra 1).** The source in this repository refuses the automatic link; the service builds the published 0.9.0, which does not: `{X,Y}` against `{X}`, and 1980 against 1990-05-01 with a shared number, are still `AutoLink`. **0.10.0 was published 2026-12-07** with these rules; left: move the service (and the domain crate) to it. **Decide** (Clinical Safety Officer): `{X,Y}` against `{X}` becomes `NonMatch`, so a true duplicate with a superseded number cannot be merged; or `Review` with a conflict. A contradictory year in the review band still carries no conflict code. **Acceptance:** both cases, both orders, through the matcher and through compare and merge, return the conflict. **Moved 2026-12-11:** the service and the domain crate build matcher 0.10.0. A unit test in `src/links.rs` holds both cases in both orders through compare and through a merge's verdict; it fails on 0.9.0 and passes on 0.10.0. The database-free tests and all 307 database tests pass. **Still open:** the Decide (so the task stays open); a merge of such a pair is not tested through HTTP against a database, only through `judge`, which `merge` calls; how many pairs change decision at a site was not measured; CQ-60's fix is not published.
- [x] **CQ-53 (S, clinical, H-017) — A photo can be added again after one is withdrawn (astra 4).** The read gives `photo_version: null` after a withdrawal, the UI sends `expected_version=0`, and the store holds the withdrawal's number: 409 every time. Add a field with the latest photo record version; keep `photo_version` meaning there is a photo. The e2e stub restarts numbering and hides it. **Acceptance:** upload, withdraw, reload, upload succeeds (database test and browser test); a stale writer still gets 409. **Landed 2026-12-04:** `photo_record_version` on the read; both tests failed first.
- [ ] **CQ-54 (S, clinical, H-005, H-006, H-016) — A background 403 stays cleared (astra 2).** The patient page clears; `my-record` clears but `load()` has no request ticket, so an older 200 can put the records back. No browser test sends a look into a 403. **Decide** whether a section's 403 clears the chart. **Acceptance:** on both pages a 403 removes the name and every action, and a late 200 does not restore them. **Landed 2026-12-05:** reproduced first on both pages. **Left, for a human:** the Decide (a section's 403 leaves the chart as it is).
- [x] **CQ-55 (M, clinical, H-043, H-005, H-006) — A replayed response is authorized again (astra 5).** The idempotency layer sits inside the route's role gate only, so after a relationship ends or consent is refused the same caller, key and body get the stored patient data for up to 24 hours, and a replayed create is audited with no patient. Run the record-level decision again before releasing the body; do not change the key (the write would run twice). **Acceptance:** after revoking, a retry is 403 with no body, no second write, and an audit row naming the patient. **Landed 2026-12-05:** reproduced first (a 201 with the observation after the relationship ended). **Left:** routes that name no patient, the second record of a merge, labels added since.
- [x] **CQ-56 (S, clinical, H-050) — Results and their signatures are read at one moment (astra 6).** `results_store::list` reads current versions, sign-offs and signed versions in separate statements, so a correction signed between them shows version 1 as current beside a signature of version 2. Use one `REPEATABLE READ, READ ONLY` transaction; look at other multi-query reads (the patient view). No screen shows results yet. **Acceptance:** a deterministic test with a write between the reads never shows a signature above the current version. **Landed 2026-12-05:** reproduced first, then one snapshot. **Left:** the patient view (version, photo, merge status) and the allergy list (entries, then the statement) are still separate statements; read only, not tested for a case that misleads.
- [ ] **CQ-57 (M) — Release tags are published only after the checks (astra 7).** `release.yml` pushes the version, `major.minor` and `sha-` tags before the attestation and the release; its tests are `--lib` only; nothing requires CI green on the tag; the image is never started; an older patch would move `major.minor` back. Push by digest, smoke test, attest, require `ci-ok`, then tag. No release has been made. **Acceptance:** a forced failure after the build leaves no public tag. **Built 2026-12-05** (`spec/local-ci.md`, "Releases"): shown by the order of the jobs and a test of it, and the copy by digest then tag run against a local registry. **Left:** the workflow has never run on GitHub, so the acceptance is not demonstrated there.
- [ ] **CQ-58 (S then people, H-009, H-042; probably a new hazard) — A restore that is checked, and witnessed (astra, recovery).** `scripts/backup-restore-drill.sh` has never run on a database, counts the dropped `outbox_events` table, compares row counts only and times `pg_restore` only; `production-readiness.md` still says no procedure exists. Fix those, then drill: the recovered patient version, signature, audit verification and pending delivery, with time and loss. A `pg_dump` drill cannot show the 5-minute recovery point. With AS-7 and AG-10. **Acceptance:** the drill passes on synthetic data and a named person witnessed it. **Script fixed 2026-12-05** (it now compares contents, sequences, triggers and functions, starts the service on the restored database to verify the audit chain, and refuses a target that is not empty); it passed on synthetic data, unkeyed chain, 18 outbox events with 5 still owed; H-086 added. **Left, for people:** a named witness, a keyed-chain run on data written with the key, scheduled backups and point-in-time recovery (AS-7).
- [x] **CQ-59 (S) — Tests for the refresh rules already fixed (astra 3).** A newer version is not overwritten by an older one, a withdrawal or merge at the same version shows, and typing survives; none of this has a test. Also copy `replaces` at an unchanged version and discard a look that was in flight during a photo change. **Acceptance:** browser tests for each. **Landed 2026-12-05:** three browser tests; the in-flight look reproduced first and fixed (`replaces` was already copied by CQ-48).

## Dependency 2026-12-06 — axa 0.25

axa 0.25.0, axa-test 0.16.0 and the axa crates beside them were published on 2026-12-06 at about 21:40 UTC, inside the
two-day cooldown; **the maintainer approved the exception on 2026-12-06.** The minimum was lifted for the one update
command; the settings are unchanged. Upgrade guide: `help/upgrading-to-0.25/index.md` in the axa repository.

- [x] **AX-20 (S) — Upgrade to axa 0.25.** **Done 2026-12-06:** only the nine axa entries of the lockfile moved.
  Migration 54 brings the outbox to `axa-transactional-outbox` 0.5.0. The job queue's changes need nothing: the service
  makes no queue tables and has no worker. The service sets no timeout override. **Not taken:** the
  `post-quantum-cryptography` feature, as the service already asks rustls to prefer the hybrid, and turning it on put
  some seventy unused crates in the lockfile.

## Audit 2026-12-07 — identity matching, chart refresh, mobile banners, release tags, and CI speed

Two reports committed by Codex, `docs/audits/codex/2026-12-07.md` (revision `31ea7cf04`) and `docs/audits/codex/testing.md` (revision `2364c86d3`), assessed against `04ef4a474`, moved here and deleted (both are in git history, `04ef4a474`). Each finding was confirmed in code, plus an additional `SuspicionAmend` / `SiteTimeInput` zone-refresh gap found during review.

- [x] **CQ-60 (S, clinical, H-001) — Isolated alphabetic combining marks must not satisfy the matcher's name guard (codex 1).** `fold_name` (`electronic-patient-record-matcher-with-rust/src/normalize.rs`) checks `is_alphabetic()` before `is_combining_mark()`, so Devanagari vowel sign AA (`U+093E`) passes as a base letter and allows `AutoLink` on a shared national health number with no real given name. Check `is_combining_mark` first and keep marks only after a base letter; update `electronic-patient-record-matcher-with-rust/spec/index.md` and `tests/main/marks.rs` (plus `H-001` noting published 0.9.0 and 0.10.0 still carry the slip until the next release and `CQ-52`). **Acceptance:** a mark alone or after a separator is dropped, consonant+mark stays intact, and `compare` returns `Review` with `FieldUnavailable(GivenName)` in both record orders. **Landed 2026-12-10, in the source:** reproduced first by two failing tests (`AutoLink` on a lone `U+093E`); the mark test now comes first. **Left:** a matcher release, and the service taking it (CQ-52).
- [x] **CQ-61 (S, clinical, H-034, H-087) — A background site-zone refresh must not overwrite or shift open correction/amendment times (codex 2 + review).** In `VitalsSection.svelte`, a refresh effect calls `startAt(thisMinute())` when `entryZone` changes, replacing an open vital-sign correction's `effective_at`; in `SuspicionAmend.svelte` / `suspicions.ts` (`buildAmendment`) and `SiteTimeInput.svelte`, changing `entryZone` shifts an untouched `point_of_suspicion` or reinterprets a pending typed wall time in the new zone. Add `rezoneTimeInput` in `src/lib/vitals.ts`, separate `patientId` reset from `refresh` and `entryZone` changes in `VitalsSection.svelte`, carry `kept` in `AmendForm` (`buildAmendment`) and `SiteTimeInput.svelte` across all 5 `SiteTimeInput` forms, and update `electronic-patient-record-ui-with-svelte/spec/index.md`, `spec/time-zones.md`, `H-034`, and `H-087`. **Acceptance:** unit and browser tests confirm a vital-sign correction keeps the exact original UTC instant (including seconds) across a background `UTC` → `America/New_York` zone refresh, and suspicion amendments / typed inputs do not silently shift zones. **Done 2026-12-10:** `rezoneTimeInput`; the vital signs section resets only for another patient; `SiteTimeInput.svelte` converts on a zone change, which covers all its forms, so `AmendForm` needed no `kept` of its own. Two browser tests failed first. **Found while doing it:** a section's `patientId` effect ran again whenever a look replaced the record on the page, zone or not (CQ-67). **Not done:** only vital signs and "asking now" were crossed in a browser; the suspicion amendment was not.
- [x] **CQ-67 (S, clinical, H-016) — A background look that brings the same patient must not start a section's form again.** `/patients/[id]/+page.svelte` passes `patientId={stored.id}`; a look that replaces `stored` (a photo, a merge, the zone, or a newer version when nothing is typed in the identity form) makes every section's `$effect` that reads `patientId` run again, though the id is the same. Seen in `VitalsSection.svelte` (CQ-61). Thirteen components read it that way; `DeathSection`, `AdjustmentsSection`, `ReferralsSection` and `AmendmentsSection` empty or close an open form in that effect. Pass a derived id from the page (and from `/my-record`), so it changes only when the patient does. **Acceptance:** a browser test types into an open adjustment or death report form, a look brings a changed photo version, and the typing is still there; no section reads its list again for the same patient. **Done 2026-12-10:** the page hands sections a derived id; `AdjustmentsSection`, `PatientAmendments` and `PatientDisclosures` compare the id themselves (on my-record the list is replaced at every look, and the form was emptied every minute). Two browser tests failed first. The banner's four feeds are still read at every look, by design. **Not done:** only the needs form was crossed in a browser; whether the extra reads before this were written to a patient's access log was not looked into.
- [x] **CQ-62 (S, clinical, H-016, H-020) — A merged chart arriving at a newer identity version while dirty shows the survivor link and hides writes (codex 3).** In `electronic-patient-record-ui-with-svelte/src/routes/patients/[id]/+page.svelte`, a background `GET` at a higher version while the form is dirty stores the response in `latest` while the survivor link and write controls still check `stored.replaced_by`. Project accepted view fields (`replaced_by`, `replaces`, `merges`, `photo_version`, `photo_record_version`, `site_time_zone`, `site_time_zone_set`) onto `stored` on newer versions too while keeping the draft, and update `electronic-patient-record-ui-with-svelte/spec/index.md`, `H-016`, and `H-020`. **Acceptance:** browser test with dirty version 2 receiving version 3 with `replaced_by` displays the survivor link and removes edit and photo controls. **Done 2026-12-10:** the look copies what a read adds at a newer version too, typed into or not; the browser test failed first. **Not done:** the typing goes out of sight with the form and is not offered to the surviving record; until the next look the old record still shows its forms (the service refuses the write).
- [x] **CQ-63 (S, clinical, H-016) — An open chart updates its banner age across midnight and month boundaries (codex 4).** `PatientBanner.svelte` defaults `today` to a mount-time `new Date()`, so an open chart stays at yesterday's age past midnight. Tick `clock` internally in `PatientBanner.svelte` when `today` is omitted, pass `today={now}` from `/patients/[id]/+page.svelte` and `/my-record/+page.svelte` (refreshing `now` on `load`/`look` answers too), and update `electronic-patient-record-ui-with-svelte/spec/index.md` and `H-016`. **Acceptance:** browser tests crossing the site's midnight update both an adult year age and an infant month age without reload. **Done 2026-12-10:** the banner keeps a 15-second clock when no date is handed to it; the patient page and my-record hand it theirs, refreshed at each read. The browser test and a unit test failed first. **Not done:** my-record and the summary and access pages were not crossed over midnight in a browser; a sleeping tab is late until its timer runs.
- [x] **CQ-64 (S, clinical, H-016) — `ageOn` validates and compares `YYYY-MM` partial birth dates at month precision (codex 5).** `ageOn` (`electronic-patient-record-ui-with-svelte/src/lib/patient.ts`) returns early before checking `m[2]` when `m[3]` is absent, returning `about 0 years` for a future month in the current year and accepting invalid months like `2026-13`. Validate `1..=12` and compare `(ty - year) * 12 + (tm - month) >= 0`; update `electronic-patient-record-ui-with-svelte/spec/index.md`, `tests/unit/patient.test.ts`, and `H-016`. **Acceptance:** unit tests cover invalid months and previous, current, and following months of the current year. **Landed 2026-12-10:** reproduced first by a failing unit test; the site's month decides. **Left:** the same rule in the mobile apps' banners was not checked.
- [x] **CQ-65 (S, clinical, H-061, H-085) — Native mobile banners show every distinct national health number (codex 6).** Extend `CQ-47` to `electronic-patient-record-mobile-app-with-swift/Sources/EPRCore/Banner.swift` and `electronic-patient-record-mobile-app-with-kotlin/core/src/main/kotlin/org/electronicpatientrecord/core/Banner.kt` before search ships: add `NationalNumber.digits`, deduplicate in record order, format `3 3 4`, join with `", "`, keep other identifiers on their own line, and update `spec/mobile-apps/index.md`, subproject specs, `H-061`, and `H-085`. **Acceptance:** shared fixture tests on web, iOS, and Android match. **Done 2026-12-10:** `NationalNumber.digits`, `.all` and `.text` in both apps; nine shared cases in `spec/mobile-apps/fixtures/national-numbers.json`, run by the web UI's unit tests, `swift test` and `:core:test`; a change to the fixture runs all three in CI. **Not done:** the mobile tests were written with the code, not seen to fail first (they name the new functions); a byte-order mark inside a number is handled differently by the web UI and is not in the cases; no device was used.
- [x] **CQ-66 (S, CQ-57) — Concurrent patch release promotions serialize per `major.minor` series (codex 7).** `.github/workflows/release.yml` computes `tags` in `verify` before `image` builds, so an older patch finishing later could move `major.minor` back. Serialize `promote` by `release-promote-<series>` concurrency group, fetch tags in `promote`, and add `scripts/release-publish.sh promote` (reading existing registry tags via `skopeo list-tags` into `scripts/release-tags.sh`); update `spec/local-ci.md` and `scripts/test_release.sh`. **Acceptance:** a reverse-order promotion test leaves `1.2` on the newer patch digest. **Done 2026-12-11:** `verify` no longer hands on tags; `promote` waits in `release-promote-<series>`, fetches every tag and runs `release-publish.sh promote`, which works out the tags then. `scripts/test_release.sh` promotes 0.1.11 and then 0.1.10 and holds that `0.1` was given once, to the newer digest. **Not done:** the registry's tags are not read (`skopeo list-tags`): git's tags decide, so a release tag deleted from git would mislead it; the workflow was not run on GitHub (no release has been made by it); with three promotions of one series queued GitHub cancels the middle one.
- [x] **CQ-68 (S, clinical, H-011) — A patient or proxy link must say how identity was checked.** Found 2026-12-11 by hand: a `self` relationship was accepted with no `reason`. A new `self` or `proxy` relationship with no reason, or a blank one, is now a 422 and nothing is kept (service spec, `tests/http_proxy_scopes.rs`, H-011). **Not done:** the reason is free text nothing checks; the clinician interface's field is required for the patient or a proxy since the same day, and a reason of spaces only still reaches the service and shows its English refusal; earlier relationships are not looked at; a second person approving a link is still H-011's residual. **Later the same day:** a change (`PUT`) that leaves a `self` or `proxy` relationship active needs the reason too, so that a proxy's terms cannot be widened silently after a narrow grant; ending needs none. Seen failing with the rule switched off.
- [ ] **CQ-69 (S, the maintainer's) — Signed commits are required, or the policy says they are not.** Read 2026-12-11: 70 of 935 commits on `main` are not verifiably signed (69 unsigned from 2026-10-31 to 2026-12-02, one whose signature cannot be checked); every commit since 2026-12-03 is; `main` has no protection rule and the repository no ruleset, so nothing refuses an unsigned commit or a force push. The security policy now says this. The tag `v0.2.0` is not signed either (its commit is). **Decide:** a ruleset on `main` that requires signatures and refuses force pushes and deletion (a GitHub setting, and the same on each mirror that allows it), or the reason there is none. **Acceptance:** the setting is on and an unsigned push is seen refused, or the policy states the decision.
- [x] **LC-20 (S) — Classify known doc and generator inputs explicitly in `scripts/ci-changes.sh` (testing 1).** `scripts/generate-status.sh` and per-project `CHANGELOG.md` edits triggered all compile/container jobs (`31ea7cf04`). Place explicit rules above the project-directory wildcards for `electronic-patient-record-*/CHANGELOG.md`, `scripts/generate-*.sh|py`, and `scripts/gates/docs-*` leaving `rust/ui/swift/kotlin` false while `docs` runs unconditionally, and add the `31ea7cf04` 5-file fixture to `scripts/test_ci_changes.sh`. **Done 2026-12-10:** one rule at the top of `ci-changes.sh`; four fixed cases in `test_ci_changes.sh`, the five files of `31ea7cf04` among them; the census of files read across projects still passes (22). **Not verified:** on a real push (the next commit that touches only such files will show it).
- [x] **LC-21 (S) — Opt pure Vitest unit suites into Node environment (testing 2).** Add `// @vitest-environment node` at the top of the 8 pure unit test files measured in `testing.md` (`data-age`, `next-link`, `axe-route-coverage`, `translation-register`, `no-api-error-text`, `links-use-localize-path`, `theme-contrast`, `locales`), verifying unchanged test count and coverage under `scripts/gates/ui-unit.sh --coverage`. **Done 2026-12-10:** the eight files carry the directive; 710 tests pass and 2 are skipped, before and after; one local run went from 6.5 s to 5.7 s (one run each, not a measurement). **Not done:** the coverage figures before and after were not compared line by line; the gate with `--coverage` passes.
- [ ] **LC-22 (M) — Separate matcher-only releases from service binary and container image jobs (testing 3).** Classify matcher-only changes separately in `scripts/ci-changes.sh` while keeping cross-project census tests (`risk_field_census`, `licence_files`) covered.
- [ ] **LC-23 (S) — Deduplicate local pre-push checks across mirrored remotes (testing 4).** Avoid re-running identical `--fast` doc/code gates four times per mirrored `git push`.
- [ ] **LC-24 (M) — Parallel sharded scratch-database execution for `service-database.sh` (testing 5).** Measure two parallel scratch-DB processes after one build against the unsharded baseline.
- [x] **LC-25 (S) — The database tests on a database many runs old.** Found 2026-12-11 on a local test database about 190 runs old (2,317 patients): `http_roles` and `openapi_responses_roles` look for a new emergency grant in the unreviewed list, which is oldest first and cut at the list limit, so they fail once more grants than that wait; `balp_claim` and `http_aggregates` were refused a registration as a possible duplicate of an earlier run's patient (the second now uses a birth date of its own; the first already did, and collided anyway). CI is not affected: its database is new each run. **Acceptance:** each test finds its own rows whatever the database holds (review the grant it made, or ask for it by id), or `spec/local-ci.md` says to run the suite on a new database named `*_test` and `service-database.sh` makes one. **Done 2026-12-11, the second way:** `ci-local.sh --full` already makes a scratch database per run (LC-4); `spec/local-ci.md` now says to run the gate by hand only on a new database, and how. **Not done:** the four tests still depend on an empty enough database; `http_aggregates` alone was changed.

## Research 2026-12-08 — OpenEMR's release features (OM)

Ranked in plan.md §43. [Spec](spec/openemr/index.md). One wiki page read; nothing built. Each clinical task needs a clinician's review of the fields before a build, and a hazard row in the commit that builds it.

- [ ] **OM-1 (S, clinical) — Every rule and score says where it comes from.** **First slice 2026-12-08, task rules:** `source_attributes.rs` in the domain crate; `[rule.source]` required on every task rule, built in or a site's file, checked when read; the dry run returns it; H-059's controls say so. **Left:** suspicion pathways (they name `sources` keys only), a task in a team's list does not carry its source, no screen shows it, and the two built-in rules' attributes are the author's own (`not-known` evidence), unreviewed. From ONC (b)(11) source attributes, without the law: author, evidence and its date, intended population, known limits, who reviewed it and when, and whether it is predictive. Shown from the alert or score ("why"), and listed for the Clinical Safety Officer. **Acceptance:** a census test fails for any score, alert or rule (EM-3, NEWS2 and the rest) without every attribute; `not-known` is allowed and shown, an empty field is not.
- [ ] **OM-2 (S, clinical) — A summary layout may reorder; it may never hide safety.** **First slice 2026-12-08, UI only:** the summary page renders through `sectionsFor` (`lib/summary.ts`); banner and allergies pinned first, the not-shown lists pinned last, vital signs movable; a layout naming a pinned section is refused whole; a test holds the list to the page (H-088). **Left:** no pack carries a layout and nothing loads one; the full patient page (`/patients/[id]`) is not under the guard; alerts do not exist yet to pin. Before any care-setting layout ships ([care settings](spec/care-settings.md)): the banner, allergies, refusals, alerts and anything labelled safety-critical are outside every layout's reach. **Acceptance:** a census over every pack's layout; a layout that names one of them fails to load, with why.
- [ ] **OM-3 (M, clinical) — Health concerns apart from problems.** A category on the [problem list](spec/problem-list/index.md), raised by the patient or the team, never shown or sent as a diagnosis; FHIR `Condition` category `health-concern`. **Needs first:** EH-15, OQ-OM2. **Acceptance:** a concern never appears in a diagnosis list, count or export as one.
- [ ] **OM-4 (M) — A record of disclosures outside.** **First slice 2026-12-08, service only:** `disclosure_versions` (migration 55), routes under `/api/patients/{id}/disclosures` to record, list, tell later and mark entered in error; the patient's list holds only what they were told (H-090). **Staff screen 2026-12-09:** `DisclosuresSection.svelte` on the record page lists, records, tells later and marks in error. **Left:** the census over outbound paths (the outbox has no sender yet, and an API token's reader is not yet known to be outside); **Patient's list 2026-12-09:** `PatientDisclosures.svelte` on `/my-record`. **Review list 2026-12-09:** `GET /api/disclosure-reviews` (and `/count`) for the clinical administrator: those not told whose day has come. **Its screen 2026-12-09:** `/disclosure-reviews`; its day is the site's day (2026-12-09). **Decided 2026-12-09:** only the patient's treating team records a disclosure not told; a proxy whose terms list the access log reads what the patient reads. **Left:** no count beside the navigation link; the access log does not show disclosures beside reads. Each disclosure to a body outside the organisation: what, to whom, why, the legal basis, who decided, whether the patient was told or why not. Readable by the patient beside the access log (SE-6). With DR-9 (compelled disclosures) and VC-6. **Acceptance:** a census over every outbound path (referral, FHIR read by an outside client, `$export`, EHI export, letter, print for another body); a path with no record fails.
- [ ] **OM-5 (S) — A log of what was printed or downloaded.** **First slice 2026-12-08:** downloads were already audited (audit export, the access-log CSV); a print of the record, summary or emergency page is now recorded (`POST /api/patients/{id}/printed`, an audit row the patient's access log reads as `printed`), and the paper says whether it was (H-089). **Left:** the versions printed are not named; the paper names who printed only when someone is signed in (2026-12-09), and by the name the sign-in gives, which may be an identifier; a print under a hidden label is not refused or redacted (DR-6); other pages are not covered; a browser's own print may say "not known". Who, when, which record and which versions, for which purpose; the copy carries who and when, and never what was hidden. **Acceptance:** every print and download route writes one audit event (census); a printout under a hidden label is refused or redacted, with DR-6.
- [ ] **OM-6 (M, clinical) — One related person.** Proxy (PA-5), next of kin, attorney or deputy and the paper seen (RF-9), carer, emergency contact: one person per patient with roles, each role with its own basis and end; FHIR `RelatedPerson`. **Acceptance:** two roles of one person are one row; two people are never joined by a name; ending one role ends nothing else.
- [ ] **OM-7 (M, clinical) — Children's growth charts.** Weight, length or height, head circumference and BMI as centiles on a named reference (UK-WHO by default; WHO or CDC as a setting), corrected for gestation where it applies. **Needs first:** OQ-OM3. **Acceptance:** centiles match the reference's published worked examples; the reference and its version are on the chart.
- [ ] **OM-8 (M, clinical) — Implantable devices.** **First slice 2026-12-08, service only:** `implant_versions` (migration 56), routes under `/api/patients/{id}/implants` to record, list and change as a version; MRI status as recorded with conditions when conditional; the list says `none-recorded`, never none, and names implants in place that are MR unsafe or not known (H-092). **FHIR R4 `Device` 2026-12-09:** `GET /fhir/R4/Device?patient=`, read-only, the same decision and audit row. **On the summary 2026-12-09:** a pinned "Implants" section lists those in place with their MRI status and notes any MR unsafe or not known. **On the record page 2026-12-09:** `ImplantsSection.svelte` lists every implant, records one, a removal, and an entry in error. **Emergency sheet 2026-12-09:** implants in place, below the refusals, decided by the maintainer. **R5 2026-12-09:** `/fhir/R5/DeviceAssociation?patient=`, each with its `Device` included, written as R5, passing the HL7 validator. **Left:** US Core Implantable Device profile (it wants the UDI parsed and a SNOMED type); a statement that the patient has none, and by whom; UDI parsing against GUDID or the UK register. Device, identifier (UDI where present), site, date in and out, MRI safety status as recorded, with its source. **Acceptance:** the list is in the summary and FHIR `Device`; "none recorded" is not "none".
- [ ] **OM-9 (S) — Occupation and employment.** Occupation, industry, dates, and exposures as told; coded where a code exists. **Acceptance:** it is a generalised field in the [research dataset](spec/research-dataset/index.md) rules (rare codes to "other").
- [ ] **OM-10 (S, clinical) — An average of readings, with its inputs.** **First slice 2026-12-08, the rule only:** `derived_average.rs` averages readings under a named, versioned rule with its source (NICE NG136 home blood pressure: 4 days, first day dropped), names the readings used and dropped with why, and gives no value with a reason on too few days; days are the site's (H-091). **Left:** no route, store or screen; no ambulatory rule; the stored observation is not yet derived from it. A derived observation (for example home blood pressure) names the readings it used, the rule (days, readings dropped) and its version; a missing reading is not a zero. With [device readings](spec/device-readings/index.md). **Acceptance:** recomputing from the named inputs gives the same value; too few readings gives `null` with a reason.
- [ ] **OM-11 (M, clinical) — Social needs.** Screening instruments as Questionnaires (DO-4), answers as observations, a need as a health concern (OM-3), a referral to a link worker or service. **Needs first:** DO-4, OQ-OM4. **Acceptance:** no answer feeds a score that decides access to care (equity audit); the patient may decline each question.
- [ ] **OM-12 (M) — A clinic flow board.** Arrived, waiting, in room, seen, left, with time in each state, for one clinic, through the scheduling port. The outpatient twin of TR-8. **Acceptance:** states from the appointment's own events; a patient with no event shows as not known, never as waiting.
- [ ] **OM-13 (S) — Check addresses and professional numbers, and keep the source.** An address offered from a national file, an organisation from ODS, a professional from the GMC, NMC or HCPC register, each with source and date; the typed text is kept. **Acceptance:** a check never rewrites what was typed; the matcher reads the checked and the typed address apart.
- [ ] **OM-14 (S) — Conformance evidence per release.** **First slice 2026-12-09:** the `conformance` release job runs the HL7 validator and attaches `conformance-report.md`; the release needs it, and its notes say the report is attached or that none is; `scripts/test_release.sh` checks the order and both notes. **Left:** Inferno and the UK Core validator (with IO-3); the release workflow has never run (CQ-57). Inferno and the UK Core validator write a report that is attached to each release and names it. With IO-3 and CQ-57. **Acceptance:** a release with no report says so in its notes.
- [x] **OM-15 (S) — Name the standard versions targeted.** **Done 2026-12-08:** a table in the interoperability spec, `src/standards.rs` and `/fhir/R4/metadata` (which claims FHIR 4.0.1 and no guide, and names the rest as targets) are held together by `standards::tests` and a test of the CapabilityStatement; UK Core 2.0.1, US Core 6.1.0 with USCDI v3, SMART 2.2.0, Bulk Data 3.0.0 (decided 2026-12-08, OQ-OM5). IPS and CDS Hooks versions not checked. SMART App Launch 2.2.0 (IO-2), Bulk Data 2.0 (IO-4), US Core and USCDI version (IO-3), UK Core version, in [`spec/interoperability`](spec/interoperability/index.md). **Acceptance:** the CapabilityStatement and the spec agree, by test.
- [ ] **OM-16 (S) — Who may send by which channel.** SMS, email, letter, voice: which roles may send what content by which channel, and the minimum an SMS may hold. **Needs first:** outbound patient messaging. **Acceptance:** a message by a channel not allowed for the role is refused and audited.

## Adoption 2026-12-10 — the newcomer's path, and adoption for production (NA)

[Spec](spec/newcomers.md). The path a newcomer is offered was walked from a fresh database on 2026-12-10 (macOS, Podman 5) and was broken in three places; NA-1 and NA-2 are what was fixed, the rest is what was found and left.

- [x] **NA-1 (S) — The sandbox loads with sign-in on.** With login on, `scripts/sandbox/load.mjs` was refused at the first observation (403): a clinician writes only when on the patient's care team, and nothing placed them there; the loader had only been run with login off. **Done 2026-12-10:** given a token, the loader places its holder (`sub` of a JWT, or `EPR_SANDBOX_SUBJECT`) on each new patient's care team with `EPR_SANDBOX_ADMIN_BEARER`, before any clinical write; a refusal says which token is needed; a token it cannot read stops before anything is sent. Tests: two more in `scripts/sandbox/test_load.mjs`; run by hand against the service through Keycloak (24 patients, 24 relationships, 32 observations, 6 allergies). **Not built:** a load that stops part-way is not resumed (the patient is skipped next time); PASETO subjects are not read.
- [x] **NA-2 (M) — One command to try it, and two tutorials run as written.** **Done 2026-12-10:** `scripts/try-it.sh up|status|down` (PostgreSQL and Keycloak under Podman, the API on the host with sign-in enforced and a keyed audit chain, two development users, the sandbox, the UI; loopback only, made-up passwords in `.try-it/`); `compose.dev.yaml` publishes PostgreSQL on loopback for a host-run API (the Keycloak guide had `DB_URL=…` and no database to point at); `docs/tutorials/` 1 (the matcher, its files held to the page by `tests/main/tutorial.rs`) and 2 (the whole record). Tests: `scripts/test_try_it.sh` (what it refuses; starts nothing). Run by hand twice from nothing, with the tutorial's browser steps and API calls. **Not tried:** Linux, Windows, a cold build cache. **Not built:** see NA-3 to NA-5.
- [ ] **NA-3 (S) — The full try-it run on a schedule.** Nothing in CI starts the stack, so the tutorial can break unseen (as the loader did). Run `try-it.sh up`, the Keycloak browser test (`playwright.keycloak.config.ts`, which is also not in CI) and `down` in the nightly workflow on Linux. **Acceptance:** a nightly job fails when sign-in, the load or the first search breaks.
- [ ] **NA-4 (S) — The public site's tutorial states a decision the matcher no longer gives.** `electronic-patient-record.github.io`, `locales/*/topics/tutorial`: step 3 shows `auto_link` for a name with a typing error and no identifier, and step 4 says removing the birth date "changes" it to `review`; since matcher 0.9.0 (2026-11-25) both are `review`. Correct it from `docs/tutorials/01-match-two-records` in every language (52 locales, machine-written), and link tutorial 2. **Acceptance:** the site's steps give what the page says, checked by running them; its check passes. **Corrected 2026-12-10** with the maintainer's go-ahead: site commit `d98f57e`, all 52 tutorial pages show `review` with its reason, and step 4 says the decision stays `review` with one more reason; `pnpm test` passed (1199 pages), the Pages deploy succeeded and the live English page was read. Machine-written, not reviewed by a speaker. **Left:** the link to tutorial 2, in every language; nothing holds the site's page to the matcher (a check of links and facts against the source repository is in the site's "not tested" list).
- [x] **NA-5 (M) — Tutorials for what is built and not shown.** The HL7 v2 feed (send a sample ADT message and find the patient), the patient's own view (a `patient` user with a `self` relationship), a duplicate and a merge, emergency access and its review, the audit trail and its verification as an auditor. Each run as written and dated. **Acceptance:** each is linked from `docs/tutorials/index.md` and names the test that holds it, or says none does. **Part done 2026-12-11:** [tutorial 3](docs/tutorials/03-a-duplicate-and-a-merge/index.md) (a duplicate refused, registered with a reason, merged, unmerged, read back and verified in the audit trail as an auditor) and [tutorial 4](docs/tutorials/04-emergency-access/index.md) (refused, an emergency declared, the record read, the access reviewed). Every command block was taken from the page and run in order on a new `try-it.sh` stack. [Tutorial 5](docs/tutorials/05-the-patients-own-view/index.md) (the patient's own view: a sign-in tied to a record with a reason, the record and the access log read as the patient) was run the same way. [Tutorial 6](docs/tutorials/06-a-patient-arrives-by-hl7/index.md) (the HL7 v2 feed: a dry run, a registration, an update, a repeat, two refusals and the queue) was run the same way, which completes the five named. **Not done:** a proxy; no test runs a tutorial's commands, so a change to a route can leave a page wrong; not tried on Linux or in the browser.
- [x] **NA-20 (M, NA-5) — A test that runs the tutorials' commands.** Tutorials 3 to 6 were each run by hand from the page on a new `try-it.sh` stack; nothing runs them again, so a renamed route or a changed answer leaves a page wrong. Extract each page's `sh` blocks and run them in order against the stack (as `scripts/test_try_it.sh` does for tutorial 2), comparing the stable lines of each quoted answer. **Acceptance:** a gate fails when a tutorial's command fails or a quoted stable line no longer appears; it runs where Podman is available and says so where it is not. **Done 2026-12-11, in two parts:** `scripts/check-tutorials.py` in the `docs-load-harness` gate checks, with no stack, each page's shell syntax and that the scripts, samples and API paths it names exist (seen failing on a misspelt route and script); `--run` starts the stack, runs every command and compares each quoted answer (seen failing on a misquoted line; passes). **Not done:** `--run` is not in CI (it needs Podman, a build and about two minutes), so a changed answer is caught only when a person runs it; tutorials 1 and 2 are not covered.

What a buyer asks, ranked in plan.md §44. [Spec](spec/adoption/index.md). Six web searches were read as summaries on 2026-12-10; **no regulation, standard or form was read**, so each task below begins with reading the text. **OQ-NA1 decided 2026-12-10: a deployer in the European Union is expected**, so NA-7, NA-9, NA-8 and NA-6 are next, in that order.

- [x] **NA-6 (M) — EN 301 549 beside WCAG.** EU public procurement asks for the standard, which holds more than WCAG's criteria. Read v3.2.1 (cited in the Official Journal, on WCAG 2.1 AA) and v4.1.1 (ETSI, 2026-09-02, on WCAG 2.2 AA; not yet cited, by secondary sources), list the clauses that apply to a web application and to the mobile apps, and say for each whether a test covers it. With AS-12 (the manual audit). **Acceptance:** a table of applicable clauses with evidence or "none" in `spec/adoption`; no conformance stated without the audit. **Done 2026-12-10:** [the table](spec/adoption/en-301-549.md), from ETSI's copies of both versions: what applies to the web UI and to the mobile apps, and for each a test or "none". **Found:** beside WCAG the gaps are a list of accessibility features (12.1.1), the documentation's own accessibility (12.1.2), the platform preferences other than light and dark (11.7), and nearly everything for the mobile apps. **Not done:** Annex C (test methods), clause 4 and V4.1.1's Annex ZA were not read row by row; the Official Journal was not checked for which version is cited; reviewed by no specialist.
- [x] **NA-18 (S) — The preferences EN 301 549 11.7 names, tested.** A browser test with a larger default font size, `prefers-contrast: more` and `forced-colors: active`: the banner and a form stay whole and readable. **Acceptance:** the tests run in the browser gate, or what fails is recorded. **Done 2026-12-10:** one browser test on the chart, in both themes. **Found and fixed:** `body` fixed the text at 16 px, so the browser's default size was ignored; it is `1rem` now. **Not done:** the browser's own setting is not driven (the test sets the root element's size); only the chart is covered; the forced-colours and contrast parts passed at once and were not seen failing; the banner's share of the screen at a larger size was not measured (H-070).
- [ ] **NA-19 (S) — A list of the accessibility features, in the application.** EN 301 549 12.1.1 (12.3 in V4.1.1): what the UI offers (themes, keyboard use, language, text size) and how to use it, linked from every page's footer; written only from what a test holds. **Acceptance:** the page exists, passes axe, and each feature it names cites its test.
- [x] **NA-7 (M) — The European Health Data Space's requirements for an EHR system.** Regulation (EU) 2025/327: read the chapter on EHR systems and Annex II (the interoperability component and the logging component), and map each requirement to what is built (the audit trail, FHIR, IPS under IO-5) or not. **Acceptance:** a page with a row per Annex II requirement, the dates that apply, and what a manufacturer placing this software on the EU market would have to do; marked as not legal advice. **Done 2026-12-10:** [the reading](spec/adoption/european-health-data-space.md), from the Official Journal text (Article 2, Article 14, Chapter III, Annex II, Article 105): a row per Annex II requirement, the dates, who may be the manufacturer, and the manufacturer's duties. **Found:** no exchange-format interface (2.1 to 2.3); the access log lacks the origin of data and the regulation's categories (3.2); no manufacturer's documents. **Not read:** Chapters II, IV, V, Annexes I, III, IV in detail, any implementing act. No lawyer reviewed it.
- [ ] **NA-12 (M) — The access log holds what Annex II 3.2 names.** Today an audit row has the token's subject, the kind of resource, the patient and the time; it lacks an identifier of the healthcare provider (an organisation role, where the token has one, is a first guess), the regulation's categories of data, and the origin of the data. **Needs first:** a decision on what "origin" means for a record written here and for one received (OQ-NA5), and the common specifications (NA-13). **Acceptance:** a census test fails for a read route whose audit row lacks any of the five; the patient's access log shows them.
- [ ] **NA-13 (S, then M) — Read the common specifications and the exchange format.** Article 36 has them due by 2027-03-26; whether they are adopted was not checked. Read them, say what the interoperability component must provide and receive for patient summaries (due 2029-03-26), and whether IPS (IO-5) is the first step. **Acceptance:** Annex II rows 2.1 to 2.4 in the reading name the specification and what is missing against it.
- [ ] **NA-14 (M) — The software's half of the manufacturer's documents.** A draft information sheet (Article 38) and the software's part of the technical documentation (Annex III), for a deployer to complete; Annex III and IV read first. **Acceptance:** each field is filled from the repository or marked as the deployer's; nothing claims conformity (Article 28).
- [x] **NA-8 (S) — A supplier's answers for a hospital under NIS2.** Read Article 21 of Directive (EU) 2022/2555 and ENISA's 2026 procurement guidelines for hospitals; write the answers a hospital's assessor would ask of this project (vulnerability handling, SBOM, update policy, support period, incident contact), each pointing at evidence or saying none. **Acceptance:** the page exists and every answer names a file or says "not offered". **Done 2026-12-10:** [the answers](spec/adoption/nis2-supplier-answers.md), from Article 21, Article 23(1) to (4) and Annex I sector 5 of the Official Journal text; twenty questions, each with a file or "not offered". **Found:** as a supplier the project fails on one maintainer, no support period, and no notice within a time; no SBOM for the UI or the image layers; no advisory yet published. **Not done:** ENISA's guidelines were not read (the questions are this project's reading of Article 21); no national transposition was read; no assessor or lawyer reviewed it.
- [ ] **NA-16 (S) — An SBOM for the container images.** The release attaches CycloneDX SBOMs for the two Rust crates and the UI's packages (`sbom` job, checked by `scripts/check-sbom.py`); the image's own layers (base image, system packages) have none. **Corrected 2026-12-10:** this task and the NIS2 and Cyber Resilience Act pages first said the UI had no SBOM; it has had one, and `scripts/test_release.sh` now fails if either step goes. Add one per image (`trivy image --format cyclonedx` or syft, on the image the release built, by digest). **Acceptance:** a release carries them, and `scripts/test_release.sh` fails if one is missing.
- [ ] **NA-17 (S) — Say how a deployer hears of a fix.** Today: a GitHub security advisory and the changelog, with no advisory yet published. Decide whether to offer a release feed or a watch instruction in `SECURITY.md`, and publish a first advisory as a drill (for a past fix, marked as such). **Acceptance:** `SECURITY.md` says how to subscribe, and the route has been used once. **Part done 2026-12-10:** `SECURITY.md` section 5 says how: watch releases, or read the release feed, and where advisories are listed; it says the route is untried. **Left (the maintainer's, since it publishes under the project's name):** the first advisory as a drill; and check whether GitHub's "Security alerts" watch option delivers a repository's advisories.
- [x] **NA-9 (S) — The project's position under the Cyber Resilience Act.** Regulation (EU) 2024/2847: read the scope (commercial activity), the open-source software steward's duties and their dates (sources conflict: 2026-09-11 or 2027-12-11), and how medical device software is treated. State whether the project is a manufacturer, a steward or neither, and what changes for someone who sells or hosts it. **Needs:** legal review. **Acceptance:** a dated statement in `SECURITY.md` or beside it, reviewed by a lawyer or marked as not reviewed. **Done 2026-12-10:** [the statement](spec/adoption/cyber-resilience-act.md), dated, from the Official Journal text (Articles 2, 3, 24, 25, 64(10), 71; recitals 15 to 20), linked from the security page. On the repository's facts the project is neither a manufacturer (nothing is sold) nor a steward (a steward is a legal person); medical devices are outside the regulation; it applies from 2027-12-11, reporting from 2026-09-11, and a steward's duties from 2027-12-11 on the text. **Left:** a lawyer's review; OQ-NA6 (are custom terms or support sold?); software as a service was not settled; Annex I and Article 13 unread (NA-15).
- [x] **NA-15 (S) — What a downstream manufacturer gets from this software under the Cyber Resilience Act.** Read Annex I and Article 13; for each essential requirement say what the software's design gives (secure defaults, update path, SBOM, logging) and what is the manufacturer's own. **Acceptance:** a table in the statement, each row naming a file or "theirs"; no conformity claimed. **Done 2026-12-10:** the table is in [the statement](spec/adoption/cyber-resilience-act.md), a row per point of Annex I with Article 13 before it. **Found:** no update mechanism, no security-only releases or backports, no published advisory, no support period (the regulation asks a manufacturer for five years); the audit trail has no opt-out (I(2)(l)) and the record no delete (I(2)(m)), which a manufacturer must justify. **Not done:** each "brings" cell was taken from `SECURITY.md` and the security policy, not re-tested; no lawyer reviewed it.
- [ ] **NA-10 (M) — DTAC answers, the project's half.** Download the form of 2026-02-24 and draft the answers the software can support (technical assurance, interoperability, accessibility), leaving the deployer's (clinical safety sign-off, data protection) marked as theirs. **Acceptance:** the draft names the form's version and date; nothing is answered "yes" without evidence.
- [ ] **NA-11 (S) — OpenSSF Best Practices badge, passing level.** Answer the criteria at bestpractices.dev with reasons, fix what is cheap, and list what is not met. With QI-15 (Scorecard). **Acceptance:** the entry is public and the README links to it, with a line that it says nothing about clinical safety.

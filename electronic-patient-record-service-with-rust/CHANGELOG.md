# Changelog

## Unreleased

Changes are recorded, with what was not done or run, in the [repository changelog](../CHANGELOG.md).

## [0.10.1] - 2027-01-02

**Synthetic data only. Not for clinical use.** Service, domain and UI 0.10.1 use matcher 0.14.0.

- Dependency updates: `axa` 0.32.0 and `tokio` 1.55.1 in the service; Lily Design System packages (`themes` 0.18), `@sveltia/i18n` 1.7.0 and `minimatch` 11.0.33 in the clinician UI. No source change, no new migration, no hazard changed.

**Known limits.** GHSA-h395-gr6q-cpjc remains open in the service and fuzz locks. The changed screens were not opened by a person. No clinical validation or live clinical deployment.

## [0.10.0] - 2027-01-01

**Synthetic data only. Not for clinical use.** Service, domain and UI 0.10.0 use matcher 0.14.0.

**Before you upgrade.**

- Two migrations, 65 (`20270101000065_idempotency_authority.sql`) and 66 (`20270101000066_export_attempts.sql`), with no way back. A retry that crosses the upgrade can write twice (H-043).
- A value of `EPR_REQUIRE_AUTH` that is neither yes nor no now stops the start.
- `EPR_INTEGRITY_MAC_KEY_ID` is now read. A deployment that changed its audit key without it can verify only the rows from before or after the change (H-042).
- Writes that are now refused: a birth date in the future, a critical bound inside the reference range, and a FHIR Patient element that would have been dropped. A FHIR search value with a comma is a 400.
- An HL7 message that may name somebody else is kept for a person and not applied.

**Changes for safety.**

- Initials of any script, and newborns numbered or lettered apart, go to a person (H-001, H-094).
- "Register anyway" registers what is on the screen; an outage no longer hides a patient's own record; an unreadable answer is not called saved (H-002, H-005).
- A disagreement about whether a patient can decide is listed even when the words match (H-080). A refused entry can be corrected after a merge (H-082).
- Keys not fetched at start are fetched later. The browser keeps nothing of a record after sign-out (H-025). The offline image check confirms that the archive is the signed image.
- Further corrections to audit maintenance, exports, worklists, alerts, CI, backup and container checks are in the [repository changelog](../CHANGELOG.md), with what each was not checked against.

Hazard rows changed; none was reviewed or accepted by a Clinical Safety Officer.

**Known limits.** GHSA-h395-gr6q-cpjc remains open in the service and fuzz locks. No clinical validation or live clinical deployment.

## [0.9.0] - 2026-12-27

**Synthetic data only. Not for clinical use.** Service, domain and UI 0.9.0 use matcher 0.13.0.
There is no new migration since the previous tag v0.8.0. Upgrading from v0.7.0 also applies
irreversible migration 64 from v0.8.0 (`20261226000064_axa_outbox_0_6.sql`).

- Review pairs whose apparent given-name agreement comes from transliterated Latin initials alone. Repeated middle names have bounded comparison work (H-001, H-094).
- Reject repeated FHIR search filters and validate decoded page sizes. Keep large error responses intact when translating them.
- Handle missing chart fields, confirmed allergy and referral retries, and translated write outcomes in the clinician UI (H-018, H-022, H-037, H-051, H-107, H-108).
- Update axa to 0.31.1, HL7 to 0.11.0 and SNOMED to 0.68.0. The ADT parser and acknowledgements share er7-core (H-021, H-046). The outbox changes in 0.8.0 still apply (H-043).
- **Known limits.** GHSA-h395-gr6q-cpjc remains open in the service and fuzz locks. The latest published authentication dependencies require jsonwebtoken 9. Neither clinical validation nor a live clinical deployment was performed.

## [0.8.0] - 2026-12-26

**Synthetic data only. Not for clinical use.** Includes service, domain and clinician UI `0.8.0`. The service and domain
build with matcher `0.12.0`. Adds irreversible migration `20261226000064_axa_outbox_0_6.sql` (64 migrations total).

- **Changed (clinical, H-001, H-094):** built with matcher `0.12.0`. Two records with one national number, one birth date and one family
  name whose given names disagree, as twins given one number have, go to a person; they were offered as an automatic link. FHIR
  `Patient/$match` grades such a pair `possible`, where it said `certain` (CQ-81, AC-4).
- **Changed (deps, H-043, H-046):** upgraded `axa` to `0.31.0` and `axa-test` to `0.22.0` (cooldown skipped), added irreversible migration
  `20261226000064_axa_outbox_0_6.sql` (`axa-transactional-outbox` `0.6.0`), bumped `rust-version` to `1.99` (matcher stays `1.98`), and updated
  `Cargo.toml`/`Cargo.lock` (`tokio 1.55`, `er7 0.5.4`, `tracing-subscriber 0.3.24`, and patch bumps).
- **Changed (containers, secrets):** moved `Containerfile` runtime to `FROM scratch` (AlmaLinux 10 pinned builder, Rust `1.100.1` and
  `cargo-auditable` `0.7.8` SHA-256 verified, `USER 1000:1000`, no shell or package manager, `ldd`/NSS DNS checks, RPM metadata retained for
  native Trivy OS CVE scanning and CycloneDX SBOMs). Added `EPR_CURSOR_KEY_FILE` (`src/cursor.rs`) and `EPR_PASETO_KEYS_FILE` (`src/auth.rs`)
  secret-file support via `integrity_mac::resolve_root_key`.
- **Not done / not verified:** full PostgreSQL database test suite beyond `service-pq-tls-db.sh` (which applied all 64 migrations over TLS 1.3
  `X25519MLKEM768`) was not re-run in this release step; `jsonwebtoken 9.3.1` (`GHSA-h395-gr6q-cpjc`) awaits upstream `authentication-verifier`
  and `axum-keycloak-auth` releases; air-gapped RPM-mirror rebuild and cross-host OCI transfer were not run; no clinical review or live deployment.

## [0.7.0] - 2026-12-25

**Synthetic data only. Not for clinical use.** Includes service, UI and domain 0.7.0. The service and domain
build with matcher 0.11.0. No new database migration since 0.6.0.

- Staff can complete both disclosure review actions on the surviving chart. The original chart keeps the entry,
  and the audit records both charts. A full review page now takes two store queries (AD-39, AD-44).
- Five forms keep the original time through a pending retry. A saved disclosure followed by a refusal of read
  access is shown as saved (AD-40).
- Archived audit events still count towards feed silence and both rolling request totals (AD-41, AD-42).
- Workers can reclaim exports stalled for 15 minutes. Only the current attempt can publish or mark a failure.
  Rust callers now receive the claim time on `Taken` and a boolean from `exports::fail` (AD-43).
- Coverage reports include Svelte components and routes, and show Rust line denominators (AD-45).
- The hazard log changed for H-001, H-002, H-021, H-023, H-033, H-042, H-087, H-090, H-094, H-107 and H-108.
  No clinical approval. The separate matcher 0.12.0 release is outside this service build.
  See the [training notes](https://github.com/electronic-patient-record/electronic-patient-record/blob/v0.7.0/operations/release/training-0.7.0.md).

- **Changed, for a program that uses the API (H-033):** only a clinical administrator may register a drill record; `"drill": true` from anybody else, an integration included, is a 403.
- **Fixed (clinical, H-021):** the HL7 feed no longer takes a word such as `UNKNOWN`, zeros only or a sign for a hospital number. The second person sent with one was written over the first.
- **Fixed (clinical, H-021):** an HL7 message that gives only some of the given names on record ("Robert" for James Robert) no longer
  takes the others away (MN-5). The rest of the message is applied, and its audit row has `given_name_left_out`. A message that gives
  another given name and fewer of them than the record holds is refused and kept for a person; it was applied before.
- **Changed (clinical, H-107, H-108):** `POST /api/patients/confirm` takes any one given name on record, or several that stand together,
  where it took the first or all of them (MN-3). The other three parts must still agree.

## [0.6.0] - 2026-12-25

With `electronic-patient-record-domain` 0.6.0 and `electronic-patient-record-matcher` 0.11.0. Not for clinical use. Each
item's detail, and what was not done or run, is in the
[repository changelog](https://github.com/electronic-patient-record/electronic-patient-record/blob/main/CHANGELOG.md).

- **Irreversible migration:** `20261225000063_axa_outbox_payloads_guard.sql` (the outbox's guard names its table by schema; no
  row is changed). A release that holds a migration cannot be undone by rolling back.
- **Changed (clinical):** a family name written two ways (`O'Brien` and `OBrien`, `Yıldız` and `Yildiz`) is one name in the
  duplicate check, in a comparison and in a merge (AD-29). With no shared number such a pair still goes to a person. Under a
  shared verified number, one whose given names differ is now offered as an automatic link, as any two records with one
  family name are. No code links two records by itself.
- **Fixed (clinical):** a write that ran past its time limit was told on the screens as not saved, though it may have been.
- **Breaking, for a program that uses the API:** such a write answers 504, where it was a 408; the `code` is
  `request_timeout` as before, and a read keeps the 408. A setting that is not UTF-8 stops the start.
- **Known defect (clinical):** two records with one number, one birth date and one family name are offered as an automatic
  link even when the given names have nothing in common, as twins given one number would have (CQ-81). Older than this
  release; open.
- **Built with:** `axa` 0.29, `fhir` 5.0.1, `snomed` 0.66.1; the clinician UI, released at the same version, with SvelteKit 3.7.
- **Clinical risk / hazards touched:** none new. Changed: `H-001`, `H-002` and `H-043`. No rating is validated and no Clinical
  Safety Officer is named.
- **Not done / not verified:** no trainers' page was written; no clinical, legal or privacy review; synthetic data only. Two
  alerts on `jsonwebtoken` 9 stay open, with no way to take the fix yet.

## [0.5.0] - 2026-12-24

With `electronic-patient-record-domain` 0.5.1 and `electronic-patient-record-matcher` 0.10.1 (0.11.0 awaits the two-day
crates.io wait). Not for clinical use. Each item's detail, and what was not done or run, is in the
[repository changelog](https://github.com/electronic-patient-record/electronic-patient-record/blob/main/CHANGELOG.md).

- **Migrations:** none since 0.4.0.
- **Breaking, for a program that uses the API:** a patient search for a birth date that cannot be read (`14/03/1980`,
  `19800314`) is a 400 with `birth_date_invalid`, where it was a 200 with nobody in it (RV-20). `birthdate=1980` in FHIR now
  finds the whole dates in that year (RV-21). `POST /api/patients/{id}/break-glass` no longer reads `Idempotency-Key`
  (RV-18). With login off, a write to a record merged into another is a 409, as it was with login on.
- **Breaking, for a program that uses the library:** some public functions take other arguments, such as
  `relationships::resolve` and `relationships::lookup`, which now take the purpose.
- **Changed (clinical):** a search for a whole birth date also finds a record that holds only its month or its year, though
  not in FHIR, and one for a year finds the whole dates in it (RV-21). When more than 200 records may be the same person,
  one with the same family name and a birth date that may be the same is kept before those that share only the date (RV-23).
  Staff who are also the patient's proxy count as staff when they treat, and as the proxy when they look as one (RV-22).
- **Fixed (clinical):** of two readings or two judgements with one time, neither is hidden (RV-19). A repeated request no
  longer gives out what a refusal has closed since (RV-17). A FHIR patient no longer gives out a death that a refusal closes
  (RV-7). An HL7 message with the number of a record that was merged away no longer replaces the survivor's own. The mark
  "written unseen" stays with its entry when a merge is undone. An old refusal can be marked as explained, and a proxy's
  next period recorded ahead (RV-15, RV-16).
- **Added:** a meaning in `openapi.json` for each of the 258 fields that a person can write into a record; sixteen unsafe
  cases, tried on each change (SM-4); every write about a patient sent twice, in a test (OF-1). Reminders are decided in batches.
- **The clinician UI**, released with the service at the same version: an unreadable birth date is told as such and not as "no
  patient"; the access page says when a refusal or a relationship has lapsed; vital signs, reports of a death and requests for
  a correction are stored once when sent again; six faults mended (RV-1 to RV-6). Its container image is new in this release.
- **Clinical risk / hazards touched:** none new. Changed: `H-002`, `H-005`, `H-006`, `H-011`, `H-018`, `H-020`, `H-024`,
  `H-025`, `H-034`, `H-043`, `H-044`, `H-046`, `H-080`, `H-085`, `H-106`, `H-107` and `H-108`. No rating is validated and no
  Clinical Safety Officer is named.
- **Not done / not verified:** no trainers' page was written; no clinical, legal or privacy review; synthetic data only. Two
  alerts on `jsonwebtoken` 9 stay open, with no way to take the fix yet.

## [0.4.0] - 2026-12-23

With `electronic-patient-record-domain` 0.5.0 and `electronic-patient-record-matcher` 0.10.1 (0.11.0 awaits the two-day
crates.io wait). Not for clinical use. Each item's detail, and what was not done or run, is in the
[repository changelog](https://github.com/electronic-patient-record/electronic-patient-record/blob/main/CHANGELOG.md). 0.3.0 was never published on crates.io: this release holds its changes too.

- **Irreversible migrations:** `20261223000061_current_views_seek_more.sql` (seven more current views read through an
  index) and `20261223000062_unseen_writes.sql` (who wrote without seeing the record). A release that holds migrations
  cannot be undone by rolling back.
- **Breaking, for a program that sends dates:** a consent or care relationship in force with a `start` or `end` needs
  `time_zone`, or it is a 422 (AD-9). The body of a FHIR update can be empty for a caller whom the patient refused.
- **Changed (clinical):** a refusal of disclosure closes looking and does not stop staff from writing (OQ-DR14). An entry
  whose writer could not see the record is marked `written_unseen`, and `epr_unseen_writes_total` counts them.
  `POST /api/patients/confirm` answers match or no match for a patient no search finds. A refusal keeps whether the
  patient was told that staff can still write (`writing_explained`). Emergency access ends at once when a review finds it
  inappropriate.
- **Fixed (clinical):** a given name that is only a combining mark no longer makes an automatic link (CQ-60); a write's
  answer and a FHIR update no longer give out what a refusal closes (AD-13, AD-14); a second final result is refused
  (AD-25); one blood sample entered twice is one collection (AD-26); "not in the future" is judged by the day at the site
  (AD-8); the HL7 feed keeps what it cannot store and trusts neither a far-off time nor a merged number (AD-6, AD-7,
  AD-10, AD-11); the audit trail names the opened chart and each patient shown (AD-15, AD-16, AD-18).
- **Security:** `rusty_paseto` 0.10.2 (RUSTSEC-2026-0714). Two alerts on `jsonwebtoken` 9 stay open, with no way to take
  the fix yet.
- **Clinical risk / hazards touched:** new and open: `H-107` and `H-108`. Changed: `H-001`, `H-002`, `H-005`, `H-006`,
  `H-008`, `H-009`, `H-010`, `H-012`, `H-013`, `H-016`, `H-021`, `H-024`, `H-025`, `H-046`, `H-050`, `H-058`, `H-066`,
  `H-069` and `H-090`. No rating is validated and no Clinical Safety Officer is named.
- **Not done / not verified:** no trainers' page was written; no clinical, legal or privacy review; synthetic data only.

## [0.3.0] - 2026-12-20

With `electronic-patient-record-domain` 0.4.0 and `electronic-patient-record-matcher` 0.10.0 (`0.10.1` awaits the two-day
crates.io publish-age cooldown). Not for clinical use. Each item's detail, and what was not done or run, is in the
[repository changelog](../CHANGELOG.md).

- **Irreversible migrations:** this release adds forward-only migrations `20261218000058_assessment_entered_in_error.sql`
  (marking an assessment entered in error, `WL-3`), `20261218000059_break_glass_review_answers.sql` (structured answers
  on emergency access reviews, `EC-11`), and `20261220000060_axa_outbox_search_path.sql` (`axa-transactional-outbox`
  0.5.2 `SECURITY DEFINER` `search_path = pg_catalog` hardening). A release containing migrations cannot be undone by
  rolling back.
- **Added / Changed:** builds `electronic-patient-record-matcher` 0.10.0 (`CQ-52`); late entries recording when a fact
  was observed or told beside when it was typed (`CA-9`); `ETag`/`If-Match` conditional read accuracy (`PR-6`);
  `FHIR Patient/$match` (`ID-6`); anonymous aggregates-only role (`AR-1`); past-time reads for problems, refusals,
  implants, adjustments, observations, results and referrals (`EH-15`); pain score scales and intervention links
  (`PN-3`, `PN-8`); drill markers on worklists, reviews and anonymous counts (`EC-10`); emergency access review
  structured answers (`EC-11`); task and suspicion pathway `rule_source` (`OM-1`); NICE NG136 blood-pressure reading
  average behind `EPR_CALCULATORS` (off by default, `OM-10`); recorded print identity version (`OM-5`); outbound TLS
  post-quantum key-exchange metrics (`PQ-5`); `authentication-verifier` 0.10 (`HO-7`); generated `who-may-read.md`
  (`VC-3`); data-quality rules catalogue checks (`DX-4`); `tests/refusal_census.rs` (`VC-6`); and dependency upgrades
  (`axa` 0.27.0, `axa-test` 0.18.0, `axa-transactional-outbox` 0.5.2, `snomed` 0.62.0, `er7` 0.5.3, `fhir` 4.2.11,
  `hl7` 0.6.0, `aws-lc-rs` 1.20, dev Keycloak 26.8.3).
- **Fixed:** combining-mark / identity edge cases from the 14 Dec audit (`AC-1`–`AC-3`, `AC-5`–`AC-11`); HL7 reader
  rejects unreadable messages before storing (`HO-2`); merges no longer hide old referrals or suspicion notices
  (`CQ-76`); patient/proxy link identity check and widening reasons (`CQ-68`); withdrawn-after-sign-off result
  `signed_version` (`EC-3`); `/fhir/R4` `fhirVersion` 406/415 refusal (`IO-17`); refusal of disclosure closing needs and
  death endpoints (`VC-6`); and unconfirmed referral cancellation returning to sender worklist as `cancel-requested`
  (**deploy the UI before the service**, `PC-4`).
- **Clinical risk / hazards touched:** new open hazard rows `H-093`–`H-106` (including `H-093` aggregates role,
  `H-094` `$match`, `H-101` non-live banner, `H-102` outages, `H-103` late entries, `H-104` downtime snapshot, `H-105`
  conditional reads, `H-106` unconfirmed cancellation); updates touched `H-001`, `H-006`, `H-014`, `H-016`, `H-017`,
  `H-021`, `H-037`, `H-050`, `H-053`, `H-054`, `H-059`, `H-079`, `H-084`, `H-085`, `H-089` and `H-091`. All ratings
  remain unvalidated; no Clinical Safety Officer is named (`AS-13` enforces closure fields).
- **Not done / not verified:** no trainers' page was written (`operations/release/checklist.md`); no clinical review or
  CSO sign-off; synthetic data only; service builds matcher `0.10.0` during the two-day crates.io publish-age wait for
  `0.10.1`; `PC-4` requires deploying the UI before the service; `fhir-validator` (Java) and full container image
  release build run in CI on tag rather than here.

## [0.2.0] - 2026-12-10

With `electronic-patient-record-domain` 0.3.0; still `electronic-patient-record-matcher` 0.9.0 (CQ-52). Not for clinical
use. Each item's detail, and what was not done or run, is in the [repository changelog](../CHANGELOG.md).

- **Added:** implants with their MRI safety, as FHIR R4 `Device` and R5 `DeviceAssociation` and `Device`, and read by
  id (OM-8); disclosures outside the organisation, the patient reading those they were told of, the treating team alone
  deciding not to tell, and those due a look listed (OM-4); a recorded print of a patient's page (OM-5); an average of
  readings that names its inputs and rule (OM-10); every task rule's source (OM-1); the standard versions targeted
  (OM-15); a conformance report with each release (OM-14); queued, encrypted, expiring and audited exports (OF-4);
  absolute FHIR `fullUrl` on `EPR_PUBLIC_BASE_URL`.
- **Changed:** audit rows are archived after 12 months unless set otherwise (OQ-OS7); Rust 1.100.1; `rustls` 0.23.48.
- **Fixed:** a need's date to check and a disclosure's day to look again are judged on the site's day (PA-6, OM-4).
- **Package:** `repository`, `homepage` and `documentation` are set, and the README links with full URLs (HO-8).

## [0.1.0] - 2026-12-07 (published)

0.1.0 was first published to crates.io on 2026-12-07, from commit `2da8e01dc`, so the published 0.1.0 holds the changes
made after the scaffold entry below.

### 2026-10-20

Scaffold. See the [repository changelog](../CHANGELOG.md) for what was and was not done.

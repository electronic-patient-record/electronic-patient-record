# Electronic Patient Record — Comprehensive Audit, Investigation, Assessment & Advisory

- **Audit date:** 2026-11-30
- **Baseline commit:** `bca3d3d70` (`main`; note pre-existing uncommitted dependency edits in `electronic-patient-record-matcher-with-rust/Cargo.lock` and `electronic-patient-record-service-with-rust/Cargo.toml`)
- **Scope:** Full-repository technical, clinical-safety, security, interoperability, CI/CD, operational, and governance audit across all five subprojects (`matcher`, `service`, `ui`, `mobile-swift`, `mobile-kotlin`), specifications, governance artifacts, container configuration, and workflows.
- **Verdict:** **NOT PRODUCTION- OR PILOT-READY. Keep strictly on synthetic data.**

---

## 1. Executive Summary

This repository demonstrates **unusually strong foundational engineering discipline** for an early-stage project: database-enforced append-only triggers across all 53 migrations, a keyed-MAC hash-chained audit trail written before commit/return, fail-closed authentication with strict token-prefix isolation, an exhaustively matrix-tested RBAC+ABAC policy engine with route-census enforcement, zero SQL injection across parameterized queries, zero `{@html}`/inline-style CSP violations in the Svelte UI, and candid "not for clinical use" disclosures throughout.

However, direct source-code investigation uncovered **18 Critical/High defects** alongside structural production-readiness blockers that must be resolved before any clinical pilot:

| # | Severity | Area | Summary | Primary Source |
|---|---|---|---|---|
| 1 | **CRITICAL** | Matcher | Multi-identifier partial overlap / conflicting extra national IDs (or IHIs) return `AutoLink` with `score: 1.0` and zero conflicts | [`src/engine.rs`](../../electronic-patient-record-matcher-with-rust/src/engine.rs) |
| 2 | **CRITICAL** | Service | Patient consent refusal bypassed by reading the merged-away record directly (`active_with_merged` traverses downward only, never upward) | [`src/consents_store.rs`](../../electronic-patient-record-service-with-rust/src/consents_store.rs) |
| 3 | **CRITICAL** | Svelte UI | Break-the-glass hides treatment refusals (`RF-7`) and never reloads `RF-7`, `RF-8`, `RF-9`, or `RF-10` sections after emergency access is opened | [`patients/[id]/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/patients/%5Bid%5D/+page.svelte) |
| 4 | **CRITICAL** | Svelte UI | Background chart refresh (`look()`) never refreshes treatment refusals, death assertions, or reasonable adjustments while updating `"Read at"` | [`patients/[id]/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/patients/%5Bid%5D/+page.svelte) |
| 5 | **CRITICAL** | CI/CD | Release workflow builds and pushes container images to GHCR without running any tests and before SBOM validation completes | [`.github/workflows/release.yml`](../../.github/workflows/release.yml) |
| 6 | **CRITICAL** | Ops / DR | Zero backup, WAL archiving, replication, or witnessed restore capability despite NFR-3 requiring RPO ≤ 5 min and RTO ≤ 4 h | [`governance/production-readiness.md`](../../governance/production-readiness.md) |
| 7 | **HIGH** | Matcher | Contradictory partial birth dates (e.g., `"1940"` vs `"1995-05-01"`) and year-only dates under a shared verified ID return `AutoLink` | [`src/engine.rs`](../../electronic-patient-record-matcher-with-rust/src/engine.rs) |
| 8 | **HIGH** | Matcher | Shared verified ID bypasses `NamesSwapped`, `ExtraGivenName`, and allows completely different given names (twins) to `AutoLink` | [`src/engine.rs`](../../electronic-patient-record-matcher-with-rust/src/engine.rs) |
| 9 | **HIGH** | Matcher | `NaN` division-by-zero and `f64::INFINITY` overflow in `EvidenceThin` for `MatchConfig::validate()`-approved configs; single-char CJK given names score `0.8` against themselves | [`src/engine.rs`](../../electronic-patient-record-matcher-with-rust/src/engine.rs) |
| 10 | **HIGH** | Service | 42 CFR Part 2 substance-abuse masking bypassed for HL7 `ETH` (`Label::SubstanceAbuse`) while enforced for `SUD` (`Label::SubstanceUse`) | [`domain/src/policy.rs`](../../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/policy.rs) |
| 11 | **HIGH** | Service | Chained patient merge (`A -> B`, then `B -> C`) bypasses unseen treatment-refusal safety gate (`H-075`) and races concurrent merges outside `MERGE_LOCK` | [`src/treatment_refusals_store.rs`](../../electronic-patient-record-service-with-rust/src/treatment_refusals_store.rs) |
| 12 | **HIGH** | Service | Write-only integration token (`patient-identity:create`) exfiltrates full patient demographics via 409 Conflict `candidates` with no per-patient audit | [`src/controllers/patients.rs`](../../electronic-patient-record-service-with-rust/src/controllers/patients.rs) |
| 13 | **HIGH** | Service | Idempotency replay middleware runs before record-level authz, allowing revoked/expired callers to replay cached 2xx clinical responses for 24 h | [`src/app.rs`](../../electronic-patient-record-service-with-rust/src/app.rs), [`src/idempotency.rs`](../../electronic-patient-record-service-with-rust/src/idempotency.rs) |
| 14 | **HIGH** | Service | Cross-patient access without care relationship or consent check on `DeclinedRefusal` (`DR-10`), `Consent`, and `Task` (including unauthorized task closure) | [`domain/src/policy.rs`](../../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/policy.rs), [`src/controllers/tasks.rs`](../../electronic-patient-record-service-with-rust/src/controllers/tasks.rs) |
| 15 | **HIGH** | Svelte UI | Loss of access (`401`/`403`) and idle session expiry leave the full patient chart and PHI visible on screen; `/my-record` polling defeats idle timeout | [`patients/[id]/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/patients/%5Bid%5D/+page.svelte), [`+layout.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/+layout.svelte), [`my-record/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/my-record/+page.svelte) |
| 16 | **HIGH** | Svelte UI | `RefusalSection` `"Mark every question not yet answered as not known"` sets `saidBy = "other"`, causing 422 on 6 of 7 refusal kinds; merged-in `RF-7..10` action buttons always 404 | [`RefusalSection.svelte`](../../electronic-patient-record-ui-with-svelte/src/lib/RefusalSection.svelte), [`AskingNowSection.svelte`](../../electronic-patient-record-ui-with-svelte/src/lib/AskingNowSection.svelte) |
| 17 | **HIGH** | Svelte UI | Emergency refusal sheet can print without patient identity and prints light text in dark mode; `/patients/[id]/access` lacks `PatientBanner` and wrong-patient guards; `Containerfile` `PROTOCOL_HEADER` bypasses `EPR_TRUST_FORWARDED_PROTO` | [`emergency/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/patients/%5Bid%5D/emergency/+page.svelte), [`access/+page.svelte`](../../electronic-patient-record-ui-with-svelte/src/routes/patients/%5Bid%5D/access/+page.svelte), [`Containerfile`](../../electronic-patient-record-ui-with-svelte/Containerfile) |
| 18 | **HIGH** | Governance / CI / Ops | `hazard-signoff` and `hazard-log` CI gates skip direct pushes to `main`; `compose.yaml` pairs `APP_ENV: production` with `DB_ALLOW_INSECURE: "true"` and unkeyed audit chain; 0 of 83 hazards reviewed by a Clinical Safety Officer; global audit lock causes 84–88% DB session wait contention | [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml), [`compose.yaml`](../../compose.yaml), [`BENCHMARKS.md`](../../BENCHMARKS.md) |

---

## 2. Detailed Investigation Findings

### 2.1 Patient Identity Matcher (`electronic-patient-record-matcher-with-rust`)

The matcher is pure, panic-free, minimal-dependency Rust with strong symmetry guarantees on the demographic path. However, its **deterministic shared-identifier fast path** (`src/engine.rs:470-544`) bypasses multiple clinical-safety invariants.

#### Critical & High Findings

1. **[CRITICAL] Multi-identifier partial overlap / conflicting extra national IDs or IHIs return `AutoLink`** (`src/engine.rs:470-497`)
   - `national_clash = !national_a.is_empty() && !national_b.is_empty() && !national_shared` suppresses clash detection whenever *any* single valid number is shared.
   - A record carrying `[N1, N2]` compared with `[N1, N3]` (contradictory valid national numbers) or `[N1]` returns `Decision::AutoLink`, `score: 1.0`, `conflicts: []`.
   - Furthermore, when `use_ihi: true` and both national health numbers and IHIs clash (lines 490-496), `ConflictCode::DifferentIhis` is dropped and only `DifferentNationalNumbers` is emitted.

2. **[HIGH] Contradictory partial birth dates and year-only dates under a shared verified ID return `AutoLink`** (`src/engine.rs:488, 507-513, 530-538, 851-856`)
   - `dob_conflict` only triggers when *both* records have a full `YYYY-MM-DD` date (`full_date`), while the CQ-37 guard only checks `dob.is_none()`.
   - Comparing `"1940"` vs `"1995-05-01"` (or `"1980-03"` vs `"1980-09-14"`) sets `dob_conflict = false` and `dob = Some(0.0)`, so neither check fires and the pair returns **`Decision::AutoLink`**.
   - Comparing `"1980"` vs `"1980"` (`dob = Some(0.6) < min_birth_date_for_auto`) also returns `AutoLink` despite absent month/day evidence. Note: `tests/main/fields.rs:205-218` currently codifies this unsafe behavior.

3. **[HIGH] Shared verified identifier bypasses `NamesSwapped`, `ExtraGivenName`, and allows twins / unrelated given names to `AutoLink`** (`src/engine.rs:372-379, 497-543`)
   - Swapped names (`"Taylor", ["Morgan"]` vs `"Morgan", ["Taylor"]`) overwrite `family` and `given` to `0.9 >= 0.85`; the `else if shared` branch never checks `swapped.is_some()` or `given_extra`, violating [`spec/index.md`](../../electronic-patient-record-matcher-with-rust/spec/index.md) §3.
   - Line 517 checks `given < min && family < min`, allowing completely different given names (`"Oliver Jones"` vs `"Noah Jones"`, same DOB, pasted NHS number) to `AutoLink`. (Note: `tests/main/fields.rs:313-329` currently asserts `AutoLink` for `Ann Smith` vs `Zed Smith` under a shared NHS number.)

4. **[HIGH] `NaN` division-by-zero and `f64::INFINITY` overflow in `EvidenceThin`** (`src/engine.rs:117-156, 440-461, 587-591`)
   - A `MatchConfig` with `death_date = 1.0` and all other weights `0.0` passes `validate()`, then produces `total_weight = 0.0` when neither record has a death date, yielding `0.0 / 0.0 = NaN` and silently skipping `ConflictCode::EvidenceThin`.
   - Line 589 evaluates `(100.0_f64 * present) / total_weight` instead of `100.0_f64 * (present / total_weight)`. Valid large finite weights (e.g., `1e307`/`1e308`, sum `< f64::MAX`) overflow `100.0 * present` to `f64::INFINITY`, serializing as JSON `null` and breaking `MatchResult` round-trips.

5. **[HIGH] Single-character given names (including identical CJK names) score `0.8` against themselves** (`src/engine.rs:776-791`)
   - `given_token_sim` checks `(initial(&fx) || initial(&fy)) && first_char_equal` *before* checking `fx == fy`.
   - A patient named `"王 伟"` compared with themselves scores `given_name = Some(0.8)` (`< 0.85`), fails self-identity `1.0`, and falsely triggers `SameNationalNumberDifferentNames` on a surname change (`"王 伟"` vs `"张 伟"`).

#### Medium & Low Findings

6. **[MEDIUM] `transliterate` fails to strip standalone combining marks** (`src/normalize.rs:8-23, 45-63`): Turkish `İ` (`'İ'.to_lowercase()` emits `'i' + '\u{0307}'`) and Yoruba `Ọ̀` retain combining marks after `transliterate`, degrading `name_sim("İbrahim", "Ibrahim")` to `~0.883`, breaking `soundex`, and breaking `initial()`.
7. **[MEDIUM] Guard conflicts dropped in the `Review` score band** (`src/engine.rs:545-596`): When `0.75 <= score < 0.92`, `NamesSwapped`, `ExtraGivenName`, `FieldUnavailable`, `FieldBelowMinimum`, and `EvidenceThin` are never recorded, returning `conflicts: []` to reviewers.
8. **[MEDIUM] Placeholder filter misses multi-word/compound placeholders** (`src/normalize.rs:29-40`): `"Unknown-Unknown"`, `"Unknown Male"`, and `"Unknown Patient"` pass `is_usable_name` and match at `1.0`.
9. **[MEDIUM] Phone & telecom normalization defects** (`src/normalize.rs:74-119`, `src/engine.rs:392-396, 949-973`): `MIN_PHONE_DIGITS` (7) is checked *after* prepending calling code (accepting 5-digit numbers under 3-digit codes); international trunk `0` is only stripped for `default_calling_code`; email-only vs phone-only returns `Some(0.0)` (violating absent != zero); non-email systems (`"url"`, `"fax"`) are digit-stripped and matched against `"phone"`; placeholder emails (`"-"`, `"unknown"`) get full `0.10` weight.
10. **[MEDIUM] `Patient` API DTO silently drops unknown fields** (`src/patient.rs:20-91`): Because `Patient` is used directly as the REST DTO without `#[serde(deny_unknown_fields)]`, FHIR camelCase payloads (`birthDate`, `temporaryIdentity: true`) silently succeed with `temporary_identity: false` (disabling `H-047`).
11. **[LOW]** `parse_date` accepts `+1980-+03-+14` and arbitrary leading zeros (`src/normalize.rs:133-157`); multi-word `given` strings (`["Mary Ann"]` vs `["Mary", "Ann"]`) are not token-split (`src/engine.rs:795-849`); `O'Brien` vs `OBrien` drops to `0.787` (`src/engine.rs:654-683`).

---

### 2.2 Backend Service (`electronic-patient-record-service-with-rust` & `electronic-patient-record-domain`)

SQL injection checks across all `AssertSqlSafe` sites passed cleanly, and all 53 migrations enforce append-only `BEFORE UPDATE OR DELETE` / `BEFORE TRUNCATE` triggers on clinical and audit tables. The highest-risk issues sit in authorization boundaries, merged-record traversal, and recently added `RF-*`/`DR-10`/`TL-3` features.

#### Critical & High Findings

1. **[CRITICAL] Patient consent refusal bypassed by reading the merged-away record** (`src/consents_store.rs:179-211`, `src/controllers/common.rs:166-172, 304-327`, `src/links.rs:7, 19`)
   - `authorize_scoped` blocks *writes* on merged-away records, not *reads*.
   - `active_with_merged` only traverses downward (`links::sources_of_many`), never upward (`links::merged_into`) or across the connected merge graph.
   - If record `A` is merged into `B` and the patient later records a consent refusal on `B`, reading `B` is denied, but **reading `A` directly (`GET /api/patients/{A}`, `/photo`, `/allergies`, `/observations`, `/problems`, `/results`, etc.) still succeeds**—violating `links.rs:7, 19` (*"the patient's consent refusals on either record apply to both"*).

2. **[HIGH] 42 CFR Part 2 substance-abuse masking bypassed for HL7 `ETH` (`Label::SubstanceAbuse`)** (`electronic-patient-record-domain/src/policy.rs:432-435, 1092-1098, 1221-1236`)
   - `evaluate_role` checks `*label == Label::SubstanceUse` only, omitting `Label::SubstanceAbuse` (`ETH`).
   - A clinician with a care relationship and `Consent::NotApplicable` has `SUD` entries masked, while `ETH` entries are returned unmasked without explicit consent, violating 42 CFR Part 2 and contradicting the module's own test invariant (`the_two_substance_labels_unmask_for_the_same_roles`).

3. **[HIGH] Chained patient merge bypasses unseen treatment-refusal safety gate & races concurrent merges (`RF-3` / `H-075`)** (`src/treatment_refusals_store.rs:360-424`, `src/controllers/links.rs:95-148`)
   - `unseen_on_merge` queries only `WHERE patient_id = $1::uuid` (`B`), not `linked_ids(B)` (`[B, A]`). In a chained merge `A -> B` followed by `B -> C`, life-critical refusals on `A` silently attach to `C` without human confirmation.
   - Additionally, `unseen_on_merge` and `unseen_on_unmerge` execute before `links::merge` / `links::unmerge` acquires `MERGE_LOCK`, creating a TOCTOU race with concurrent merges.

4. **[HIGH] Write-only integration token (`patient-identity:create`) exfiltrates full patient demographics via 409 Conflict** (`src/controllers/patients.rs:213-304`)
   - `POST /api/patients` authorizes only `(PatientIdentity, Create)`, yet returns full `Stored` duplicate candidate records (names, DOB, identifiers, addresses, telecoms, match scores) in the 409 response without checking `PatientIdentity:Search` or `PatientIdentity:Read` (unlike `POST /fhir/R4/Patient`, which strips candidates).
   - The accompanying `audit_access` writes `patient_id: None`, leaving no record on the disclosed patients' access logs.

5. **[HIGH] Idempotency replay bypasses record-level authorization, consent refusals, break-glass expiry, and per-patient audit** (`src/app.rs:368-375`, `src/idempotency.rs:62-108`)
   - `idempotency::layer` runs after coarse route-level `authz::authorize_mw` and *before* handler-level `common::authorize` (care relationships, consents, break-the-glass expiry, `X-Permission-Basis`).
   - A caller whose care relationship is revoked, whose break-glass expires, or whom the patient subsequently refuses via consent can replay a cached `POST` for 24 h and recover the full 2xx response body with `patient_ref: None` in the audit log (and raw URI path in `event.detail`).

6. **[HIGH] Cross-patient access without care relationship or consent check on `DeclinedRefusal` (`DR-10`) and `Consent`** (`domain/src/policy.rs:356-357, 726, 753-754, 848`, `src/controllers/common.rs:304-313, 343-355`, `src/controllers/declined_refusals.rs:150-207`, `src/controllers/consents.rs:132-183`)
   - Both resources return `clinical() == false`, bypassing care-relationship and consent evaluation in `common.rs`.
   - Any clinician/nurse can read any patient's `GET /api/patients/{id}/consents` (inferring sensitive labels such as `HIV`, `PSY`, `SUD` that the patient refused) and any clinician can read `GET /api/patients/{id}/declined-refusals` (grounds such as `risk-to-another` and free-text `why`) with no care relationship and under an active refusal.

7. **[HIGH] Cross-patient task visibility and unauthorized task closure/cancellation (`TL-3` / `RF-7`)** (`src/controllers/tasks.rs:146-295`, `domain/src/policy.rs:367, 828-836`)
   - `Resource::Task` has `clinical() == false`. Any user holding `task.team`'s role can list open tasks across all patients (exposing `patient_id`, `rule`, `title` e.g. `"Look at the doubted refusal of treatment"`, and `source`) and call `POST /api/tasks/{task_id}/close` to close or cancel safety-critical tasks for patients with whom they have no care relationship or from whom they are consent-denied.

#### Medium & Low Findings

8. **[MEDIUM] Multi-role Clinician+Patient can self-approve their own amendment** (`src/controllers/amendments.rs:346-362`): `authorize` succeeds via `Role::Patient` (`SelfPatient` + `patient-access`), then `subject.roles.contains(&Role::Clinician)` passes even though `Clinician` did not authorize the request. Route-level 403s here and in `src/controllers/deaths.rs:430-432` are also unaudited.
9. **[MEDIUM] Absent `refusal-record` pack rule reported as `[]` instead of `null`** (`src/controllers/asking_now.rs:52-54, 190-192`): Violates `domain/src/asking_now.rs:128` and the repo's *"absent is `null`, never zero"* rule; the shipped England & Wales pack lacks `refusal-record`, yet the API returns `"pack_gaps": []` (implying full compliance).
10. **[MEDIUM] Outbox audit rows omit `"Patient/"` prefix** (`src/outbox.rs:140-147, 355-358`): Stores bare UUIDs in `patient_ref`, making every outbox dispatch/refusal invisible to `GET /api/me/patients/{id}/access-log` and `GET /api/audit?patient=<id>` (which filter on `"Patient/<uuid>"`).
11. **[MEDIUM] Unaudited death-status oracle on `PUT /fhir/R4/Patient/{id}`** (`src/controllers/fhir.rs:527-536`): Queries `death_of` and validates `deceasedBoolean`/`deceasedDateTime` *before* `patients::update_service` runs authorization or auditing, leaking deceased status and death dates via unaudited 422 responses.
12. **[MEDIUM] Doubted refusal transitioning to `withdrawal_heard = true` emits no task event** (`domain/src/treatment_refusal.rs:473-500`): `task_event(Some(State::Doubted), &after)` returns `None` whenever both before and after are `Doubted`, silently missing rules matching `withdrawal_heard = "true"`.
13. **[MEDIUM] Missing merged-record audit provenance (`with_records`, AG-6)** across newer list endpoints: `treatment_refusals.rs`, `speakers.rs`, `decision_ability.rs`, `asking_now.rs`, `declined_refusals.rs`, `results.rs:364-380`, `deaths.rs:306-317`, `entries.rs:497-501`, `watch_list.rs:173-184`, `suspicions.rs:197-208`.
14. **[MEDIUM] Unbounded full-table scans in `tasks_store::reminders_due`** (`src/tasks_store.rs:648-682`): Loads the entire `task_reminder_decisions` history table and all open tasks into memory on every reminder tick.
15. **[MEDIUM] Blocking synchronous file I/O + TOML re-parse on every request** in `src/refusal_pack.rs:28, 37` and `src/disclosure_pack.rs:24, 33` (unlike `tasks_store::init_rules()`, which loads once at boot with a 1 MB cap).
16. **[MEDIUM] Concurrent MLLP ADT race can insert duplicate `DeathAssertion` rows** (`src/adt_feed.rs:462, 523-649`) because `death_report` runs outside the write transaction and without an advisory lock on `Plan::Nothing`.
17. **[LOW]** `Accepts-version` header is documented in `openapi.rs` and `AGENTS.md` but never parsed or validated at runtime; N+1 DB queries in `fhir.rs:466-475` (`search_patients`) and `results_store.rs:419-424`; offset pagination under signed cursors (`patients_store.rs:578`) and hardcoded `"limit": 50` in `controllers/patients.rs:669`; case-sensitive `"json"` check in `list_limits.rs:19-26` (`application/JSON` bypass); unchecked NUL bytes in JSON bodies reaching PostgreSQL `jsonb` as 500s (`authz.rs:118-128`); `POST /api/patients/compare` skips `purpose_of`/`authorize` (`patients.rs:71-90`); `GET /api/patients/{id}/photo` returns unaudited 404 for unknown patients (`photos.rs:98-100`); overly broad FHIR R5 URL `rebase()` rewriting any JSON string starting with `"/fhir/R4/"` (`fhir_r5.rs:108-119`).

---

### 2.3 Clinician UI (`electronic-patient-record-ui-with-svelte`)

The UI exhibits solid baseline web-security hygiene (zero `{@html}` or inline `style=""`, strict nonced CSP, AES-256-GCM server-side BFF sessions, PKCE S256, origin-checked CSRF, and per-request `AsyncLocalStorage` locale isolation). However, **clinical safety gaps in chart refresh, break-the-glass, access revocation, and the recent unreviewed `RF-7..10` workflows** are severe.

#### Critical & High Findings

1. **[CRITICAL] Break-the-glass hides treatment refusals (`RF-7`) and never reloads `RF-7`, `RF-8`, `RF-9`, or `RF-10`** (`src/routes/patients/[id]/+page.svelte:412-438`, `src/lib/treatment-refusals.ts:86-96`, `src/routes/patients/[id]/emergency/+page.svelte:125-126`)
   - `TreatmentRefusal`, `DecisionAbility`, `AskingNow`, and `Speakers` all require clinical authorization and return `403 { break_glass_offer: true }` in an emergency when no care relationship exists.
   - `bannerRefusals()` silently hides any `403` (`{ show: false, text: "", loud: false }`).
   - `BreakGlassSection`'s `onopened` callback **only** calls `reloadAllergies()`. It **never** calls `reloadRefusals()`, and `AskingNowSection`, `DecisionAbilitySection`, and `SpeakersSection` do not accept/watch `refresh={glassUntil}`. Even after breaking the glass in an emergency, life-critical refusals (e.g., DNAR, blood refusal) remain completely invisible until a manual page reload.
   - `/patients/[id]/emergency` displays `"Your role does not show refusals of treatment."` on any `403`, with no `role="alert"` and no break-the-glass option.

2. **[CRITICAL] Background chart refresh (`look()`) never refreshes treatment refusals, death assertions, or reasonable adjustments** (`src/routes/patients/[id]/+page.svelte:171-201`)
   - `look()` refreshes only patient demographics and allergies, then updates `lastRead = new Date()`. Newly recorded treatment refusals or death reports remain invisible in `PatientBanner` while the UI asserts the banner was read at the current minute.
   - Additionally, `look()` uses `res.body.version === stored.version` to short-circuit, ignoring independent banner field updates (`photo_version`, `replaced_by`) when the identity version stays unchanged, and lacks a monotonic version guard against out-of-order responses.

3. **[HIGH] Loss of access (`401`/`403`) and idle session expiry leave the full patient chart and PHI on screen** (`src/routes/patients/[id]/+page.svelte:187-190, 266-267, 313-315`, `src/routes/+layout.svelte:240-257`, `src/routes/my-record/+page.svelte:61-64`)
   - On `401` or `403`, `look()` sets `lookFailed = true` and retains `stored`, `PatientBanner`, allergies, refusals, vitals, and referrals on screen.
   - On idle timeout (`minutesLeft === 0`), `+layout.svelte` shows an expiry banner above `<main>` while continuing to render `{@render children()}` (the full chart) on an unattended terminal.

4. **[HIGH] `/my-record` polling defeats idle session timeout** (`src/routes/my-record/+page.svelte:53-95, 243-247`)
   - Polls every 60 seconds without `{ background: true }`, sending requests without `x-epr-background: 1` and calling `noteActivity()`, resetting `session.lastSeen` indefinitely until the 8 h absolute ceiling. Passing a fresh object literal to `PatientBanner` also re-fetches `/photo` every 60 s, inflating the patient's own access log.

5. **[HIGH] `RefusalSection.svelte` `"Mark every question not yet answered as not known"` breaks 6 of 7 refusal kinds** (`src/lib/RefusalSection.svelte:149-157`)
   - Sets `if (saidBy === "") saidBy = "other"`, which the backend rejects with `422 "said_by does not fit kind"` for every kind except `"reported"` (`domain/src/treatment_refusal.rs:326-335`) and fabricates a speaker rather than keeping it unknown.

6. **[HIGH] Action buttons on merged-in `RF-7..10` entries always fail with 404** (`RefusalSection.svelte`, `AskingNowSection.svelte`, `DecisionAbilitySection.svelte`, `SpeakersSection.svelte` vs Rust stores `WHERE <id> = $1 AND patient_id = $2`)
   - Merged-in items (`from_merged_record: true`) retain their source record's `patient_id`. Clicking Doubt/Withdrawal/Stands/Entered-in-error posts to `/api/patients/${survivingId}/.../${r.id}`, which returns `404` (rendered as generic `"Something went wrong"`).

7. **[HIGH] Emergency refusal sheet can render/print without patient identity and breaks dark-mode printing** (`src/routes/patients/[id]/emergency/+page.svelte:37-48, 108-190`, `src/app.css:416-430`)
   - If `GET /api/patients/{id}` fails while `loadRefusals()` succeeds, the sheet renders and prints refusals with no patient name, DOB, or identifier. It also omits `drill`, `replaced_by`, secondary IDs, and print timestamp; `@media print` does not reset dark-mode `--fg`/`--bg` variables.

8. **[HIGH] `/patients/[id]/access` lacks `PatientBanner` and wrong-patient/race guards** (`src/routes/patients/[id]/access/+page.svelte:53-85, 111-197`)
   - Staff managing care relationships, proxy access, and opt-out consents have no patient banner, no ticket/ID guards on loads, and no state reset on patient navigation.

9. **[HIGH] `Containerfile` `PROTOCOL_HEADER=x-forwarded-proto` bypasses `EPR_TRUST_FORWARDED_PROTO`** (`Containerfile:23`, `container-server.mjs:17-18`, `src/lib/security-headers.ts:45-49`, `src/env.ts:11-13`)
   - `adapter-node` unconditionally trusts `X-Forwarded-Proto` to set `event.url.protocol`, making `isHttps(...)` return `true` even when `EPR_TRUST_FORWARDED_PROTO` is disabled.

#### Medium & Low Findings

10. **[MEDIUM] Timezone / display defects in `RF-7..10`:** `AskingNowSection` displays UTC timestamps with `"Z"` stripped and no timezone conversion (`whenText`); `emergency/+page.svelte:182` prints raw ISO strings; `DecisionAbilitySection` freezes server-computed `age_minutes`.
11. **[MEDIUM] Missing ticket / patient-change guards** in `AskingNowSection`, `DecisionAbilitySection`, `SpeakersSection`, and `tasks/+page.svelte` (double-fetch `$effect` race).
12. **[MEDIUM] Form usability/safety bugs:** `SpeakersSection` hides `views` when `role === "nobody"` while still validating them (trapping submit) and lacks row removal; `RF-8..10` inline error forms lack Cancel buttons; `AllergySection` mutates status on single click without confirmation and attaches unrelated `why` text; `bannerAllergies` sets `high: false` on load failure.
13. **[MEDIUM] Session store & cookie bugs:** `auth-instance.ts:39-43` caches a rejected Redis connection promise permanently; double `auth.store.get(..., { activity: true })` per proxy call creates a lost-update race during token rotation; `cookies.delete()` omits `secure`, failing on plain-HTTP `127.0.0.1` and dev HTTPS `__Host-` cookies; `proxy.ts` allows decoded `?`/`#`/control chars in `params.path` and `proxy-handler.ts` omits `redirect: "manual"`.
14. **[LOW]** `patients/compare/+page.svelte` bypasses `call()`; `AmendmentsSection` makes redundant audited allergy/observation reads; `my-record` revokes CSV object URL synchronously; UI does not send `X-Permission-Basis` (WL-4); RF-7..10 Playwright tests stub all routes and miss BTG/merged-action/empty-`saidBy` paths.

---

### 2.4 Mobile Scaffolds (`swift` and `kotlin`)

Both mobile subprojects are strictly **M0 UI scaffolds** (3 of 33 `MP-*` tasks ticked): pure-logic core types + a single hardcoded synthetic drill patient (`Featherstonehaugh-Montgomery`). Networking, OIDC/PKCE (`MP-5`), Keychain/Keystore token storage, idle/device lock (`MP-6`), clinical screens, localization (`MP-9`), and release signing are not built.

Concrete defects found in the existing scaffolds:
- **[MEDIUM] Kotlin `ApiRequest.kt` URL injection gap** (`electronic-patient-record-mobile-app-with-kotlin/core/src/main/kotlin/.../ApiRequest.kt:72, 109-117` vs Swift `ApiRequest.swift:57-59, 90-98`): `checkPath` does not reject whitespace, `\r`/`\n`, or ASCII control characters; unlike Swift's `URLComponents`, Kotlin concatenates `origin + path` verbatim.
- **[MEDIUM] Android missing `FLAG_SECURE` & release config** (`MainActivity.kt:9-15`, `app/build.gradle.kts:9-24`): Violates [`spec/mobile-apps/index.md`](../../spec/mobile-apps/index.md) screen-capture/task-switcher privacy requirement; no `release` build type or R8 shrinking.
- **[MEDIUM] iOS missing runtime privacy controls & UI accessibility tests** (`ElectronicPatientRecordApp.swift:6-12`): No `scenePhase` cover, no zero-disk `URLCache`, no XCUITest accessibility checks.
- **[LOW/MEDIUM] Hardcoded UK NHS URI & locale-sensitive uppercasing** (`Banner.swift:4`, `Banner.kt:6, 48`): Hardcodes `https://fhir.nhs.uk/Id/nhs-number` (conflicts with national neutrality); `Banner.kt:48` uses default-locale `uppercase()` (corrupts Turkish/Azeri `i`).
- **[LOW]** Spec vs string mismatch (`"not available"` vs `"none recorded"` in `Strings.swift:43` / `Strings.kt:47`); unpublished Lily Design System monorepo fetched via commit pin with no Dependabot or CVE scanning (`MP-12`).

---

### 2.5 CI/CD, Container/Ops, Performance & Governance

#### Critical & High Findings

1. **[CRITICAL] Release workflow publishes container images without running tests and before SBOMs complete** ([`.github/workflows/release.yml`](../../.github/workflows/release.yml):24-165)
   - Runs only `verify` (version/changelog check) and `deny`, then builds and pushes `:VERSION`, `:MAJOR_MINOR`, and `:sha-<sha>` API images to GHCR with provenance attestations. Zero tests (`cargo test`, DB tests, clippy, FHIR validator, UI unit/E2E, `pnpm audit`, gitleaks, CodeQL, hazard checks) run before publishing, and `sbom` runs in parallel with `image`.
   - Directly contradicts [`GOVERNANCE.md`](../../GOVERNANCE.md) line 31 (*"The release workflow builds, tests and publishes"*), and omits publishing the UI image even though `verify` checks the UI version and `sbom` generates a UI SBOM.

2. **[CRITICAL] Zero Backup, Restore, Replication & DR capability vs. NFR-3** ([`spec/07-non-functional-requirements.md`](../../spec/07-non-functional-requirements.md):12-13, [`governance/production-readiness.md`](../../governance/production-readiness.md):15, 17, 25)
   - NFR-3 specifies 99.9% availability, PostgreSQL replication, RPO ≤ 5 min, RTO ≤ 4 h, 72 h restoration, and a downtime snapshot.
   - Reality: no backup procedure, no WAL archiving, no restore drill or CI chain-verify restore test (`AS-7`), no replication, no downtime snapshot, no incident/rollback runbook, and no alerting rules.

3. **[HIGH] `hazard-signoff` and `hazard-log` CI gates bypassed on direct pushes to `main`** ([`.github/workflows/ci.yml`](../../.github/workflows/ci.yml):318-347)
   - Both jobs guard on `if: github.event_name == 'pull_request'`. Direct pushes to `main` skip `--base` regression checks (preventing hazard deletion or unauthorized `accepted`/`closed` transitions). Also `ci.yml:326` interpolates `${{ github.base_ref }}` directly in `run:`, and `release.yml:92` interpolates `${{ secrets.GITHUB_TOKEN }}` / `${{ github.actor }}` in `run:`.

4. **[HIGH] `compose.yaml` production-labelled stack ships insecure defaults & dead Redis** ([`compose.yaml`](../../compose.yaml):33-45, 86-170)
   - Pairs `APP_ENV: production` with `DB_ALLOW_INSECURE: "true"`, leaves `EPR_INTEGRITY_MAC_KEY` empty (permanently creating unkeyed audit rows), reuses `POSTGRES_PASSWORD` for Redis and Keycloak admin, exposes API (`1241`) and UI (`3000`) on `0.0.0.0` over plain HTTP, lacks container hardening (`read_only`, `cap_drop: [ALL]`, `no-new-privileges`, resource limits), and runs Redis for the service (which no longer reads it) while leaving UI sessions in process memory (unwired to `EPR_SESSION_REDIS_URL`).

5. **[HIGH] Severe database scalability bottleneck under concurrent load (`CQ-18`)** ([`BENCHMARKS.md`](../../BENCHMARKS.md):50-103)
   - Single global audit hash-chain advisory lock accounts for **84% (laptop) to 87–88% (CI) of busy DB session waits**.
   - At 32 workers, FHIR Patient read p50 hit 32.5 ms (NFR-2 budget ≤ 10 ms) and search p95 hit 247.7 ms (budget ≤ 200 ms); mixed stress broke the 1 s p95 ceiling at 64 workers (1,149 ms). Benchmarks ran with auth, TLS, Redis, and reverse proxy disabled.

6. **[HIGH] Governance, clinical safety sign-off, privacy & MFA gaps**
   - Single maintainer (`Joel Parker Henderson`), unnamed Clinical Safety Officer (`OQ-2`, empty [`reviewers.txt`](../../governance/clinical-safety/reviewers.txt)), unnamed DPO.
   - Hazard log: **83 hazards** (`62 open`, `21 controlled-unreviewed`, **`0 accepted`**, **`0 closed`**); **31 open hazards have no named test** and **39 have no measure** in `measures.csv`. Five score-15 hazards (`H-073`, `H-064`, `H-027`, `H-026`, `H-018`) remain open/unreviewed.
   - Privacy: [`dpia.md`](../../governance/dpia.md), [`retention-schedule.md`](../../governance/retention-schedule.md), and [`record-of-processing.md`](../../governance/record-of-processing.md) are unsigned drafts; retention periods are unset (infinite retention); GDPR erasure vs. append-only is unresolved; November clinical domains are omitted from the DPIA/RoPA.
   - MFA ([`mfa-plan.md`](../../governance/mfa-plan.md)): Not enforced or checked (`acr`/`amr` claims unread).
   - Supply-chain policy contradiction: [`docs/security/policy.md`](../../docs/security/policy.md):72 claims `cargo deny` blocks unknown sources, whereas [`electronic-patient-record-service-with-rust/deny.toml`](../../electronic-patient-record-service-with-rust/deny.toml):59-60 sets `unknown-registry = "warn"` and `unknown-git = "warn"`.
   - Action pinning & Dependabot: GitHub Actions use mutable major tags (`@v7`, `@v4`, `@v2`); runtime tools (`cargo-cyclonedx`, `podman-compose`, `cargo-nextest`, `cargo-llvm-cov`) and Containerfile base images lack version/SHA pins; `.github/dependabot.yml` omits `docker`, `gradle`, and `swift`.

#### Documentation Drift & Contradictions

- **Clinical record existence:** `README.md`, `AGENTS.md`, `SECURITY.md`, `compose.yaml`, and `H-015` still claim *"no clinical record yet"* / *"still only allergies"*, whereas 164/733 tasks are ticked and allergies, observations, results, problems, relative history, typing, assessments, referrals, death assertions, and refusal-of-treatment workflows exist.
- **MLLP TLS:** `production-readiness.md`, `dpia.md`, `data-flow.md`, `record-of-processing.md`, and `H-021` residual state MLLP is plaintext, whereas `SECURITY.md` and `operations/hl7/README.md` document implemented rustls TLS/mTLS + SAN pinning.
- **Stale hazard-log residuals & quality docs:** `H-001`/`H-002` say *"no merge yet"*, `H-012` says *"HL7 has no listener yet"*, `H-016` says *"no photo exists"*; `docs/safety/index.md` cites 44 hazards (actual: 83); `operations/keycloak/README.md` contradicts itself on `EPR_KEYCLOAK_ROLE_MAP`, consent/BTG, and Redis sessions; `spec/16-open-questions.md` lists `OQ-MP1`/`OQ-MP5` open while `spec/mobile-apps/index.md` marks them answered.
- **Stray AI summary artifact:** `docs/audits/gpt-6-2-astra-high.md` (since deleted; in git history, `d4171e8bc`) contains a 17-line agent chat summary linking to itself rather than a full report.
- **Translations:** 0 of 9 non-English locales have been reviewed by a human speaker; 8 of 9 translate only `/my-record`.

---

## 3. Maturity Assessment

| Subsystem | Functional Completeness | Engineering Hygiene | Clinical Safety / Security Posture | Readiness |
|---|---|---|---|---|
| **Matcher (Rust)** | High for core demographics + NHS/IHI | Excellent (pure, property-tested, strict docs) | **Needs immediate fixes** in shared-ID fast path, partial DOBs, `EvidenceThin` math, CJK names | Pre-pilot (after P0/P1 fixes + real-cohort weight validation) |
| **Service (Rust)** | ~22% of full EPR backlog; strong identity/consent/audit/refusal/referral slice | Excellent (append-only triggers, parameterized SQL, matrix-tested policy) | **Needs immediate fixes** on merged-record consent bypass, `ETH` Part 2, chained-merge refusal gate, 409 exfiltration, idempotency replay, cross-patient `Consent`/`DeclinedRefusal`/`Task` | Pre-pilot (after P0/P1 fixes + `CQ-18` audit lock redesign) |
| **Clinician UI (Svelte 5)** | Covers implemented API slice; RF-7..10 unreviewed | Strong CSP/XSS/BFF hygiene | **Needs immediate fixes** on BTG refusal visibility, background refresh staleness, 401/403/idle PHI clearing, `RefusalSection` 422, merged actions, `PROTOCOL_HEADER` | Pre-pilot (after P0/P1 fixes + real-backend E2E & accessibility audit) |
| **Mobile Apps (Swift / Kotlin)** | M0 scaffold only (~9% of `MP-*`) | Clean core/UI split | Missing auth, Keychain/Keystore, idle lock, `FLAG_SECURE`, Kotlin path validation | Scaffold only |
| **CI/CD & Ops** | 42 local/CI gates, strong doc automation | Good local parity (`ci-local.sh`) | **Critical gaps:** untested release pushes, no backup/restore/DR, insecure `compose.yaml` defaults, PR-only hazard sign-off | Not deployable |
| **Governance & Safety Case** | Comprehensive templates & tooling | High honesty & traceability | **0% clinical/privacy sign-off** (unnamed CSO/DPO, 0/83 hazards accepted/closed, 168/204 open questions) | Pre-governance |

---

## 4. Verification Record (What Was Run vs. Not Run)

**Verified locally against baseline `bca3d3d70`:**
- **Matcher (`electronic-patient-record-matcher-with-rust`):** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace`, and `cargo test --workspace` — **136 passed, 0 failed**.
- **Service domain (`electronic-patient-record-domain`):** `cargo test -p electronic-patient-record-domain` — **330 passed, 0 failed**.
- **Service library (`electronic-patient-record --lib`):** **367 passed, 1 failed** (`dependencies::tests::a_stopped_key_service_is_degraded_and_a_listening_one_is_not` failed because loopback TCP binding is blocked in the sandboxed environment; note service compilation required `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` due to the uncommitted `axa = "0.24.2"` bump in `Cargo.toml`).
- **Clinician UI (`electronic-patient-record-ui-with-svelte`):** `pnpm run lint`, `pnpm run check`, and `pnpm exec vitest run` — **451 passed, 2 skipped** (live Redis tests).
- **Docs & static repo gates:** `check-links.py` (0 broken links), `generate-status.sh --check`, `generate-llms.py --check`, `generate-schema-map.py --check`, `check-hazard-log.py --report`, `generate-requirements-trace.py --check`, `generate-measures.py --check`, `check-checked-arithmetic.py`, `check-gates.py`, `check-ids.py` — **all passed**.

**Not run / not verified in this environment:**
- PostgreSQL-backed service integration tests (`293 #[ignore]`d tests, including `audit_immutable::`), HL7 FHIR validator, Playwright browser E2E tests (135 tests), Keycloak E2E, iOS/Android mobile builds and tests, container builds, load/soak harness, and backup/restore drills.

---

## 5. Prioritized Advisory & Engineering Roadmap

### Priority 0 — Immediate Clinical Safety & Security Defects (Fix Now)
1. **Matcher deterministic-ID safety & math (`src/engine.rs`, `src/normalize.rs`):**
   - Deduplicate canonical valid national IDs/IHIs per record; treat multi-ID records (`> 1` distinct valid ID) or any non-identical ID sets across records as a conflict (`DifferentNationalNumbers` / `DifferentIhis`), emitting both when both clash.
   - Trigger `SameNationalNumberDifferentBirthDates` / `SameIhiDifferentBirthDates` on *any* contradictory partial date (different year or different month when both present), and block `AutoLink` on incomplete birth dates (`dob < min_birth_date_for_auto` or missing month/day).
   - Enforce `NamesSwapped`, `ExtraGivenName`, and given-name mismatch guards on the shared-ID fast path.
   - Fix `EvidenceThin` division-by-zero (`total_weight <= 0.0`) and overflow (`100.0 * (present / total_weight)`).
   - Check `fx == fy` before the single-character initial heuristic in `given_token_sim` so identical CJK given names score `1.0`.
2. **Service authorization & clinical-safety boundaries:**
   - **Merged-record consent traversal (`src/consents_store.rs` / `src/links.rs`):** Load refusals across the full merge component (both merged-in sources *and* surviving target/ancestors) so reading a merged-away record can never bypass a refusal placed on the survivor.
   - **42 CFR Part 2 `ETH` parity (`domain/src/policy.rs`):** Apply Part 2 explicit-consent masking to both `Label::SubstanceUse` and `Label::SubstanceAbuse`.
   - **Chained-merge refusal safety gate (`src/treatment_refusals_store.rs`, `src/controllers/links.rs`):** Check `linked_ids(source)` transitively and run `unseen_on_merge` / `unseen_on_unmerge` *inside* the `MERGE_LOCK` transaction.
   - **Write-only 409 exfiltration (`src/controllers/patients.rs`):** Redact duplicate candidate records (`{ "restricted": true }`) unless the caller is authorized for `PatientIdentity:Search` or `PatientIdentity:Read` (or strip candidate details for write-only tokens), and audit per-disclosed-patient access when full candidates are returned.
   - **Idempotency replay authorization (`src/idempotency.rs`, `src/app.rs`):** Bind replay keys to caller authorization/scope/path or prevent replaying clinical/patient-scoped responses without re-checking record-level authorization and writing per-patient audit rows.
   - **Cross-patient `Consent`, `DeclinedRefusal`, and `Task` access (`domain/src/policy.rs`, `src/controllers/tasks.rs`):** Enforce care-relationship and consent-refusal checks before returning or mutating patient-specific consents, declined refusals, and clinical tasks.
3. **Svelte UI clinical safety & session security:**
   - **Break-the-glass & background refresh (`patients/[id]/+page.svelte`, `treatment-refusals.ts`, `AskingNowSection`, `DecisionAbilitySection`, `SpeakersSection`, `emergency/+page.svelte`):** Show explicit loud/clear status when refusals return `403` with `break_glass_offer`; reload `refusals` and trigger `refresh={glassUntil}` on `RF-8`/`RF-9`/`RF-10` when break-the-glass succeeds; refresh `refusals`, `death`, and `adjustments` in `look()`; preserve monotonic versions and update independent banner fields (`photo_version`, `replaced_by`).
   - **Clear PHI on 401/403 and idle timeout (`patients/[id]/+page.svelte`, `+layout.svelte`, `my-record/+page.svelte`):** Clear `stored` and clinical state when confirmed access is lost (`401`/`403`) or idle timeout reaches zero; mark `/my-record` polling `{ background: true }` and stabilize banner props so idle timeout works and photo fetches do not spam audit logs.
   - **Fix `RefusalSection` `notKnownForTheRest()`** so it never fabricates `saidBy = "other"` on incompatible refusal kinds; fix dark-mode `@media print` and block printing refusals when patient identity failed to load on `/emergency`; remove hardcoded `PROTOCOL_HEADER=x-forwarded-proto` from UI `Containerfile` (or gate it on `EPR_TRUST_FORWARDED_PROTO`).
4. **CI/CD & Supply-Chain Hardening:**
   - Gate `.github/workflows/release.yml` `image` and `release` jobs on full CI verification + `sbom` completion (never push untrusted images before tests and SBOMs pass), pass tokens/refs via `env:`, switch `deny.toml` `unknown-registry`/`unknown-git` to `"deny"`, and run `hazard-signoff` on `push` to `main` as well as PRs.

### Priority 1 — Before Any Pilot Deployment
5. **Implement `AS-7` Backup, WAL Archiving & Witnessed Restore Drill:** Add automated backup/WAL scripts, a scheduled CI restore test that verifies `GET /api/audit/verify`, patient versions, signatures, and outbox rows, and record measured RPO/RTO.
6. **Redesign `CQ-18` Audit Chain Serialization:** Replace the single global advisory lock (84–88% DB wait time) with partitioned/sharded hash chains or batched Merkle/epoch anchoring so concurrent reads/writes meet NFR-2 budgets with auth and TLS enabled.
7. **Fix remaining Service & UI High/Medium items:** Merged-in `RF-7..10` mutation routing (or explicit read-only UX with link to source/resolution path), `/patients/[id]/access` `PatientBanner` + ticket guards, `AskingNowSection` site-timezone rendering, `asking_now` `pack_gaps: null` when pack has no `refusal-record` rule, `outbox.rs` `"Patient/"` audit prefix, `amendments.rs` multi-role self-approval guard, `fhir.rs` pre-auth death oracle, `treatment_refusal.rs` `withdrawal_heard` task event, startup-cached packs (`refusal_pack`/`disclosure_pack`), and `cookies.delete` `secure` parity + Redis reconnect reset.
8. **Harden `compose.yaml` & Mobile Foundations:** Split dev vs. prod compose; remove `DB_ALLOW_INSECURE: "true"`, empty `EPR_INTEGRITY_MAC_KEY`, shared passwords, and dead Redis; wire `EPR_SESSION_REDIS_URL` for UI; add `FLAG_SECURE` and strict path character checks in Kotlin mobile scaffold.

### Priority 2 — Clinical Governance & Production Go-Live
9. **Appoint an independent Clinical Safety Officer (`OQ-2`) and DPO:** Begin formal sign-off of all 83 hazards (starting with score-15 items), add missing test citations (31 hazards) and safety measures (39 hazards), sign the DPIA/RoPA/retention schedule, and enforce IdP MFA (`acr`/`amr` verification).
10. **Reconcile documentation drift & build WL-11 per-site readiness tooling:** Update stale README/governance/hazard-log text, resolve blocking `OQ-*` questions (`OQ-1`, `OQ-4`, `OQ-6`, `OQ-7`), review translations with native clinicians before enabling non-English clinical locales, and perform real-partner HL7/FHIR and assistive-technology audits.

---

## 6. High-Priority Fixes Applied (2026-11-30)

Following the audit above, the following high-priority clinical-safety, security, and CI/CD fixes were implemented in the working tree:

### Matcher (`electronic-patient-record-matcher-with-rust`)
- **Multi-identifier clash & deduplication (`src/engine.rs`, `spec/index.md`):** Deduplicated canonical valid national health numbers and IHIs per record; any non-identical sets across two records carrying valid identifiers (including `[N1, N2]` vs `[N1]` and `[N1, N2]` vs `[N1, N3]`) now produce `Decision::NonMatch` with `DifferentNationalNumbers` / `DifferentIhis` (emitting both when both clash) in either input order.
- **Contradictory & incomplete birth dates under shared verified ID (`src/engine.rs`, `spec/index.md`):** Replaced full-date-only `dob_conflict` with `birth_dates_contradict` across any shared component (year, month, day), and added a `FieldBelowMinimum` guard on incomplete agreeing partial dates (e.g., `"1980"` vs `"1980"`) so neither can `AutoLink`.
- **Swapped & extra given names under shared verified ID (`src/engine.rs`, `spec/index.md`):** Enforced `NamesSwapped` and `ExtraGivenName` on the deterministic shared-identifier path.
- **`EvidenceThin` math safety & single-character CJK given names (`src/engine.rs`):** Guarded `total_weight <= 0.0` against `0.0 / 0.0 = NaN`, reordered `100.0 * (present / total_weight)` to avoid `f64::INFINITY` overflow on valid large weights, and distinguished non-Latin single-character full given names (e.g., `"伟"`) from single-letter Latin initials so identical CJK given names score `1.0`.
- **Tests (`tests/main/fields.rs`):** Added regression tests covering all five fixes; all **140** matcher tests, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `RUSTDOCFLAGS="-D warnings" cargo doc --document-private-items` pass.

### Service (`electronic-patient-record-service-with-rust` & `electronic-patient-record-domain`)
- **Bidirectional merged-record consent enforcement (`src/links.rs`, `src/consents_store.rs`):** Added `links::component_of_many` (bidirectional recursive CTE over active `patient_link_current` edges) and updated `consents_store::active_with_merged` so consent refusals on a surviving record or merged sibling apply equally when reading a merged-away record.
- **42 CFR Part 2 `ETH` parity (`electronic-patient-record-domain/src/policy.rs`):** Extended explicit-consent masking to both `Label::SubstanceUse` (`SUD`) and `Label::SubstanceAbuse` (`ETH`), with unit-test verification across roles and consent verdicts.
- **Chained-merge treatment refusal safety gate & lock ordering (`src/treatment_refusals_store.rs`, `src/controllers/links.rs`, `src/links.rs`):** Acquired `MERGE_LOCK` before checking unseen treatment refusals, and updated `unseen_on_merge` to check `links::linked_ids(source)` transitively in sorted lock order so chained merges (`A -> B -> C`) cannot silently carry unseen refusals (`H-075`).
- **Write-only 409 candidate exfiltration (`src/controllers/patients.rs`):** Redacted duplicate candidate details in `POST /api/patients` 409 responses as `{ "restricted": true }` unless the caller holds `PatientIdentity:Search` or `PatientIdentity:Read`.
- **Additional high-impact security & safety fixes:** Prevented multi-role `Clinician + Patient` amendment self-approval by authorizing `step()` against a subject narrowed to `request.step.role()` (`src/controllers/amendments.rs`); eliminated the pre-authorization death-status oracle on `PUT /fhir/R4/Patient/{id}` (`src/controllers/fhir.rs`); returned `pack_gaps: null` when a refusal pack defines no `refusal-record` rule (`src/controllers/asking_now.rs`); prefixed outbox audit `patient_ref` with `"Patient/"` (`src/outbox.rs`); and set `unknown-registry = "deny"` and `unknown-git = "deny"` in `deny.toml`.

### Clinician UI (`electronic-patient-record-ui-with-svelte`)
- **Break-the-glass refusal visibility & `RF-7..10` reload (`src/lib/treatment-refusals.ts`, `src/routes/patients/[id]/+page.svelte`, `src/lib/AskingNowSection.svelte`, `src/lib/DecisionAbilitySection.svelte`, `src/lib/SpeakersSection.svelte`):** Propagated `break_glass_offer` on `loadRefusals`, surfaced a loud banner warning on break-the-glass-gated `403`, triggered `BreakGlassSection` on refusal or allergy offers, reloaded both allergies and refusals on break-the-glass open, and passed `refresh={glassUntil}` with ticket/patient guards into `RF-8`, `RF-9`, and `RF-10` sections.
- **Background refresh & loss-of-access PHI clearing (`src/routes/patients/[id]/+page.svelte`, `src/routes/+layout.svelte`, `src/routes/my-record/+page.svelte`):** Refreshed `refusals`, `death`, and `adjustments` alongside allergies and identity in `look()`; added monotonic version and ticket guards; propagated `photo_version`/`replaced_by` updates when identity version is unchanged; cleared patient PHI and invalidated in-flight requests on `401`/`403`; hid `<main>` content when idle timeout reaches `0`; and marked `/my-record` background polling `{ background: true }`.
- **Refusal workflow, emergency sheet & proxy hardening (`src/lib/RefusalSection.svelte`, `src/routes/patients/[id]/emergency/+page.svelte`, `src/app.css`, `container-server.mjs`):** Stopped `notKnownForTheRest()` from setting invalid `saidBy = "other"` on non-`reported` kinds; blocked rendering/printing refusals when patient identity fails to load on `/emergency` and reset dark-mode print variables in `@media print`; and gated trusting `X-Forwarded-Proto` in `container-server.mjs` on `EPR_TRUST_FORWARDED_PROTO`.

### CI/CD & Mobile Scaffold
- **Release & CI workflows (`.github/workflows/release.yml`, `.github/workflows/ci.yml`):** Added a `test` job (matcher, service domain/lib, and UI lint/check/unit tests) and gated container image publishing on `needs: [verify, deny, test, sbom]`; moved `${{ secrets.GITHUB_TOKEN }}`, `${{ github.actor }}`, and `${{ github.base_ref }}` into `env:` blocks; extended `hazard-signoff` to run on direct pushes to `main` as well as pull requests.
- **Android mobile scaffold (`ApiRequest.kt`, `MainActivity.kt`):** Rejected whitespace and ASCII control characters in Kotlin `ApiRequest.checkPath` (matching Swift) and enabled `WindowManager.LayoutParams.FLAG_SECURE` in `MainActivity.onCreate`.

### Wave 2 Fixes Applied (2026-11-30)
- **Matcher (`src/normalize.rs`, `src/engine.rs`, `tests/main/phone.rs`):** Stripped standalone combining marks after Latin letters in `transliterate` (fixing Turkish `İbrahim` and Yoruba `Ọ̀kafor` without altering non-Latin scripts); enforced `MIN_PHONE_DIGITS` before prepending `default_calling_code`; compared phones and emails strictly within their own modality (email-only vs phone-only now returns `None`, and non-phone/email systems like `url` are ignored); tightened `parse_date` to exact ISO digit lengths without `+` signs.
- **Service (`treatment_refusals_store.rs`, `speakers_store.rs`, `asking_now_store.rs`, `decision_ability_store.rs`, `tasks_store.rs`, `list_limits.rs`, `controllers/fhir_r5.rs`, `idempotency.rs`):** Allowed updating/marking-entered-in-error merged-in `RF-7..10` entries via the surviving patient record (`links::linked_ids`) while preserving the original `patient_id` on appended versions; scoped `tasks_store::reminders_due` decision lookup to open task IDs instead of scanning the full historical table; made `list_limits::is_json` case-insensitive (`application/JSON`); restricted FHIR R5 `rebase()` to `fullUrl`/`url`/`reference` keys; scoped idempotency keys by caller roles and integration scopes, logged route templates instead of raw paths, and populated `patient_ref` on patient-scoped replays.
- **Clinician UI (`patients/[id]/access/+page.svelte`, `SpeakersSection.svelte`, `AskingNowSection.svelte`, `emergency/+page.svelte`, `tasks/+page.svelte`, `proxy.ts`, `proxy-handler.ts`, `auth/logout/+server.ts`, `auth/callback/+server.ts`, `hooks.server.ts`, `auth-instance.ts`, `my-record/+page.svelte`):** Added `PatientBanner`, ticket/patient guards, and full state reset on navigation to `/patients/[id]/access`; fixed hidden-views validation trap in `SpeakersSection` when `role === "nobody"`; switched `AskingNowSection` and `/emergency` timestamps to `siteWhenText`; added ticket guard and `untrack` to `tasks/+page.svelte`; rejected `?`, `#`, whitespace, and control chars in `proxyTarget`; set `redirect: "manual"` in `proxy-handler.ts`; passed explicit `secure` to `cookies.delete()` and `LOCALE_COOKIE`; reset failed Redis connection promise in `auth-instance.ts`; and deferred CSV `URL.revokeObjectURL`.

### Wave 3 Fixes Applied (2026-11-30)
- **Service (`controllers/treatment_refusals.rs`, `controllers/speakers.rs`, `controllers/decision_ability.rs`, `controllers/asking_now.rs`, `controllers/declined_refusals.rs`, `controllers/photos.rs`, `controllers/patients.rs`, `list_limits.rs`, `refusal_pack.rs`, `disclosure_pack.rs`):** Added merged-record audit provenance (`with_records`, AG-6) to all five `RF-*`/`DR-10` list endpoints; rejected embedded NUL bytes (`\u0000`) in JSON request bodies with `400 Bad Request` before reaching PostgreSQL `jsonb` (with unit tests); added 1 MiB file-size caps and `(path, len, mtime)` caching to `refusal_pack` and `disclosure_pack`; audited `404` misses in `GET /api/patients/{id}/photo`; validated `X-Purpose-Of-Use` in `POST /api/patients/compare`.
- **Matcher (`src/normalize.rs`, `src/engine.rs`, `tests/main/placeholders.rs`):** Treated multi-word compound placeholders where every token is a placeholder word (`"Unknown-Unknown"`, `"UNK-001 Unknown"`) as absent while preserving real names; surfaced `NamesSwapped` and `ExtraGivenName` conflicts to reviewers in the `Review` score band as well as `AutoLink`.
- **Clinician UI, Mobile & Supply Chain (`patients/compare/+page.svelte`, `DecisionAbilitySection.svelte`, `AskingNowSection.svelte`, `SpeakersSection.svelte`, `Banner.kt`, `.github/dependabot.yml`):** Switched `/patients/compare` from raw `fetch()` to `call()`; ticked `DecisionAbilitySection` judgement `age_minutes` every 60 s while open; added Cancel buttons to inline `entered-in-error` forms on `RF-8`, `RF-9`, and `RF-10`; replaced default-locale `.uppercase()` with `Locale.ROOT` in Kotlin `Banner.kt`; and added Dependabot `docker` updates for the API and UI `Containerfile`s.

### Wave 4 Fixes Applied (2026-11-30)
- **Service (`controllers/deaths.rs`, `controllers/watch_list.rs`, `adt_feed.rs`):** Added merged-record audit provenance (`with_records`, AG-6) to `deaths::list` and `watch_list::list`; audited role-step `403` refusals in `deaths::update`; moved `adt_feed::death_report` inside the write transaction under a per-patient advisory lock (`one_at_a_time`) to eliminate concurrent MLLP duplicate death assertions.
- **Clinician UI (`PatientBanner.svelte`, `patients/[id]/emergency/+page.svelte`, `AllergySection.svelte`):** Keyed `PatientBanner`'s photo `$effect` on a derived primitive `photoKey` (`id:photo_version`) so 60 s background refreshes with new object references do not re-fetch `/photo` or spam the access log; added drill-patient, merged-record, secondary-identifier, and read-timestamp headers to `/emergency`; stopped `AllergySection::changeNow` from reusing the unrelated "Add allergy" `why` field.
- **Containers & Docs (`compose.yaml`, `operations/keycloak/README.md`, `spec/mobile-apps/index.md`):** Added `cap_drop: [ALL]` and `no-new-privileges:true` to `migrate`, `api`, and `ui`; removed the unused `redis` dependency from `migrate`; bound `api` and `ui` ports to `${EPR_BIND_HOST:-127.0.0.1}` by default; reconciled internal contradictions in `operations/keycloak/README.md`, `compose.yaml`, and `spec/mobile-apps/index.md`.

### Wave 5 Fixes Applied (2026-11-30)
- **Service & Domain (`controllers/tasks.rs`, `domain/src/treatment_refusal.rs`, `treatment_refusals_store.rs`):** Enforced patient consent refusals on `GET /api/tasks` (filtering denied patients' tasks and recording `hidden_by_consent` in the audit detail) and on `POST /api/tasks/{task_id}/close` (refusing and auditing closure under `Consent::Deny`); updated `treatment_refusal::task_event` so a doubted refusal newly gaining a heard withdrawal (`withdrawal_heard: false -> true`) raises `TreatmentRefusalDoubted` with `withdrawal_heard = "true"` (with unit test coverage).
- **Clinician UI (`AmendmentsSection.svelte`, `SpeakersSection.svelte`):** Eliminated redundant audited `loadObservations`/`loadAllergies` calls on every patient chart load when a patient has no amendment requests; added per-row removal buttons to `SpeakersSection` view rows.
- **iOS Scaffold & Container Metadata (`ElectronicPatientRecordApp.swift`, `service/Containerfile`, `ui/Containerfile`):** Configured a zero-disk `URLCache` and `scenePhase` app-switcher privacy cover on iOS; populated `org.opencontainers.image.source` in the API `Containerfile` and added matching OCI labels to the UI `Containerfile`.

### Wave 6 Fixes Applied (2026-11-30)
- **Clinician UI (`src/hooks.server.ts`, `tests/unit/hooks-server.test.ts`):** Skipped the duplicate `sessionFrom` store read/refresh in `hooks.server.ts` for `/api/proxy` routes (where `proxy-handler.ts` already reads and refreshes the session), halving session-store traffic on API calls and preventing concurrent token-refresh lost-update races while keeping security headers intact.
- **Service (`src/results_store.rs`, `src/controllers/results.rs`, `src/entries_store.rs`, `src/controllers/entries.rs`, `src/controllers/patients.rs`, `src/controllers/fhir.rs`):** Replaced the N+1 `version_of` query loop in `results_store::list` with a single batched `UNNEST` query (`versions_of`) for `ChangedSinceSignOff` results; added merged-record audit provenance (`with_records`, AG-6) to `results::sign_off` and `entries::labels`; returned the effective page `limit` (`page.limit()`) from `GET /api/patients` instead of always hardcoding `50`.
- **Matcher (`src/engine.rs`, `src/normalize.rs`, `spec/index.md`, `tests/main/names.rs`, `tests/main/phone.rs`):** Split whitespace-separated tokens inside each `given` name element (so `["Mary Ann"]` matches `["Mary", "Ann"]` at `1.0` and `["John Paul"]` vs `["John"]` properly triggers `ExtraGivenName`); dropped explicit parenthesised trunk `(0)` after any international country code (`+33 (0)6…`, `0049 (0)30…`) while preserving bare geographic leading zeros in other countries (e.g. Italy `+39 06…`).
- **Backup & Restore Drill (`scripts/backup-restore-drill.sh`, `scripts/test_backup_restore_drill.sh`, `operations/backup/README.md`):** Added a POSIX backup-and-restore drill script (with identical-URL safety refusal, SHA-256 checksum, measured RTO, core table row-count parity, `audit_events` trigger presence check, and optional `/api/audit/verify` check), offline unit tests, and an operations runbook covering WAL archiving (`archive_timeout=300`) and witnessed restore records.

### Wave 7 Fixes Applied (2026-11-30)
- **Matcher (`src/engine.rs`, `spec/index.md`, `tests/main/phone.rs`):** Filtered malformed and placeholder email strings (`"-"`, `"unknown"`, `"none"`, `"n/a"`, whitespace, or missing `local@domain.tld`) out of `telecom_similarity` via `is_usable_email` so placeholders never score `1.0` at full `0.10` individual email weight.
- **Service (`src/controllers/suspicions.rs`, `src/death_store.rs`, `src/controllers/fhir.rs`):** Added merged-record audit provenance (`with_records`, AG-6) to `suspicions::history` (closing the final AG-6 gap); added batched `death_store::answers_for_many` (2 queries total via `links::sources_of_many`) and replaced the per-patient `death_of` N+1 loop in `fhir::search_patients`.
- **Clinician UI, Mobile & Supply Chain (`patients/[id]/emergency/+page.svelte`, `mobile-app-with-kotlin/app/build.gradle.kts`, `.github/dependabot.yml`):** Added `role="alert"` to the `403` refusal-not-shown notice and a patient-chart link on break-the-glass-offered `403` on `/patients/[id]/emergency`; added R8 minification and resource shrinking (`buildTypes.release`) to the Kotlin Android scaffold; added Dependabot `gradle` updates for the Android app.

### Remaining High-Priority Items Not Changed in This Pass
The following require broader architectural, infrastructure, or organizational decisions and remain open for follow-up:
- **Live execution & infrastructure for `AS-7` (continuous WAL archiving, PITR, and a witnessed restore on a real deployment)** and **global audit hash-chain lock redesign (`CQ-18`)**.
- **Full record-level re-authorization on idempotency replay** inside `axa`'s middleware layer (beyond caller role/scope key binding).
- **Cross-patient authorization policy redesign** for `Consent`, `DeclinedRefusal`, and `Task` (requires updating the committed RBAC/ABAC `access_table.csv` and specs).
- **PostgreSQL integration test run (`293 #[ignore]` tests)**, **Playwright E2E run**, **mobile build/test execution**, and **independent CSO/DPO governance sign-off**.


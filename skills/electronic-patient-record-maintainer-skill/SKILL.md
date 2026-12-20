---
name: electronic-patient-record-maintainer-skill
description: Expert maintainer workflow for the Electronic Patient Record repository (Rust matcher, Axum/axa service on PostgreSQL 19, SvelteKit 3 UI, Swift and Kotlin scaffolds, specs, clinical-safety hazard log, governance, releases). Use when changing code, specs, tasks.md, migrations, CI or translations, reviewing a change, preparing a release, or choosing the next backlog item. For running or using the product see electronic-patient-record-skill.
---

# Maintaining Electronic Patient Record

Read the root `AGENTS.md`, then the `AGENTS.md` and `spec/index.md` of each project you touch, before editing. If this
skill disagrees with a file, the file wins and this skill needs fixing. Pre-release scaffold, **not for clinical use**:
never claim compliance, certification or clinical validation. An older working-in-the-repo note is
`electronic-patient-record-skill/` at the repo root (with `references/`). The user skill is
`skills/electronic-patient-record-skill/`.

## Map

| Where | What |
|---|---|
| `electronic-patient-record-service-with-rust/` | workspace; `electronic-patient-record-domain/` holds pure rules (may not depend on the service, sqlx, axum, axa or tokio); `src/routes.rs` `TABLE` gates every route; `migrations/*.sql` (no down files) |
| `electronic-patient-record-matcher-with-rust/` | the `Patient` identity DTO and matching engine |
| `electronic-patient-record-ui-with-svelte/` | SvelteKit 3, backend-for-frontend, Vitest and Playwright |
| `...-mobile-app-with-swift/`, `...-with-kotlin/` | scaffolds (`spec/mobile-apps`) |
| `spec/` | numbered entity spec (`01`-`19`) plus topic dirs; the entity spec wins on cross-project contract |
| `plan.md`, `tasks.md`, `spec/16-open-questions.md` | research, backlog of record (ID prefixes such as `AS-`, `QA-`, `RF-`, `MP-`), owner questions |
| `governance/`, `operations/`, `agents/`, `scripts/` | hazard log and registers, run guides, shared agent rules, gates and generators |

## Working rules

1. **Spec first**: one commit holds a spec edit, a code edit and a test edit (`agents/spec-driven-development.md`,
   `spec/18-change-control.md`). A silence in the spec is the maintainer's to rule on; write the ruling into the spec.
2. **One item, one commit, one push**, then look at CI. Stage named files, never `git add -A`.
3. **Say plainly what is not built or verified** in every `CHANGELOG.md` entry (root and project). Never weaken a guard or
   census test to get green.
4. **Clinical risk**: if a change could alter what a clinician sees, decides, signs or is alerted to (when unsure, assume
   yes), update `governance/clinical-safety/hazard-log.csv` in the same commit (edit with the csv module). A
   `clinical-impact` PR without it fails CI. **Never set a hazard to `accepted` or `closed`**: only the Clinical Safety
   Officer does.
5. Never loosen a matcher refusal, add a delete path for clinical data, or show a missing value as zero.
6. Translations are machine-written until reviewed; never claim one is.
7. Podman, never Docker, in instructions, scripts and CI (`Containerfile`, `.containerignore`; `.dockerignore` is a symlink, keep it).

## Pitfalls

- Never add `/api/v1`: versioning is the `Accepts-version` header.
- A new endpoint needs a `TABLE` row in `src/routes.rs`; pick the resource and action deliberately, do not widen a role in
  `policy.rs`. A handler that loads a record calls `policy::evaluate`, honours its obligations and audits (`audit::append`).
- No migration may add a delete path; `audit_events` has UPDATE/DELETE/TRUNCATE-refusing triggers.
- The binary needs the explicit `[[bin]]` entry in the service `Cargo.toml`. `axum-test` must match `axa`'s copy.
- SvelteKit 3: declare env vars in `src/env.ts` with `defineEnvVars`, read from `$app/env/private`; use `style:` directives,
  never inline `style=""` (CSP). TypeScript 7 broke `svelte-kit sync` before SvelteKit 3.5.
- Checked arithmetic is a rule (`spec/rust-checked-arithmetic`, `scripts/check-checked-arithmetic.py`).
- Curl local services on `127.0.0.1`, not `localhost`.

## Gates

`sh scripts/ci-local.sh --fast` runs the database-free gates; `--full` runs all, with a results table
(`spec/local-ci.md`). `sh scripts/install-hooks.sh` once per clone installs `.githooks/pre-commit` and `pre-push`. By hand:

```sh
# matcher and service
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace
# database tests (override busy ports)
TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f electronic-patient-record-service-with-rust/compose.test.yaml up -d --wait
# UI
cd electronic-patient-record-ui-with-svelte && pnpm run lint && pnpm run check && pnpm run check:tests && pnpm exec vitest run && PW_PORT=4183 CI=true pnpm exec playwright test
# docs and generated files, from the root
python3 scripts/check-links.py . && sh scripts/generate-status.sh --check && python3 scripts/generate-llms.py --check && python3 scripts/generate-schema-map.py --check
make test-coverage        # cargo-llvm-cov; floors: matcher 95 percent, service 50 percent of lines
```

Regenerate after the matching edit: `sh scripts/generate-status.sh` (tests added, tasks ticked),
`python3 scripts/generate-llms.py` (documents added or moved), `generate-schema-map.py` (migration adds a table),
`generate-requirements-trace.py` (functional requirement or `governance/requirements-trace.csv`), `generate-measures.py`
(hazard added or `measures.csv` changed). Boot the service for real when you change routes or migrations.

## CI and releasing

- `.github/workflows/ci.yml`: jobs include matcher, api, api-db, fhir-validator, msrv, deny, ui, docs, performance,
  hazard-log, hazard-signoff, container, coverage, codeql, pnpm-audit, secrets, mobile-swift, mobile-kotlin; `ci-ok` aggregates.
- A release is a tag `vX.Y.Z` (`.github/workflows/release.yml`): it verifies the tag equals the API crate's version
  (matcher and UI version independently), pushes an image to GHCR and builds CycloneDX SBOMs. Notes come from
  `CHANGELOG.md` (`scripts/release-notes.sh`). The project is pre-1.0 and may change the API between minor versions.
- Bump `rust-toolchain.toml` and the version comments together; a dependency bump is one commit with its gates.
  Check `gh run list` on the tagged commit before tagging; never move or reuse a tag.

## Governance and managing work

Single maintainer (`GOVERNANCE.md`, `MAINTAINERS.md`): the specification decides; the maintainer rules on silences; AI
does not merge, decide spec questions or weaken tests (`AI_STATEMENT.md`). Pick from `tasks.md`, tick an item only with
what landed and what did not; research goes to `plan.md`; lessons to `spec/lessons/`. Security: `SECURITY.md`; privacy:
`governance/dpia.md`, `personal-data-inventory.csv`. Before saying "done", state which gates you ran, which you did not
(CI, database suite, Playwright, mobile builds) and what the change cannot show. Do not push or tag unless asked.

## Other languages

This skill is also written in 20 other languages, in `locales/<locale>.md` beside this file: `ar-001 bn-001 cy-001 da-001 de-001 es-001 fr-001 hi-001 id-001 it-001 ja-001 ko-001 nl-001 pt-001 pt-pt ru-001 sv-001 sw-001 ur-001 vi-001 zh-001 zh-tw`.
A regional locale reads its language's `-001` file (`es-mx` reads `es-001`), except `pt-pt` and `zh-tw`, which have their own. If the person writes to you in one of them, read that file as well. The translations are **machine-written and not reviewed** by a speaker; this English text wins wherever they differ. Commands, paths, setting names and code stay in English in every language.

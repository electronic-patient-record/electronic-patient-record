# AGENTS.md — Electronic Patient Record

Entry point for AI coding agents at the repository root. Five projects live here; each has its own `AGENTS.md`.

| Project | Directory | Guide |
| --- | --- | --- |
| Service (Axum and `axa`, REST + FHIR API, PostgreSQL) | `electronic-patient-record-service-with-rust` | [AGENTS.md](electronic-patient-record-service-with-rust/AGENTS.md) |
| Matcher (pure Rust library, patient identity) | `electronic-patient-record-matcher-with-rust` | [AGENTS.md](electronic-patient-record-matcher-with-rust/AGENTS.md) |
| Clinician UI (SvelteKit, Svelte 5, backend-for-frontend) | `electronic-patient-record-ui-with-svelte` | [AGENTS.md](electronic-patient-record-ui-with-svelte/AGENTS.md) |
| iOS app (Swift, SwiftUI, Lily Design System for Swift; a scaffold) | `electronic-patient-record-mobile-app-with-swift` | [AGENTS.md](electronic-patient-record-mobile-app-with-swift/AGENTS.md) |
| Android app (Kotlin, Jetpack Compose, Lily Design System for Kotlin; a scaffold) | `electronic-patient-record-mobile-app-with-kotlin` | [AGENTS.md](electronic-patient-record-mobile-app-with-kotlin/AGENTS.md) |

Service 0.10.1, domain 0.10.1, matcher 0.14.0 (built locally by the service and domain). On crates.io: service and domain 0.10.0, matcher 0.14.0; 0.10.1 is not published there yet. Rust 1.101.0 (pinned in `rust-toolchain.toml`; minimum supported 1.99 across the service, domain and matcher, N-2 against stable 1.101), Node 26, pnpm, Podman.
**NOT FOR CLINICAL USE.** This is a pre-release scaffold (milestone M0): built identity and clinical slices run on synthetic data only; see [`spec/14-implementation-status.md`](spec/14-implementation-status.md).

## How work is done here

1. **Spec first.** `spec/` and each project's `spec/index.md` are the source of truth. A behavioural change is one
   commit with a spec edit, a code edit and a test edit ([`agents/spec-driven-development.md`](agents/spec-driven-development.md)).
2. **One item, one commit, one push**, then look at CI. Stage named files, never `git add -A`.
3. **Say plainly what is not built or not tested.** Every change to `CHANGELOG.md` states what was not done or not
   verified. Never weaken a guard or a census test to get green; fix the cause or record why.
4. **Clinical risk.** If a change could alter what a clinician sees, decides or signs, say so and update `governance/clinical-safety/hazard-log.csv` (task AS-1) in the same commit; a `clinical-impact` PR without that change fails CI. Never set a hazard to `accepted` or `closed`: only the Clinical Safety Officer does. When unsure, treat it as clinical.
5. **Run the gates before pushing** (below), and `sh scripts/generate-status.sh` after adding tests or ticking tasks, and
   `python3 scripts/generate-llms.py` after adding or moving a document it lists (`llms.txt`, `llms.json`), or the docs job fails; `python3 scripts/generate-schema-map.py` after a migration adds a table or view (`spec/schema-map.md`); `python3 scripts/generate-data-dictionary.py` after changing `openapi.json` or `src/data_dictionary.tsv`; `python3 scripts/generate-requirements-trace.py` after changing a functional requirement or `governance/requirements-trace.csv`; `python3 scripts/generate-measures.py` after adding a hazard or changing `governance/clinical-safety/measures.csv`.

## Gates

`sh scripts/ci-local.sh --changed` runs `--smoke` (fmt, checked-arithmetic, lint, single-pass clippy/check, unit/smoke tests, fail-fast) on only the changed projects and defers integration, DB, browser and container suites to `--fast`, `--full` or free GitHub Actions CI ([`spec/local-ci.md`](spec/local-ci.md)). By hand:

```bash
# matcher and service
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
# and the documentation, private items included (a broken link or a missing public doc fails)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace
# service database tests need Postgres 19 (ports 5432/6379 are often taken: override them)
#   TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f electronic-patient-record-service-with-rust/compose.test.yaml up -d --wait
#   DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test cargo test --test main audit_immutable:: -- --ignored --test-threads=1
# UI (another project may hold port 4173: use PW_PORT; the port after it is used too, for the theme cookie tests)
cd electronic-patient-record-ui-with-svelte && pnpm run lint && pnpm run check && pnpm run check:tests && pnpm exec vitest run && PW_PORT=4183 CI=true pnpm exec playwright test
# mobile apps (spec/mobile-apps): each app's tests and build; each script fetches the pinned Lily checkout (Xcode for iOS; a JDK and the Android SDK for Android)
sh scripts/gates/mobile-swift-test.sh && sh scripts/gates/mobile-swift-build.sh && sh scripts/gates/mobile-kotlin-test.sh && sh scripts/gates/mobile-kotlin-build.sh
# load and benchmarks (spec/performance-testing.md): a release build on a scratch database; `--profile standard` to measure
sh scripts/load/run-local.sh --profile smoke && (cd electronic-patient-record-matcher-with-rust && cargo bench --bench matcher -- --test)
# docs
python3 scripts/check-links.py . && sh scripts/generate-status.sh --check && python3 scripts/generate-llms.py --check && python3 scripts/generate-schema-map.py --check && python3 scripts/generate-data-dictionary.py --check
```

## Things that are easy to get wrong

- API versioning is the `Accepts-version` request header on the unversioned `/api` path. Never add `/api/v1`, `/api/v2` or any
  version segment to a route ([`spec/09-api-surface.md`](spec/09-api-surface.md)).
- The crate and binary are `electronic-patient-record`; migrations are `.sql` files in the service's `migrations/`, with no down files;
  the directories keep their `-with-rust` / `-with-svelte` names. Run `electronic-patient-record check` to validate `axa`'s settings with no database; the service's own `EPR_*` settings are checked at boot. The service's `src/bin/main.rs` needs the explicit
  `[[bin]]` entry in `Cargo.toml`.
- `localhost` can resolve to IPv6 `::1` where another project is listening. When curling a local service, use
  `127.0.0.1`.
- The matcher's `Patient` is the API identity DTO. Do not add an adapter type; change the matcher and its spec.
- The clinical record is append-only. There is no delete path for clinical data and no migration may add one;
  `audit_events` is protected by database triggers.
- Absent evidence is `null` with a reason, never zero. A missing field blocks an automatic patient link; it never
  counts as agreement.
- SvelteKit 3: environment variables are declared in `src/env.ts` with `defineEnvVars` and read from
  `$app/env/private`, not `$env/dynamic/private`. Computed styles use Svelte's `style:` directive; the CSP forbids
  inline `style=""`.
- `axum-test` follows `axa`: a second copy gives errors that say `TestServer` does not match `TestServer`.
- Run `sh scripts/install-hooks.sh` once per clone: it makes git run `.githooks/pre-commit` (UI lint, `cargo fmt --check`, generated docs, links; only what the staged files need) and `.githooks/pre-push` (`ci-local.sh --smoke` by default via `EPR_PRE_PUSH_MODE`, deduplicated across mirror pushes). Skip either once with `--no-verify`; CI runs everything either way.
- Use Podman (`podman build`, `podman compose`), not Docker, everywhere: instructions, scripts and CI. Container files are named `Containerfile` and `.containerignore`. The one exception is `.dockerignore`, a symlink to `.containerignore`: `podman compose` may hand off to `docker-compose`, which reads only `.dockerignore`, and without it sends `target/` (hundreds of GB) as build context. Edit `.containerignore`; never replace the symlink with a copy.
- The Podman VM's clock drifts (after sleep, say). Keycloak then issues tokens that are already expired by the host's clock, and the API answers
  401 `keycloak: … InvalidSignature` (the verifier keeps only the last key's error, so expiry looks like a bad signature). Compare `date -u +%s`
  with `podman exec <container> date -u +%s`; reset with `podman machine ssh "sudo date -u -s @$(date -u +%s)"`.
- The API image needs a Podman VM with about 16 GB or more: `fhir-r4` and `fhir-r5` each take about 4.5 GB to compile at `opt-level=3`, side by side. With 12 GB the kernel kills `rustc` (`signal: 9, SIGKILL`; `podman machine ssh 'sudo dmesg'` shows `Out of memory`). Raise it with `podman machine stop && podman machine set --memory 32768 && podman machine start`; that stops every running container.
- Translations are machine-written until a speaker reviews them. Never claim a translation is reviewed.

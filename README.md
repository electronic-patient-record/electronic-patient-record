# Electronic Patient Record

Open-source electronic patient record software: a safe, append-only, audited longitudinal patient record,
with FHIR R4 as both data model and API, and explainable patient identity matching.

> **Pre-release scaffold. Not for clinical use. Do not enter real patient data.** Built identity and clinical features are for synthetic data only;
> see [`spec/14-implementation-status.md`](spec/14-implementation-status.md) for exactly what is built,
> [the path to production](governance/production-readiness.md) for what production means and what must be done first,
> and [adoption](spec/adoption/index.md) for what a buyer asks and where each answer is.

Project site: <https://electronic-patient-record.github.io> (source: [electronic-patient-record.github.io](https://github.com/electronic-patient-record/electronic-patient-record.github.io)).

| Subproject | What it is | Run | Test |
|---|---|---|---|
| [`electronic-patient-record-matcher-with-rust`](electronic-patient-record-matcher-with-rust) | Rust library: the `Patient` identity type and the explainable matching engine | `cargo run -- a.json b.json` | `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check` |
| [`electronic-patient-record-service-with-rust`](electronic-patient-record-service-with-rust) | Axum and `axa` service; the API identity DTO is the matcher's `Patient` | `cargo run -- start` (needs Postgres) | `cargo test --lib`; `cargo test --test main audit_immutable:: -- --ignored` (needs Postgres) |
| [`electronic-patient-record-ui-with-svelte`](electronic-patient-record-ui-with-svelte) | SvelteKit 3, Svelte 5 UI with a backend-for-frontend proxy | `pnpm install && pnpm dev` | `pnpm run check`, `pnpm exec vitest run`, `pnpm exec playwright test` |
| [`electronic-patient-record-mobile-app-with-swift`](electronic-patient-record-mobile-app-with-swift) | iOS app: Swift 6, SwiftUI, Lily Design System for Swift; a scaffold | `sh scripts/fetch-lily.sh`, then open `App/ElectronicPatientRecord.xcodeproj` | `swift test`; the iOS Simulator build |
| [`electronic-patient-record-mobile-app-with-kotlin`](electronic-patient-record-mobile-app-with-kotlin) | Android app: Kotlin, Jetpack Compose, Lily Design System for Kotlin; a scaffold | `sh scripts/fetch-lily.sh && ./gradlew :app:installDebug` | `./gradlew :core:test :app:testDebugUnitTest :app:assembleDebug` |

The Rust toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (1.101.0). The UI needs Node 26 and
pnpm; its browser tests stub the backend, so they do not need the service.

## Try it

Two [tutorials](docs/tutorials/index.md), each run as written:

1. [Match two records](docs/tutorials/01-match-two-records/index.md): the patient matcher on example files. Needs Git and Rust.
2. [Run the record on your machine](docs/tutorials/02-run-the-record/index.md): the API, sign-in and the clinician
   interface with 24 made-up patients. Needs Podman, Rust, Node 26 and pnpm.

```sh
sh scripts/try-it.sh up      # then open http://127.0.0.1:4310 and sign in as it says
sh scripts/try-it.sh down    # stop it and delete its data
```

Development only, on `127.0.0.1` only, with made-up people.

## Run the API from a fresh clone

`compose.yaml` runs the API with its database. The API has no cache: the Redis the file also starts is there for
shared UI sessions, and nothing in the file connects to it yet. Login is enforced, so the API needs the public keys of
whatever issues your tokens; without them it refuses to start.

```sh
POSTGRES_PASSWORD=change-me EPR_PASETO_KEYS_URL=https://auth.example.com/.well-known/paseto-keys \
  podman compose up -d --build --wait
curl -fsS http://127.0.0.1:1241/_health/live
```

Keycloak (development) and standalone PostgreSQL/Redis under Podman: [`operations/keycloak/README.md`](operations/keycloak/README.md).

## How the parts fit

A solid line is built and tested; a dashed line is planned, with nothing built. The detail, and what "built" does not
cover, is in [`spec/08-architecture.md`](spec/08-architecture.md). The outbox relay is built and tested as a mechanism:
nothing puts an event in it yet, and no real receiver exists.

```mermaid
flowchart LR
  clinician(["Clinician or patient"])
  sender(["Hospital system sending HL7 v2"])
  others(["Other systems that subscribe"])
  idp["Identity provider: OpenID Connect, run by the deployer"]

  subgraph clients ["Clients"]
    ui["Clinician UI: SvelteKit with a backend for the frontend"]
    apps["iOS and Android apps: scaffolds"]
  end

  subgraph service ["Service: Axum and axa"]
    api["REST API under /api, version in a header"]
    fhir["FHIR R4 facade, and R5 read-only"]
    mllp["HL7 v2 listener over MLLP"]
    policy["Policy: roles, relationships, consent, emergency access"]
    audit["Audit trail: append-only, hash-chained"]
    outbox["Outbox relay: checks policy again before anything leaves"]
  end

  matcher["Matcher: a pure library that says whether two records are one person"]
  db[("PostgreSQL 19")]
  search["Search index"]
  terms["Terminology service"]

  clinician --> ui
  clinician --> apps
  ui -- signs in --> idp
  ui --> api
  apps -. planned .-> api
  sender --> mllp
  api --> policy
  fhir --> policy
  mllp --> policy
  policy --> audit
  api --> matcher
  api --> db
  fhir --> db
  mllp --> db
  audit --> db
  db -. planned: nothing puts an event in the outbox yet .-> outbox
  outbox -. subscriptions and webhooks .-> others
  api -.-> search
  api -.-> terms
```

## Where things live

- [`spec/`](spec/index.md): the living specification (start at `spec/index.md`).
- [`plan.md`](plan.md): the research and decisions (standards, products, evidence, architecture, milestones).
- [`tasks.md`](tasks.md): the backlog of record; records what is built, open and not verified.
- [`agents/`](agents/index.md): guidance for AI agents. Each subproject has an `AGENTS.md`.
- [`LICENSES/`](LICENSES): the licence texts, one `<id>/index.md` each.

## About the project

[Contributing](CONTRIBUTING.md) · [Governance](GOVERNANCE.md) · [Maintainers](MAINTAINERS.md) ·
[Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [News](NEWS.md) · [Request for comments](RFC.md) ·
[AI statement](AI_STATEMENT.md) · [How to cite](CITATION.cff)

## Licence

Any of these, or contact us for custom terms. [`LICENSE.md`](LICENSE.md) explains the choice.

* [MIT](LICENSES/mit/index.md) · [Apache-2.0](LICENSES/apache-2.0/index.md) · [BSD-3-Clause](LICENSES/bsd-3-clause/index.md) ·
  [GPL-2.0-only](LICENSES/gpl-2.0-only/index.md) · [GPL-3.0-only](LICENSES/gpl-3.0-only/index.md) ·
  [OGL-UK-3.0](LICENSES/ogl-uk-3.0/index.md) · [CC-BY-SA-4.0](LICENSES/cc-by-sa-4.0/index.md) ·
  [CECILL-B](LICENSES/cecill-b/index.md)

SPDX expression: `MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0 OR CECILL-B`.

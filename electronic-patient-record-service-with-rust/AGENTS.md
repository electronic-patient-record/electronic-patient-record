# AGENTS.md — Service

Axum 0.8 service on `axa`, on PostgreSQL 19. Read [`spec/index.md`](spec/index.md) first.

- **Status**: pre-release scaffold (milestone M0; **not for clinical use**, synthetic data only). For what is built and what is not, read [`../spec/14-implementation-status.md`](../spec/14-implementation-status.md) and [`spec/index.md`](spec/index.md) rather than a list here. Architectural boundaries: REST API under `/api` (versioned by `Accepts-version`), `/fhir/R4` facade and read-only `/fhir/R5` facade, inbound MLLP TLS HL7 v2 ADT feed, policy engine (`electronic-patient-record-domain/src/policy.rs`, `src/authz.rs`, `src/routes.rs`), hash-chained audit trail (`src/audit.rs`), append-only versioned stores, break-the-glass grants, entry labels, and queued encrypted exports. Care relationships (`src/relationships.rs`) are recorded by an administrator; nothing derives them from encounters.
- **Two token kinds**: `v4.…` goes to the PASETO verifier, anything else to Keycloak (when `EPR_KEYCLOAK_URL` is set). Never route one to the other. The token's `role` attribute (Keycloak: `EPR_KEYCLOAK_ROLE_MAP_FILE=operations/keycloak/role-map.json`) is the only thing authorization reads. See `operations/keycloak/README.md`.
- **Auth is on unless explicitly off.** The defaults in `src/app.rs` (off only in `development`, `test` and `container-dev`) are set only in development/test config.
  The service refuses to start with login off in `production`, and with login on and no keys or key URL.
- **Append-only.** No migration may add a delete path for clinical data. `audit_events` has triggers refusing
  UPDATE/DELETE/TRUNCATE; keep the DB-gated test green.
- The binary needs the explicit `[[bin]]` entry in `Cargo.toml` (it lives in `src/bin/main.rs`).
- **Domain rules live in `electronic-patient-record-domain/`**, a workspace crate with no database and no web
  (policy, consent, referral, pathways, observations, adjustments, amendments, death, hazard rules and the rest). A
  rule goes there when it is a plain function of its inputs; a store, a route, a controller or anything async stays
  in `src/`. The service re-exports each domain module under its old path (`crate::consent`), so callers do not
  change. The domain crate may not depend on the service, sqlx, axum, axa or tokio.
- Gates: `cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace --lib`, and `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace`; then
  the DB-gated tests (see the repository `AGENTS.md`).
- **Every new endpoint needs a row in `src/routes.rs` `TABLE`** (method, path template, resource, action). A route
  without one is refused with 403 for every caller, and `tests/route_census.rs` fails. Pick the resource and action
  deliberately; do not widen a role in `policy.rs` to make a test pass. A handler that loads a stored record must also
  call `policy::evaluate` with the record's labels and the caller's relationship, honour its `Obligation`s (mask,
  audit, break-the-glass flag), and audit with `audit::append` before it returns data (see `compare_audited`).
- The permission table, label lists and purpose rules in `policy.rs` are an engineer's first draft, not clinical
  governance. Say so in any change to them and update the hazard log (AS-1).
- No panic in production code: `unwrap`, `expect`, `panic!`, indexing and slicing are denied by `[workspace.lints.clippy]` (tests and benches are exempt). Use `get`, `?`, and `crate::json::set` for JSON writes.

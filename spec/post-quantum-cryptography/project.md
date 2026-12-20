# Post-quantum cryptography in this project

[The guidance](index.md) is for any project. This page says what this one does about it. Built 2026-12-04. **No cryptographer, security officer or lawyer has reviewed it**, and it is not a claim that this product is quantum-safe or complies with anything. Task: SE-12.

## Where it stands

| Connection | Hybrid `X25519MLKEM768` | How known |
|---|---|---|
| HL7 feed over TLS (inbound) | Yes, for a sender that offers it at all, wherever it lists it (since 2026-12-18, `rustls` 0.23.49; before, only one that listed it first). A sender that does not offer it, or speaks TLS 1.2, gets a classical one and is served | `tests/mllp_feed.rs` |
| Sign-in key fetches (outbound) | Offered first | PASETO fetch of the real binary: `tests/start_binary.rs`. Counted since 2026-12-18. The Keycloak fetch takes the same default provider; not observed |
| UI server's outbound TLS | Offered by Node's default | `tests/unit/post-quantum-tls.test.ts`, a local server, not each real peer |
| Service to PostgreSQL, over TLS | Offered first, since 2026-12-06 (PQ-11) | In CI since 2026-12-10 (`service-pq-tls-db`, HO-4): a PostgreSQL 19 that accepts only the hybrid, and refuses a classical-only client, is migrated by the service's binary |
| Browser to UI, and anything behind a proxy | The deployment's | Not known |
| Mobile apps | They make no connection yet | Read |

**The database connection carries the whole record.** `sqlx` uses `ring` whenever any crate enables its `ring` TLS feature, whatever provider the process has installed. Since `axa` 0.25 no crate here does, and [`deny.toml`](../../electronic-patient-record-service-with-rust/deny.toml) refuses those features, because the loss would be silent. Checked on 2026-12-06 against a PostgreSQL 19.0 with `ssl_groups = 'X25519MLKEM768'`, TLS 1.3 only and `sslmode=verify-full`: `db migrate` succeeded, and with `sqlx` put back on `ring` it failed with `HandshakeFailure`. CI repeats the first part (the table above), not the second.

## What was done

- **Inventory** (PQ-1): [`governance/crypto-inventory.csv`](../../governance/crypto-inventory.csv). `tests/crypto_inventory.rs` fails when a locked crate in the service's `Cargo.lock` that looks cryptographic is in no row. The matcher's `tests/main/crypto_inventory.rs` and the UI's `tests/unit/crypto-inventory.test.ts` fail if a cryptographic dependency enters their own lockfiles (each reads only its own lockfile to keep CI paths independent). They go by name.
- **Provider** (PQ-3): `aws-lc-rs` in `src/crypto.rs`, installed before anything connects. `ring` stays compiled in, for `authentication-verifier`, `jsonwebtoken` (Keycloak token signatures, through `axum-keycloak-auth`) and `rusty_paseto`, so the guidance's check that fails when `ring` returns cannot cover the whole build; it covers `sqlx`.
- **Seen** (PQ-5): `epr_mllp_tls_hybrid_total` and `epr_mllp_tls_classical_total`, and measure M-18. Since 2026-12-18 also `epr_outbound_tls_hybrid_total` and `epr_outbound_tls_classical_total`, for the connections that take the installed provider (the sign-in key fetches): the HTTP client does not report the group, so the provider counts each key exchange it completes. That is before the certificate is checked, so a connection refused after that is counted.
- **The database connection is not counted, and cannot be from here.** `sqlx` 0.9.1 builds its own provider and returns no session details, and PostgreSQL 19's `pg_stat_ssl` gives the version, cipher and bits but not the group. Absent, not zero: no metric is served for it. `SHOW ssl_groups` on the server says what it accepts, not what a connection got. It needs a change in `sqlx` or PostgreSQL.
- **Preferred, never required.** No peer is refused for being old, and no group list is written in code: the library's default is used.

## For a deploying organisation

- **Proxy:** offer `X25519MLKEM768` to browsers, and check each hop behind it, which is a separate connection. Measure with the `openssl s_client` command in [the guidance](index.md#standards).
- **PostgreSQL 19:** its default `ssl_groups` is `X25519:prime256v1`. With OpenSSL 3.5 or later (the `postgres:19-alpine` image had 3.5.9 on 2026-12-05, and its default `ssl_groups` was still the same as 18's) set `ssl_groups = 'X25519MLKEM768:X25519:prime256v1'`. The service then gets the hybrid when the connection uses TLS (`sslmode=verify-full` in `DB_URL`); so do other clients built to offer it. The development stack's database has no TLS.
- **HL7 senders:** ask each for TLS 1.3 with the hybrid offered, and watch the classical count.
- **Theirs entirely:** certificates, disks, backups and how their keys are wrapped, Keycloak, SSH and VPN, network devices.

## Operational risk

A larger first message can meet old equipment that drops it (H-084). On the HL7 listener only a sender that offers the hybrid is affected. The sign-in key fetch now offers it to every peer: if it fails, the service logs `key set fetch failed` and refuses every token until keys load. **There is no setting that turns the hybrid off**; going back means the previous build.

## Order of work

| Step | What | State |
|---|---|---|
| PQ-1 | Inventory and a test over the lock files | Done for service, matcher and UI lockfiles; mobile scaffolds have no third-party crypto lockfiles scanned |
| PQ-2 | Measure what each connection negotiates | Part: the table above. No deployment was measured |
| PQ-3 | `aws-lc-rs`, hybrid preferred | Done for the feed, the fetches and the database |
| PQ-4 | Database and proxy settings | Advice above; no setting is shipped or tried |
| PQ-5 | Count connections without the hybrid | Done for the feed and, 2026-12-18, the sign-in key fetches; the database connection cannot be counted from here (above) |
| PQ-6 | The audit chain verifies across a change of scheme | Not done here (SE-12's acceptance) |
| PQ-7 | A token of ML-DSA-65 size through the proxy, UI and service | Done 2026-12-12: a 6.4 KB token reaches the verifier (401, as a short one); the service closes the connection on a 1 MiB header (500,000 bytes passed) |
| PQ-8 | Keycloak ML-DSA | Waits for a release and a verifier |
| PQ-9 | A migration plan for a deploying hospital, reviewed | Drafted 2026-12-14: [hospital-migration.md](hospital-migration.md); not reviewed |
| PQ-10 | Commit and release signing | Watch |
| PQ-11 | The database connection offers the hybrid | Done 2026-12-06 with `axa` 0.25 |

## Open questions

| Question | State |
|---|---|
| OQ-PQ1: whose dates apply? | Open |
| OQ-PQ2: may `aws-lc-rs` replace `ring`? | "Not yet" on 2026-11-25; superseded by the maintainer's instruction of 2026-12-04 to implement the guidance. The licence gate passes |
| OQ-PQ3: hybrid required or preferred? | Built as preferred; refusing would be a decision and a setting |
| OQ-PQ4: does PASETO stay? | Stays; waiting loses nothing for short-lived signatures |
| OQ-PQ5: who reviews this? | Open |

## Not done, not verified

- No connection of a running deployment was measured, and no real HL7 sender, identity provider or proxy was tried.
- The `aws-lc-rs` build was tried on macOS arm64 and, as a small program, in the arm64 builder image. CI built the container images on 2026-12-04 (run 47422695655); an image built there was not run against a peer.
- The FIPS 140 build of `aws-lc-rs` is not used.
- Signatures are unchanged: nothing here is post-quantum for signing.

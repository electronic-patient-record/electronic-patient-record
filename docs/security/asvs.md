# OWASP ASVS 5.0: where the project stands, chapter by chapter (QA-9)

**No compliance is claimed, at any level.** This is a first reading by chapter, not a verification of each requirement:
nobody has gone through the requirements one by one, and no outside tester has looked. It says, for each chapter of the
[OWASP Application Security Verification Standard 5.0](https://github.com/OWASP/ASVS/tree/master/5.0/en), what in this
repository bears on it and what is known to be missing. Read 2026-12-12; chapter names from the standard's own files.

## The level

**Proposed: Level 3 as the target before any real use; Level 2 as the next milestone.** The standard leaves the choice
to the organization, by the sensitivity of the application, and gives as its example that a bank "may have difficulty
justifying anything less than Level 3" for online banking. A health record is at least as sensitive, and a leak cannot
be undone the way a password can be changed ([security](index.md)). Level 2 is "most applications should be striving"
for: about 70 percent of the requirements. The level is a proposal for the maintainer and, for a deployment, the
deployer; it is not decided.

## By chapter

"Evidence" names what holds a part of the chapter today; "Missing" what is known not to be there. A chapter with
evidence is not met: only a requirement-by-requirement reading could say that.

| Chapter | Evidence in the repository | Missing or not assessed |
|---|---|---|
| V1 Encoding and Sanitization | SQL through `sqlx` with bound parameters; built SQL only behind `AssertSqlSafe` (134 calls in 32 files), reviewed 2026-12-12 with nothing from a request reaching a query's text, and pinned by a census test ([built SQL](built-sql.md)); Svelte escapes output by default and the CSP forbids inline script and style; HL7 values never reach a log (`tests/mllp_feed.rs`) | Output encoding of the CSV exports not assessed |
| V2 Validation and Business Logic | Domain rules refuse a record with every reason and a code (`error_codes`); arrays over 1,000 refused before a handler; idempotency keys stop a double write; the seeded hostile-input sweep (`tests/chaos_api.rs`) | Business-logic abuse (sequence, timing) not assessed; limits per field not listed in one place |
| V3 Web Frontend Security | Strict Content Security Policy and security headers (`tests/unit/security-headers.test.ts`, the UI's smoke test); `nosniff` and no shared caching on photos; the UI proxy refuses paths outside `/api` | Subresource integrity, and a check of every response's headers rather than a sample |
| V4 API and Web Service | Every route in the OpenAPI document with its policy (`openapi_census.rs`); a body not JSON is 415, the wrong shape 422, never the framework's text; rate limits per token subject (`rate_limit.rs`) | Rate limits are per process, not shared between replicas; no limit per client address unless lockout is on; FHIR search not assessed |
| V5 File Handling | Photos: at most 512 KiB, type from the file's magic bytes (PNG or JPEG only), served with `nosniff` (`photos_store.rs`) | The clinician interface removes photo metadata (location, camera, comments, thumbnails) from the bytes before upload, keeping the orientation; a photo sent by another client keeps its metadata; export files not assessed |
| V6 Authentication | Login on by default and refused off in `production`; delegated to Keycloak or PASETO v4 tokens; integration tokens shown once, kept as a hash, compared in constant time; lockout by address (`lockout.rs`, off by default: H-049) | **No multi-factor authentication is required or read** (`governance/mfa-plan.md`); password rules are the identity provider's |
| V7 Session Management | UI session id random and opaque in an `httpOnly`, `SameSite=Lax` cookie, `Secure` on HTTPS, with an absolute lifetime; tokens stay on the server | Idle timeout and sign-out of every session not assessed here; the session store is in memory unless Redis is set |
| V8 Authorization | A policy table with a route census (`route_census.rs`); role, care relationship, purpose of use and consent; `404` rather than `403` where a refusal would show a record exists; break-glass with reason, time limit and review; mutation-checked (`docs/maintainability/mutation-testing.md`) | Multi-tenancy not built (SE-5); masking of sensitive records in part (SE-4) |
| V9 Self-contained Tokens | Signature, issuer, audience and expiry checked; a verified `email` where the claim is present (`tests/keycloak_guard.rs`); PASETO v4.public | Token replay and revocation before expiry rely on short lifetimes; not assessed |
| V10 OAuth and OIDC | Authorization code flow with PKCE `S256` (`src/lib/oidc.ts` in the UI); the UI's server holds the tokens and the browser only an opaque session id | The development realm registers the UI as a public client (no client secret; `operations/keycloak/epr-realm.json`), though its server could keep one; not assessed against the chapter; the identity provider's own settings are the deployer's |
| V11 Cryptography | Audit chain with a keyed MAC and retired keys; SHA-256 of 244-bit token secrets; hybrid post-quantum TLS to PostgreSQL proven by a gate (`service-pq-tls-db`) | Keys at rest, rotation procedures and a cryptographic inventory are the deployer's or not written |
| V12 Secure Communication | TLS to the database (above); HL7 MLLP with TLS and client certificates when set (IH-6) | TLS for the API and the UI is the deployer's proxy; MLLP without TLS has no authentication (IH-10) |
| V13 Configuration | Settings checked at boot, and a wrong one stops the service; no secret has a usable default; secrets scanned in CI (gitleaks); `cargo deny` and `pnpm audit`; non-root containers | `/metrics` is public when on; hardening of the container runtime is the deployer's |
| V14 Data Protection | No personal data in logs, errors or metrics (`http_log_privacy.rs`); the patient's own access log; append-only record; the idempotency table is the one copy outside it, kept 24 hours | Encryption at rest is the deployer's; data minimisation not reviewed field by field; retention periods not set (QA-4) |
| V15 Secure Coding and Architecture | `#![forbid(unsafe_code)]` in the service; checked arithmetic (`spec/rust-checked-arithmetic`); lockfiles, a release cooldown, SBOMs and provenance; fuzz targets for the HL7, MLLP and FHIR Patient readers and the matcher (run by hand) | The matcher does not forbid `unsafe`; no threat model per component |
| V16 Security Logging and Error Handling | Every access, allowed or refused, is an audit row, hash-chained; a write whose audit row fails is refused; a 500 says only "internal error"; a scheduled chain check (`scripts/audit-verify-check.sh`) | Alerting is the deployer's; no external witness of the chain head (QA-11) |
| V17 WebRTC | Not applicable: no WebRTC | — |

## Not done

- A requirement-by-requirement reading at any level, with the evidence for each.
- An outside assessment or penetration test.
- A decision on the level.

The rules the project holds itself to are in the [security policy](policy.md); a security-relevant change goes through
the [review checklist](review-checklist.md).

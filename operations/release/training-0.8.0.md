# Version 0.8.0 training notes

**For synthetic records only. Not for clinical use.** Use synthetic patient records and non-production keys.

## Role and workflow changes

| Role | Where | Previous lesson | Updated exercise |
|---|---|---|---|
| Receptionist and clinical administrator | Registration, duplicate check, compare, merge, and FHIR `Patient/$match` | Two records sharing one national number, birth date, and family name were offered as an automatic link even when given names disagreed. | Test a synthetic twin pair sharing one national number, birth date, and family name with distinct given names (e.g. different first names). Confirm the pair goes to a person (`review` / `possible`) and is excluded from `onlyCertainMatches` (CQ-81, AC-4). |
| Operators and deployers | Deployment and secret configuration | Inline environment variables were required for `EPR_CURSOR_KEY`, `EPR_PASETO_KEYS`, `EPR_SESSION_REDIS_URL`, and `EPR_SESSION_ENCRYPTION_KEY`. | Supply secrets via `*_FILE` secret mounts (`EPR_CURSOR_KEY_FILE`, `EPR_PASETO_KEYS_FILE`, `EPR_SESSION_REDIS_URL_FILE`, `EPR_SESSION_ENCRYPTION_KEY_FILE`). Confirm conflicting inline + file settings stop startup without echoing key material. |
| Operators and deployers | Container runtime and scanning | Debian/Node slim runtime images included shells and package managers. | Run the `FROM scratch` AlmaLinux 10 OCI images as `USER 1000:1000` with read-only rootfs, `/tmp` `noexec,nosuid,nodev`, `cap_drop: ALL`, `no-new-privileges`, and resource limits. Verify readiness with `/app/electronic-patient-record health --ready` and UI health with `/usr/local/bin/node`. |
| Clinician, nurse, pharmacist, allied health, patient, proxy, auditor | Patient record and worklists | Unchanged from 0.7.0. | Unchanged from 0.7.0. |

## Looks the same and behaves differently

- The service and domain crates now build against matcher `0.12.0` (previously `0.11.0`). Twins sharing a national number whose given names disagree now require manual human review.
- `axa 0.31.0` adds irreversible migration `20261226000064_axa_outbox_0_6.sql`: outbox `owed` indexing normalizes null tenant names, the 24-hour hold counts elapsed hours across daylight-saving changes, and lease guards check `clock_timestamp()`. Service MSRV is now Rust `1.99` (matcher remains `1.98`).
- The API binary is built with `cargo-auditable 0.7.8` so Trivy scans compiled-in crates directly inside the container image.

## Known defects and limits

- Twins whose given names differ by a single letter (e.g. Kofi, Kofe) can still be offered as an automatic link under one shared number.
- `jsonwebtoken 9.3.1` (`GHSA-h395-gr6q-cpjc`, medium) remains in `Cargo.lock` awaiting upstream `authentication-verifier` and `axum-keycloak-auth` updates.
- Air-gapped container rebuilds with a cached RPM mirror and cross-host OCI bundle transfer have not yet been executed.
- Translations remain machine-written and unreviewed. No clinician or Clinical Safety Officer has validated this exercise.

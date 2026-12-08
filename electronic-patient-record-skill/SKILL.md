---
name: electronic-patient-record
description: How to run and use Electronic Patient Record, an open-source append-only, audited patient record with FHIR R4, explainable patient-identity matching, a Rust API and a SvelteKit clinician UI. Use when someone wants to start the API or UI, try the matcher, call the REST API, or find out what is and is not built. A pre-release scaffold, not for clinical use. Not for changing the code (see skills/electronic-patient-record-maintainer-skill).
---

# Using Electronic Patient Record (short form)

**NOT FOR CLINICAL USE.** Pre-release scaffold (milestone M0). Never enter real patient data; never call it certified, compliant or clinically validated. If this file and a document disagree, the document wins.

This is the short entry for people who use the project. The full user skill, with the API, the failure modes and 20 other languages, is `skills/electronic-patient-record-skill/SKILL.md` (translations in its `locales/`; they are machine-written and not reviewed by a speaker). To change the code, use `skills/electronic-patient-record-maintainer-skill/SKILL.md`.

## Run it

Podman with Compose (not Docker), or Rust 1.100.1 plus PostgreSQL 19; Node 26 and pnpm for the UI.

```sh
POSTGRES_PASSWORD=change-me EPR_PASETO_KEYS_URL=https://auth.example.com/.well-known/paseto-keys \
  podman compose up -d --build --wait
curl -fsS http://127.0.0.1:1241/_health/live

cd electronic-patient-record-ui-with-svelte && pnpm install && pnpm dev

cd electronic-patient-record-matcher-with-rust && cargo run -- a.json b.json
```

Use `127.0.0.1`, not `localhost`. Login is on: the API will not start without the token keys.

## Things the product does on purpose

- The record is append-only: nothing is deleted; a correction is a new version.
- Absent evidence is `null` with a reason, never zero, and it never counts as agreement.
- The matcher refuses rather than guesses: an uncertain match is advice with reasons, not a link.
- The API is unversioned at `/api`; the version is the `Accepts-version` header. There is no `/api/v1`.
- Every call needs `Authorization: Bearer <token>`; what a caller may do comes only from the token's `role`.

## Where to look

`spec/14-implementation-status.md` (what exists), `governance/production-readiness.md` (the road to production), `README.md`, `spec/index.md`, `llms.txt`.

# For a chief information security officer

**This software is not for clinical use.** It is a scaffold, used by no clinic, and no security officer has reviewed it or this page.
Written 2026-12-18 from the files it links. Where this page and a linked file differ, the linked file is right.

## What there is to read

The [vulnerability disclosure policy](../../SECURITY.md), the [security policy](../security/policy.md) the project holds
itself to, its own reading of [OWASP ASVS](../security/asvs.md), and the list of [SQL built from text](../security/built-sql.md).
Each was written by the project about itself.

## What is built

- Access is refused by default, and every route has an entry in one table that a test compares with the routes.
  [Who may read what](../../electronic-patient-record-service-with-rust/who-may-read.md) is made from it.
- A write is refused when its audit row cannot be written. The audit log is append-only and chained by hash.
- Tokens stay on the server side of the screens. Releases carry an SBOM and a provenance attestation.

## What is not

- **No penetration test** and no outside security review.
- A second factor for staff is not enforced or checked: [plan](../../governance/mfa-plan.md).
- Request limits are counted in each process and not shared between copies of the service.
- The HL7 port is off by default, and is encrypted only when you give it a certificate.
- Key rotation has not been tried from end to end, and no alert rule has been tried in a live system.

## Questions to ask

1. Who reads the alerts and the audit log, and how often?
2. Where are the keys, who can read them, and when were they last changed?

The other pages: [index](index.md). What every site must show before real use: [path to production](../../governance/production-readiness.md).

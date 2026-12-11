# NIS2: a supplier's answers for a hospital

A hospital in the European Union is a healthcare provider under Annex I, sector 5 of Directive (EU) 2022/2555, and
its national law must make it manage the risk from its suppliers (Article 21(2)(d) and 21(3)). This page gives the
answers its assessor would ask of this project (task NA-8). A deployer in the Union is expected (OQ-NA1).

**Dated 2026-12-10. A reading by an AI coding assistant, not legal advice; reviewed by no lawyer and no assessor.**
**Not for clinical use.**

**What was read:** the Official Journal text (CELEX 32022L2555) from the Publications Office
(<https://publications.europa.eu/resource/celex/32022L2555>): Article 21, Article 23(1) to (4), Annex I sector 5.
**Not read:** ENISA's procurement guidelines for hospitals, the Commission's implementing regulation for digital
providers, and any Member State's transposition, which is what binds a hospital. The questions below are this
project's reading of Article 21(2) and (3), not a list from an assessor.

## What the directive asks, and of whom

- The duties are the **hospital's** (an essential or important entity), under its Member State's law. Article 21(2)
  lists ten measures; (d) is **supply chain security**, "including security-related aspects concerning the
  relationships between each entity and its direct suppliers or service providers", and (e) is security in
  acquisition, development and maintenance, "including vulnerability handling and disclosure".
- Article 21(3): the hospital takes into account "the vulnerabilities specific to each direct supplier" and "the
  overall quality of products and cybersecurity practices of their suppliers and service providers, including their
  **secure development procedures**".
- Article 23(4): a significant incident is reported in an early warning within **24 hours**, a notification within
  **72 hours**, and a final report within a month. A hospital will want its suppliers to help it meet those.
- **This project is not a supplier in the contractual sense.** It is open-source software with one maintainer and no
  contract with anyone. Whoever installs it for the hospital, or the hospital's own team, is the direct supplier.
  These answers are what that supplier can pass on, and what it cannot.

## The answers

| An assessor asks | Answer | Evidence |
|---|---|---|
| Who is responsible for the software's security? | One maintainer, a natural person. No company, no team, no cover for absence | [`MAINTAINERS.md`](../../MAINTAINERS.md), [`GOVERNANCE.md`](../../GOVERNANCE.md) |
| Is there a security policy? | Yes, with a review date. Nothing checks the date | [`docs/security/policy.md`](../../docs/security/policy.md) |
| How is a vulnerability reported? | Privately, by email or GitHub's private reporting | [`SECURITY.md`](../../SECURITY.md) section 1 |
| How fast is it handled? | Targets, not guarantees: acknowledged in 5 business days, triaged in 15; a fix in 7 days if critical, 30 if high, 90 if medium. Raised to at least high where the harm could be clinical | `SECURITY.md` section 2 |
| Is disclosure coordinated? | Yes: 90 days or the fix, an advisory, a CVE asked for at medium and above. **No advisory has been published yet**, so the process is untried | `SECURITY.md` section 3 |
| How will we hear of a vulnerability? | From a GitHub security advisory and the changelog. **Not offered:** a mailing list, direct notice to deployers, or a list of who runs it | `SECURITY.md` sections 3 and 5 (how to watch releases) |
| Can you tell us within 24 hours of an incident on your side? | **Not offered.** One maintainer, no on-call. An incident in the project (an account, key or dependency compromised, a release that is not what its tag says) is answered by an advisory, with no time promised; the steps are a runbook that has never been followed | `docs/security/policy.md` section 8; [`operations/security/incident-response.md`](../../operations/security/incident-response.md) |
| What is in the software? | CycloneDX SBOMs for the two Rust crates and for the UI's packages, attached to each release and checked against the lock files; from the next release, one for the API image's own layers too (its base system and packages, read from the image by its digest; NA-16, not yet run in a release). **Not offered:** the UI image, which is not released (CQ-22) | [`.github/workflows/release.yml`](../../.github/workflows/release.yml) |
| Can we verify what we run? | Release images are published by digest with build provenance; commits on `main` are signed | `release.yml`; `docs/security/policy.md` section 6 |
| How are dependencies controlled? | `cargo deny` (advisories, licences, sources) and `pnpm audit` in CI; lockfiles committed; a two-day wait before a new release is taken; ignored advisories expire | `docs/security/policy.md` section 5 |
| What is the secure development procedure? | Every change passes formatting, lints as errors, tests, CodeQL, a secret scan and the dependency checks; a specification, a test and a hazard-log entry travel with a clinical change. **One person reviews**, and much of the code is machine-written and says so | [`spec/local-ci.md`](../local-ci.md), [`AI_STATEMENT.md`](../../AI_STATEMENT.md), [`CONTRIBUTING.md`](../../CONTRIBUTING.md) |
| Has it been tested by someone independent? | **No.** No penetration test, no DAST job, no audit, no certification | `docs/security/policy.md` section 11 |
| Which versions get fixes, and for how long? | The latest release and `main`. **No support period is promised**, no backports, no security-only releases | `SECURITY.md` section 5 |
| How are updates delivered? | A new tagged release and image. **Not offered:** an update mechanism or notice inside the software | `release.yml` |
| What cryptography is used? | TLS 1.2 or 1.3 through rustls; a keyed hash chain on the audit trail; tokens verified, never only decoded. Encryption at rest and key storage are the deployment's | `docs/security/policy.md` section 7; [`governance/crypto-inventory.csv`](../../governance/crypto-inventory.csv) |
| Does it support multi-factor authentication (Article 21(2)(j))? | Through the identity provider, which the hospital runs. The software does not enforce a second factor itself | [`governance/mfa-plan.md`](../../governance/mfa-plan.md) |
| Access control and logging (Article 21(2)(i))? | Roles, care relationships, consent and emergency access; every read and write audited in an append-only table | `SECURITY.md` section 7 |
| Backup and recovery (Article 21(2)(c))? | A backup drill script and notes for the database. The hospital's own backups, tested on its own data, are its own | [`operations/backup/README.md`](../../operations/backup/README.md) |
| What must we do ourselves? | A risk assessment and a data protection impact assessment; TLS in front; encryption at rest; an identity provider with a second factor; monitoring; a penetration test before real data; incident response | `docs/security/policy.md` section 10 |
| Is it fit for clinical use today? | **No.** It is a scaffold with no clinical record | [`spec/14-implementation-status.md`](../14-implementation-status.md) |

## What a hospital should conclude

Taken as a supplier, this project fails an assessment on three points that no document can fix: **one person**, **no
support period** and **no notice within a time**. A hospital that wants the software needs a direct supplier, or its
own team, who takes those three on: watches the advisories, carries fixes to the version it runs, and answers within
the hours its own reporting duty allows. The software's part, which is real, is that its components are listed, its
releases can be verified, and its policy says plainly what is not done.

## Not done

- ENISA's guidelines and the national law of any Member State were not read; an assessor's real list will differ.
- No assessor has asked these questions of the project.
- Each answer was taken from the documents named, as they stood on the date above, and not re-tested.

# Adoption: what a buyer asks, and where the answer is

For someone deciding whether a hospital, a clinic, a health board or a government body could adopt this software:
each question such a reader asks, where this repository answers it, and the state of the answer on 2026-12-10.

**Not for clinical use. No certification, approval or compliance is claimed, by this page or any other.** The software
is a scaffold (milestone M0). Software can support an organisation's compliance; only the organisation that deploys it,
with its own people, can meet a duty. Most lines below say "not done", and that is the honest state.

Research behind this page: [plan.md §44](../../plan.md). First version; nobody who buys, assures or regulates such
software has reviewed it (OQ-NA2).

## Start here, by reader

| You are | Read first | Then |
|---|---|---|
| Someone who wants to see it run | [Tutorials](../../docs/tutorials/index.md) | [FAQ](../../docs/faq/index.md) |
| A clinical safety officer | [Hazard log](../../governance/clinical-safety/hazard-log.csv), [risk management plan](../../governance/clinical-safety/risk-management-plan.md) | [Clinical safety](../clinical-safety/index.md), the [safety case template](../../governance/clinical-safety/safety-case-report-template.md) |
| A privacy or information governance lead | [DPIA draft](../../governance/dpia.md), [data flow](../../governance/data-flow.md) | [Record of processing](../../governance/record-of-processing.md), [retention](../../governance/retention-schedule.md), the [personal data inventory](../../governance/personal-data-inventory.csv) |
| A security assessor | [Security policy](../../SECURITY.md), [security as a quality](../../docs/security/index.md) | [Crypto inventory](../../governance/crypto-inventory.csv), [second factor plan](../../governance/mfa-plan.md), [post-quantum cryptography](../post-quantum-cryptography/project.md) |
| An integration lead | [Interoperability](../interoperability/index.md), [API surface](../09-api-surface.md) | `openapi.json` in the service, `/fhir/R4/metadata` on a running service |
| A procurement or programme lead | [The path to production](../../governance/production-readiness.md) | [Implementation status](../14-implementation-status.md), [compliance](../12-compliance.md), [licences](../../LICENSE.md) |
| An operations lead | [The path to production](../../governance/production-readiness.md), "Operations" and "Data" | [Performance testing](../performance-testing.md), [backup](../../operations/backup) |

## The questions

State is one of: **built** (in the code, with tests), **drafted** (a document exists, unreviewed by the person whose
job it is), **planned** (a task exists), **none** (nothing yet). "Built" never means assured: see the path to production.

| Area | A buyer asks | Where | State |
|---|---|---|---|
| Clinical safety | Is there a hazard log, and who reviewed it? | [hazard-log.csv](../../governance/clinical-safety/hazard-log.csv), `reviewers.txt` | drafted: no hazard is accepted or closed, and no reviewer is named |
| Clinical safety | Is there a manufacturer's clinical risk management file (England: DCB0129)? | [risk management plan](../../governance/clinical-safety/risk-management-plan.md), [safety case template](../../governance/clinical-safety/safety-case-report-template.md) | drafted: no Clinical Safety Officer is appointed |
| Clinical safety | Is the software a medical device? | [compliance](../12-compliance.md) | none: the boundary is named, no determination is made |
| Privacy | DPIA, record of processing, retention | [governance](../../governance/dpia.md) | drafted |
| Privacy | Can a patient see who looked at their record, and what was shared outside? | service spec (access log, disclosures) | built, in part |
| Security | Authentication and second factor | [mfa-plan](../../governance/mfa-plan.md), [Keycloak](../../operations/keycloak/README.md) | sign-in built; a second factor is not enforced |
| Security | Authorisation, and emergency access with review | service spec (policy, break-the-glass) | built |
| Security | Audit that cannot be altered | [persistence](../10-persistence.md), service spec (audit chain) | built; no scheduled verification |
| Security | Vulnerability handling and disclosure | [SECURITY.md](../../SECURITY.md) | built for the project; a deployer needs its own |
| Security | Supply chain: SBOM, build provenance, dependency scanning | [local CI](../local-ci.md), the release workflow | built: SBOMs and build provenance attached to the one release made |
| Security | A penetration test | | none |
| Security | Cryptography, and the move to post-quantum | [crypto inventory](../../governance/crypto-inventory.csv) | built in part; see the page |
| Interoperability | FHIR R4 and R5, HL7 v2 | [interoperability](../interoperability/index.md) | built for a few resources; no conformance is claimed |
| Interoperability | Can all of a patient's data be exported? | tasks IO-4, IO-8 | planned |
| Accessibility | WCAG 2.2 AA; a conformance report | NFR-4; task AS-12 | automated checks built; no manual audit, no report |
| Accessibility | EN 301 549 (EU public procurement) | [the clauses that apply, and what tests them](en-301-549.md) | axe on every page, for part of clause 9; no manual audit, no conformance stated |
| EU law | Does it meet the European Health Data Space's requirements for an EHR system? | [the reading](european-health-data-space.md) | no: no exchange-format interface; the access log lacks the origin of data; no manufacturer's documents |
| Language | Reviewed translations | [translation review](../../governance/translation-review.md) | machine-written; none reviewed |
| Operations | Backup and a tested restore | [production readiness](../../governance/production-readiness.md) | a drill script; no schedule, no witness |
| Operations | Monitoring, on-call, a rollback | [production readiness](../../governance/production-readiness.md) | none |
| Operations | Performance under load | [performance testing](../performance-testing.md), [benchmarks](../../BENCHMARKS.md) | a harness and one laptop run; not a capacity claim |
| Function | Is it a whole patient record? | [implementation status](../14-implementation-status.md), [module map](../19-module-map.md) | no: identity, allergies, observations and some governance; no notes, orders, medications or scheduling |
| Licence | May we use, change and sell it? | [LICENSE.md](../../LICENSE.md) | yes, under any of the listed licences |
| Project | Who maintains it, and how are decisions made? | [GOVERNANCE.md](../../GOVERNANCE.md), [MAINTAINERS.md](../../MAINTAINERS.md), [AI statement](../../AI_STATEMENT.md) | written; much of the code and text was written with an AI model under the maintainer's direction, as the statement says |

## By jurisdiction

| Place | What is written here | Not written |
|---|---|---|
| England and Wales | DCB0129 and DCB0160, DTAC, the DSPT, UK GDPR: [compliance](../12-compliance.md); [Wales](../wales/index.md) | answers drafted against the DTAC form of 2026-02-24 (NA-10) |
| United States | HIPAA, ONC criteria, information blocking: [compliance](../12-compliance.md) | any certification work |
| European Union | [The European Health Data Space's requirements for a record system](european-health-data-space.md), from the regulation's text; [where the project stands under the Cyber Resilience Act](cyber-resilience-act.md); [a supplier's answers for a hospital under NIS2](nis2-supplier-answers.md); refusal and disclosure by country ([refusal of disclosure](../patient-refusal-of-disclosure-of-records/index.md)) | EN 301 549 (NA-6). Found missing on 2026-12-10. **A deployer in the EU is expected (decided 2026-12-10), so these are next** |
| Elsewhere | [national assumptions](../../governance/national-assumptions.md) | most of it |

## What a deployer must bring

The software cannot supply these, in any country: a named Clinical Safety Officer and a deployment safety case; a data
protection officer and a signed DPIA; an identity provider with a second factor; TLS, secrets, backups, monitoring and
on-call; partner testing of every interface; clinical configuration reviewed by clinicians; training; and a named
person who accepts the residual risk. [The path to production](../../governance/production-readiness.md) lists them
with the evidence each needs.

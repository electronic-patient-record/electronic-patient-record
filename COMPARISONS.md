# Comparisons

How this project stands beside five open-source systems: OpenEMR, OpenMRS, Medplum, HAPI FHIR and EHRbase. Written
2026-12-18 for someone choosing software.

**If you need software to care for patients now, choose one of the others, not this.** This project is a scaffold. It is
not for clinical use, has been used by no clinic, and lacks most of what a clinic needs on its first day.

## How to read this

- **[read]**: the file or page linked was found in that project's repository on 2026-12-18. That shows the thing exists,
  not how well it works.
- **[scan]**: from this project's [benchmark](spec/benchmark.md) of 2026-10-30, which read repositories and their
  documents through the GitHub API. It was not read again for this page.
- **[unverified]**: nobody here has checked it.
- What is said of this project is from its own files, linked, on the same day.

Nothing was installed or run side by side. A project's own account of its certification is its account, not a finding.

## What each one is

They are not five of the same thing, so "which is best" has no answer across them.

| Project | What it is | Licence, as GitHub identifies it | Stars | Last push |
|---|---|---|---|---|
| **This project** | A scaffold of a patient record: service, matcher and clinician screens | see [LICENSE.md](LICENSE.md) | | |
| [OpenEMR](https://github.com/openemr/openemr) | A whole practice system: record, scheduling, billing, portal [scan] | GPL-3.0 [read] | 5,705 | 2026-12-18 |
| [OpenMRS](https://github.com/openmrs/openmrs-core) | A modular record platform that others build on [scan] | not identified [read] | 2,027 | 2026-12-18 |
| [Medplum](https://github.com/medplum/medplum) | A FHIR platform for building health applications [scan] | Apache-2.0 [read] | 2,876 | 2026-12-18 |
| [HAPI FHIR](https://github.com/hapifhir/hapi-fhir) | A FHIR library and server, with no screens for a clinician [scan] | Apache-2.0 [read] | 2,469 | 2026-12-18 |
| [EHRbase](https://github.com/ehrbase/ehrbase) | An openEHR data repository, with no screens for a clinician [scan] | Apache-2.0 [read] | 394 | 2026-12-18 |

Stars say how many people pressed a button. They say nothing about safety.

## Where this project is behind

| What | This project | The others |
|---|---|---|
| Use in real care | None. [Not for clinical use](README.md) | Not checked project by project here [unverified] |
| Clinical notes and forms | Not built (the DO items of [tasks.md](tasks.md)) | OpenEMR, OpenMRS and EHRbase have them; Medplum in part [scan] |
| Scheduling | Not built (PA-1) | OpenEMR and OpenMRS have it; Medplum in part [scan] |
| Medicines | Not built (the OR and EM items) | OpenEMR, OpenMRS and Medplum each in part [scan] |
| Orders and results | No orders. Results are typed in by a clinician; no laboratory sends them (OR-4) | OpenEMR and OpenMRS have both; Medplum in part [scan] |
| Billing | Out of [scope](spec/02-scope.md) | OpenEMR has it; OpenMRS and Medplum in part [scan] |
| SMART App Launch | Not built (IO-2) | [OpenEMR](https://github.com/openemr/openemr/blob/master/Documentation/api/SMART_ON_FHIR.md) [read]; Medplum, and OpenMRS by a module [scan] |
| FHIR bulk export | Not built (IO-4) | OpenEMR, Medplum and HAPI FHIR [scan] |
| FHIR conformance tests (Inferno) in CI | Not built. An HL7 validator runs instead | [OpenEMR](https://github.com/openemr/openemr/blob/master/.github/workflows/inferno-test.yml) [read] |
| Adding behaviour without a fork | No extension mechanism. Country packs are data and only partly built (OS-10) | [OpenEMR modules](https://github.com/openemr/openemr/tree/master/interface/modules/custom_modules) and the [EHRbase plugin](https://github.com/ehrbase/ehrbase/tree/develop/plugin) directory [read]; OpenMRS modules, Medplum bots, HAPI interceptors [scan] |
| Work done in the background | An outbox and its relay, off by default. Nothing in the service puts an event in it yet, and it can deliver only to a log (OS-3) | [Medplum workers](https://github.com/medplum/medplum/tree/main/packages/server/src/workers) and [HAPI Batch2](https://github.com/hapifhir/hapi-fhir/tree/master/hapi-fhir-storage-batch2) [read] |
| Tracing | None. Counters and request times only (OS-6) | [Medplum](https://github.com/medplum/medplum/tree/main/packages/server/src/otel) [read] |
| Performance | [One laptop run](BENCHMARKS.md), not a capacity claim | EHRbase keeps [load tests](https://github.com/ehrbase/ehrbase/tree/develop/tests/perf) in its repository [read] and runs them in CI [scan] |
| Many organisations on one system | Planned, not built | Medplum by project, HAPI by [partition](https://github.com/hapifhir/hapi-fhir/tree/master/hapi-fhir-docs/src/main/resources/ca/uhn/hapi/fhir/docs/server_jpa_partitioning) ([read] for HAPI, [scan] for Medplum) |
| Translation | 52 locales, all machine-written outside English and [reviewed by no speaker](governance/translation-review.md) | OpenEMR has 34 languages, OpenMRS uses Transifex [scan]; whether theirs are reviewed is [unverified] |
| People | A very small project. See [MAINTAINERS.md](MAINTAINERS.md) | Larger communities [unverified] |

## Where this project does something the others were not seen to do

"Not seen" is what the October scan found. It is not proof that a project lacks it.

| What | Where | The others |
|---|---|---|
| A write is refused when its audit row cannot be written | [`tests/http_audit_refusal.rs`](electronic-patient-record-service-with-rust/tests/http_audit_refusal.rs) | None was seen to refuse. OpenEMR and Medplum do audit reads and writes [scan] |
| The hazard log is in the repository, and a clinical change must update it | [`hazard-log.csv`](governance/clinical-safety/hazard-log.csv) | None seen [scan]. **No Clinical Safety Officer has accepted any hazard here**, so this is a method and not an assurance |
| A match between two records is explained field by field, and a missing field never counts as agreement | [matcher](electronic-patient-record-matcher-with-rust/spec/index.md) | HAPI has [MDM](https://github.com/hapifhir/hapi-fhir/tree/master/hapi-fhir-docs/src/main/resources/ca/uhn/hapi/fhir/docs/server_jpa_mdm) [read] and Medplum has `$match` [scan]. They are used in practice and this one is not [unverified] |
| Each change says what was not done or not verified | [CHANGELOG.md](CHANGELOG.md) | Not looked for [unverified] |

Other things here are good practice and not special. Versions of a record are kept by Medplum, HAPI and EHRbase too [scan], and
access rules held as data, as in [Medplum](https://github.com/medplum/medplum/blob/main/packages/server/src/fhir/accesspolicy.ts) [read],
are more flexible than the table in code here.

## Which to look at

This is an opinion, from reading and not from use.

- **Running a practice:** OpenEMR.
- **A programme or hospital that will adapt a record to itself:** OpenMRS, or a distribution of it.
- **Building a health application:** Medplum.
- **A FHIR server or library in Java:** HAPI FHIR.
- **A repository of openEHR data:** EHRbase.
- **This project:** to read, to criticise, or to work on how a record can be made safe. Not to use.

## Corrections

If something here is wrong about your project, open an issue with a link, and it will be changed. The wider comparison,
with twelve projects and more detail, is the [benchmark](spec/benchmark.md).

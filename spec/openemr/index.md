# OpenEMR: comparison with this project

Public-source research read 2026-12-08 from one page, OpenEMR's wiki [Release Features](https://www.open-emr.org/wiki/index.php/Release_Features)
(revision 37617, last edited 10 July 2026) [RF]. Nothing here was verified by running OpenEMR; no OpenEMR user was asked; the GitHub
releases and `CHANGELOG.md` that the page points to for 8.0.0 and later were **not read**. A release number after a feature is the
release the page says introduced it. Direction only: nothing in this project was built from it. Plan: [plan.md §43](../../plan.md);
tasks OM-1 to OM-16 in [tasks.md](../../tasks.md).

## What it is

- The most-deployed open-source ambulatory EHR, PHP, GPL-3 (already in [plan.md §3.2](../../plan.md) and the
  [benchmark](../benchmark.md), which looked at its repository on 2026-10-30: SMART 2.2, `$export`, Inferno in CI, 30 security advisories).
- Releases on the page run from 4.0.0 to 7.0.4 (changelog dated 2025-12-23). For 8.0.0 the page lists only "ONC Certification" and a changelog
  link dated 2026-02-11; for 8.2.0 and later it points to GitHub releases [RF].
- The page says ONC certification of version 7 was **retired on 2026-02-27** and version 8 is needed for it [RF]. Certification belongs to a
  version, not to a product.

## Features by area, as the page lists them

| Area | What the page lists (release) | This project today |
|---|---|---|
| Demographics and identity | Multiple addresses, USPS address verification (7.0.0); nationality (7.0.2); merge duplicates (4.1.2); death (4.1.0); photo and ID card (4.0.0); implantable devices (6.1.0); employer, industry, occupation, dates (7.0.4) | Identity, matcher, merge (ID-5), photo; **no** implant list (the [bereavement](../bereavement/index.md) page already notes it), **no** occupation, **no** address verification |
| Scheduling and flow | Recurring appointments; Patient Flow Board (4.2.1, 6.0.0, 7.0.3); Recall Board (5.0.1); birthday reminders | [Scheduling](../scheduling/index.md) through a port; it already cites OpenEMR's recall board and status list; **no** clinic flow board (TR-8 is for the emergency department) |
| Summary page | **Dashboard Context Manager** (7.0.4): switch care context (primary care, emergency, outpatient, specialty) so only that context's widgets show | Specialty packs may hold a summary layout ([care settings](../care-settings.md)); nothing says what a layout may never hide |
| Documentation | Layout-based forms (4.2.0); WYSIWYG note templates (4.1.0); eye module (5.0.0); PHQ-9 (7.0.1), GAD-7 (6.1.0); social screening tool (7.0.0); questionnaires (7.0.1); SDOH assessments and **Health Concerns** as an issue type (7.0.4); an Observation form with nested observations and linked QuestionnaireResponse (7.0.4); growth charts (4.0.0); "Track Anything" (4.2.0); e-sign of forms and encounters (4.2.0) | Versioned assessment forms (WL-3); Questionnaire round-trip not built (DO-4); **no** health concerns, **no** social needs, **no** growth charts; flowsheets in [nursing flowsheets](../nursing-flowsheets/index.md) |
| Decision support | Clinical Decision Rules engine (4.1.0); **ONC (b)(11) Decision Support Interventions** (7.0.3) | No rule engine; CDS Hooks client planned (OR-5, OE-6); scores in code (EM-3); **no** statement of each rule's source |
| Medicines and orders | e-prescribing (4.1.0) through US networks (NewCrop, Weno); electronic lab orders and results (4.1.2); FHIR `ServiceRequest` for orders, medication route (7.0.4) | Orders and results first slices (OR-*); inpatient prescribing is the drug chart in [order entry](../order-entry/index.md) (EM-2) |
| Immunisations | CVX coded (4.1.0); export to spreadsheet (7.0.1) | Planned with RC-5 |
| Billing | X12 5010, clearinghouse, eligibility, payments, NPI verification (4.x to 7.0.4) | Out of scope for 1.0 ([scope](../02-scope.md)) |
| Portal and telehealth | Portal (4.1.0, revamped 6.0.0); Direct messaging from the portal; portal-ready encounter forms (7.0.0); **Related Persons** service as the base for delegated portal access (7.0.4); telehealth module (7.0.1) | [Patient portal](../patient-portal/index.md): proxy terms with scopes (PA-5), access log (SE-6); **no** FHIR `RelatedPerson`; proxies, next of kin and "who speaks" (RF-9) are separate shapes |
| Quality reporting | CQM and automated measures (7.0.0); QRDA; eCQM periods 2023–2025 with measure path by year (7.0.4) | [Population health](../population-health/index.md) designs measures; none built |
| Security and audit | MFA with TOTP and U2F, brute-force prevention (5.0.2); Argon2 (6.0.0); OIDC, LDAP (6.0.0); PKCE (7.0.1); login tokens (7.0.1); logging engine with optional ATNA (4.0.0); **print logging** (4.1.2); emergency user access (4.0.0); **recording disclosures** (4.0.0); permissions per channel for fax, SMS, email and voice (7.0.4) | Keycloak OIDC and PASETO; audit chain with triggers; break-glass with review; passkeys planned (SE-10), lockout planned (OS-2); **no** print or export log; **no** record of disclosures to outside bodies |
| Interoperability | REST API (5.0.2); FHIR, SMART, OAuth2, OIDC (6.0.0); Swagger (6.1.0); C-CDA and import (4.1.2 to 7.0.3); Direct; EHI export, ONC (b)(10) (7.0.2); **SMART App Launch 2.2.0, Bulk Data Export 2.0, US Core 8.0 / USCDI v5** (7.0.4); granular scopes for Observation and Condition (7.0.4) | FHIR R4 and R5 read; SMART 2.2 planned (IO-2), US Core and UK Core (IO-3), `$export` (IO-4), EHI export (IO-8) |
| Languages | 34 languages (5.0.1 onward); right-to-left (4.2.2); an in-product translation editor (4.0.0) | 52-locale plan, machine-written and marked unreviewed ([locale](../locale/index.md)) |
| Platform | Docker, Kubernetes, multisite (one install, many sites), module manager | Podman, one deployment per tenant (SE-5 not built) |

## What to take

Ranked in [plan.md §43](../../plan.md); each is a task OM-n.

1. **Say where each decision-support rule comes from (OM-1).** ONC (b)(11) asks a certified product to show "source attributes" for
   each intervention. The idea does not need US law: a score or alert that cannot say who wrote it, on what evidence, for whom, and when it
   was last reviewed, cannot be governed by a Clinical Safety Officer.
2. **A context may reorder the summary; it may never hide safety (OM-2).** OpenEMR's Dashboard Context Manager shows only a context's
   widgets. Here a care-setting pack can hold a layout. A layout that drops allergies, refusals, alerts or the banner is a hazard; a census
   test keeps those out of reach of any layout.
3. **Health concerns apart from problems (OM-3).** USCDI v5 and US Core separate a health concern (what worries the patient or the team)
   from a diagnosis. The [problem list](../problem-list/index.md) has no place for one, so a worry gets coded as a disease or lost.
4. **A record of disclosures outside (OM-4) and of what was printed or downloaded (OM-5).** OpenEMR has had both since 4.x. This record
   logs every read inside, but not what left it. A printout already escapes a hidden label (see
   [protected information](../access-control/protected-information.md)); DR-6 and DR-9 assume a log that does not exist.
5. **One related person (OM-6).** OpenEMR built a Related Persons service before portal delegation. Here a proxy (PA-5), a next of kin,
   an attorney or deputy (RF-9) and a carer are separate shapes of the same person. FHIR `RelatedPerson` is one resource for them.
6. **Children's growth charts (OM-7), implants (OM-8), occupation (OM-9), averaged readings (OM-10), social needs (OM-11).** Each is in
   OpenEMR and in USCDI v5, and each has a UK use: UK-WHO centiles, the medical certificate of cause of death and MRI safety, occupational
   exposure, the home blood-pressure average that NICE uses to diagnose hypertension, social prescribing.
7. **A clinic flow board (OM-12).** OpenEMR's Patient Flow Board is the outpatient twin of the emergency tracking board (TR-8).
8. **Check addresses and professional numbers on entry, and keep the source (OM-13).** OpenEMR checks US addresses and NPIs. The UK
   analogues are the Postcode Address File or AddressBase, the ODS for organisations, and the GMC, NMC and HCPC registers. Never rewrite
   silently: the patient's own words stay.
9. **Conformance evidence per release (OM-14), and named standard versions (OM-15).** OpenEMR's certification ended with a version.
   Inferno and the UK Core validator should leave a report with each release, and the spec should say which SMART, Bulk Data, US Core
   and UK Core versions it targets.
10. **Who may send by which channel (OM-16).** OpenEMR has a permissions manager for fax, SMS, email and voice. A message to a
    patient by SMS is a disclosure with its own risk (a shared phone).

## What not to take

- Billing, claims, clearinghouses, payments, prior authorisation, NPI and USPS checks: US, and out of scope for 1.0.
- US e-prescribing networks (NewCrop, Weno): US only. Medication ordering here is the drug chart in [order entry](../order-entry/index.md); a national prescription service is not researched in this pass.
- A general rule engine in the style of OpenEMR's Clinical Decision Rules: CDS Hooks (OR-5, OE-6) keeps rules outside the record.
- "Track Anything": [nursing flowsheets](../nursing-flowsheets/index.md) and the observation model already cover it.
- Birthday reminders: no clinical use, and a privacy cost.
- An in-product translation editor: translations here are files reviewed in the repository, where a reviewer is named. A screen to
  edit them would hide who changed clinical words.
- Google Sign-In: Keycloak federates identity providers if a deployment wants one.
- Multisite in one install: tenancy is SE-5's design.

## Lessons

- **Features follow regulation.** Most of OpenEMR's 7.0.x list is an ONC criterion or a USCDI version. The UK's drivers differ
  (DCB0129, DSPT, DTAC, the national APIs); this project should keep a list of which features a regulation requires, by place, so that
  one place's rule is not mistaken for good practice everywhere.
- **Certification is per version.** v7's ended on a date. A conformance claim here should name the release it was tested on.
- **A status list with no distinct reasons loses information.** Already learnt from OpenEMR in the [scheduling](../scheduling/index.md)
  page (no-show versus cancellation).
- **Thirty advisories on a legacy stack** (from the benchmark, not from this page): the security work in this repository (census tests,
  triggers, cargo-deny, SBOM) is the cheaper side of that trade.

## Not verified

- Only the wiki page was read. The 8.x features, the 7.0.4 changelog and the linked pages (Dashboard Context Manager, B10, ClaimRev) were not.
- Whether the (b)(11) source attributes are shown to a clinician in OpenEMR, or only kept for certification: not read.
- Whether OpenEMR's disclosure record and print log are complete or used: not read; the page names them only.
- The page does not say whether its audit log detects tampering or is encrypted.
- USCDI v5 and US Core 8.0 content is taken from the page's wording, not from the ONC or HL7 documents.
- The UK analogues named under "What to take" (PAF, AddressBase, ODS, GMC, NMC, HCPC, UK-WHO, NICE NG136, MCCD) were not re-read for this pass.

## Sources

- [RF] OpenEMR Project Wiki, Release Features: https://www.open-emr.org/wiki/index.php/Release_Features (revision 37617, read 2026-12-08)
- OpenEMR releases on GitHub (pointed to by [RF], not read): https://github.com/openemr/openemr/releases
- OpenEMR changelog (pointed to by [RF], not read): https://github.com/openemr/openemr/blob/master/CHANGELOG.md

## 12. Compliance

The software **supports** compliance; it cannot **be** compliant. No certification is claimed.

- **Cookies and browser storage (GDPR reporting)**: anything the clinician UI keeps in the browser is off by default and listed on the privacy page. The theme cookie (`epr-theme`) is off unless a deployment sets `EPR_THEME_COOKIE`, so a deployment's report of the cookies it sets holds only what it chose (UI spec, Theme; CQ-41, built 2026-12-18). The `locale` cookie is still set by opening a page in a language, so "off by default" is not yet true of everything: see CQ-71.
- **Data classification**: all patient data is special-category (GDPR Art. 9) and PHI (HIPAA).
- **UK**: UK GDPR and Data (Use and Access) Act 2025; England's DSPT; DTAC (2026 form); DCB0129 (manufacturer) and DCB0160
  (deployer) with a named Clinical Safety Officer, hazard log and safety case (a review of both standards was open in
  2026: re-check); Records Management Code of Practice 2023; the [MHRA](https://www.gov.uk/government/organisations/medicines-and-healthcare-products-regulatory-agency)
  (Medicines and Healthcare products Regulatory Agency) Software as a Medical Device boundary.
- **US**: HIPAA Security Rule (build to the January 2025 NPRM baseline: encryption, MFA, asset inventory, 72-hour
  restoration, segmentation, scanning cadence; not final); ONC §170.315 (g)(10), (d)(2)/(d)(3), (b)(10), (g)(3); HTI-1
  (USCDI v3 from 1 January 2026); HTI-5 is final (published 2026-10-28, effective 2026-12-28, in part 2027-01-01; what it removes: [plan.md §12](../plan.md#12-primary-source-checks-as-11)); information
  blocking (45 CFR 171); 42 CFR Part 2 via the `SUD` label.
- **Standards**: ISO/IEC 27001:2022, ISO 27799, ISO 14971 and IEC 62304 if any module is a device, SAFER Guides (2025).

- **EU**: the European Health Data Space, Regulation (EU) 2025/327, read for what it asks of an EHR system and set against
  this repository: [the reading](adoption/european-health-data-space.md) (not legal advice; no conformity claimed). The Cyber Resilience Act, Regulation (EU)
  2024/2847: [where the project stands](adoption/cyber-resilience-act.md) (on the repository's facts neither a manufacturer nor a
  steward; not legal advice). NIS2, Directive (EU) 2022/2555, from a
  supplier's side: [the answers a hospital's assessor would ask for](adoption/nis2-supplier-answers.md) (one maintainer, no support
  period and no notice within a time are what a direct supplier must take on). EN 301 549:
  [the clauses that apply beside WCAG, and what tests them](adoption/en-301-549.md); no conformance is stated without the manual audit (AS-12, MP-10). A deployer in the EU is expected (OQ-NA1, decided 2026-12-10), so they are next.

What a buyer asks, with where each answer is and its state: [adoption](adoption/index.md).

Deliverables are the governance pack (task AS-2). Items still needing primary-source confirmation: [`../plan.md`](../plan.md) §12.

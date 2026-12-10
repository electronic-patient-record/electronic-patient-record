# Changelog

## Unreleased

Nothing yet. Changes are recorded, with what was not done or run, in the [repository changelog](../CHANGELOG.md).

## [0.2.0] - 2026-12-10

With `electronic-patient-record-domain` 0.3.0; still `electronic-patient-record-matcher` 0.9.0 (CQ-52). Not for clinical
use. Each item's detail, and what was not done or run, is in the [repository changelog](../CHANGELOG.md).

- **Added:** implants with their MRI safety, as FHIR R4 `Device` and R5 `DeviceAssociation` and `Device`, and read by
  id (OM-8); disclosures outside the organisation, the patient reading those they were told of, the treating team alone
  deciding not to tell, and those due a look listed (OM-4); a recorded print of a patient's page (OM-5); an average of
  readings that names its inputs and rule (OM-10); every task rule's source (OM-1); the standard versions targeted
  (OM-15); a conformance report with each release (OM-14); queued, encrypted, expiring and audited exports (OF-4);
  absolute FHIR `fullUrl` on `EPR_PUBLIC_BASE_URL`.
- **Changed:** audit rows are archived after 12 months unless set otherwise (OQ-OS7); Rust 1.100.1; `rustls` 0.23.48.
- **Fixed:** a need's date to check and a disclosure's day to look again are judged on the site's day (PA-6, OM-4).
- **Package:** `repository`, `homepage` and `documentation` are set, and the README links with full URLs (HO-8).

## [0.1.0] - 2026-12-07 (published)

0.1.0 was first published to crates.io on 2026-12-07, from commit `2da8e01dc`, so the published 0.1.0 holds the changes
made after the scaffold entry below.

### 2026-10-20

Scaffold. See the [repository changelog](../CHANGELOG.md) for what was and was not done.

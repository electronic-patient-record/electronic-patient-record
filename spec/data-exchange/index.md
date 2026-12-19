# Data exchange: getting data in and out

Public-source research read 2026-11-04 plus this repository's own files. A proposal: nothing here is built, and no clinician or data protection officer has reviewed it.

Question: how do we get data in and out, such as import and export? This file covers the machine paths (feeds, files, APIs, migrations) and the patient's right to a copy. People in the middle are covered in [manual steps](../manual-steps/index.md); how we judge and govern what arrives is in [data quality](../data-quality/index.md). It extends [interoperability](../interoperability/index.md) (standards and national packs), [audit](../audit/index.md) and [persistence](../10-persistence.md).

## The paths

**Live feeds (HL7 v2).** HL7 v2 messages are carried over MLLP, a TCP framing [1]. Typical feeds are ADT (admit, discharge, transfer), ORU (results) and SIU (scheduling). The sender expects an acknowledgement (accept, error, reject), and a message refused with no one watching is a silent loss.

**FHIR REST.** Search and read of single resources. Fine for small data; the Bulk Data IG notes that large exports can need hundreds of thousands of requests [2].

**FHIR Bulk Data `$export`.** The Bulk Data Access IG (2.0.0; the project targets 3.0.0, [interoperability](../interoperability/index.md#standard-versions-targeted-om-15)) defines a system-level `[base]/$export`, a patient-level `[base]/Patient/$export`, and a group-level form. They use the FHIR Asynchronous Request Pattern: the client asks, polls a status URL, then downloads files, by default NDJSON (`application/fhir+ndjson`). `_type` filters resource types, and a server declares conformance in `CapabilityStatement.instantiates` [2]. A patient-level export can include the latest or all related `Provenance` resources (a ballot-stage 4.0.0 draft of the IG, so not final) [3]. The IG is cited by US certification criterion 45 CFR 170.315(g)(10) [2]; the Australian Digital Health Agency lists 2.0.0 with "Trial" status [2]. Whether `Patient/$everything` returns Provenance is unclear in the base specification, per an open HL7 feedback ticket [3].

**Documents.** C-CDA documents, and IHE document sharing (XDS.b). IHE's "Sharing of IPS" profile exchanges the HL7 International Patient Summary over document sharing, built on FHIR and not CDA, and maps `Composition` elements to document-entry metadata [4]. I did not retrieve the IPS implementation guide itself, so its version and Provenance rules are unchecked.

**CSV and flat files.** Still the commonest way in for a legacy system and for reporting. No standard; every file needs a data dictionary and a checksum, and the mapping is where errors enter.

**Patient-facing export.** Three legal drivers, each different:
- HIPAA right of access (45 CFR 164.524): action within 30 calendar days with one 30-day extension on written notice; form and format requested, including electronic, if readily producible; cost-based fees; psychotherapy notes and litigation material excluded [5]. Seen through secondary sources only; the regulation text was not opened.
- UK GDPR Article 15 access: one calendar month in hospital trust guidance. Article 20 portability applies only to automated processing on consent (or contract) bases, and health service guidance says public-task processing is outside it [6]. That is a health service summary, not the legal text.
- US information blocking: ONC says that charging fees to export electronic health information to switch systems or to give patients their data does not qualify for the fees exception [7]. The EU European Health Data Space adds a portability right that does not depend on legal basis [8]; that is EU, not UK, law.

## Migration and cut-over

The most rigorous public source I found is a peer-reviewed migration of 10 data categories from over 300,000 patient records: automated checks for missing or extra records plus manual sampling, with the authors calling validation costly but critical for patient safety [9]. Vendor guides add four layers: row-level reconciliation (every source has a target with matching identifiers), field-level checks on critical fields, workflow validation by clinical users, and a rehearsed rollback [10]. They single out allergies and medications as safety-critical, advise a freeze window and parallel legacy access until validated [10]. They are marketing, and a "failure rate" repeated across them has no primary citation I could find; I do not use it.

Principles that follow, and that fit an append-only record:
1. **Import is a write, and is audited like one**, each with the source system, file, run and row.
2. **Import never overwrites.** Imported data becomes new versions with a Provenance naming the import run and the source; it does not edit what is there.
3. **Identity first.** Each imported patient goes through the matcher; a non-certain match goes to a review queue, never to an automatic link (a missing field blocks a link; it never counts as agreement).
4. **Reconcile before go-live.** Counts per resource type, per patient, and field-level agreement on a sample, with the report kept.
5. **Rollback in an append-only store** means marking a run's versions as withdrawn (a status and a Provenance), never deleting them.
6. **Unmapped is kept, not dropped.** Anything with no target stays in a raw-source store with the reason.

## Export safety

- Encrypt exports at rest and in transit; sign or checksum them; give the recipient a manifest.
- Apply consent and security labels to exports as to reads: a masked item says restricted data exists and carries none of it (spec 5.6).
- An export is a disclosure and a read of many patients: audit it as one, with purpose of use and the requesting agent.
- A bulk token should be short-lived and scoped; the status URL and files need the same access check as the request.

## Write-back and reconciliation (WL-5)

Some data lives in two places, and one of them is written first. A vaccination is recorded at the point of care in the
Welsh Immunisation System and belongs in the GP record too. For the 2024/25 flu mop-up, Welsh Government said "timely
write-back of vaccinations recorded in WIS" to GP systems "will not be possible"; health boards sent weekly summaries
and practices keyed the codes in by hand ([Wales](../wales/index.md), [WHC24]). Nothing was lost by design, but
nothing said what had not arrived. For any data held in two places, this project names the following before it is
built. Spec only: immunisations are not built (RC-5).

| What is named | For immunisations, as an example |
|---|---|
| The system of record: the one place a correction is made | The register where it was given (WIS in Wales); this EPR when it records the vaccination itself |
| The direction of flow, per kind of record | Register to GP record and to this EPR; this EPR to the register only for what it recorded |
| What is written back, and what is not | The vaccine, dose, batch, site, date, who gave it and where; never a note the receiver does not hold |
| What counts as arrived | The receiver's acknowledgement that it **filed** the record, not that the message was delivered |
| The report of what failed to arrive | Per receiver and period: sent, filed, refused (with the receiver's reason), and unanswered after a stated time |
| The fallback when write-back is not possible | A list for the receiver to key by hand, recorded as a manual step ([manual steps](../manual-steps/index.md)), and the hand-keyed records counted in the report like any other |

Rules for building it:

1. **One path out.** A write-back is an outbound event through the outbox (`src/outbox.rs`), so the gate, the audit
   and the retry apply. Today the outbox counts a sink that returns success as delivered; it has no notion of the
   receiver's filing, so **an acknowledgement of filing is a new thing to build**, matched to the event by its id.
2. **Sent is not done.** Until the receiver says it filed a record, the record is in the report as unanswered, never
   as arrived. A refusal is shown with the receiver's reason and goes to a person, as feed refusals do now.
3. **A received copy keeps its source.** A vaccination this EPR receives keeps the sending system and that system's
   id, so a repeat is recognised and never filed twice, and a correction at the source is applied as a new version
   that names it.
4. **Unknown is not zero.** A receiver that has not answered is "not known", and the report says so; it never counts
   as nothing missing.
5. **The report is kept.** Each reconciliation run is stored with its period and counts, so a gap found later can be
   traced to the run that should have shown it.

**Not done (WL-5):** immunisations, the acknowledgement of filing, the report and its store, and any write-back sink
are unbuilt; which registers and GP systems accept a write-back, and in what format, was not checked.

## Compared with this project

| Need | This project today | Gap |
| --- | --- | --- |
| HL7 v2 inbound | ADT A01/A04/A08/A28/A31 over MLLP (off by default), AA/AE/AR acknowledgements, review queue for refusals, raw message kept (`feed_refusals`) | ORU and SIU planned only; no outbound v2; MLLP over TLS not claimed |
| FHIR read | R4 Patient and AllergyIntolerance read facade, `metadata`; R5 as derived read | No other resources; no `_history` export; no `$everything` |
| Bulk `$export` | None | Nothing: no async pattern, no NDJSON, no status endpoint |
| Documents (C-CDA, XDS, IPS) | Named in the interoperability plan only | No document store, no IPS builder |
| CSV or flat-file import | None | No mapping tool, no dictionary, no dry-run |
| Legacy migration | None | No import run entity, no reconciliation report, no rollback design |
| Identity on import | Matcher with explainable scores; merge and unmerge audited | No batch mode, no review queue for imports (the feed review queue is for HL7 refusals) |
| Audit of import and export | Audit rule: the audit row is part of the write; reads audited | No row shape for a bulk run |
| Outbox | `axa-outbox` 0.2: insert-only events, payloads and attempts; relay off unless set | Nothing is enqueued yet |
| Patient right of access | Patients can see who accessed their record (planned) | No patient copy export, no timer for the 30-day or one-month deadline |
| Encrypted export | Per-tenant keys planned | No export encryption design |
| National standards as packs | Pack mechanism designed, not built | No pack exists |
| Retention of imported raw data | Retention schedule is draft; feed raw messages kept for ever | Raw import files have no class or period |

## The import run (DX-1)

A design; nothing is built. An import moves records from another system in a batch. It is never just "a file was loaded": it
is a run with an identity, so that any imported entry can be traced to the file, the mapping and the person behind it.

| Field | Holds |
|---|---|
| `run_id` | Made here, and never used again |
| `source_system`, `source_extract_at` | Which system, and when the extract was taken from it, which is not when it was loaded |
| `files` | For each file its name, size and SHA-256. The files are kept apart from the record, for a time the controller sets |
| `mapping` | The name, version and SHA-256 of the mapping, and who approved it |
| `software` | The version of this service |
| `operator`, `approved_by` | The person who started it, and a different person who allowed it |
| `kind` | `dry-run` or `write`. A `write` names the dry run it follows, with the same files and mapping by checksum |
| `started_at`, `ended_at` | Times here. `ended_at` is `null` while it runs, and after a crash, with why |
| `counts` | For each kind of record, as below |
| `status` | `running`, `completed`, `stopped`, `failed` or `withdrawn`: a chain of versions, never an edit |

**The counts must add up.** For each kind of record, rows read = written + already here + held for a person + refused. A run
whose counts do not add up is `failed`, whatever it wrote. A count that could not be taken is `null` with a reason and never
zero. Each row held or refused is kept with its row number and the reason, so no row is only a number.

**Every imported version points to its run.** A version holds `import_run_id` and the row it came from, beside
`recorded_at`, the time it was written here. When the care happened is the source's own time, or `null` with a reason. It is
never the time of the import (DX-8). In FHIR this is a `Provenance` whose `entity` is the run. A page shows "from" with the
source system and the date of the extract, so nobody takes an imported entry for one made here.

Rules:

1. **Only an empty place is filled.** An import adds records and new versions. It never replaces a version made here after the
   extract was taken: that row is held for a person.
2. **A row is written once.** The source system, the source's own id and its version make the key. A run started again after a
   crash carries on and finds its own rows "already here".
3. **"None" is never made from nothing.** An empty allergy field is "not recorded". "No known allergies" is written only when
   the source says it in so many words (DE-H1).
4. **Patients first, through the matcher.** Only a certain match with complete evidence joins an existing patient; anything
   else is held, and so are that patient's other rows.
5. **Labels come across, or the row is held.** A row the source marks as restricted, with no label that fits here, is not
   written unlabelled.
6. **Undoing is a withdrawal.** A withdrawn run gives each of its versions a new version entered in error, naming the run.
   Versions that people have since added to are listed for a person and left alone.
7. **The run, its counts and its audit rows are written as the writes are**, in one transaction for each batch.

**Who may start one** needs a new kind in the access rules, and whether an import is a clinical write is open (OQ-DE1), as are
who owns the mapping (OQ-DE5) and whether withdrawal satisfies a records manager (OQ-DE6). The dry run and its report are
DX-2. No hazard was added: those for an import are the candidates below, for the Clinical Safety Officer.

## Candidate hazards

For the Clinical Safety Officer, none accepted; none is yet in the hazard log.

- DE-H1. A migration drops, truncates or mis-maps an allergy or medication, so a clinician sees "none" where there was a record. Empty must never become "none".
- DE-H2. An imported patient is auto-linked to the wrong existing patient, mixing two records.
- DE-H3. An imported duplicate creates a second record for one patient, splitting history.
- DE-H4. A feed message is refused and nobody reviews the queue, so an admission or result is missing.
- DE-H5. An export includes data the patient or a proxy should not receive (third-party information, restricted labels), or omits data they are owed.
- DE-H6. Units, codes or timezones are changed in transit, so a value is read at the wrong scale or time.
- DE-H7. A rollback or a re-run duplicates or hides clinical versions.
- DE-H8. An export file is lost or sent to the wrong recipient.

## Ideas

1. An **import run** entity: id, source system, file checksum, mapping version, operator, start and end, counts in/out/refused, status. Every imported version carries its run id in Provenance.
2. A dry-run mode that matches and maps but writes nothing, and produces the reconciliation report.
3. A review queue for import identity decisions, reusing the shape of the feed refusal queue.
4. A reconciliation report as a kept artefact: counts by type, a field-level sample, and every refused or unmapped row.
5. Withdrawal of a run as an append-only status with a Provenance, and a UI that hides withdrawn versions but can show them.
6. `$export` first as system-level and patient-level, async, NDJSON, `_type`, with Provenance included; declare it in `metadata` only when a validator passes (the pack rule).
7. A patient copy export in a human-readable form plus FHIR JSON, with a due-date timer by jurisdiction (a pack setting).
8. Export manifests with SHA-256 checksums, and encryption with a key the recipient holds.
9. A read-only "downtime extract" per ward or clinic, produced on a schedule (links to [manual steps](../manual-steps/index.md)).
10. Raw-source retention class for import files, decided by the controller, defaulting to kept.
11. Country packs name their own import and export profiles (for example UK Core, US Core, AU Core), per the existing pack rules [see interoperability].

## Open questions

- OQ-DE1. Is an import run a clinical write (hazard-log scope) or an administrative one?
- OQ-DE2. Should bulk export require a second approver, as a bulk read of many patients?
- OQ-DE3. How are third-party and restricted items handled in a patient copy?
- OQ-DE4. What is the minimum legacy format a first deployment must accept (CSV, HL7 v2 batch, C-CDA)?
- OQ-DE5. Who owns the mapping tables, and do they need clinical review?
- OQ-DE6. Is rollback by withdrawal acceptable to a records manager when the record is meant to be append-only?

## Not verified

- The Bulk Data IG pages were seen as a search summary of the Argonaut-branch build, which is not an authorised publication; the 2.0.0 normative text, and the 4.0.0 ballot, were not read.
- HIPAA and UK GDPR points come from secondary summaries; the legal text was not opened. Time limits and fees may have changed.
- The IPS implementation guide and the MLLP specification were not retrieved.
- The migration sources are mostly vendor content; only [9] is peer-reviewed style.
- No national standard pack, other than UK Core and US Core as references, was checked.
- Link check 2026-11-04: these cited pages returned 404. They may have moved, but what rests on them is unconfirmed: https://build.fhir.org/ig/HL7/bulk-data/branches/argo24/OperationDefinition-export.html

## Sources

1. FHIR endpoint connection types (HL7v2 over MLLP described), via Sequoia Project: https://sequoiaproject.org/SequoiaProjectHealthcareDirectoryImplementationGuide/output/ValueSet-EndpointConnectionType.html
2. HL7 Bulk Data Access IG (export operation; trial status listings): https://build.fhir.org/ig/HL7/bulk-data/branches/argo24/OperationDefinition-export.html and https://developer.digitalhealth.gov.au/standards/hl7-fhir-implementation-guide-bulk-data-access-implementation-guide-v2-0-0
3. Bulk Data patient export and Provenance handling: https://build.fhir.org/ig/HL7/bulk-data/en/OperationDefinition-patient-export.html ; $everything ticket: https://jira.hl7.org/browse/FHIR-33173
4. IHE Sharing of IPS: https://profiles.ihe.net/ITI/sIPS/volume-1.html
5. HIPAA right of access (secondary): https://canons.sog.unc.edu/?p=3297 ; rule text: https://www.govinfo.gov/content/pkg/CFR-2010-title45-vol1/pdf/CFR-2010-title45-vol1-sec164-524.pdf (2010 edition, not current)
6. England's national health body, information governance, shared care records appendix on rights: https://digital.nhs.uk/data-and-information/information-governance/guidance/information-governance-framework-shared-care-records/appendix-4 (seen via a mirror)
7. ONC information blocking FAQ on fees for export: https://healthit.gov/faq/are-contractual-fees-export-electronic-health-information-ehi-using-technology-not-certified-45/
8. EIPA on EHDS data portability: https://www.eipa.eu/blog/data-portability-in-the-european-health-data-space/
9. Large EHR migration with validation (PMC): https://pmc.ncbi.nlm.nih.gov/articles/PMC11741007
10. EHR migration guides (vendor): https://www.mindbowser.com/ehr-data-migration/ and https://ehrsource.com/articles/ehr-data-migration-checklist/

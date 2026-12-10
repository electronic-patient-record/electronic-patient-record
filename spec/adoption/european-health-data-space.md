# The European Health Data Space: what it asks of a record system

Regulation (EU) 2025/327, read for what it requires of an "EHR system" and set against this repository (task NA-7).
A deployer in the European Union is expected (OQ-NA1, decided 2026-12-10).

**This is a reading by an AI coding assistant, not legal advice, and no lawyer has reviewed it.** No conformity is
claimed. **Not for clinical use.**

**What was read, on 2026-12-10:** the Official Journal text (document `L_202500327`, CELEX 32025R0327) from the
Publications Office (<https://publications.europa.eu/resource/celex/32025R0327>): Article 2 (definitions), Article 14,
Chapter III (Articles 25 to 49), Annex II and Article 105, with recitals 44 and 112. **Not read:** Chapters II, IV and
V in full, Annexes I, III and IV in detail, any implementing or delegated act, and any national law. Whether the
Commission has yet adopted the common specifications of Article 36 was not checked.

## What the regulation says

- **An EHR system** is software (or hardware with software) that lets personal electronic health data in the
  *priority categories* be stored, intermediated, exported, imported, converted, edited or viewed, and that its
  manufacturer intends for healthcare providers giving care or for patients reading their data (Article 2(2)).
- **The priority categories** (Article 14(1)): (a) patient summaries, (b) electronic prescriptions, (c) electronic
  dispensations, (d) medical imaging studies and reports, (e) medical test results, laboratory included, (f) discharge
  reports.
- **Two components are required** (Article 25(1)): a *European interoperability software component*, which provides
  and receives priority-category data in the European electronic health record exchange format, and a *European
  logging software component*. Each is to be independent of the other. The chapter does not apply to general purpose
  software used in healthcare (Article 25(2)).
- **Conformity is declared by the manufacturer**, not certified by a third party, in what was read: technical
  documentation (Article 37, Annex III), an information sheet and instructions for use (Article 38), an EU declaration
  of conformity (Article 39, Annex IV), the CE marking (Article 41), registration in an EU database (Article 49), and
  before all of that a run in a **digital testing environment** whose results go in the technical documentation
  (Article 40). The Commission is to publish that environment's software as open source.
- **The detail is not yet in the regulation.** Common specifications for Annex II, with the exchange format, are to
  be adopted by implementing act by 2027-03-26 (Article 36).
- **Claims are regulated** (Article 28): nothing accompanying or advertising an EHR system may ascribe functions it
  lacks, or fail to tell a professional user of likely limits to its interoperability or security.

### Dates (Article 105)

| Date | What applies |
|---|---|
| 2025-03-26 | In force (the twentieth day after publication on 2025-03-05) |
| 2027-03-26 | General application; the common specifications are due by this date |
| 2029-03-26 | Articles 25 to 27 and 47 to 49 for categories (a) to (c), and for EHR systems intended to process them |
| 2031-03-26 | The same for categories (d) to (f); and Chapter III for systems *put into service* under Article 26(2): made and used inside a health institution, or offered as a service |

### Who is the manufacturer

This is the question a deployer must settle, and this page does not settle it (OQ-NA4).

- The regulation takes "manufacturer" and "placing on the market" from Regulation (EU) 2019/1020. In what was read
  there is **no exemption for free or open-source software** in Chapter III. Recital 112 says the Cyber Resilience Act
  does not cover software offered as a service or developed and used in-house; that is about the other regulation.
- A **health institution that builds and uses** an EHR system, and anyone **offering one as a service** to someone in
  the Union, has "put it into service" (Article 26(2)) and, by recital 44, meets the manufacturer's requirements, from
  2031-03-26.
- An importer, distributor or **user who supplies it under their own name, or modifies it** so that conformity or the
  intended purpose may change, is treated as the manufacturer (Article 34).
- So an organisation in the EU that takes this repository, configures or changes it and runs it for care is likely to
  carry the manufacturer's duties itself. Whether publishing the source makes the project a manufacturer was **not
  established**.
- A manufacturer outside the Union appoints an authorised representative in it (Article 31).

## Annex II against this repository

State on 2026-12-10, from the code and specifications. "Built" means in the code with tests, never assessed against
the regulation: the common specifications that define a pass are not yet read, and may not yet exist.

| Annex II | Requirement, shortened | Here | State |
|---|---|---|---|
| 1.1 | The components achieve their intended performance and do not put patient safety at risk | A hazard log and risk plan exist; no Clinical Safety Officer has reviewed them | drafted |
| 1.2 | Can be supplied and installed, following the manufacturer's instructions, without harm to performance | Compose files and a development walkthrough; no production installation guide | none |
| 1.3 | Interoperability, safety and security uphold the rights of natural persons under Chapter II | The patient's access log, record of disclosures, amendment requests and refusal of disclosure are built in part; Chapter II was not read against them | not assessed |
| 1.4 | Reliable, secure interoperation with other products, medical devices included | FHIR R4 and R5 facades for a few resources; an HL7 v2 ADT feed; no device interface | built in small part |
| 2.1 | An interface giving access to the data in the European exchange format, through the interoperability component | None. FHIR R4 reads exist for `Patient`, `AllergyIntolerance`, `Device` and `AuditEvent`; the format's specifications were not read | none |
| 2.2, 2.3 | Able to receive data in that format | None | none |
| 2.4 | Structured entry fine enough to give the data in that format | Vital signs under LOINC codes with units; allergies coded where a code is given; no problems, medications, results feed or documents | built in small part |
| 2.5 | No feature that prohibits, restricts or burdens authorised access, sharing or use | None known. Access is refused by role, care relationship, consent and label, each a rule a deployer sets | not assessed |
| 2.6 | No feature that burdens authorised export for replacing the system | None known; a whole-record export is planned and not built (IO-4, IO-8) | none |
| 3.1 | Reliable identification and authentication of health professionals | Sign-in enforced (PASETO, or OpenID Connect through Keycloak); a second factor is not enforced; no European electronic identification | built in part |
| 3.2(a) | Each access logged with the healthcare provider | The caller's organisation, where the token carries one; a first guess, not a provider register's identifier | built in part |
| 3.2(b) | ... and the natural person who accessed | The token's subject on every audit row | built |
| 3.2(c) | ... the categories of data accessed | The kind of resource and the record; not the regulation's categories | built in part |
| 3.2(d) | ... the time and date | `recorded_at` on every row, in an append-only, hash-chained table | built |
| 3.2(e) | ... the origin or origins of the data | Not recorded on the access event | none |
| 3.3 | Tools to review and analyse the log, or support for external software | Audit search, export (CSV, NDJSON), chain verification, and the patient's own access log | built |
| 3.4 | Different retention periods and access rights by the origin and category of data | Access rights by kind of record and by security label; audit rows archived after a set number of months; no retention period per category, and nothing by origin | built in small part |

The whole audit trail here is one mechanism inside the service. The regulation asks for a logging *component* that is
independent of the interoperability component; whether one service with two modules meets that is a question for the
common specifications.

## What a manufacturer would have to do, beyond the software

From Article 30 and the articles it points to: keep technical documentation (Annex III) and a declaration of
conformity for ten years; supply an information sheet and instructions for use, free of charge; run the digital
testing environment before placing on the market and keep its results; register in the EU database; name a single
point of contact; keep registers of complaints and of non-conforming systems; take corrective action, recall or
withdraw, and tell the authorities and users; give market surveillance authorities documentation, and source code on
a reasoned request. None of this exists here, and most of it only an organisation can do.

## What follows for this project

1. **Nothing here may say the software is interoperable or secure in a way it is not** (Article 28). The project's
   habit of stating what is not built is the right one; keep it on every page a buyer reads.
2. **Log what Annex II 3.2 names** (NA-12): the provider as an identifier, the categories as the regulation names
   them, and the origin of the data. The origin needs a decision about what "origin" means for a record written here
   and for one received.
3. **Follow the common specifications** (NA-13): when adopted, read them with the exchange format's specifications,
   and decide whether IPS (IO-5) is the first step toward 2.1 to 2.3 for patient summaries, due 2029-03-26.
4. **Draft the documents the software's author is best placed to draft** (NA-14): an information sheet (Article 38)
   and the software's part of the technical documentation (Annex III), for a deployer to complete.
5. **Ask a lawyer who the manufacturer is** (OQ-NA4) before any deployment in the Union is planned.

## Not verified

Everything under "Here" was read from this repository's code and specifications on 2026-12-10 and was not tested
against the regulation by anyone qualified to. Articles were shortened, and a shortened article can mislead: read the
text. Dates come from Article 105 as published; later amendments were not looked for.

# Interoperability

FHIR R4 (4.0.1) with UK Core 2.0.1 and US Core 6.1.0 (newest 9.0.0), IPS; SMART App Launch 2.2.0; CDS Hooks 2.0; Bulk Data 3.0.0; the versions are fixed in [Standard versions targeted](#standard-versions-targeted-om-15); HL7 v2.5.1 inbound (ADT, ORU, SIU); C-CDA only when a US network requires it (HTI-5, final since 2026-10-28, removes some C-CDA requirements). Tasks IO-1 to IO-8, OR-3.

Planned; nothing here is built yet unless stated. **Built (2026-10-21):** `/fhir/R4/Patient`, a read-only `/fhir/R4/AllergyIntolerance?patient=` and `/fhir/R4/metadata` (controller `controllers/fhir.rs`; see the service spec) over `interop::fhir_patient` (FHIR R4 `Patient` <-> the identity record, via the `fhir` crate), `interop::fhir_allergy` (an allergy out as `AllergyIntolerance`; empty is never "none"; one entered in error is sent only to a receiver that asks for those alone, `verification-status=entered-in-error`, and says only that it is withdrawn; a vital sign the same with `status`), `mllp` and `adt_feed` (an MLLP listener for ADT feeds, off by default; see [`operations/hl7`](../../operations/hl7/README.md)) over `interop::hl7_adt` (HL7 v2 ADT A01/A04/A08/A28/A31 to an identity record, with `AA`/`AE`/`AR` acknowledgements, via `er7` and `hl7`) and `interop::terminology` (SNOMED CT identifier check, via `snomed`). See also [the `openehr` crate compared with this project](openehr-comparison.md) and the draft [closed-loop referral state model](closed-loop-referral.md) (CA-3, PA-14, plan.md §24). Proposed hardening of the HL7 v2 feed (acknowledgements, ordering, privacy of the control id, feed health): [HL7 v2 feed hardening](hl7-v2-feed-hardening.md) (IH, plan.md §36, not built). Source: [`../../plan.md`](../../plan.md).

## Standard versions targeted (OM-15)

Each standard below is named with the version this project builds towards. **Claimed** means the service's
`/fhir/R4/metadata` says it conforms: only FHIR R4 itself is, and no guide is, because none is built and validated yet
(IO-2 to IO-4). A target is not a claim: the CapabilityStatement names every target in its `description` as a target
and lists in `implementationGuide` only those claimed. This table, `src/standards.rs` and the CapabilityStatement are
held together by `standards::tests` in the service: a change to one fails the test until the others follow.

| Standard | Package | Version | Claimed | Tasks |
| --- | --- | --- | --- | --- |
| FHIR R4 | hl7.fhir.r4.core | 4.0.1 | yes | IO-1 |
| UK Core | fhir.r4.ukcore.stu2 | 2.0.1 | no | IO-3 |
| US Core | hl7.fhir.us.core | 6.1.0 | no | IO-3 |
| USCDI | - | v3 | no | IO-3 |
| SMART App Launch | hl7.fhir.uv.smart-app-launch | 2.2.0 | no | IO-2 |
| Bulk Data Access | hl7.fhir.uv.bulkdata | 3.0.0 | no | IO-4 |

Why these versions, read 2026-12-08:

- **UK Core 2.0.1** (STU2, 16 July 2024) is the newest release on HL7 UK's version history; the "STU3" entries there are
  development builds (`fhir.r4.ukcore.stu3.currentbuild`), not releases. The Wales package read on 2026-11-09 depends on
  `fhir.r4.ukcore.stu2` 2.0.2, which the history page does not list ([Wales](../wales/index.md)).
- **US Core 6.1.0 and USCDI v3** are what US certification requires from 1 January 2026 (plan §5). The newest published
  US Core is 9.0.0 (USCDI v6); the project tracks it but does not target it until a market needs it.
- **SMART App Launch 2.2.0** (STU 2.2) is the current published version.
- **Bulk Data Access 3.0.0** (STU3, trial use, active as of 2025-12-11) is the current published version. The plan named
  2.0.0 (STU2); the maintainer chose 3.0.0 on 2026-12-08 (OQ-OM5). Whether US certification accepts 3.0.0 was not checked.
- IPS and CDS Hooks are not in the table yet. The current IPS is 2.0.1 (STU 2, 2026-06-19, [HL7 publication list](https://hl7.org/fhir/uv/ips/package-list.json), read 2026-12-18); the version of CDS Hooks was not checked.

Sources: [UK Core version history](https://simplifier.net/guide/ukcoreversionhistory),
[US Core](https://hl7.org/fhir/us/core/), [SMART App Launch](https://hl7.org/fhir/smart-app-launch/),
[Bulk Data Access](https://hl7.org/fhir/uv/bulkdata/en/), all read 2026-12-08.

## National standards

The target is worldwide, so FHIR support means **each country's own standard**, not UK Core and US Core alone, under the
[equity rule](../02-scope.md). The same pack idea covers other protocols: HL7 v2 national variants, CDA and C-CDA, openEHR
and national messaging, and the federations and exchanges a region runs (for example the European Health Data Space,
national and state exchanges, and the US TEFCA). Those too are packs, not special cases.

1. **Base is international.** The stored record is base FHIR (R4 today, R5 as a derived read, see below). A country's rules
   are layered on, never baked into the base model.
2. **A national profile pack per country.** A pack names: the country's core implementation guide and version (for
   example UK Core, US Core, AU Core, the Canadian Core, the German MII or ISiK profiles, the French and Spanish national
   guides, the IPS-based European guides, and others as they exist), its required terminologies and code systems, its
   patient and provider identifier systems (national health number, SSN-style ids, IHI, and so on), its extensions, and its
   capability-statement claims.
3. **Selected by deployment, advertised honestly.** A deployment turns on the packs it needs. `metadata` lists only the
   profiles of enabled packs that pass validation, and claims no other conformance.
4. **A pack is supported only when its validator passes.** The HL7 validator runs with the pack's package loaded, as it does
   for UK Core and US Core today, with a control that must fail. A country with no published FHIR guide gets base FHIR
   and is listed as such.
5. **Terminology is not assumed.** SNOMED CT is licensed per member country, and some countries use other systems (ICD-10
   modifications, local drug codes, LOINC use varies). A pack declares its code systems; the service never invents
   a mapping between them.
6. **No pack changes the clinical rules.** Absent evidence stays `null` with a reason, and the record stays append-only,
   whatever the country.
7. **Review by someone who knows the country.** A pack written from a published guide is machine-assembled until a person
   who works with that country's standard reviews it. Never claim it is reviewed before that.

Status: **planned, nothing built.** The list of countries above is from my knowledge of what exists and has not been
checked against each publisher (task IO-18). Today the service has UK Core and US Core as references only; no pack mechanism
exists.

### Pack mechanism (design, OS-10)

**Proposed 2026-10-30. Not built, and not confirmed by the maintainer** (OQ-OS5, OQ-OS6). It turns the seven rules above into
a mechanism and names where today's country assumptions (`spec/equity-audit.md`) would move. It borrows four working shapes
from other systems and rejects two (sources at the end).

**1. A pack is data, never code.** No pack runs anything. A rule that needs an algorithm (a check digit) names one from a
small closed set that lives in the service and the matcher (`mod11` with weights, `mod10-luhn`, `mod23`, and so on); adding
an algorithm is an ordinary reviewed code change with test vectors. This is the line between a deployer's configuration and
the manufacturer's software, and it keeps a pack reviewable by someone who is not a programmer.

**2. Shape on disk.** One directory per pack, `packs/<id>/`, with a manifest and one file per domain. The rule files are
TOML (typed, comments allowed for the reviewer, one strict parser with unknown keys refused); tables of names are CSV.

| File | Holds | Replaces (equity audit row) |
|---|---|---|
| `pack.toml` | `id`, `version` (semver), `kind` (`country`, `region`, `federation`), `requires` (core range, other packs), `sources` (URL and date read for each rule), `reviewed` (`none`, or reviewer, role and date) | none |
| `identifiers.toml` | per identifier: system URI, length and pattern, allowed separators, check rule (algorithm and parameters), placeholder rule, `weight` = `decides` or `supports`, and test vectors (valid, invalid, placeholder) | row 1: the national health number rule in `matcher/src/national_number.rs` and `engine.rs` |
| `names.toml`, `names/*.csv` | name parts that exist, comparison rule per locale, nickname and phonetic tables; absence is "no claim" | rows 2 and 3 |
| `phone.toml` | calling code and the trunk-prefix rule (not always `0`; Italy keeps it) | row 4: the constant 44 |
| `address.toml` | which address parts exist and which carry evidence (a country with no postcode names none) | row 5 |
| `units.toml` | display unit per quantity, with the stored UCUM unit always shown | row 9 |
| `terminology.toml` | code systems the country uses, and which are not licensed here | rows 6 and 12 |
| `fhir.toml` | core guide name, package id, version, profiles and extensions it adds | row 6; IO-18 |
| `locales/`, `regulatory.md` | locale data (script direction, calendar, plural rules); the regimes the pack maps, never a claim of compliance | rows 10 and 11 |

Row 13 (sex and gender) is not a pack: it is a data-model question and stays with the maintainer.

**3. Typed schema and validators.** Each file has a Rust struct that refuses unknown keys. Loading then runs four checks, and
any failure stops startup: (a) the schema; (b) semantic rules (a named algorithm exists, a pattern compiles, a system URI is
absolute, a calling code is a number); (c) **the pack's own test vectors pass** through the real code, and its invalid and
placeholder vectors are refused; (d) for a FHIR pack, the HL7 validator accepts the pack's example resources with its
package loaded and **a control must fail** (rule 4 above). A pack with no vectors does not load.

**4. One `enabled` list per deployment.** The deployment, not the pack, switches packs on: `packs.enabled = ["uk-core",
"us-core"]` in the service configuration, overridable by an environment variable. A pack that is installed and not listed
does nothing. `metadata` advertises only enabled packs that passed (c) and (d); a deployment with none gets base FHIR.

**5. Load order and merge.**
1. Core defaults, which are neutral: no identifier decides, no phone default, every name part optional.
2. Enabled packs in the order listed, each validated alone first.
3. The deployer's override directory (`packs-override/`, mounted read-only). It may set a value a pack left open or choose
   in a conflict (below). It may not add an algorithm or run code.
4. Environment variables, for secrets and per-host values only.

The result is one **effective rule set**, loaded once at start (never edited at runtime, unlike a concept dictionary), whose
SHA-256 is logged at startup and written on every patient version, link decision and audit row it influenced, so a record
always says which rules applied.

**6. Conflicts (equity rule, item 4).** Two packs may both define a thing without clashing: two identifier systems coexist and
each applies to its own system, so a deployment serving two countries can have two deterministic identifiers. They clash
only when they set **the same key** to different values (the phone calling code; the same identifier system URI; the same
unit for one quantity). A clash stops startup unless the deployer's override names the winner for that key
(`resolve."phone.calling_code" = "au"`). Neither pack wins silently, and the resolution is part of the effective rule set,
so it is in the hash.

**7. What no pack can do.** The validator and a census test refuse a pack that: lets absent evidence count as agreement or
as zero; lets a missing field allow an automatic patient link; lowers a core threshold or minimum-evidence rule; makes an
identifier decide without a check rule, a placeholder rule and vectors; adds any delete or overwrite of clinical data; or
claims review it does not have. Packs add evidence kinds and tighten rules; they cannot loosen a guard.

**8. Where the code changes.** The matcher stays a pure library: it receives the identifier and phone rules as values in its
configuration (a matcher change, spec first, with its own version bump), never reads a file. The service loads packs, builds
the rule set and passes it in. Today's national health number rule becomes the first identifier rule of a `uk` pack with its current vectors,
and the default configuration reproduces today's behaviour exactly, so the existing tests are the regression guard.

**9. Review and honesty.** `reviewed = none` is printed at startup and exposed to the deployer; a pack built from a
published guide stays "machine-assembled" until a person who works with that standard signs it. Changing the enabled packs on
a running deployment changes who is linked to whom, so it is a **clinical** change: a hazard row first (AS-1), and before it
goes live a dry run that replays a labelled corpus (ID-1) under the old and the new rule sets and lists every pair whose
decision changed.

**10. First slice, in order.** (a) The phone calling code from a pack (row 4, smallest, a wrong code can fake a match) with
the service finally setting `default_calling_code`; (b) the national health number as the first identifier rule, behaviour unchanged;
(c) a second identifier rule from a sourced guide (Australia's IHI: 16 digits, prefix `800360`, Luhn) to prove the mechanism
is not shaped like the national health number. Each is its own commit with a hazard row.

**Built (c), 2026-10-31:** a pack may carry `identifiers.toml` (`use_ihi`, plus `[[match]]` and `[[differ]]` vectors of two IHIs each, every number a valid IHI); the vectors run through the real matcher (a shared number must `AutoLink`, two different numbers must `NonMatch`), a file with an unknown key, a missing vector kind or an invalid number stops startup, and any enabled pack that sets `use_ihi = true` turns the matcher's `use_ihi` on (no pack can turn it off); the rule-set hash includes it. Pack `au` turns it on; `uk` does not. Matcher 0.5.0, hazard H-041. **Not built:** (b) as a pack-configurable rule list (the national health number stays in the matcher); the IHI checked against an official test number or the specification; an override directory; the hash on records.

**Built (a), 2026-10-30:** `packs/<id>/pack.toml` and `phone.toml` (calling code, `[[match]]` and `[[differ]]` vectors), `electronic-patient-record-domain/src/packs.rs` (schema that refuses unknown keys, id equals directory, code 1 to 999, vectors run through the real matcher, no vectors no load, a clash needs `EPR_PACK_WINNER_PHONE_CALLING_CODE`, a SHA-256 of the rules logged at start), `EPR_PACKS` (unset means none, and nothing changes), `EPR_PACKS_DIR`, and the service's three matching call sites now take their engine from `packs::engine()`. Packs `uk` (44) and `au` (61) ship, both `reviewed = "none"`. **Not built:** the override directory, the rule-set hash on records (needs a migration), the neutral core (the matcher still defaults to 44, so an empty list is today's UK behaviour, not neutral), any other pack key, a dry run over a labelled corpus (ID-1), the HL7 validator step, steps (b) and (c). H-040.

**Borrowed.** OpenMRS Initializer loads metadata domains (concepts, roles, privileges, global properties, forms, MDM rules)
idempotently from a config folder ([readme](https://github.com/mekomsolutions/openmrs-module-initializer/tree/master/readme));
OpenMRS 3 declares a typed schema with defaults and validators per module and merges config files, later wins
([configuration system](https://o3-docs.vercel.app/docs/configuration-system)); the HAPI JPA starter puts each optional
feature behind one `*_enabled` key overridable by environment
([application.yaml](https://github.com/hapifhir/hapi-fhir-jpaserver-starter/blob/master/src/main/resources/application.yaml));
Ozone builds a distribution as a child project that overrides only configuration directories, never a fork
([create a distro](https://docs.ozone-his.com/implementers/create-distro/)). **Rejected:** a metadata dictionary editable at
runtime through an admin screen (a change to who links to whom must not be one click, and must be hashed and reviewed), and
Medplum-style bots (packs are data, not code). I read these from their documentation, not their code.

**Not decided here:** the file format and where packs live (OQ-OS5); whether an unreviewed pack may be enabled in
production (OQ-OS6); how a pack carries translations (locale packs follow `spec/locales.md`); whether the ABAC policy becomes
a pack-like data file (OQ-OS2); a signing scheme for packs (none exists, and none is proposed until a deployer asks).

## FHIR R5

R4 (4.0.1) stays the baseline: it is what UK Core and US Core track. R5 (5.0.0) is added as a **second, read-only facade at
`/fhir/R5`**, built from the same stored record, so that a partner that speaks R5 (the patient administration system does,
OQ-PA3) does not need its own edge. Planned here, and **the read side is built (see below).** The `/api` rule against version segments does not
apply: that rule is about the application API, which versions by the `Accepts-version` header, and FHIR already carries its
release in the path (`/fhir/R4`).

**Built 2026-10-29 (IO-16), read side only:** `GET /fhir/R5/metadata`, `Patient` (search and read by id),
`AllergyIntolerance` and `Observation` (search by patient). Each route calls its R4 twin and converts the body, so the gate,
care relationship, purpose, consent and audit row are the R4 ones. The conversion fails the response (500 outcome, no value
named) if it reports any loss or warning; one retyping is mapped by hand (`AllergyIntolerance.reaction.manifestation`, a
`CodeableConcept` in R4, a `CodeableReference` in R5, so the R4 value goes in `concept`) and any other is still a failure.
A search set gets the `self` link R5 requires (bdl-18). Not built: `AuditEvent`, `Consent`, `Provenance`, any write,
and choosing a release by `fhirVersion` at one address: each address answers in its own release or refuses.

**Rules**

1. **R4 is the source; R5 is derived.** The service writes and stores R4-shaped resources only. An R5 response is made by
   converting the R4 resource, never by a second set of converters that could drift from the first.
2. **A conversion that loses something does not pass silently.** The `fhir` crate's `convert::between::<R4, R5>` returns a
   loss report. For a clinical resource (`AllergyIntolerance`, `Observation`) a report that names a dropped or changed field
   makes the response fail (an `OperationOutcome`, 5xx) rather than serve a quieter record. Absent evidence is never "none".
3. **The same access rules.** Every `/fhir/R5` route has a row in the policy table, the same audit row and the same amendment
   notice as its R4 twin; the route census and the audit-failure census cover it.
4. **Say which release.** `/fhir/R5/metadata` states `fhirVersion` 5.0.0. A request that names the release another way (the
   `fhirVersion` parameter on `Accept`) is answered or refused with the release it asked for, never the other one. The same
   holds at `/fhir/R4`, and for a body whose `Content-Type` names another release.
5. **R5 is validated.** The HL7 validator runs on what `/fhir/R5` writes, with `-version 5.0`, as it does for R4.
6. **No R5 writes at first.** Reads only (Patient, AllergyIntolerance, Observation, `metadata`). A write from an R5 sender is
   a separate decision, because a lossy R5 to R4 conversion on the way in would change what the record says.

**What differs, and where it bites.** Checked 2026-12-19 against the "Changes from both R4 and R4B" list on each resource's own
R5 page (task IO-17): [Patient](https://hl7.org/fhir/R5/patient.html), [AllergyIntolerance](https://hl7.org/fhir/R5/allergyintolerance.html),
[Condition](https://hl7.org/fhir/R5/condition.html), [Observation](https://hl7.org/fhir/R5/observation.html), [Flag](https://hl7.org/fhir/R5/flag.html),
[Device](https://hl7.org/fhir/R5/device.html), [AuditEvent](https://hl7.org/fhir/R5/auditevent.html), [Consent](https://hl7.org/fhir/R5/consent.html),
[Provenance](https://hl7.org/fhir/R5/provenance.html) and [Subscription](https://hl7.org/fhir/R5/subscription.html). The rows give what matters here,
not every change.

| Resource | R4 to R5 differences, as the page states them | Risk |
|---|---|---|
| `Patient` | Only `communication.language`: binding changes from preferred (Common Languages) to required (All Languages) | Low: a language code outside All Languages would now be invalid |
| `AllergyIntolerance` | `verificationStatus` gains `presumed`; `type` becomes a `CodeableConcept` with no required binding; `reaction.manifestation` becomes a `CodeableReference`; `recorder` and `asserter` are deleted and replaced by `participant` (with `function` and a mandatory `actor`) | Medium: the amendment notice and the "not recorded" states ride on these fields; the converter's handling of `participant` is tested only where the service writes a recorder |
| `Condition` | `clinicalStatus` becomes mandatory and gains `unknown`; `recorder` and `asserter` are deleted and replaced by `participant`; `evidence` becomes a `CodeableReference` | Medium: R4 forbids `clinicalStatus` on a problem entered in error and R5 requires one, so the R5 view says `unknown` for it (`retype` in `controllers/fhir_r5.rs`, tested) |
| `Flag` | `subject` and `author` may point at more kinds of resource; nothing removed | Low |
| `Observation` | Added `instantiates[x]`, `triggeredBy`, `bodyStructure`, `referenceRange.normalValue`; `referenceRange.text` string to markdown; `value[x]` gains `Attachment` and `Reference(MolecularSequence)`; `derivedFrom` loses `Media` as a target | Low: value, unit and range are not renamed |
| `AuditEvent` | `type`/`subtype` renamed `category`/`code` as `CodeableConcept`; `outcome` a backbone; `purposeOfEvent` renamed `authorization`; `period`, `outcomeDesc`, `agent.name`, `agent.altId`, `entity.type`, `entity.name` and more deleted; `agent.who` mandatory; `source.site` a reference to a `Location`; `patient`, `encounter`, `severity`, `occurred[x]` added | High: fields deleted outright; not served in R5 |
| `Consent` | `status` loses `proposed` and `rejected`; `patient` renamed `subject`; `dateTime` renamed `date` (type narrowed to `date`); `provision.type` moved to `decision`, which modifies the meaning of the rest; `performer` renamed `grantee`; `scope`, `organization`, `policyRule`, `source[x]` deleted | High: a lossy conversion could change who may see a record; not served in R5 |
| `Device` | `patient` deleted (the link is the new `DeviceAssociation`); `deviceName` renamed `name` (`value`, `type`); `udiCarrier` needs `deviceIdentifier` and `issuer` | High: the converter reports a loss, so implants are written as R5 directly (OM-8, decided 2026-12-09), the UDI as printed going in `identifier` until a UDI is parsed; one is read by its id at `/fhir/R5/Device/{id}`, as at `/fhir/R4/Device/{id}` |
| `Provenance` | `reason` renamed `authorization` as a `CodeableReference`; `recorded` becomes optional; `patient`, `encounter`, `basedOn` added; `entity.role` code `derivation` removed | Medium: not served in R5 |
| `Subscription` | Reshaped: `criteria`, `channel` and `error` are deleted; `topic` (a `SubscriptionTopic`) and `channelType` are mandatory; `filterBy`, `endpoint`, `content`, `heartbeatPeriod` and more added. R5 says topic-based subscription [is in the core from R5](https://hl7.org/fhir/R5/subscriptions.html); the [backport guide](https://hl7.org/fhir/uv/subscriptions-backport/), 1.1.0, gives a subset to R4 and R4B | High for IO-6: an R4 subscription is a query and an R5 one names a topic, so one cannot be turned into the other field by field. Not served |

**`fullUrl` (2026-12-09).** Base FHIR requires each search set entry's `fullUrl` to be absolute. The service cannot know the address its clients reach it at, so the operator sets `EPR_PUBLIC_BASE_URL` and every search set, R4 and R5, writes `fullUrl` on it; unset, it stays relative to the server, which base FHIR refuses, and start-up warns.

**`fhirVersion`.** The HTTP page defines it as a MIME parameter (`Accept: application/fhir+json; fhirVersion=5.0`) naming
major and minor version, valid on `Accept`, `Content-Type` or both, and an `Accept` that disagrees with `Content-Type` is an
error unless the call is a conversion operation. It states **no status code for an unsupported version** (406 and 415 are
described for unsupported formats only). The service's answers are therefore our choice, not a rule: 415 when
`Content-Type` names only other releases, 406 when `Accept` does, at `/fhir/R4` (since 2026-12-19) and `/fhir/R5`. An `Accept` that
lists this release among others is answered. The `_format` parameter is not read for a release.

**Profiles.** UK Core and US Core are R4 guides; I found no R5 release of either: UK Core's published releases (STU2 line) and US Core 9.0.0 ("based on FHIR 4.0.1") are R4. So `/fhir/R5` is **base R5 only**, with no
claim of UK Core or US Core conformance, and says so in its capability statement.

**Conformance evidence per release (OM-14).** A release carries `conformance-report.md`: the HL7 validator's result on
what the service writes (R4 base, the BALP audit events, and R5 base), each check with its resource count and the
validator's own output. The `conformance` job in `release.yml` runs `scripts/gates/fhir-validator.sh` with
`FHIR_VALIDATOR_REPORT_DIR` set; `tests/fhir_validator.rs` keeps only the checks that must pass, and
`scripts/conformance-report.sh` fails on a failed or missing check, so no release is created without the report. The
notes say it is attached (`scripts/release-conformance-note.sh`), or that none is. The report names what is not run:
Inferno and the UK Core validator.

**Clinical risk.** Serving a second shape of the same record can change what a clinician or a partner's system sees. Treat
the change that builds it as `clinical-impact` and add a hazard row first (AS-1). Tasks IO-16 and IO-17.

## FHIR R6 watch (IO-15)

**Read 2026-12-13 from HL7's directory of published versions** (hl7.org/fhir/directory.html): the current published
release is 5.0.0. R6 is in ballot: `6.0.0-ballot5`, the second full ballot, and `6.0.0-snapshot1` ("FHIR R6 Stable
(Sept 2026)"), both dated 2026-07-17 and both of status draft. The ballot5 introduction says the whole specification is
balloted as normative and "There is certain to be another ballot after this". Secondary sources disagree on a final
date (late 2026 to early 2028); none is relied on here.

**What keeps the record ready for it:** storage is version-neutral. The tables hold this project's own JSON (the
matcher's `Patient`, the domain crate's records), never a FHIR resource, and FHIR exists only at the edge: `/fhir/R4`
renders from the stored records, and `/fhir/R5` converts the R4 answer (IO-16). R6 would be one more rendering, with
no data migration. Held by `fhir_census::storage_holds_no_fhir_resource_and_the_domain_depends_on_no_fhir_crate`: no
migration mentions `resourceType`, and the domain crate depends on no FHIR crate.

**Revisit** when HL7 publishes 6.0.0 as a release (not a ballot or snapshot), or when a regulator this project targets
names R6. Until then no `/fhir/R6` route is planned. Not done: no R6 package has been read for changes to the
resources served (Patient, AllergyIntolerance, Observation, Flag, Device, AuditEvent).


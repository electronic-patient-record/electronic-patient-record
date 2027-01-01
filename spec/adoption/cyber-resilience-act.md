# The Cyber Resilience Act: where this project stands

Regulation (EU) 2024/2847, read for whether it reaches this project and what it asks of someone who sells or hosts the
software (task NA-9). A deployer in the European Union is expected (OQ-NA1, decided 2026-12-10).

**Dated 2026-12-10. A reading by an AI coding assistant, not legal advice; not reviewed by a lawyer.** No conformity
is claimed.

**What was read:** the Official Journal text (CELEX 32024R2847) from the Publications Office
(<https://publications.europa.eu/resource/celex/32024R2847>): Article 2 (scope), the definitions of manufacturer,
open-source software steward, free and open-source software, and placing and making available on the market in
Article 3, Article 24, Article 25, Article 64(10), Article 71, and recitals 15 to 20. Later the same day, Annex I and Article 13(1) to (13). **Not read:** Article 14 (reporting) in detail, the conformity assessment chapters, the Commission's guidance and questions and answers, and any national law.

## What the regulation says

- **Scope** (Article 2(1)): products with digital elements *made available on the market*, which means supplied for
  distribution or use on the Union market **in the course of a commercial activity**, for payment or free of charge
  (Article 3(22)).
- **Medical devices are out** (Article 2(2)): the regulation does not apply to products to which Regulation (EU)
  2017/745 or 2017/746 applies. So if a deployment of this software is a medical device, this regulation does not
  apply to it and the device rules do. No determination has been made here
  ([compliance](../12-compliance.md)).
- **Free and open-source software that is not monetised is not a commercial activity** (recital 18). Regular
  releases alone do not make it one, nor does financial support from manufacturers. Recital 15 lists what can:
  a price for the product, a price for technical support beyond recovering actual costs, an intention to monetise
  (for example through a platform that sells other services), requiring personal data for reasons other than
  security, compatibility or interoperability, or accepting donations above the costs of development.
- **Publishing on a repository or a package registry is not, in itself, making available on the market**
  (recital 20).
- **A manufacturer** develops products with digital elements, or has them developed, and markets them under its name,
  "whether for payment, monetisation or free of charge" (Article 3(13)).
- **An open-source software steward** is a **legal person**, other than a manufacturer, whose purpose is to support,
  on a sustained basis, free and open-source products *intended for commercial activities* (Article 3(14)). Its
  duties (Article 24) are a documented cybersecurity policy that covers handling and sharing vulnerabilities,
  cooperation with market surveillance authorities, and reporting under Article 14 as far as it is involved in
  development. Administrative fines do not apply to stewards (Article 64(10)(b)), and a steward may not affix the CE
  marking (recital 19).
- **Dates** (Article 71): in force twenty days after publication; **applies from 2027-12-11**, except Article 14
  (reporting) from 2026-09-11 and Chapter IV (notification of conformity assessment bodies) from 2026-06-11.
  A steward's reporting duty is in Article 24(3), which is not among the exceptions, so on the text it applies from
  2027-12-11. Secondary sources say the Commission reads it the same way; that was not checked.

## Where the project stands, on what the repository shows

| Question | Reading | Why |
|---|---|---|
| Is the project a manufacturer? | **Not on the facts in this repository**, and this is the line most likely to change | The software is published under open-source licences, by one maintainer who is a natural person, with nothing sold here. But [`LICENSE.md`](../../LICENSE.md) offers custom terms on request: selling those, or paid support beyond cost, could make the supply commercial (recital 15). See OQ-NA6 |
| Is the project an open-source software steward? | **No, as it is organised today** | A steward is a legal person; the project has no legal entity ([maintainers](../../MAINTAINERS.md)). A foundation or company formed to sustain it could become one |
| Does publishing to GitHub and crates.io place it on the market? | Not in itself | Recital 20 |
| Is anything owed today? | Nothing was found that is | The general date is 2027-12-11, and the reporting date reaches manufacturers |

## Who it does reach

- **A company that sells this software, a product built on it, or paid support beyond cost** is a manufacturer of its
  product, with the essential requirements of Annex I, a conformity assessment, the CE marking, and reporting of
  actively exploited vulnerabilities and severe incidents (Article 14, from 2026-09-11). It must exercise due
  diligence over the open-source components it integrates (Article 13(5), by reference from Article 25), which
  includes this project.
- **A public body that changes the software for its own use only** is not making it available on the market
  (recital 16).
- **A deployment that is a medical device** is outside this regulation (Article 2(2)) and inside the device rules.
- **Software offered as a service** was not settled in what was read.

## What the project offers someone who must comply

Not because the regulation requires it of the project, but because a downstream manufacturer will ask:

| A manufacturer needs | Here |
|---|---|
| A way to report a vulnerability, and a policy for handling it | [`SECURITY.md`](../../SECURITY.md); private reporting is on at GitHub |
| A list of components | CycloneDX SBOMs attached to each release |
| To know how long fixes are made | `SECURITY.md`, "Supported versions": the latest release and `main` only. **No support period is promised** |
| Provenance of what was built | Build provenance on the container image of each release |
| A documented cybersecurity policy of the kind Article 24 asks of a steward | [`docs/security/policy.md`](../../docs/security/policy.md); not written against Article 24 |
| Notice of an exploited vulnerability in time for a 24-hour report | **Not offered**: one maintainer, no on-call, no advisory list beyond GitHub's |

## Annex I and Article 13, for a manufacturer who builds on this software (NA-15)

Read on 2026-12-10 from the same text: Annex I (both parts) and Article 13(1) to (13). The duties are the
manufacturer's, for the manufacturer's product. This table says what this software brings to each, from the
repository on that date, and what stays theirs. "Brings" is not "meets": nobody has assessed it.

**Article 13 first.** The manufacturer makes and keeps a **cybersecurity risk assessment** of its product (13(2) to
(4)); nothing here is one, though the [threat notes and the security policy](../../docs/security/policy.md) and the
[hazard log](../../governance/clinical-safety/hazard-log.csv) are inputs. It exercises **due diligence over
components**, open-source ones included (13(5)), and **reports a vulnerability it finds in a component to whoever
maintains it**, sharing its fix (13(6)): for this project that is [`SECURITY.md`](../../SECURITY.md). It sets a
**support period of at least five years**, or the product's expected life if shorter (13(8)), and keeps each security
update available for ten years or the support period (13(9)). **This project promises no support period**: only the
latest release and `main` get fixes. A manufacturer who needs five years must provide them itself.

| Annex I | Requirement, shortened | What this software brings | The manufacturer's own |
|---|---|---|---|
| I(1) | An appropriate level of cybersecurity, based on the risks | The design choices listed in `SECURITY.md` section 7 | The risk assessment that says what is appropriate |
| I(2)(a) | No known exploitable vulnerabilities when placed on the market | `cargo deny` and `pnpm audit` in CI, with advisory ignores that expire; CodeQL; a secret scan | The state of its own build on the day; its own additions |
| I(2)(b) | Secure by default; can be reset to the original state | Sign-in is on by default and the service will not start in `production` with it off; the HL7 listener is off unless configured | Its configuration, keys and identity provider; a "reset" is a new deployment |
| I(2)(c) | Vulnerabilities can be fixed by security updates, automatic where applicable, with notice to users | Tagged releases and container images published by digest | Any update mechanism, automatic or not, and telling its users: **none is built** |
| I(2)(d) | Protection from unauthorised access; report possible unauthorised access | Token verification, roles, care relationships, consent, emergency access with review; refused requests are in the audit trail | Multi-factor authentication (the identity provider's), monitoring of the audit trail |
| I(2)(e) | Confidentiality of data stored and in transit | A TLS option on the HL7 listener and to the database | TLS in front of the service and the UI; encryption at rest: **not built here** |
| I(2)(f) | Integrity of data, commands, programs and configuration; report corruption | Append-only clinical tables; an audit table that refuses change, hash-chained and keyed when a key is set, with a verification route; build provenance on release images | Running the verification; protecting the key and the configuration |
| I(2)(g) | Data minimisation | Purpose of use is declared and recorded; the audit detail holds no clinical content by rule | What it chooses to collect and keep |
| I(2)(h) | Availability of essential functions, also after an incident; resilience to denial of service | A per-subject request limit inside one process; a backup drill script; load tests | Limits shared between replicas, redundancy, restore tested on its own data: **not built here** |
| I(2)(i) | Minimise harm to the availability of other services | An outbox with bounded retries for what it sends | Its integrations |
| I(2)(j) | Limit attack surfaces, external interfaces included | Unauthenticated: the three health probes, `/_dependencies` (labels and states) and `/metrics` (404 unless turned on); the UI's proxy refuses any path outside `/api`; a strict Content Security Policy | Network exposure, the metrics path, what it adds |
| I(2)(k) | Reduce the impact of an incident | Memory-safe languages for the service; least privilege by role | Segmentation, its own incident response |
| I(2)(l) | Record and monitor security-relevant activity, **with an opt-out for the user** | Every read and write is audited; a write whose audit row cannot be written is refused | **There is no opt-out and none is intended:** a health record's audit trail cannot be switched off. The manufacturer must justify that in its documentation (13(4)) |
| I(2)(m) | Users can permanently remove all data and settings | **Not as the regulation words it:** the clinical record is append-only by design and has no delete path. Removing everything is dropping the database | Decommissioning, and the justification, with the health-record retention law that applies |
| II(1) | Identify components; a software bill of materials | CycloneDX SBOMs for the Rust crates and the UI's packages on each release, and from the next release one for the API image's base system and packages (NA-16; not yet run in a release) | The SBOM of its whole product, of anything it adds to the image |
| II(2) | Fix vulnerabilities without delay; security updates apart from feature updates where feasible | Fixes go to the latest release and `main`. **No security-only releases; no backports** | Backports for the versions it supports |
| II(3) | Regular tests and reviews of security | The CI gates above on every push. **No penetration test, no DAST, no independent audit** | Its own test before real data |
| II(4) | Publish fixed vulnerabilities, with severity and what to do | `SECURITY.md` section 3 says how; **no advisory has been published yet** | Advisories for its product |
| II(5), II(6) | A coordinated disclosure policy; a contact address | `SECURITY.md`; private reporting at GitHub | Its own contact and policy |
| II(7), II(8) | Distribute updates securely, without delay, free of charge, with advice | Images by digest with provenance; the source is free | Distribution to its users |

Three rows are worth a manufacturer's attention before any other: **(l)** and **(m)**, where a health record's
rules and the regulation's wording pull apart and a written justification is needed, and **the support period**.

## What follows

1. Decide and record whether custom licence terms or support are ever sold (OQ-NA6). If so, take legal advice before
   2027-12-11 on whether the project is a manufacturer.
2. If a legal entity is ever formed to sustain the project, read Article 24 against `SECURITY.md` then.
3. Done 2026-12-10: Annex I and Article 13 are set against the software above (NA-15). Left from it: no update
   mechanism, no security-only releases or backports, no published advisory, no support period.

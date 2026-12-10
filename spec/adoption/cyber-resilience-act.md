# The Cyber Resilience Act: where this project stands

Regulation (EU) 2024/2847, read for whether it reaches this project and what it asks of someone who sells or hosts the
software (task NA-9). A deployer in the European Union is expected (OQ-NA1, decided 2026-12-10).

**Dated 2026-12-10. A reading by an AI coding assistant, not legal advice; not reviewed by a lawyer.** No conformity
is claimed.

**What was read:** the Official Journal text (CELEX 32024R2847) from the Publications Office
(<https://publications.europa.eu/resource/celex/32024R2847>): Article 2 (scope), the definitions of manufacturer,
open-source software steward, free and open-source software, and placing and making available on the market in
Article 3, Article 24, Article 25, Article 64(10), Article 71, and recitals 15 to 20. **Not read:** Annex I (the
essential cybersecurity requirements), Article 13 (the manufacturer's obligations) and Article 14 (reporting) in
detail, the conformity assessment chapters, the Commission's guidance and questions and answers, and any national law.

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

## What follows

1. Decide and record whether custom licence terms or support are ever sold (OQ-NA6). If so, take legal advice before
   2027-12-11 on whether the project is a manufacturer.
2. If a legal entity is ever formed to sustain the project, read Article 24 against `SECURITY.md` then.
3. Read Annex I and Article 13 and say, for a downstream manufacturer, which requirements this software's design
   helps with and which are theirs (NA-15).

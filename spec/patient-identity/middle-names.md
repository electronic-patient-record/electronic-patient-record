# Middle names, and the name a person goes by

**Asked for by the maintainer on 2026-12-25. A specification: nothing here is built, except where the page says so.** Nobody who
registers patients, and nobody from the regions named below, has read it. The rules are proposals until the questions at the end
are answered.

Related: [patient identity](index.md), [multiple births](multiple-births.md), the
[matcher's spec](../../electronic-patient-record-matcher-with-rust/spec/index.md), hazards H-001, H-002 and H-021. Tasks MN-1 to MN-5.

## Why

In some regions it is common to have a first given name, one or more middle names and a last family name, **and to go by the middle
name for most purposes**. James Robert Smith is Robert to his family, his employer and himself. His passport and his insurer say
James. At one desk he is registered as James Smith and at the next as Robert Smith.

A study of 398,939 pairs of confirmed duplicate records in the United States found the middle name to be the field that differed
most often: in 58.1% of the pairs. In 62.0% of those it was blank on one record, and in 20.3% one record had the initial and the
other the whole name ([Just and others, 2016](https://pmc.ncbi.nlm.nih.gov/articles/PMC4832129/)). It also counts pairs whose first
and middle names were swapped, 4.0% in its tables. It does not say how many people go by a middle name, and no figure for that was
found.

What goes wrong today, each tried or read in this repository:

| Today | What follows |
|---|---|
| Nothing on a record says which name the person goes by | Staff call out "James", and Robert does not answer |
| The form has one box, "Given name", and splits it at each space | "Mary Anne" as one first name cannot be told from Mary with the middle name Anne |
| ~~A hospital message that sends only "Robert" replaces "James Robert"~~ | James was gone from the current version of the record, and the earlier version kept it. **Fixed 2026-12-25** (MN-5) |
| ~~Adding to a record that is hidden from the writer asks for the name the patient gives, and takes the first given name or all of them~~ | "Robert" with the right family name, birth date and number was answered "no match". **Fixed 2026-12-25** (MN-3) |
| The rules for names that sound alike, and for a given and a family name in each other's boxes, look only at the first given name | A slip in the middle name of somebody who goes by it is not noticed |

## What is recorded

**The middle names stay where they are.** `given` is a list in order: the first entry is the first name, and each later entry is a
middle name. FHIR does the same, whose `given`
[includes middle names](https://hl7.org/fhir/R4/datatypes.html#HumanName), and so does HL7 v2, with the first name in one component and
["second and further given names"](https://hl7.eu/refactored/dtXPN.html) in the next. So every record there is stays valid, and no second list can disagree with the first.

| | |
|---|---|
| `given: ["James", "Robert"]` | First name James, middle name Robert |
| `given: ["Mary Anne", "Louise"]` | First name Mary Anne, middle name Louise: one entry may hold a space |
| `given: ["Robert"]` | One given name is recorded. **It never means that the person has no middle name** |

**One new optional field on a name, `goes_by`:** the name the person wants to be called by, as text.

| `goes_by` | Means |
|---|---|
| absent | **Nobody has recorded it.** It never means "the first name" |
| `"Robert"` | Goes by the middle name |
| `"Mary Anne"` | Goes by both |
| `"Bob"` | Goes by a name that is not among the given names (question 1) |

- It is asked, never worked out: not from the order of the names, not from an initial ("J. Robert Smith"), and not from which name
  another system sent.
- It is not an alias, a former name or a legal name, and it is no evidence of a change of name. The rules on
  [former names](../access-control/protected-information.md) are untouched.
- A temporary identity has none.

## What the matcher does

**Built, in the matcher's source since 2026-12-25 or before:** each given name on one record is compared with every one on the
other, so the order does not matter.

| The two records, with one verified number, family name and birth date | Result |
|---|---|
| James Robert, and Robert James | May be linked |
| J Robert, and James Robert | May be linked |
| James Robert, and Robert | To a person: a name is left over |
| James, and Robert | To a person: the given names disagree (CQ-81). Nothing on either record says that they are one |
| Anna Maria, and Eva Maria | To a person (CQ-81). **Brothers and sisters often share a middle name** |

**Proposed (MN-2):**

- `goes_by` counts as one more given name when names are compared, so James who goes by Robert is found when Robert is registered
  again. **It can send a pair to a person and never makes a link automatic.** It never counts as a name left over.
- The rules for names that sound alike and for swapped names look at every given name.

**What it cannot do.** With James on one record, Robert on the other and no name in common, nothing finds the pair but the rest of
the record. Recording every name is what helps, so the form asks for them.

## What the service does with it (proposed)

- **A hospital message never drops a given name by leaving it out (MN-5, built 2026-12-25).** When what it sends is only some of the
  given names on record, in any order, all of them stay and the rest of the message is applied; the audit row says that one was left
  out. This page first said that such a message waits for a person. That would have held back a new address or a report of death each
  time a sender who knows him as Robert writes. A message that gives another given name and fewer of them than the record holds
  ("Bob") does wait for a person, and so does another family name with only a middle name.
- **An initial keeps the middle name (MN-6).** On an HL7 update, a single Latin initial, optionally followed by a
  full stop, keeps the recorded word in the same middle-name position when the initials agree. Compare without case
  or accents. The initials O and Ö both keep Özlem, whether the diaeresis is part of the letter or a separate
  combining mark. Two letters such as Oe remain a correction. Count words after the first given-name
  component, which may itself contain spaces. Preserve the recorded spelling and grouping when
  only initials differ. A single character in another script can be a complete name. Other fields still update.
  An initial supplies no evidence for finding or linking a patient.
- **Adding to a hidden record** takes any one recorded given name, or several that stand together (built 2026-12-25), and `goes_by`
  (not built). The family name, the birth date and the number must still all agree.
- **Losing it.** A writer that does not know `goes_by` cannot drop it unnoticed: a new version that leaves it out keeps it, unless it
  says that it takes it away.
- **Storage.** The identity is one document for each version, so no migration is expected.

## Other systems (proposed)

| | Says | Taken as |
|---|---|---|
| FHIR `name.given` | a list | `given`, in order, as today |
| FHIR [`name.use`](https://hl7.org/fhir/R4/valueset-name-use.html) = `usual`, beside an `official` name | "the one you normally use" | `goes_by`, from its given name |
| FHIR [`iso21090-EN-qualifier`](https://hl7.org/fhir/R4/v3/EntityNamePartQualifier/cs.html) = `CL` on a given name | "preferred when a person is directly addressed" | `goes_by` |
| HL7 v2 PID-5, component 3 | second and further given names, with spaces between | middle names |
| HL7 v2 PID-5, component 15 | called by | `goes_by` |

Going out, FHIR gets an `official` name with every given name and, when `goes_by` is recorded, a second, `usual` one. Today no `use` is
sent, and a `use` that comes in is not read. HL7's own [mapping to FHIR](https://build.fhir.org/ig/HL7/v2-to-fhir/branches/master/ConceptMap-datatype-xpn-to-humanname.html) suggests the `usual` name for "called by".
HL7 leaves open whether two words in component 3 are one name or two.

## On the screen (proposed)

- **The form** has two boxes, "First name" and "Middle names", and asks "What name do you go by?" with the names typed so far to choose
  from, and "Another name". "Not recorded" is the opening answer. A space in the first box does not split it.
- **The banner** shows every recorded name, and then the other: "SMITH, James Robert. Goes by Robert". **`goes_by` never stands in
  the place of a recorded name**, because the wristband, the request form and the blood bottle carry the recorded one.
- **A list or a search result** shows both, so that a colleague who says "Robert Smith" finds him.
- **Checking who somebody is** uses the recorded name, the birth date and the number. Calling somebody in uses `goes_by`.
- It is in every language of the screens. A machine makes the translations, and no speaker has reviewed them.

## A middle name is not the same thing everywhere

| Where | What is known | What it means here |
|---|---|---|
| Germany | A person whose name is under German law may have the order of the first names changed, so that the name by which they are known comes first ([Munich](https://stadt.muenchen.de/service/en-GB/info/explanation-of-the-order-of-first-names/10466171/)) | The order on record can change with no change of name |
| Sweden | The population register can hold a name of address. The national health site shows it, and the first of the first names where none is registered ([1177](https://www.1177.se/Orebrolan/fragor--svar/e-tjanster/inloggning-och-installningar/varfor-visas-fel-fornamn-nar-jag-har-loggat-in/)) | A register may have the answer already |
| Philippines | The middle initial stands for the mother's family name before marriage ([W3C](https://www.w3.org/International/questions/qa-personal-names)) | It is not a given name, and brothers and sisters share it. Question 2 |
| Norway | The law lets a family name be a middle name (seen as a search extract) | The same |
| Russia | The middle name is made from the father's given name ([W3C](https://www.w3.org/International/questions/qa-personal-names)) | Brothers and sisters share it, but for its ending |
| China | The middle character may be common to all brothers and sisters ([W3C](https://www.w3.org/International/questions/qa-personal-names)) | The same |
| Spanish-speaking countries | José in "María José" is part of the given name ([W3C](https://www.w3.org/International/questions/qa-personal-names)) | One entry with a space, and not a middle name |

So a middle name that agrees is weaker evidence than a first name that agrees, and nobody is made to have one.

## What could go wrong

For the hazard log with the first code, except the third, which is there now.

1. **The wrong person answers to a name called out.** Two people in a waiting room go by Robert. Calling is not checking.
2. **`goes_by` is copied to a label or a request in place of the recorded name**, and the laboratory refuses the sample or files it
   under a new record.
3. **A feed drops a recorded name** (H-021, MN-5, fixed 2026-12-25).
4. **More pairs reach a person** (H-002's work), since one more name can agree.
5. **It tells something.** The name somebody goes by can say more than they meant for the reader. It is shown to whoever may read the identity,
   and to the patient.

## Questions

| | Question | Recommendation |
|---|---|---|
| OQ-MN1 | May the name somebody goes by be one that is not among their given names, such as Bob? | Yes. The purpose is to call a person what they answer to |
| OQ-MN2 | Is a middle name that is a family name (Philippines, Norway) kept apart from a given one? | Not at first: record it as the person's own document does. Ask somebody who registers patients there before any rule counts it |
| OQ-MN3 | Where does the name somebody goes by stand in the banner? | After the recorded name, never in its place. For the Clinical Safety Officer |
| OQ-MN4 | Are older records, where a space split "Mary Anne" in two, put right? | Never by a machine. The form asks when the person is next seen |

## Not verified

- That it is common in some regions to go by a middle name is the maintainer's knowledge. No figure was found.
- The FHIR code lists, HL7's name type and its mapping to FHIR, the W3C page, the page of the city of Munich, that of 1177 and the
  study were read on 2026-12-25. The study's tables do not agree on what its 4.0% of swapped names is a share of. The HL7 page read is of
  a version that has "called by"; senders on older versions may not have it.
- The regions are examples, seven of many, and simplified. The W3C page says that real use is more complicated.
- How the national profiles of FHIR hold the name of address was not looked at.

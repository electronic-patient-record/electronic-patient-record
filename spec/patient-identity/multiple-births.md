# Twins, triplets, quadruplets and more: an explicit marking

**Asked for by the maintainer on 2026-12-25. A specification: nothing here is built.** No midwife, neonatal nurse, records
officer or parent has read it. The rules in it are proposals until the questions at the end are answered.

Related: [patient identity](index.md), [the birth event](../maternity/index.md#the-birth-event-mt-2), the
[matcher's spec](../../electronic-patient-record-matcher-with-rust/spec/index.md), hazards H-001, H-002 and H-020. Tasks MB-1 to MB-5.

## Why

Children of one birth share what the matcher looks at: birth date, family name, address, telephone, often sex, and sometimes
nearly the given name. Today nothing on a record says that there is a brother or sister so like them. Two things go wrong:

| Today | Task |
|---|---|
| ~~Twins who were given one national number are offered as an automatic link, though their given names have nothing in common~~ (fixed in the service 2026-12-25; not where the names differ by a letter) | CQ-81 |
| Two newborn twins with no number yet can be merged, if an administrator confirms | MT-3 |

A marking lets the record say so, once, by a person who knows. FHIR gives the same purpose for its own field: "for
disambiguation of multiple-birth children, especially relevant where the care provider doesn't meet the patient, such as labs"
([FHIR R4](https://hl7.org/fhir/R4/patient-definitions.html#Patient.multipleBirth_x_)).

## What is recorded

One optional field on the identity record, `multiple_birth`. It is kept with every version, as a name is.

| `multiple_birth` | Means |
|---|---|
| absent | **Nobody has recorded it.** It never means "a single birth" |
| `{"state": "single"}` | Born alone |
| `{"state": "multiple", "number": 3, "order": 2}` | The second born of triplets |
| `{"state": "multiple", "number": 3}` | A triplet; the order is not known |
| `{"state": "multiple"}` | One of a multiple birth; how many is not known |
| `{"state": "not-known"}` | Somebody asked, and it cannot be known |

- `number` is how many babies were born of the pregnancy, 2 to 15. It counts a baby who was stillborn or has died: **a twin whose
  twin has died is still a twin.**
- `order` is the place in the order of birth, from 1 to `number`. An `order` above the `number` is refused, and so is a number or
  an order on any other state.
- The top of 15 is that of a maternity data set in England, whose birth order runs from 1 to 15 (seen as a search extract of the
  [data dictionary](https://archive.datadictionary.nhs.uk/DD%20Release%20September%202020/data_elements/birth_order__maternity_services_.html)).

**The words follow from the number**, and are never typed:

| Number | One of them is a | | Number | One of them is a |
|---|---|---|---|---|
| 2 | twin | | 6 | sextuplet |
| 3 | triplet | | 7 | septuplet |
| 4 | quadruplet ("quad") | | 8 | octuplet |
| 5 | quintuplet | | 9 | nonuplet |

From 10 the screen says "one of 10 born together". So does any language with no everyday word for a number. The short form "quad"
is not used on a screen, where it can be read as a paralysis.

**What it does not say:**

- **Who the others are.** The marking names nobody and links to no record. The tie between the records of one birth belongs to
  the [birth event](../maternity/index.md#the-birth-event-mt-2).
- **Whether they are identical.** That is a clinical fact with its own evidence, and the relatives' history already holds it
  (`identical-twin`, `fraternal-twin`).
- **That birth dates agree.** Twins can be born either side of midnight, and sometimes days apart.

## What the matcher does with it (proposed)

**The marking never raises a score.** Being a twin is not evidence of being the same person. It only takes an automatic link away,
or says that two records are two people.

| The two records | Result |
|---|---|
| Both multiple, with **different orders**, and no shared verified number | `NonMatch`, with the conflict `different_birth_order`: two people |
| Both multiple, with different orders, and one shared verified number | `Review`, with the same conflict: one of the three facts is wrong, and a person finds which |
| At least one is multiple, and the given names are not the same after folding | Never `AutoLink`: `Review`, with `multiple_birth`. "Kofi" and "Kofe" are two names here |
| One is multiple and the other is single | Never `AutoLink`: `Review`, with `multiple_birth_disagrees` |
| Both multiple, with different numbers (a twin and a triplet) | Never `AutoLink`: `Review`, with `multiple_birth_disagrees` |
| Both multiple, with the same order and the same given name | As today. The marking adds nothing |
| Not recorded or not known on both | As today |

Every rule reads the same in either direction. A temporary name ("Baby One") stays absent evidence when it is marked as temporary.

**The marking and CQ-81 do different things.** The marking protects only records that somebody has marked, and at first none is. CQ-81
([decided 2026-12-25](index.md)) needs nobody to have typed anything: under a shared number, a very different given name goes to a
person. It does not catch twins whose names differ by a letter, and the marking does.

## What the service does with it (proposed)

- **Merge.** Two records with different birth orders are not merged, whoever asks (422, `different_birth_order`). If one order is
  wrong it is corrected first, as a new version with a reason, and then the merge is possible. This is MT-3's rule for
  records that carry the marking; the birth event brings it for the rest.
- **Registration.** When the duplicate check finds somebody alike, "They are twins, or of another multiple birth" is one of the
  answers. It marks the new record, and asks for the other to be marked too. It never writes on the other record by itself.
- **Losing it.** A writer that does not know the field would drop it unnoticed, as could happen to a temporary identity. So a new
  version that takes away or changes a marking needs a reason, and is refused without one.
- **Who.** Whoever may register or correct an identity. It is read by whoever may read the identity.
- **Storage.** The identity is stored as one document for each version, so no migration is expected.

## Other systems (proposed)

| | Says | Taken as |
|---|---|---|
| FHIR `multipleBirthBoolean` | true / false | multiple, order not known / single |
| FHIR `multipleBirthInteger` | 2 or more | multiple, with that order; the number not known |
| FHIR `multipleBirthInteger` | **1** | **Not taken as multiple by itself**; see below |
| HL7 v2 PID-24, multiple birth indicator | Y / N | multiple / single |
| HL7 v2 PID-25, birth order | a number | the order, only when PID-24 is Y or the number is 2 or more |

**A birth order of 1 is ambiguous.** In FHIR it is the first of several. In a national data dictionary in England, 1 is "the first
or only birth" (seen as a search extract). A record that says 1 and nothing else leaves the marking as it was, and the answer
says so.

Going out, FHIR gets the order when it is known, else `true` for multiple and `false` for single; "not recorded" and "not known"
send nothing. FHIR R4 has no field on `Patient` for how many were born, so the number would go in an extension of our own.

A message or a FHIR write with no marking says nothing about it: what is recorded stays. A feed never takes a marking away, and one
that contradicts it goes to a person.

## On the screen (proposed)

- **The banner** says it in words, beside the birth date: "Twin 2 of 2", "Triplet 2 of 3", "Twin, order not known". Nothing is
  shown for a single birth, and nothing for "not recorded".
- **A list or a search result** with two people of one family name and one birth date shows it on each, since that is where one is
  taken for the other (H-020).
- **The form** asks "Born as one of twins, triplets or more?" with "Not recorded" as the opening answer, never "No".
- It is words and never only a colour or a picture, and in every language of the screens. A machine makes the translations, and no
  speaker has reviewed them.
- **It can hurt, or tell a secret.** A parent whose other baby died sees "Twin 1 of 2" at each visit, and it is still true and still
  needed. An adopted person may not know that they are a twin, and would read it in their own record. Question 3.

## What could go wrong

For the hazard log with the first code. Nothing is added to it now, since nothing has changed.

1. **A wrong marking hides a real duplicate** (H-002): one child registered twice, with order 1 and then 2, is no longer offered as a
   duplicate and cannot be merged until the order is corrected.
2. **The absence of a marking is read as "not a twin"** (H-001, H-020). This is why "not recorded" is its own state and why the form
   does not open on "No".
3. **The markings are swapped** between two babies. The marking comes from the wristband and the birth record, never from the order in which
   the babies are registered.
4. **It tells somebody of a brother or sister** they did not know of.

## Questions

| | Question | Recommendation |
|---|---|---|
| OQ-MB1 | Are different birth orders two people for the matcher (`NonMatch`), or always a question for a person (`Review`)? | `NonMatch`, unless they share a verified number. A warning that is nearly always wrong teaches people to dismiss it |
| OQ-MB2 | Does the number count babies who were stillborn, and one lost early in the pregnancy? | Stillborn yes; lost early no. For a midwife to answer |
| OQ-MB3 | Does a patient see the marking in their own record? | Yes, with a way to hold it back for one patient with a reason. For the Clinical Safety Officer and somebody who works with adopted people |
| OQ-MB4 | Are records from before the marking looked for? | A report that a person runs lists records with one family name and one birth date and different given names. Nothing is marked by a machine |

## Not verified

- The FHIR definition and the HL7 v2 field list ([PID](https://hl7.eu/refactored/segPID.html)) were read on 2026-12-25. The English data
  dictionary was seen only as search extracts, and the FHIR and HL7 rules of other countries were not looked at.
- That FHIR has no standard extension for the number born was not checked.
- No figure was found for how often records of twins are confused. A United States government report is said, in a search extract, to call newborns
  and siblings of a multiple birth particularly hard to match.
- The words for five and more, and that twins can be born days apart, are general knowledge, with no source looked up.

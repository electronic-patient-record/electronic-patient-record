# Pain scores (PN-2)

**Built in part (2026-12-18):** the service takes, refuses, stores and exports the numeric scale (PN-3), the pages show it, and the patient page records it (PN-4). FACES (PN-6), the rest are not built. A score taken after an intervention is linked to the score before it, in the service and on the patient page (PN-8). This is the model the pain tasks (PN-3 to PN-9) build to. **NOT FOR CLINICAL USE.** Background and the
licence reading are in [plan.md §16](../../plan.md). The hazards are H-095 to H-100 in
[the hazard log](../../governance/clinical-safety/hazard-log.csv).

## 1. The rule

A pain score is an `Observation` (a vital sign, RC-6) that **always names its instrument**. Two instruments are
never one series: a FACES 6 is not a numeric-scale 6. A pain that was not scored has **no value and a reason**, never
0.

| Instrument | Values | LOINC (checked 2026-12-13) | LOINC scale | Licence |
| --- | --- | --- | --- | --- |
| Numeric rating scale (NRS), 0-10, self-report | integer 0 to 10 | 72514-3 *Pain severity - 0-10 verbal numeric rating [Score] - Reported* | Qn (quantitative) | none needed; ships first |
| Wong-Baker FACES, self-report | 0, 2, 4, 6, 8, 10 only | 38221-8 *Pain severity Wong-Baker FACES pain rating scale* | Ord (ordinal) | licensed artwork (PN-1); not shipped until settled |
| Observer scales (FLACC, CPOT, PAINAD) | per scale | not chosen | | undecided (OQ-P3, PN-10) |

**How the codes were checked:** `CodeSystem/$lookup` on the HL7 terminology server (tx.fhir.org, LOINC 2.83), with the
NLM Clinical Tables LOINC search agreeing on the names. Both codes are active. LOINC 56840-2 *Pain severity verbal numeric
scale [Score]* is DISCOURAGED there, so it is not used. loinc.org itself refused the automated read.

**Open (OQ-P2, the maintainer's):** 38221-8 is ordinal, so LOINC may expect a coded answer (an answer list) rather than
an integer. The answer list was not read: NLM Clinical Tables returns no answers for 38221-8, and tx.fhir.org has no
value set for it (both tried 2026-12-13), which suggests but does not show that LOINC gives none. Until it is, the FACES value is proposed as `valueInteger` limited to the six
values, and this is the one part of the mapping that may change.

## 2. FHIR mapping

| Element | Value |
| --- | --- |
| `status` | `final`; a correction is `amended` or `entered-in-error` and keeps the original (the record is append-only) |
| `category` | `vital-signs` (`http://terminology.hl7.org/CodeSystem/observation-category`) |
| `code` | the instrument's LOINC code above; the code **is** the instrument |
| `subject`, `effectiveDateTime`, `performer` | the patient, when the score was taken, who took it |
| `valueInteger` | the score, in the instrument's range; refused out of range (PN-3) |
| `dataAbsentReason` | instead of a value, when there is no score (below) |
| extension `observation-sequelTo` | a reassessment: the earlier score ("this observation follows the target observation", FHIR 4.0.1, read 2026-12-18). Not `derivedFrom`, as first planned: that says a value was worked out from another. When the intervention was has no element and is not sent; `partOf` waits for a record of medicines given (EM-2) (PN-8) |

## 3. No score: `dataAbsentReason`

The codes are from `http://terminology.hl7.org/CodeSystem/data-absent-reason` (version 2.0.0, read 2026-12-13). Two of
the four reasons the plan names have no code of their own, so they carry `not-performed` and say why in `text`:

| Reason | Code | `text` |
| --- | --- | --- |
| Declined | `asked-declined` | |
| Not asked | `not-asked` | |
| Unable to self-report | `not-performed` | "unable to self-report" |
| Asleep | `not-performed` | "asleep" |

A rule that reads pain (triage TR-5 and TR-6, the early-warning prompt TR-9) treats every one of these as **unknown**,
never as no pain.

## 4. Worked example

Three Observations, as a JSON array: a numeric-scale score of 6, then a reassessment of 3 after an analgesic, then a patient asleep at the next round. Ids
are illustrative.

```json
[
{ "resourceType": "Observation", "id": "pain-1", "status": "final",
  "category": [{ "coding": [{ "system": "http://terminology.hl7.org/CodeSystem/observation-category", "code": "vital-signs" }] }],
  "code": { "coding": [{ "system": "http://loinc.org", "code": "72514-3",
    "display": "Pain severity - 0-10 verbal numeric rating [Score] - Reported" }] },
  "subject": { "reference": "Patient/example" },
  "effectiveDateTime": "2026-12-13T09:00:00Z",
  "valueInteger": 6 },

{ "resourceType": "Observation", "id": "pain-2", "status": "final",
  "category": [{ "coding": [{ "system": "http://terminology.hl7.org/CodeSystem/observation-category", "code": "vital-signs" }] }],
  "code": { "coding": [{ "system": "http://loinc.org", "code": "72514-3" }] },
  "subject": { "reference": "Patient/example" },
  "effectiveDateTime": "2026-12-13T09:45:00Z",
  "partOf": [{ "reference": "MedicationAdministration/analgesic-1" }],
  "derivedFrom": [{ "reference": "Observation/pain-1" }],
  "valueInteger": 3 },

{ "resourceType": "Observation", "id": "pain-3", "status": "final",
  "category": [{ "coding": [{ "system": "http://terminology.hl7.org/CodeSystem/observation-category", "code": "vital-signs" }] }],
  "code": { "coding": [{ "system": "http://loinc.org", "code": "72514-3" }] },
  "subject": { "reference": "Patient/example" },
  "effectiveDateTime": "2026-12-13T13:00:00Z",
  "dataAbsentReason": { "coding": [{ "system": "http://terminology.hl7.org/CodeSystem/data-absent-reason",
    "code": "not-performed" }], "text": "asleep" } }
]
```

## 5. Not decided

- The FACES value type, until the LOINC answer list for 38221-8 is read (OQ-P2).
- Observer scales and their codes (OQ-P3, PN-10).
- Whether `partOf` or an extension carries the intervention, once RC-6 and the medication administration record exist.

Not verified: neither the examples nor the service's own pain Observations were run through the FHIR validator. The service sends no `partOf` or `derivedFrom` (PN-8), and no unit: FHIR's integer has none.

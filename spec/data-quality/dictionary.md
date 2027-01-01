# Data dictionary

Every field that a person writes into a patient's record: what it means, what it means when it is absent, and which rules
apply. **Generated** by [`scripts/generate-data-dictionary.py`](../../scripts/generate-data-dictionary.py) from the
[API document](../../electronic-patient-record-service-with-rust/openapi.json) and the [hand-written dictionary](../../electronic-patient-record-service-with-rust/src/data_dictionary.tsv): change those, not this
page. A new field with no line there fails the service's tests (DX-5).

**Written by engineers. No clinician or data owner has reviewed a meaning, and no field has an owner yet** (OQ-DQ1).

- **Needed** is "yes" where a record without the field is refused. Other fields may be needed by a rule, as the page says.
- **Rules** are those of the [catalogue](rules.csv), which is not complete. "none" means that no rule there names the field;
  its type and allowed words are still checked.
- A code system is named where one is fixed. SNOMED CT codes are checked for their shape only, not looked up.
- **Not here:** what the service adds to each record (its id, version, author and time of writing), a patient's photo, steps
  and answers that change a record (a referral's steps, an amendment, a merge), and what arrives by HL7, which becomes the
  same fields.

258 fields in 25 records.


## AllergyRecord

One allergy as recorded. An absent optional field means not stated; criticality is never defaulted to low.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `substance` | text, up to 200 characters | yes | What the patient reacts to. In words; required. |  | DQ-33 |
| `coding` | group | no | The same substance, coded. | Not coded; the words are what is shown | DQ-34 |
| `coding.system` | text | yes | The code system. A URI; a SNOMED CT code is checked. |  | DQ-34 |
| `coding.code` | text, up to 64 characters | yes | The code in that system. |  | DQ-34 |
| `category` | `food`, `medication`, `environment`, `biologic` | no | The kind of substance. | Not stated | none |
| `criticality` | `low`, `high`, `unable-to-assess` | no | How serious a reaction could be. | Not stated, never low | none |
| `reaction` | text, up to 500 characters | no | The reaction, in words. | Not stated | none |
| `onset` | text | no | When it started. YYYY, YYYY-MM or YYYY-MM-DD. | Not known | DQ-35 |
| `status` | `active`, `inactive`, `entered-in-error` | yes | Whether the allergy is current. `entered-in-error` is final. |  | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it happened, at `recorded_at` | DQ-46 |

## Asked

One time of asking a person now, or of their leaving against advice: what was offered and explained, how, what they refused and accepted. Never changed; not known is a value and never counts as done. Nothing here decides whether a refusal stands.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `offered` | text, up to 500 characters | yes | What was offered, in words. |  | none |
| `explained` | group | yes | What was explained. |  | none |
| `explained.risks` | `yes`, `no`, `not-known` | yes | Whether the risks of refusing were explained. |  | none |
| `explained.benefits` | `yes`, `no`, `not-known` | yes | Whether the benefits of what was offered were explained. |  | none |
| `explained.alternatives` | `yes`, `no`, `not-known` | yes | Whether the other choices were explained. |  | none |
| `explained.language` | text, up to 500 characters | no | The language it was explained in, when it is not the record's usual one. | The record's usual one | none |
| `explained.helped_by` | text, up to 500 characters | no | Who helped: an interpreter, a supporter, by role. | Nobody recorded as helping | none |
| `refused` | text, up to 500 characters | no | What they refused; required with leaving_against_advice. One of refused and accepted is required. | Nothing recorded as refused | none |
| `accepted` | text, up to 500 characters | no | What they accepted, instead or of what was offered. | Nothing recorded as accepted | none |
| `told_may_change_mind` | `yes`, `no`, `not-known` | yes | Whether they were told that they may change their mind and come back. |  | none |
| `in_private` | `yes`, `no`, `not-known` | yes | Whether it was in private. |  | none |
| `with_whom` | text, up to 500 characters | no | Who else was there, by role, when it was not in private. | Nobody else recorded | none |
| `leaving_against_advice` | true or false | no | They left, or are leaving, against advice (EC-6). | Not recorded as leaving | none |
| `written` | `yes`, `no`, `not-known` | yes | Whether the refusal was put in writing. |  | none |
| `signed` | `yes`, `no`, `not-known` | yes | Whether they signed that writing. |  | none |
| `witnessed` | `yes`, `no`, `not-known` | yes | Whether it was witnessed. |  | none |
| `at` | text | yes | When they were asked. RFC 3339, not in the future. |  | none |
| `by` | text, up to 500 characters | yes | Who asked, in words: a name and a role. |  | none |

## AssessmentRecord

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `form` | text | yes | The id of the form. |  | none |
| `form_version` | whole number | yes | The version of the form that was answered. |  | none |
| `answers` | list of groups | yes | One answer for each question, in any order. |  | none |
| `answers.question` | text | yes | The id of the question. |  | none |
| `answers.value` | any | no | The answer: true or false for a yes-no question, one of its choices for a choice. | Not answered; `absent_reason` says why | none |
| `answers.absent_reason` | text, up to 200 characters | no | Why there is no answer. Required when `value` is null. | There is an answer | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was done, at `recorded_at` | DQ-46 |

## ConsentRecord

A refusal of disclosure, or a permission: who may read what. Not a refusal of treatment, which is a TreatmentRefusalRecord. Provisions are required for a general consent and none for a national-data-opt-out. The opt-out is held by this service only; no national check is built.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `kind` | `general`, `national-data-opt-out` | no | A general consent, or the national data opt-out. | A general consent | none |
| `status` | `active`, `inactive`, `entered-in-error` | yes | Whether it is in force, withdrawn, or entered in error. |  | none |
| `provisions` | list of groups | no | What it permits and denies. Required for a general consent; none for an opt-out. | It is an opt-out | none |
| `provisions.effect` | `permit`, `deny` | yes | Permit or deny. A deny wins. |  | none |
| `provisions.actors` | list of text | no | The roles it applies to. Empty means any. | Any role | none |
| `provisions.purposes` | list of text | no | The purposes of use it applies to. Empty means any. | Any purpose | none |
| `provisions.resources` | list of text | no | The kinds of record it applies to. Empty means any. | Any kind of record | none |
| `provisions.labels` | list of text | no | The security labels it applies to. Empty means any. | Any label, or none | none |
| `provisions.period` | group | no | When this provision applies. YYYY-MM-DD, both ends optional and inclusive, as days in time_zone. | No limit in time | none |
| `provisions.period.start` | text | no | The first day covered. | No first day | none |
| `provisions.period.end` | text | no | The last day covered. | No last day | none |
| `provisions.period.time_zone` | text | no | The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's. | Refused with a date in force | none |
| `period` | group | no | When it applies. YYYY-MM-DD, both ends optional and inclusive, as days in time_zone. | No limit in time | none |
| `period.start` | text | no | The first day covered. | No first day | none |
| `period.end` | text | no | The last day covered. | No last day | none |
| `period.time_zone` | text | no | The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's. | Refused with a date in force | none |
| `in_emergency` | `holds`, `does-not-hold`, `not-said` | no | For a refusal: whether the patient said it holds in an emergency (DR-2). Optional; not-said when absent, as for every record from before. Decides nothing yet: break-the-glass never lifts a refusal (OQ-PI8). | Not said | none |
| `in_private` | `yes`, `no`, `not-said` | no | For a refusal: whether it was made in private (DR-2). Optional; not-said when absent. Decides nothing. | Not said | none |
| `writing_explained` | `yes`, `no`, `not-said` | no | For a refusal: whether the patient was told that it closes looking, and that staff who treat them can still write (DR-13). Optional; not-said when absent. Decides nothing. | Not said | none |

## DeathOccurred

When the person died (`known`, with `at`), or why that is not known (`not-known`, with `reason`).

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `kind` | `known`, `not-known` | yes | Whether the time of death is known. |  | none |
| `at` | text | no | When the person died. `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or an RFC 3339 instant. | Not known; `reason` says why | none |
| `reason` | text | no | Why the time of death is not known. | The time is known | none |

## Declined

A refusal of disclosure that the organisation declined. Possible only where the tenant's pack allows it: never under strength binds (the default) and never with no pack (422). It decides nothing yet: the refusal still applies.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `by` | text, up to 500 characters | yes | Who declined it, by name and role. |  | none |
| `ground` | `law`, `risk-to-another`, `cannot-be-done-safely` | yes | What allowed the refusal to be declined. |  | none |
| `because` | text, up to 500 characters | yes | Why, in the words the patient was given. |  | none |
| `told_at` | text | yes | When the patient was told (RFC 3339), not in the future. |  | none |
| `told_how` | text, up to 500 characters | yes | How they were told: in person, by letter, by telephone, in words. |  | none |
| `complain_to` | text, up to 500 characters | yes | How they may complain, and to whom, as they were told. |  | none |

## Disclosure

What went to a body outside the organisation. told_at is given exactly when told is yes; not_told_because and review_on exactly when it is no or not-yet (422 otherwise).

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `what` | text, up to 500 characters | yes | What was disclosed, in words. |  | none |
| `to` | text, up to 500 characters | yes | The body outside the organisation that received it. |  | none |
| `why` | text, up to 500 characters | yes | Why, in words. |  | none |
| `basis` | `consent`, `law`, `court-order`, `vital-interests`, `public-interest` | yes | What allowed it. |  | none |
| `compelled` | true or false | yes | Whether the law compelled it. |  | none |
| `decided_by` | text, up to 500 characters | yes | Who decided to disclose, by name and role. |  | none |
| `disclosed_at` | text | yes | When it was disclosed. RFC 3339, not in the future. |  | none |
| `told` | `yes`, `no`, `not-yet` | yes | Whether the patient was told. |  | DQ-43 |
| `told_at` | text | no | When the patient was told. RFC 3339, not in the future. | The patient was not told, or not yet | DQ-43 |
| `not_told_because` | text, up to 500 characters | no | Why the patient was not told. Given exactly when `told` is `no` or `not-yet`. | The patient was told | DQ-43 |
| `review_on` | text | no | YYYY-MM-DD: when to look at not telling again. | The patient was told | DQ-43 |

## Implant

An implantable device. implanted_on or implanted_on_not_known_because, exactly one; mri_conditions exactly when mri is conditional (422 otherwise). Days are YYYY-MM-DD, not in the future; removed_on not before implanted_on.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `device` | text, up to 500 characters | yes | What it is, in words: kind, maker, model. |  | none |
| `udi` | text, up to 200 characters | no | The unique device identifier, as printed. | Not known | none |
| `site` | text, up to 500 characters | yes | Where it is in the body. |  | none |
| `implanted_on` | text | no | The day it went in, YYYY-MM-DD. | Not known; `implanted_on_not_known_because` says why | DQ-41 |
| `implanted_on_not_known_because` | text, up to 500 characters | no | Why the day it went in is not known. Given exactly when `implanted_on` is not. | The day is known | DQ-41 |
| `removed_on` | text | no | The day it came out, YYYY-MM-DD. | Not recorded as removed | DQ-41 |
| `mri` | `safe`, `conditional`, `unsafe`, `not-known` | yes | Whether a scan by MRI is safe. As recorded (ASTM F2503 terms); never inferred. |  | DQ-42 |
| `mri_conditions` | text, up to 500 characters | no | The conditions for a scan. Given exactly when `mri` is `conditional`. | The MRI status is not `conditional` | DQ-42 |
| `source` | text, up to 500 characters | yes | Where this is known from. |  | none |

## Judgement

One person's judgement of whether a person can make one decision, at one time. No score and no verdict: nothing in the service answers whether a person has capacity, and a judgement is never copied forward or changed.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `about` | text, up to 500 characters | yes | The decision, in words. |  | none |
| `at` | text | yes | When it was made (RFC 3339), not in the future. |  | none |
| `conscious` | `yes`, `no`, `not-known` | yes | Whether they were conscious. |  | none |
| `communicates` | `speaks`, `other-means`, `no`, `not-known` | yes | How they communicated. other-means (writing, a board, blinking) is not no. |  | none |
| `decides` | `can`, `cannot`, `not-known` | yes | What the judge concluded about this one decision, now. |  | none |
| `help_given` | list of `interpreter`, `communication-aid`, `time`, `place`, `supporter`, `information`, `other` | no | What help was given first. Empty is none recorded, never none needed. | None recorded, never none needed | none |
| `help_words` | text, up to 500 characters | no | The help, in words. Required when help_given holds other. | No other help recorded | none |
| `because` | text, up to 500 characters | yes | Why, in the judge's words. |  | none |
| `by` | text, up to 500 characters | yes | Who judged, in words: a name and a role. |  | none |

## LateEntry

For an entry written after the care happened (CA-9). recorded_at stays the time of writing.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `occurred_at` | text | yes | When it happened: RFC 3339 with an offset, from 1900, not after the time of writing (5 minutes of skew allowed). Answered in UTC. |  | DQ-46 |
| `source` | `downtime`, `retrospective` | yes | downtime: written on paper during a downtime; retrospective: recorded later for another reason. |  | none |

## NewWatchEntry

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `reason` | text, up to 500 characters | yes | Why the patient is on the list. Required. |  | none |
| `until` | text | no | The last day the entry holds, YYYY-MM-DD, today or later. | No last day | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was decided, at `recorded_at` | DQ-46 |

## ObservationRecord

A vital sign, or a pain score (LOINC 72514-3, a whole number from 0 to 10, unit {score}, with no range). A value needs a unit; no value needs an absent_reason; absence is never zero.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `code` | text | yes | What was measured. LOINC. |  | DQ-7 |
| `value` | number | no | The measured value. Never zero for a value that was not taken. | Not taken; `absent_reason` says why | DQ-8, DQ-9, DQ-10, DQ-13, DQ-14 |
| `unit` | text | no | The unit of the value. UCUM; required with a value. | Refused with a value | DQ-11, DQ-12 |
| `absent_reason` | `not-done`, `declined`, `failed`, `unknown`, `not-asked`, `unable-to-self-report`, `asleep` | no | Why there is no value. The last three are for a pain score only; not-done, failed and unknown are not for one. | Refused when there is no value | DQ-8, DQ-9, DQ-15 |
| `effective_at` | text | yes | When it was measured. RFC 3339; stored and returned in UTC. |  | DQ-20, DQ-21, DQ-22, DQ-23, DQ-24 |
| `range` | group | no | The reference range that the sender gave. Either end may be absent (unbounded); inclusive. | The sender gave no reference range; not the same as normal | DQ-16, DQ-17 |
| `range.low` | number | no | The lower end. | No lower limit | DQ-17 |
| `range.high` | number | no | The upper end. | No upper limit | DQ-17 |
| `critical` | group | no | The critical range that the sender gave: a value outside it is critical. Either end may be absent (unbounded); inclusive. | The sender gave no critical range | DQ-18, DQ-19 |
| `critical.low` | number | no | The lower end: a value below it is critical. | No lower limit | DQ-18, DQ-19 |
| `critical.high` | number | no | The upper end: a value above it is critical. | No upper limit | DQ-18, DQ-19 |
| `reassesses` | group | no | For a pain score taken after an intervention: the score before it (same scale, this patient, not entered in error) and when the intervention was (RFC 3339, between the two scores; stored and returned in UTC). The earlier score is not changed. | Not a second look at an earlier score | DQ-25, DQ-29, DQ-30, DQ-31, DQ-32 |
| `reassesses.observation_id` | text | yes | The id of the earlier score. |  | DQ-29, DQ-30, DQ-31, DQ-32 |
| `reassesses.intervention_at` | text | yes | When the intervention was. |  | DQ-26, DQ-27, DQ-28 |
| `status` | `final`, `entered-in-error` | yes | Whether the reading stands. `entered-in-error` is final. |  | none |

## Patient

The thin identity record (the matcher's Patient). Absent evidence is null or empty, never zero.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `id` | text | no | The service's own id for the record. The service sets it and ignores one that is sent. | Not stored yet | none |
| `names` | list of groups | no | The person's names; one record may carry several. | Refused: a family name is needed | DQ-1, DQ-49, DQ-50 |
| `names.family` | text | no | The family name. | Refused unless another name has one | DQ-1, DQ-49 |
| `names.given` | list of text | no | The given names, in order. | None recorded | DQ-49, DQ-50 |
| `birth_date` | text | no | The birth date. ISO 8601; may be partial (YYYY, YYYY-MM, YYYY-MM-DD). | Not known; it blocks an automatic link | DQ-2, DQ-49, DQ-52 |
| `sex` | `male`, `female`, `other`, `unknown` | no | The administrative sex. `unknown` was recorded as not known; null was not recorded. | Not recorded, which is not the same as unknown | none |
| `identifiers` | list of groups | no | Numbers that name the person, such as a national health number or a hospital number. | None recorded; it never counts as agreement | DQ-4, DQ-5, DQ-6, DQ-48, DQ-51 |
| `identifiers.system` | text | yes | Who issued the number, named by a URI where there is one. |  | DQ-6 |
| `identifiers.value` | text | yes | The number, as issued. |  | DQ-4, DQ-5, DQ-6 |
| `addresses` | list of groups | no | The person's addresses. Only the postcode is kept. | None recorded | none |
| `addresses.postal_code` | text | no | The postcode. | Not recorded | none |
| `telecom` | list of groups | no | Telephone numbers and email addresses. | None recorded | none |
| `telecom.system` | text | yes | What it is, such as phone or email. |  | none |
| `telecom.value` | text | yes | The number or address. |  | none |
| `temporary_identity` | true or false | no | Set by a person for someone who cannot yet be identified. The names and birth date are then not evidence (matcher rule 7), and the record can never be linked automatically. Absent means false. Every write replaces the whole record, so a write that drops this needs a reason, or it is refused with temporary_identity_reason_required. | The names and birth date are taken as the person's own | none |

## ProblemRecord

One problem as recorded. It belongs to the patient, not to a visit. An absent optional field means not stated.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `title` | text, up to 200 characters | yes | The problem. In words; required. |  | DQ-36 |
| `coding` | group | no | The same problem, coded. | Not coded; the words are what is shown | none |
| `coding.system` | text, up to 200 characters | yes | The code system. A URI; a SNOMED CT code is checked. |  | none |
| `coding.code` | text, up to 64 characters | yes | The code in that system. |  | none |
| `certainty` | `unconfirmed`, `provisional`, `differential`, `confirmed`, `refuted` | yes | How sure the author was; never assumed. A refuted problem cannot be active or in remission. |  | DQ-38 |
| `status` | `active`, `remission`, `inactive`, `resolved`, `entered-in-error` | yes | Whether the problem is current. `entered-in-error` is final. |  | DQ-38 |
| `severity` | `mild`, `moderate`, `severe` | no | How severe it is. | Not stated, never mild | none |
| `body_site` | text, up to 200 characters | no | Where in the body, in words. | Not stated | none |
| `onset` | text | no | When it started. YYYY, YYYY-MM or YYYY-MM-DD; not in the future. | Not known | DQ-36 |
| `abated` | text | no | When it ended or went into remission. The same. Not for an active problem. | Not known, or the problem is active | DQ-36, DQ-37 |
| `due_to` | text | no | The id of the problem that causes this one, on the same patient's list. Never itself, directly or through others, and never one entered in error. | No cause named | DQ-39 |

## RecordAdjustment

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `code` | text | yes | A code from the service's catalogue of adjustments. |  | none |
| `note` | text, up to 200 characters | no | A short note. `interpreter-spoken` needs the language here. | No note | none |
| `review_by` | text | no | The day by which to check it with the person again. `YYYY-MM-DD`, today or later. | No day was set to ask again | none |
| `reason` | text | yes | Why this is recorded. |  | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was said, at `recorded_at` | DQ-46 |

## ReferralRecord

The request. It does not change after it is made; the steps are in the versions.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `recipient` | text | yes | The service or clinician, as the referrer names it. |  | none |
| `reason` | text | yes | Why the patient is referred. |  | none |
| `question` | text | yes | What the referrer asks the recipient. |  | none |
| `priority` | `routine`, `urgent`, `asap`, `stat` | yes | How soon it is needed. |  | none |
| `external_ids` | list of groups | no | Numbers other systems use for this referral. | None recorded | none |
| `external_ids.system` | text | yes | Who issued the number, named by a URI where there is one. |  | none |
| `external_ids.value` | text | yes | The number, as issued. |  | none |
| `replaces` | text | no | A redirected referral of this patient that this one replaces, once (RS-2); its suspicion is carried here. | It replaces none | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was made, at `recorded_at` | DQ-46 |

## RelationshipRecord

Who may treat or act for a patient. proxy is required for kind proxy and refused for every other kind.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `subject` | text | yes | The token sub of the person. |  | none |
| `kind` | `care-team`, `active-encounter`, `self`, `proxy` | yes | What the person is to the patient. |  | none |
| `status` | `active`, `ended` | yes | Whether it is in force. |  | none |
| `period` | group | no | When it holds. YYYY-MM-DD, both ends optional and inclusive, as days in time_zone. | No limit in time | none |
| `period.start` | text | no | The first day covered. | No first day | none |
| `period.end` | text | no | The last day covered. | No last day | none |
| `period.time_zone` | text | no | The IANA name of the zone whose days they are, such as Pacific/Auckland, as the person recording them gave it. Required with a start or an end in a record that is in force; never filled in. Null with dates: recorded before it was asked, and the days are UTC's. | Refused with a date in force | none |
| `proxy` | group | no | The terms of a proxy. | The person is no proxy | none |
| `proxy.basis` | `parental-responsibility`, `power-of-attorney`, `deputyship`, `patient-request` | yes | What the administrator relied on. |  | none |
| `proxy.scopes` | list of `identity`, `allergies`, `photo`, `access-log`, `adjustments` | yes | What the proxy may use. |  | none |
| `proxy.expires_at` | whole number | yes | When it ends. Unix seconds. |  | none |

## RelativeHistoryRecord

A finding about a relative, for an inherited or a shared risk. A relative is never named: there is no place for a name, a birth date or a note. The genetic, gestational and environment links are asked apart and none is guessed from another. A relative with none of the three is refused.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `genetic` | `genetic-parent`, `full-sibling`, `half-sibling`, `identical-twin`, `fraternal-twin`, `genetic-child`, `grandparent`, `aunt-uncle`, `cousin`, `none`, `unknown` | yes | How they share genes. `none` (adoptive, step, foster, a partner, a surrogate) is never counted towards inherited risk; `unknown` was asked. |  | none |
| `line` | `maternal`, `paternal`, `unknown` | no | Through which genetic parent. Required for genetic-parent, half-sibling, grandparent, aunt-uncle and cousin; refused for the rest. | Refused where the relation has a side | none |
| `gestational` | `yes`, `no`, `unknown` | no | Whether they carried the pregnancy the patient was born from. Required for a genetic-parent whose line is not paternal; refused for a twin, a child and a paternal genetic-parent. | Refused where it is needed | none |
| `environment` | `childhood`, `adulthood`, `both`, `never`, `unknown` | yes | When they lived in the same place, in the patient's life. |  | none |
| `sex` | `female`, `male` | no | At birth, where an inheritance depends on it. Absent means not stated. | Not stated | none |
| `member` | whole number | no | Which one, when there are several. A number and never a name. | Not numbered | none |
| `condition` | text, up to 120 characters | yes | The condition, in words. |  | none |
| `coding` | group | no | The same condition, coded. | Not coded; the words are what is shown | none |
| `coding.system` | text, up to 200 characters | yes | The code system. A URI; a SNOMED CT code is checked. |  | none |
| `coding.code` | text, up to 64 characters | yes | The code in that system. |  | none |
| `presence` | `present`, `absent`, `unknown` | yes | `absent` and `unknown` are findings; an entry that is not there is neither. |  | none |
| `onset_age` | whole number | no | How old they were when it started. Whole years. Only when they had it. | Not known, or they did not have it | DQ-40 |
| `source` | `patient`, `acting-for-patient`, `genetics-service`, `professional` | yes | Who said so. |  | none |
| `status` | `recorded`, `entered-in-error` | yes | Whether the entry stands. |  | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was told, at `recorded_at` | DQ-46 |

## ReportDeath

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `source` | `registrar`, `national-demographics`, `hospital`, `general-practice`, `care-home`, `coroner`, `family-member`, `other-system` | yes | Where the report came from. |  | none |
| `occurred` | [DeathOccurred](#deathoccurred) | yes | When the person died (`known`, with `at`), or why that is not known (`not-known`, with `reason`). |  | none |
| `reason` | text | yes | Why this is recorded. |  | none |

## ResultRecord

One version of a result, as the reporting service sent it. Text fields at most 500 characters.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `test` | text | yes | The test, in the reporting service's words. |  | DQ-44 |
| `value` | text | no | The value. As reported, text, so that "<0.5" survives. | No value was reported | none |
| `unit` | text | no | The unit, as reported. | The report gave none | none |
| `reference_range` | text | no | The reference range, as reported. | The report gave none; not the same as normal | none |
| `interpretation` | `normal`, `abnormal`, `critical` | no | The reporting service's flag. Absent means the service said nothing, never normal. | The service gave no flag, never normal | none |
| `status` | `preliminary`, `final`, `amended`, `corrected`, `entered-in-error` | yes | Where this version of the result stands. |  | DQ-45 |
| `issued` | text | yes | When the reporting service issued this version. RFC 3339. |  | DQ-44 |
| `performer` | text | no | The laboratory or person that reported it, as reported. | The report gave none | none |

## Speaker

One person who speaks for someone who cannot, or the record that nobody does. A power nobody saw is not a power. Nothing here decides who wins.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `role` | `attorney`, `guardian`, `court`, `parent`, `relative`, `nobody` | yes | Who they are to the person. Each parent is an entry; a relative has no power. |  | none |
| `name` | text, up to 500 characters | no | Their name, or for a court the court and the order. Required, except for nobody, who has none. | Nobody speaks for them | none |
| `paper` | `original`, `copy`, `register`, `not-seen` | no | What was seen of the paper that gives the power. Required for a role that can hold a power (not-seen is an answer), and refused otherwise. | The role holds no power | none |
| `seen_by` | text, up to 500 characters | no | Who saw the paper and when; required when it was seen, and only then. | No paper was seen | none |
| `covers` | text, up to 500 characters | no | What the power covers, as seen paper says. | Not recorded | none |
| `views` | list of groups | no | One view per decision. | None recorded | none |
| `views.about` | text, up to 500 characters | yes | The decision, in words. |  | none |
| `views.says` | `agrees`, `refuses`, `undecided` | yes | What they say about it. |  | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it was said, at `recorded_at` | DQ-46 |

## Suspicion

What the referrer suspects, under a pathway version from the pathway catalogue (`suspicion_pathways.toml`). The whole suspicion is sent every time.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `condition` | text, up to 200 characters | yes | The referrer's words, always kept. |  | none |
| `code` | group | no | A code for the suspected condition. | Not coded; the words are what is shown | none |
| `code.system` | text | yes | The code system. |  | none |
| `code.code` | text | yes | The code in that system. |  | none |
| `code.display` | text | no | The code's own words. | Not given | none |
| `subtype` | group | no | The subtype. From the pathway version's subtype list (a primary cancer site, a type of dementia): required where the list is, refused where there is none. | Refused where the pathway has a list | none |
| `subtype.scheme` | text | yes | The list, as the pathway names it. |  | none |
| `subtype.code` | text | yes | A code from that list. |  | none |
| `point_of_suspicion` | text | yes | When the suspicion arose. RFC 3339; not in the future (5 minutes' skew). |  | none |
| `source` | `clinician`, `screening-programme`, `result` | yes | Who or what raised it. |  | none |
| `by` | text, up to 200 characters | yes | The clinician, programme or test, named. |  | none |
| `grounds` | group | yes | What the suspicion rests on. |  | none |
| `grounds.kind` | `criterion`, `result`, `judgement` | yes | Which kind of ground. |  | none |
| `grounds.detail` | text, up to 500 characters | yes | The criterion named, the result as the referrer reads it, or the judgement in words. |  | none |
| `grounds.result_id` | text | no | Required for kind result, and only then: a result on this patient's record. | Refused for a result; otherwise it rests on none | none |
| `instruction` | text, up to 500 characters | no | Anything the receiving team must see. | None given | none |
| `patient_told` | `told`, `not-told` | yes | Whether the patient has been told of the suspicion. |  | none |
| `pathway` | text | yes | The id of the pathway it is made under. |  | none |
| `pathway_version` | whole number | yes | The version of that pathway. |  | none |
| `band` | text | no | The band chosen. Required by a pathway with bands, refused by one without. | Refused where the pathway has bands | none |
| `factors` | list of text | no | The pathway's factors that apply. | None recorded | none |
| `agreed` | true or false | no | Whether the person agrees to the referral. Required by a pathway that needs the person's agreement, refused by one that does not. | Refused where the pathway needs agreement | none |

## SuspicionOutcome

How a suspicion ends. confirmed needs diagnosis; ruled-out needs by; only confirmed carries a diagnosis or code.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `kind` | `confirmed`, `ruled-out`, `withdrawn` | yes | What became of the suspicion. |  | none |
| `diagnosis` | text, up to 200 characters | no | For `confirmed`: the diagnosis, in words. | The suspicion was not confirmed | none |
| `code` | group | no | For `confirmed`: a code for the diagnosis. It is not looked up. | Not coded; the words are what is shown | none |
| `code.system` | text | yes | The code system. |  | none |
| `code.code` | text | yes | The code in that system. |  | none |
| `code.display` | text | no | The code's own words. | Not given | none |
| `by` | text, up to 200 characters | no | For `ruled-out`: who ruled it out. | The suspicion was not ruled out | none |
| `detail` | text, up to 500 characters | yes | What it rests on, or why it was withdrawn. |  | none |

## TreatmentRefusalRecord

A refusal of treatment, as recorded. Not a refusal of disclosure, which is a ConsentRecord with a deny provision. Nothing here says whether a person may be treated or whether a refusal is valid; not known is always a value and never decides. Who said it is kept apart from whom it is about. A withdrawal that was heard is kept as heard and ends a refusal only where a rule in force says so: no rule is loaded, so it is recorded as doubted.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `kind` | `spoken-now`, `advance`, `order`, `representative`, `parent`, `carried`, `reported` | yes | What kind of refusal it is. |  | none |
| `treatment` | text, up to 500 characters | yes | What is refused, in the person's words where they are known. |  | none |
| `coding` | group | no | A code for it, if one was chosen. The words are what is shown. | Not coded; the words are what is shown | none |
| `accepts` | text, up to 500 characters | no | What they would accept instead. | Not recorded | none |
| `circumstances` | text, up to 500 characters | no | When it is meant to apply. | Not recorded | none |
| `if_life_at_risk` | `yes`, `no`, `not-stated` | yes | Whether it says that it applies though life is at risk. |  | none |
| `form` | group | yes | The facts of its form. |  | none |
| `form.written` | `yes`, `no`, `not-known` | yes | Whether it is in writing. |  | none |
| `form.signed` | `yes`, `no`, `not-known` | yes | Whether it is signed. |  | none |
| `form.witnessed` | `yes`, `no`, `not-known` | yes | Whether it was witnessed. |  | none |
| `form.witnesses` | whole number | no | How many witnesses there were. | Not known | none |
| `form.seen` | `original`, `copy`, `not-seen` | yes | What was seen of the paper. |  | none |
| `form.kept` | text, up to 500 characters | no | Where the paper is. | Not recorded | none |
| `made_on` | text | no | When it was made. YYYY, YYYY-MM or YYYY-MM-DD. Absent is not known. | Not known | none |
| `confirmed_on` | text | no | When the person last confirmed it. | Not recorded | none |
| `said_by` | `patient`, `attorney`, `guardian`, `parent`, `relative`, `clinician`, `other` | yes | Who said it. |  | none |
| `power_seen` | `yes`, `no`, `not-known` | no | Whether an attorney's, guardian's or parent's power was seen. Required for a representative or a parent, and refused otherwise. | The role needs no power | none |
| `identity` | `certain`, `uncertain` | yes | Whether the person it is recorded on is certainly the person it is about. |  | none |
| `state` | `stands`, `doubted`, `withdrawn`, `entered-in-error` | yes | Where it stands. `entered-in-error` is final. |  | none |
| `doubt` | text, up to 500 characters | no | Why it is doubted. Required when doubted. | It is not doubted | none |
| `withdrawal` | group | no | A withdrawal that someone noticed. | None noticed | none |
| `withdrawal.how` | `spoken`, `written`, `conduct` | yes | How it was withdrawn. |  | none |
| `withdrawal.noticed_by` | text | yes | Who heard it, read it or saw it, in words. |  | none |
| `withdrawal.at` | text | yes | When it was withdrawn. RFC 3339. |  | none |
| `late_entry` | [LateEntry](#lateentry) | no | For an entry written after the care happened (CA-9). recorded_at stays the time of writing. | Written as it happened, at `recorded_at` | DQ-46 |

## TypingRecord

What a laboratory reported. It never says what a person's group is, and nothing matches two people: compatibility is decided by a transfusion or histocompatibility laboratory on its own samples.

| Field | Type or words | Needed | Meaning | When absent | Rules |
|---|---|---|---|---|---|
| `finding` | any | yes | What was reported: an ABO group, an RhD type, or HLA alleles at one locus. |  | none |
| `laboratory` | text, up to 80 characters | yes | The laboratory that reported it. |  | none |
| `sample` | text, up to 80 characters | yes | The laboratory's number. |  | none |
| `collected_at` | text | yes | RFC 3339; when the sample was taken. Two samples are separate only when these differ. |  | none |
| `status` | `reported`, `entered-in-error` | yes | Whether the report stands. |  | none |

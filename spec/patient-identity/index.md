# Patient identity

**Measured 2026-11-25:** [what registration can find](candidate-recall.md) — 16 of 19 synthetic kinds of duplicate are retrieved, and no pair of twins is offered as an automatic link (one was, until matcher 0.9.0).

Explainable weighted matching, deterministic national-health-number rule, refusals for missing evidence, twins and differing verified numbers; registration-time duplicate prevention; reversible merge with `Patient.link` and provenance; FHIR `$match`. Tasks ID-1 to ID-8. What is built and what is not is in [the implementation status](../14-implementation-status.md). See [matcher spec](../../electronic-patient-record-matcher-with-rust/spec/index.md).

Planned; nothing here is built yet unless stated. Source: [`../../plan.md`](../../plan.md).

**Specified 2026-12-25, not built:** [twins, triplets, quadruplets and more](multiple-births.md) — an explicit marking of a multiple birth on
the identity record, with the number born and the order.

**Specified 2026-12-25, not built:** [middle names, and the name a person goes by](middle-names.md) — for somebody who has a first name,
a middle name and a family name, and is known by the middle one.

## A shared national health number (CQ-37, decided 2026-10-25)

A shared valid national health number no longer links two records automatically on its own. Missing evidence is not agreement: if the given name, the family name or the birth date is absent on either record, the pair goes to Review and the matcher says which field is missing. A pair with all three present, no full-birth-date disagreement and not both names disagreeing still links; a family name that differs (marriage) does not block it. The decision was the maintainer's, taken on the recommendation to apply the project-wide rule here too; the Clinical Safety Officer has not reviewed it (H-001 stays `controlled-unreviewed`).

## Differing number sets and a contradicting birth year (CQ-52, in the service since 2026-12-11)

Two rules reached the service with matcher 0.10.0, through compare, through
registration's duplicate check and through a merge:

- **Two records that both carry national health numbers and do not carry the same set are a non-match.** A record
  with numbers X and Y against a record with X alone was an automatic link (one number in common was enough); it is
  now refused, with the conflict codes, in either order. A merge of such a pair is refused with the same codes.
- **Birth dates contradict on any part both carry.** 1980 against 1990-05-01 under a shared number was an automatic
  link; it is never one now, and the conflict is listed, in either order.

With a shared number and contradictory years, a person can still decide to merge. The successful HTTP response
must say `review` and include `same_national_number_different_birth_dates` from the comparison used for the merge.
A differing set of verified numbers must return 422 and `different_national_numbers` without writing a link.
The router tests exercise both directions against PostgreSQL.

`links::tests::differing_number_sets_and_a_contradicting_birth_year_never_link_by_themselves_in_either_order` holds
both, and fails on matcher 0.9.0.

**Open, for the Clinical Safety Officer:** a true duplicate where one record holds a superseded number beside the
current one can no longer be merged at all; the other choice is Review with a conflict, which lets a person decide.
The matcher's changelog says this may change.

## A given name that is only a combining mark (CQ-60, in the service since 2026-12-23)

This reached the service with matcher 0.10.1. A given name with no letter in it, such as a lone Devanagari vowel sign, is no
name, so the pair goes to Review under a shared national number. On 0.10.0 it was an automatic link.
`links::tests::a_given_name_that_is_only_a_combining_mark_never_links_by_itself` holds it, and fails on 0.10.0.

## One family name written two ways (AD-29, in the service since 2026-12-25)

This reached the service with matcher 0.11.0. A family name that differs only in what separates its parts (`O'Brien`, `OBrien`) or
in a letter such as `ı` or `đ` (`Yıldız`, `Yildiz`) is one name, so the pair is judged as two records with one family name are:

- **With no shared number** the pair scores higher and still goes to a person.
- **With a shared verified number** a pair whose given names also differ was sent to a person because both names differed. Only
  one differs now, which the matcher allows, so the pair is offered as an automatic link. Nothing links by itself.

`links::tests::one_family_name_written_two_ways_is_judged_as_one_name` holds it, and fails on 0.10.1.

## A given name that disagrees under one number (CQ-81, in the service since 2026-12-25)

Two people with one number, one birth date and one family name were offered as an automatic link though their given names had
nothing in common, as twins have when one was given the other's number. The maintainer decided that such a pair always goes to a
person. The Clinical Safety Officer, not yet named, has not reviewed it (AC-4 asked for that).

- **The line** is the given name's usual minimum, 0.85. A short form or an initial alone is under it. A small difference of
  spelling is not, so twins called Kofi and Kofe with one number are still offered as a link: the
  [explicit marking](multiple-births.md) is what would catch them.
- **A family name that changed by itself** still links, because family names change with marriage.
- **Somebody known by a middle name** is not taken for somebody else where both records hold that name: each given name is compared
  with every one on the other record.

The service first took this rule in matcher 0.12.0. The local matcher 0.13.0 also limits Latin initials to 0.8 after transliteration (RV-24). A FHIR `$match` grades such a pair `possible`, where it said `certain` (AC-4).
`links::tests::twins_who_carry_one_number_never_link_by_themselves` and
`http_patient_match::a_wholly_different_given_name_under_one_number_is_never_a_certain_match` hold it, and fail on 0.11.0. Releases of
the service up to 0.7.0 were built without it.

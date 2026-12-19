# For a Caldicott guardian

**This software is not for clinical use.** It is a scaffold, used by no clinic, and no Caldicott guardian has reviewed it or this page.
Written 2026-12-18 from the files it links. Where this page and a linked file differ, the linked file is right.

A Caldicott guardian is a role in the United Kingdom. Elsewhere, read this as the person who answers for the
confidentiality of patients' information.

## Who can see a record

Access is refused unless the rules allow it. Clinical content needs a role, a declared purpose and a care relationship,
and a patient's refusal of disclosure is checked. Every role and kind of
information: [who may read what](../../electronic-patient-record-service-with-rust/who-may-read.md), made from the code. The
rules behind it: [access control](../../spec/access-control/index.md).

## When the rules are overridden

In an emergency a clinician can open a record by giving a reason. The access ends by itself, and each one waits for a
review, which can say whether it was necessary, whether only what was needed was read, and whether the patient was told.
Nothing tells anyone that a review is late except the list itself.

## What the patient can see

The log of who opened their record, and whether it was printed.

## What needs your judgement

- Labels that hide an entry work on three lists only, and not on allergies.
- Paper, photographs of a screen and what is copied by hand are outside every control. A print is recorded.
- When figures about groups of patients may be released, and how small numbers are hidden (OQ-AR1 in
  [open questions](../../spec/16-open-questions.md)).

## Questions to ask

1. Who reviews emergency access here, and how soon?
2. How does a patient ask for the log, a correction or a restriction, and who answers?

The other pages: [index](index.md). What every site must show before real use: [path to production](../../governance/production-readiness.md).

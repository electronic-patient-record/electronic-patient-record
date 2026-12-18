# For a clinical safety officer

**This software is not for clinical use.** It is a scaffold, used by no clinic, and no clinical safety officer has reviewed it or this page.
Written 2026-12-18 from the files it links. Where this page and a linked file differ, the linked file is right.

## What is waiting for you

The [hazard log](../../governance/clinical-safety/hazard-log.csv) holds every hazard the author could think of, with
cause, effect, controls, the test that shows each control, and what is left. **None is accepted or closed.** Severity and
likelihood are the author's proposals and nobody has validated them. The plan is a template:
[risk management plan](../../governance/clinical-safety/risk-management-plan.md).

The project names no clinical safety officer. Each site names its own (OQ-2), and only that person can accept or close a
hazard. A check refuses either state from anyone else.

## How it is kept

A change that could alter what a clinician sees, decides or signs must change the hazard log in the same commit. Each
entry in the [changelog](../../CHANGELOG.md) says what was not done or not verified. That is a method. It is not evidence
that the software is safe.

## What to look at first

Two records taken for one person (H-001, H-020), a record missing in an emergency (H-008), absent information read as
none (H-018, H-076), a result nobody has signed (H-050), and an outage (H-102).

## Questions to ask

1. Which hazards are missing? The log was written by its author and not by a group of clinicians.
2. Does each test named as evidence show what the control claims?
3. Is any standard claimed? None is. DCB0129 and ISO 14971 shaped the files and neither has been assessed.

The other pages: [index](index.md). What every site must show before real use: [path to production](../../governance/production-readiness.md).

# Version 0.9.0 training notes

**Use synthetic data only. Not for clinical use.** For upgrades from 0.7.0, start with the [0.8.0 exercises](training-0.8.0.md) on identity review and the irreversible outbox migration.

## Role and workflow changes

| Role | Lesson | Previous exercise | Updated exercise |
|---|---|---|---|
| Receptionist, clinical administrator | Patient matching | Rely on matching initials and a shared number | Send E and É with the same number to a person for review. Check the full identity before linking. |
| Clinician, nurse, pharmacist, allied health professional, on-duty clinician | Recording an allergy or referral where permitted | Inspect the draft after a lost response | Retry the same submission. After confirmed success check the recorded item before entering another. Editing a refused submission leaves its refusal visible. |
| Vaccinator, auditor, safety officers, patient and proxy | Existing role exercises | Follow the current lesson | Nothing changed in the steps for these roles. |

## Looks the same and behaves differently

An accent can make initials compare equally. That alone no longer meets the automatic link threshold. Missing chart data carries no evidence of a normal finding. A translated message alone cannot establish that a write succeeded.

## Known defects and what to do instead

Very similar full names can still link under a shared number. Check ambiguous records manually. Both JWT dependency alerts remain open. Keep exercises isolated and use non-production keys.

## Words on screen

No new translations. All locales remain machine-written and unreviewed. The chart trace covered light and dark themes. The changed forms have not all been exercised by trainers or reviewed by a clinician.

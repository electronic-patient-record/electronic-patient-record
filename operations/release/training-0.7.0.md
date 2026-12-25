# Version 0.7.0 training notes

**For synthetic records only. Not for clinical use.** Before the exercise, have a clinical administrator create the drill records. Use a synthetic patient with a disclosure due for review and a second record for the same person.

## Role changes

| Role | Where | Previous lesson | Updated exercise |
|---|---|---|---|
| Clinical administrator | Registration | Other roles could create drill records. | Register each drill record with the clinical administrator account. Other accounts and integrations receive 403. |
| Clinical administrator | Disclosure reviews | A review could fail after a merge. | Follow the link to the surviving record. Check the source marker. Record that the patient was told, or mark a mistaken entry in error with a reason. Check the due list again. |
| Clinician, nurse, pharmacist, allied health professional and on-duty clinician | Patient record, where permitted | A retry after a pending response could change the recorded time. | Use the same unchanged form to retry an uncertain save. Check the original time once the save is confirmed. |
| Receptionist | Registration | A drill registration could be submitted. | Ask the clinical administrator to create a drill record. Ordinary registration is unchanged. |
| Auditor and safety officers | Audit trail, feed monitoring and reporting | Archiving could remove recent activity from counts and silence assessments. | Compare the same reporting period before and after archiving. Look for the opened chart and the source chart in a merged disclosure action. |
| Vaccinator, patient and proxy | Their usual screens | Nothing changed. | Nothing changed. |

## Looks the same and behaves differently

When adding to a hidden record, staff can enter a middle name given by the person. A single recorded given name or a consecutive group can match. The family name, birth date and number must still agree with one eligible record. Include an exercise where siblings share a middle name and the number differs.

The five forms are vital signs, pain, asking now, decision ability and disclosures. A pending response leaves the outcome unknown. A message that the entry was saved but cannot be displayed means it was recorded. Do not create a second entry.

A disclosure stays on its source record. If a merge was reversed while the form was open, refresh the list and check the chart again. Export workers can reclaim stalled jobs after 15 minutes.

## Known defects and limits

An incoming hospital message can still replace a full middle name with an initial. Review the identity details on synthetic examples. Messages with a placeholder hospital number or conflicting shortened names may now need manual review. The service still uses matcher 0.11.0.

## Screen wording and languages

No translation strings changed in this release. The disclosure form can now show the existing saved message in a case where it previously showed a refusal. Translations remain machine-written and unreviewed. No clinician has validated this exercise.

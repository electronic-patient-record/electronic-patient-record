# Feature files: a spike (EC-13)

Two rules written as Given, When, Then, and run against the code by one small runner
(`electronic-patient-record-service-with-rust/tests/features.rs`). Each file names the hazard it is about.

| File | Hazard | Scenarios |
|---|---|---|
| [`allergy-summary.feature`](allergy-summary.feature) | H-016 | 6 |
| [`refused-disclosure.feature`](refused-disclosure.feature) | H-006 | 6 |

**The file is the rule.** If the file and the code differ, the test fails. Then either the code is wrong, or the file is changed on
purpose and reviewed. A sentence the runner does not know fails too, so nothing can be written there that is not checked.

## What it cost

- A runner of about 270 lines, most of it the code behind each sentence. There is no new dependency. It reads a small part of
  Gherkin: no outlines, tables or backgrounds.
- Every new sentence needs code, so a clinician can read and correct a file but cannot add a new kind of rule alone.
- The same rules already had unit tests. The files repeat them in other words, and found no fault.

## What it gave

- A page a clinician or a privacy officer can read without reading code, which is known to be true of the code.
- Writing it out raised a question the unit tests had not asked: what "the record is shown" includes. The answer, that the access is
  always written in the audit log, is now a step.

## Recommendation

Keep it for rules that someone outside the project must approve, and write nothing else this way. Ten to twenty such rules would
repay the runner, and two do not. It should not be ported to the UI or the apps. **The maintainer decides**, after a clinician has
tried to read the two files. If nobody will review them, remove them: the unit tests remain.

## Not done, not verified

No clinician or privacy officer has read the files. They check pure functions and not a running service or a page.

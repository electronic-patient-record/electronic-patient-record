# Role-to-task matrix (TO-7)

Which tasks each role does, so that lessons are listed from it and not invented. The "yes" marks were taken on 2026-12-19 from
[who may read what](../../electronic-patient-record-service-with-rust/who-may-read.md), which is made from the code. They say what
the software lets a role do, and not what a site wants that role to do. **No trainer or clinician has reviewed this page, and no
lesson exists.**

## Tasks by role

| Task | Clinician | Nurse | Pharmacist | Allied health | Receptionist | Clinical admin | On-duty clinician | Vaccinator | Auditor |
|---|---|---|---|---|---|---|---|---|---|
| Find a patient and check who they are | yes | yes | yes | yes | yes | yes |  | yes |  |
| Register a patient, and act on "this may be someone already here" | yes |  |  |  | yes | yes |  |  |  |
| Read problems | yes | yes | yes | yes |  |  |  |  |  |
| Read allergies | yes | yes | yes |  |  |  |  | yes |  |
| Record an allergy | yes | yes |  |  |  |  |  |  |  |
| Record vital signs | yes | yes |  | yes |  |  |  |  |  |
| Record a problem | yes | yes |  | yes |  |  |  |  |  |
| Read and record a refusal of treatment | yes | yes |  | yes |  |  |  |  |  |
| Record a need (a reasonable adjustment) | yes | yes | yes | yes | yes | yes | yes |  |  |
| File and sign a result | yes |  |  |  |  |  |  |  |  |
| Send or answer a referral | yes | yes |  | yes |  |  |  |  |  |
| Work the team's task list | yes | yes | yes | yes | yes | yes | yes |  |  |
| Report a death | yes | yes | yes | yes | yes | yes | yes |  |  |
| Join or part two records of one person |  |  |  |  |  | yes |  |  |  |
| Clear the feed queue |  |  |  |  |  | yes |  |  |  |
| Clear the referral queue |  |  |  |  |  | yes |  |  |  |
| Open a record in an emergency (the auditor's part is to review it) | yes | yes | yes | yes |  |  |  |  | yes |
| Read who looked at a record |  |  |  |  |  |  |  |  | yes |

- **Everyone learns two more:** what to do when the system is down ([downtime](../../operations/downtime/README.md)), and that a
  training copy is not the real record (TO-1).
- **An empty cell is a lesson too.** An allied health professional cannot read allergies here today (OQ-WR1), so their lesson says
  whom to ask.
- **A patient or a proxy** reads their own record, sees who looked at it, says what they need and may ask for a correction. A proxy
  does only what they were given.
- **The safety officers** read and write the hazard register; the rest of their work is outside this software.

## What differs by setting

The software has no [setting profiles](../care-settings.md) yet, so every setting gets the same screens. What changes is which tasks
come first and what goes wrong.

| Setting | First lessons | What to practise there |
|---|---|---|
| **Hospital ward** | Find a patient, read allergies and refusals, vital signs, the task list, results | Two patients with similar names; a result corrected after it was signed; the system down during a round |
| **Emergency department** | The emergency sheet, opening a record in an emergency, registering someone who cannot say who they are | Giving a reason under pressure; what happens to that reason afterwards. No triage or department list is built |
| **Clinic or general practice** | Registering, the duplicate warning, problems, sending a referral and seeing its answer | A referral nobody answered; a patient who asks for a correction |
| **Community and home visits** | Find a patient on a phone, needs, vital signs, an entry written down later | No signal in the middle of an entry; a relative who is in the room |
| **Mental health** | Labels that hide an entry, refusals, decision ability, who speaks for the person | Saying that something is hidden without saying what. No legal status record is built |
| **The records office** | The duplicate warning, joining and parting records, the two queues | Two people who are truly different; undoing a join |

## How to use it

1. One lesson for each "yes" in a role's column, the first ones for the setting first.
2. A lesson names its task and the page it happens on, so a [release](../../operations/release/checklist.md) can say which lessons changed.
3. When the permissions page changes, look at this matrix again. Nothing checks that it was.

## Not done

Orders, medicines, notes, beds and appointments are not built, so they have no row, and a ward's lessons are mostly about them.
Which tasks matter most in each setting is the project's reasoning, not a study.

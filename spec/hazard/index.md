# Hazard removal

Who may take a hazard off the active list, and what they must show. Related: [Clinical safety](../clinical-safety/index.md),
the [hazard log](../../governance/clinical-safety/hazard-log.csv), the
[risk management plan](../../governance/clinical-safety/risk-management-plan.md). Tasks AS-1, AS-13 to AS-18.

Planned unless stated. **NOT FOR CLINICAL USE.** No Clinical Safety Officer is named yet (OQ-2), so today nobody can remove
a hazard, and that is the intended state until one is.

## The rule

1. **Only the Clinical Safety Officer (CSO) can remove a hazard.** Not a maintainer, not an agent, not a pull request's
   author unless they are the CSO. (The role is called the Clinical Safety Officer in DCB0129 and in this repository;
   "chief safety officer" in the request that started this page means the same role.)
2. **The CSO must put in evidence that the hazard has been removed.** A removal with no evidence is refused, whoever makes it.
3. **Removal means retirement, not deletion.** The row stays in `hazard-log.csv` with its history; it leaves the active
   list by taking a closing status. No one, the CSO included, deletes a row.
4. **Reopening is open to anyone.** Any contributor may set a closed hazard back to `open` with a reason. Closing is hard
   and reopening is easy on purpose: a doubt should never need the CSO's permission to be recorded.

## What counts as evidence of removal

The evidence must show that the hazard **no longer applies** or that its **controls were verified**, not that someone says so.
It goes in the log row and every path must exist (the checker already refuses a path that does not).

| The hazard is removed because | Evidence the CSO must attach |
|---|---|
| The feature or data flow that caused it is gone | The commit or spec change that removed it, and a test that shows the route, column or screen is absent |
| A control now stops it | The test that fails when the control is removed (a planted failure, not only a passing run), with the run's output |
| The cause cannot occur any more (for example a data migration) | The migration, and a query or census that finds none left |
| A clinician reviewed it | A dated review record naming the reviewer and what they looked at (a file in `governance/clinical-safety/`) |

Not evidence: "no incident reported", a green build alone, the author's own rating, or a link that cannot be opened.
Each closure also records **who** (the CSO's name), **when**, **what was checked** and **what is left over** (the residual
column is never empty, even for a closed hazard).

## What the code enforces today, and what it does not

| Part of the rule | Today |
|---|---|
| Only the CSO may set `accepted` or `closed` | **Enforced on pull requests**: `scripts/check-hazard-log.py --base` fails unless the author's login is in `reviewers.txt` on the base branch. The list is empty, so every such change fails |
| `closed` needs a named reviewer | Enforced (`reviewed_by` must be non-empty) |
| No row is deleted | Enforced on pull requests (a removed row fails) |
| `closed` needs evidence of removal | **Enforced** (AS-13, 2026-12-13): `closed` needs `closed_on` (a date), `closure_evidence` (at least one entry; every path, and every `path::test` named, must exist) and `closure_note`; changing a closed hazard's closure needs a listed reviewer. `scripts/test_check_hazard_log.py` |
| A closed hazard's evidence does not rot | **Enforced** (AS-15, 2026-12-13): every run checks that a closed hazard's `evidence` and `closure_evidence` paths exist, so deleting one fails the docs job; and the sign-off job fails a change to any file a closed hazard names, or a file under a directory it names, unless the author is a listed reviewer (anyone else reopens the hazard in the same change). The watched paths are the evidence columns; there is no separate column. A signed tag per release is **not built** |
| Reopening is recorded with a reason | **Not built** |
| The CSO is who they say they are | **Enforced, with no key listed** (AS-14, 2026-12-13): a sign-off must also come in commits carrying an SSH signature by a key in `governance/clinical-safety/reviewer-keys` as it is on the base branch; an unsigned commit or an unlisted key fails. The file is empty (OQ-2). Tests in `scripts/test_check_hazard_log.py` (`Signatures`) |
| The check runs on every change | **Yes, on pull requests and pushes to `main`**: the `hazard-signoff` job compares with the pull request's base or the push's previous commit (`.github/workflows/ci.yml`). Not seen failing on a real push, since that would need a closing commit on `main` |

## Weaknesses found, and advice

1. **Direct pushes are checked after the fact.** The sign-off job now also runs on pushes to `main`, against the
   last commit whose own sign-off passed (`scripts/hazard-base.sh`), so a closing push by someone not on the list turns CI red,
   and **stays red on every later push** until the hazard is reopened or a listed reviewer signs it. Until 2026-12-22 it was
   compared with the previous push, and the next push cleared it (AD-5). It cannot stop the push itself: that needs branch
   protection requiring pull requests (a repository setting only the owner can change).
2. **A login is not a signature.** Anyone who controls the CSO's account, or a bot with its token, can close a hazard.
   Now (AS-14) the commits that sign off must also carry an SSH signature by a key in `reviewer-keys`, so the account alone
   is not enough; whoever holds the key still is.
3. **Closure evidence is now required** (AS-13): a closed hazard needs `closed_on`, `closure_evidence` (paths that exist) and
   `closure_note`, and the log's columns must include them. The checker cannot judge whether the evidence is good; the CSO
   does.
4. **Evidence rots.** A path that existed on the day of closure could be deleted later while the hazard stayed closed. Now
   (AS-15) the checker fails when a closed hazard's evidence path disappears, and a change to a file a closed hazard names
   needs a listed reviewer or a reopening. Still open: a signed tag per release to freeze the log.
5. **The CSO and the author may be one person.** On a one-maintainer project the maintainer would also be the CSO, which
   removes the point of a second pair of eyes. Advice: DCB0129 expects the CSO to be a registered clinician trained in
   clinical risk management; the maintainer may not hold both roles for a release.
6. **Closed is not the same as accepted.** Accepting says "this residual risk is tolerable and stays on the log"; closing says
   "this no longer applies". Only closing removes it from the active list. The CSO must say which, in the note.
7. **The log is a file.** A row's history lives in git. Advice: never rewrite that history (no force-push, no squash of the
   log's commits); a signed tag at each release freezes the log as the release saw it.

## In the EPR system itself

Everything above governs the hazard log **file** in this repository, which the manufacturer keeps (DCB0129). The request
"in the EPR system" is a different thing: a **hazard register inside the running product**, where a deploying organisation
keeps its own hazards (DCB0160, the deployer's duty, with its own CSO). **Nothing of it is built:** the service has no
`ClinicalSafetyOfficer` role (`electronic-patient-record-domain/src/policy.rs` lists ten roles, none of them this one), no hazard table and no hazard route.
`electronic-patient-record-domain/src/gate.rs` already names the CSO as an example approver, and that is the only trace.

**Built 2026-10-28 (AS-17, in part):** the `clinical-safety-officer` role and the `Hazard` resource in the policy table
(CSO and clinician read, raise, record controls and reopen; the auditor reads; nobody else); the append-only
`hazard_versions` table with view `hazard_current` (migration 16, triggers refuse update, delete and truncate); the pure
rules (`electronic-patient-record-domain/src/hazard.rs`); the store (`src/hazard_store.rs`, no delete function); `GET` and `POST /api/hazards` and
`PUT /api/hazards/{hazard_id}` with the steps `control`, `retire` and `reopen`; the 403 for a retirement without the role,
which does not switch off when login is off; the 422 without evidence; four eyes (whoever recorded a control cannot
retire); an audit row per step holding the evidence hashes and no free text; the table in the personal-data inventory;
the role in the Keycloak realm and role map; hazard H-036. **Not built:** a person holding the role (OQ-2), the deployer
baseline, the gate link and the re-hash that reopens (AS-18), any screen in the UI, a copy of the evidence itself (only its
hash and reference are stored), the repository-file items (AS-13 to AS-15).

### The rule, in product terms

1. **Only a person holding the `clinical-safety-officer` role can retire a hazard.** The role is a new `Role` variant with
   one new permission, `hazard:retire`, in the policy table, so the route census (CQ-16) fails if any other role gets it.
   No clinical role has it, and a service, script or agent identity never has it.
2. **A retirement without evidence is refused with a 422**, whoever asks: at least one evidence item, each with a kind
   (`removal-change`, `test-run`, `review-record`, `census`), a reference, the time it was taken, and the **SHA-256 of the
   artefact as it was then**. The hash means later edits to the evidence can be detected.
3. **The register is append-only.** Events (`raised`, `rated`, `control-added`, `retired`, `reopened`) are rows that are never
   updated or deleted; a database trigger refuses both, as for `audit_events`. A hazard's state is the last event. There is
   no delete route and no migration may add one.
4. **Any authenticated clinical-safety reader may reopen**, with a reason; the system itself may reopen when a re-check of the
   evidence fails (see below). Retiring needs the CSO; reopening never does.
5. **Every event is audited** in the hash-chained trail, with the actor, the role used and the evidence hashes.
6. **The register holds no patient data.** Free text is length-limited and the table is listed in
   `governance/personal-data-inventory.csv`, so the census test forces its columns to be declared.

### Design questions I could not settle alone

| Question | Advice |
|---|---|
| Two registers (the repository's CSV and the product's) | Keep both, with different owners: the CSV is the **manufacturer's** file; the product register is each **deployer's**. A deployer should receive the manufacturer's hazards as a shipped baseline it **cannot retire**, only mark "does not apply here" with evidence. **[uncertain]**: I have not checked how DCB0160 splits these |
| The CSO is also a clinician | Retiring needs the CSO role **in that session's token**, not the clinician role: a separate login or a step-up, so a clinician's session cannot retire by accident |
| Four eyes | The person who recorded the control or the removal cannot also retire it. On a one-person site this fails; allow it only with a recorded override and flag it on the safety case |
| A hazard stuck open when the CSO leaves | Safe, but a lock-out: require **two** named CSOs (a deputy) and record who holds the role |
| Evidence rots | Store the hash and a copy of small artefacts; a scheduled re-check re-hashes the evidence and **reopens** the hazard if it no longer matches, then raises an alert |
| Retiring a hazard that gates a feature | Link a hazard to a gate (`electronic-patient-record-domain/src/gate.rs`): a feature with an open linked hazard may not reach `Show`. Retiring is then clinical, because it can turn a feature on |
| Time of day and clock | Use the server clock; the Podman clock-drift note in `AGENTS.md` applies to the test setup, not the rule |

### Risks

- **Clinical impact.** The register itself shows clinicians nothing, but a linked gate makes retirement able to switch a
  feature on. Treat any change that links them as `clinical-impact` and add a hazard row (AS-1).
- **Evidence can be forged by the CSO.** Hashes prove it did not change afterwards, not that it was true. Only an independent
  reviewer or the audit trail narrows that; do not claim more.
- **Nothing here is clinically reviewed.** It is an AI agent's proposal, with no compliance claim.

Tasks AS-17 (role, table, route, the 422 and the trigger) and AS-18 (the deployer baseline and the gate link).

## ISO 14971 (medical device risk management)

ISO 14971:2019 is the risk management process for medical devices; ISO/TR 24971:2020 is its guidance. It applies **only if a
module is a device** (the MHRA boundary in [`../12-compliance.md`](../12-compliance.md)). Today nothing here is claimed to be one,
so this is a mapping to prepare with, not a claim of conformity. The clause list below is from my general knowledge of the
standard, which is paywalled and **was not read**: every row is **[uncertain]** until someone with the text checks it (AS-11).

| 14971 activity | Where it lives here | Gap | Mark (2026-12-13) |
|---|---|---|---|
| Risk management plan, with the manufacturer's **criteria for acceptable risk** | [`risk-management-plan.md`](../../governance/clinical-safety/risk-management-plan.md) | The plan rates severity x likelihood but sets **no acceptability matrix**, so "accepted" has no yardstick | **Not met** |
| Intended use and foreseeable misuse | `spec/01`, `spec/02` (scope) | No written intended-use statement or misuse list | **Partial**: `spec/02-scope.md` says what is in and out of scope; there is no intended-use sentence or misuse list a regulator would read |
| Hazard identification, hazardous situations, harms | hazard log columns `hazard`, `cause`, `effect` | No separate "hazardous situation" or "harm" field; one row mixes them | **Partial**: Every hazard has a cause and an effect (100 rows); harm is not separated |
| Risk estimation (severity, probability of harm) | `severity`, `likelihood`, `score` | Likelihood is of the hazard, not of harm following it; ratings are the author's, unvalidated | **Partial**: Every row is scored and the score is checked (`scripts/check-hazard-log.py`) |
| Risk control, in order: safe design, protective measures, information for safety | `controls` | The column does not say which kind each control is; a warning in the UI is the weakest kind | **Not met** |
| Verification of control implementation and effectiveness | `evidence` | Two checks in one column; only existence of the path is machine-checked | **Partial**: A path and, for any hazard not `open`, a named test must exist; closure evidence must exist and is watched (AS-13, AS-15). Effectiveness is not checked |
| Residual risk evaluation, and overall residual risk | `residual` | No overall residual-risk judgement across all hazards | **Partial**: Every row has a `residual` text; nothing across rows |
| Benefit-risk analysis where residual risk is not acceptable | none | Not started | **Not met** |
| Risk management review before release; report | [`safety-case-report-template.md`](../../governance/clinical-safety/safety-case-report-template.md) | Unsigned template | **Partial**: The template exists; nothing has been reviewed or signed |
| Production and post-production information | none | No complaint, incident or field-feedback loop | **Partial**: Measures watch hazard indicators in use (`governance/clinical-safety/measures.csv`, eight computed); the product holds a hazard register a deployer can raise hazards in (AS-17). No complaint or field-feedback loop back to the manufacturer |

**Tally:** 0 met, 7 partial, 3 not met. A mark says what this repository holds, by this author's reading of a standard not
read (above); it is **not a claim of conformity** to ISO 14971, and none is made anywhere. The three gaps that are decisions,
not code (the acceptability criteria, the intended-use and misuse statement, and the benefit-risk method), belong to the
manufacturer and the Clinical Safety Officer (OQ-2).

Two differences matter for the removal rule above. ISO 14971 has no "closed" state: a hazard stays until verified and its
residual risk is judged acceptable, and the file is kept as a **risk management file** for the product's life. And
DCB0129 (the UK health service standard) is a separate duty that sits beside it; meeting one does not meet the other.

## Sources and how far to trust them

DCB0129 vendor guides (not the standard itself) say closed hazards stay in the log for auditability, that each log version
is approved by the CSO, and that control evidence should trace to a requirement, design decision, test or code change:
[Presencis hazard-log article](https://presencis.com/regulations/dcb0129/article-hazard-log/),
[Presencis CSO guide](https://cdn.presencis.com/regulations/dcb0129/guide/clinical-safety-officer). I did **not** read the
standard text of England's national health body, so the closure criteria and retention period are **[uncertain]** and go to AS-11 for checking.
This page is a proposal by an AI agent: it is not clinically reviewed and claims no compliance.

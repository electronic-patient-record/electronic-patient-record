# SAFER Guides 2025 against this project (AS-3)

**Read 2026-12-13** from the US Assistant Secretary for Technology Policy (ONC) page *SAFER Guides*
(healthit.gov/topic/safety/safer-guides). It links eight 2025 guides as PDFs. This page maps the **High Priority Practices** guide
(`SAFER-Guide-4.-High-Priorities-Final.pdf`, dated August 2024 inside, 35 pages, SHA-256 `452a6d83…a316`): 16 practices chosen
from the other seven guides' 88. Patient Identification, Test Results Reporting, Contingency Planning, System Management, Clinician Communication, CPOE and Organizational Responsibilities follow: all eight guides are mapped.

**How to read it.** The guides assess an organization running an EHR, not a code base. "Met", "partial" and "not met" here
say what **this software** gives a deployer towards the practice, with the evidence. Most practices also need the
deploying organization's own policy, people and training, which no software meets. **This is not a self-assessment of any
organization, and it claims no conformance.** NOT FOR CLINICAL USE.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Top decision makers commit to a culture of safety that includes safe use of EHRs | Not met (the deployer's) | The project's own side: [risk management plan](../../governance/clinical-safety/risk-management-plan.md), [hazard log](../../governance/clinical-safety/hazard-log.csv). No organization has adopted it |
| 1.2 | Users are warned when a new patient's names match another patient's, or a search returns several patients with the same or similar names | Partial | Registration runs the matcher's duplicate check and refuses without a reason to register anyway (`src/controllers/patients.rs`, `likely_duplicates`). Not checked: whether a search result warns of look-alike names |
| 1.3 | Patient data and critical configuration are backed up regularly, and restores are tested | Partial | A restore drill and its test ([operations/backup](../../operations/backup/README.md), `scripts/test_backup_restore_drill.sh`). Running it on a schedule is the deployer's |
| 1.4 | EHR secure messaging transmits high-risk information accurately and reliably | Partial | Referral messages with acknowledgement and a worklist of what came back (`src/controllers/referral_worklist.rs`); one way out, the outbox, held by `tests/outbound_census.rs`. No general clinical messaging |
| 1.5 | Developers, vendors and organizations share responsibility for AI safety, with governance and monitoring | Not met | The product has no AI feature. No AI governance document exists; one is needed before any is added |
| 2.1 | Organizations and vendors share responsibility for finding and fixing EHR safety concerns | Partial | The hazard log is public and checked on every push; a closed hazard needs evidence (AS-13). No route for a deployer to report a safety concern to the project is described |
| 2.2 | The EHR inbox is set up to reduce inbox burden | Not met | Counts for worklists exist (referrals, overdue reviews); no inbox |
| 2.3 | Patient photographs are taken at registration and shown in several places | Partial | A banner photo, audited, under the identity record's access rules (`src/controllers/photos.rs`, ID-7, `PatientBanner.svelte`). Shown in the banner only; taking it at registration is the deployer's workflow |
| 2.4 | Written policies make responsibility for test-result follow-up unambiguous | Partial | Results carry a sign-off of the exact version seen, and a change after sign-off is refused as stale (`src/controllers/results.rs`). The written policy is the deployer's |
| 2.5 | Updates and customizations are tested before and after go-live with realistic scenarios; users are told about changes | Partial | The project's side: CI gates on every push, database tests, load tests ([local CI](../local-ci.md), [performance testing](../performance-testing.md)), a changelog that says what was not verified. Testing as installed and telling users are the deployer's |
| 2.6 | Decision-support alerts are unambiguous, in context, actionable and limited | Not met | No decision-support alerts are built (OR-7) |
| 2.7 | Users are trained against ransomware and phishing for login details | Not met (the deployer's) | Phishing-resistant sign-in is planned ([MFA plan](../../governance/mfa-plan.md)); training is the deployer's |
| 2.8 | Staff are trained and tested on downtime and recovery | Not met | A downtime snapshot is a requirement ([NFR](../07-non-functional-requirements.md)) and not built; training is the deployer's |
| 3.1 | A strategy and mechanisms to prevent, find, measure, monitor and mitigate EHR safety risks | Partial | Hazard log, [safety measures](measures.md) each tested to move (SM-5), alert rules with tests (`operations/monitoring`). No measure is reviewed by a Clinical Safety Officer |
| 3.2 | Patients are told of normal and abnormal results in time, and timeliness is monitored | Not met | No patient notification of results |
| 3.3 | The EHR lets communication patterns (clinical messages, referrals, portal notifications) be monitored | Partial | Referral acknowledgement and the referral queue are counted (M-05, M-06) and draft metrics name acknowledgement time (AN-4). Nothing for portal notifications |

**Tally:** 0 met, 9 partial, 7 not met (1.1 and 2.7 are the deployer's own). No "met": each partial row lacks either
a deployer's part or a piece of software named in the row.

## Patient Identification guide

`Safer-Guide-6.-Patient-Identification-Final.pdf` (dated August 2024 inside, 30 pages, SHA-256 `765d92e1…7fdc5`, read 2026-12-13): 14 practices.
Read in the same way as above.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | An enterprise master patient index, with demographics and every record number, identifies patients before data is imported | Partial | The matcher compares records before a link, and identifiers from several systems are keyed per system (`identifier_keys` migration); an inbound HL7 message is matched before it is applied. One organization's index only; no cross-organization index |
| 1.2 | Clinicians make personal patient lists by several criteria, and names on adjacent lines look visually distinct | Partial | A personal watch list (`src/controllers/watch_list.rs`, WL-6). Lists by location, time or service are not built, and visually distinct adjacent names were not checked |
| 1.3 | Identifying information shows clearly on every part of the user interface | Partial | The patient banner on patient pages (`PatientBanner.svelte`), with the photo and a death line. Not checked on every page |
| 1.4 | Printed wristbands, labels and reports carry several identifiers and a barcode or QR code | Not met | A print is recorded in the audit log (`src/controllers/prints.rs`, OM-5). No wristband, label or barcode |
| 1.5 | Record numbers carry a check digit | Partial | National numbers are checked by modulus 11 and repeated-digit numbers are refused (matcher `national_number.rs`). The service's own record ids are UUIDs, not typed by people, and carry no check digit |
| 1.6 | Users are warned when a new patient's names match another's, or a search returns patients with the same or similar names | Partial | As High Priority 1.2 above |
| 2.1 | Patients are registered in one central database by standard procedures | Partial | One database and one registration route with the duplicate check. The procedures are the deployer's |
| 2.2 | Temporary unique ids for when registration is down or the legal name is unknown, merged into permanent ids later | Partial | A placeholder name counts as absent evidence in the matcher (EC-2, first slice), and records merge and unmerge with a reason (`src/controllers/links.rs`, ID-5). The temporary record and its flag are not built (EC-2) |
| 2.3 | Barcode or RFID wristband scanning confirms identity at key points of care | Not met | Not built |
| 2.4 | Biometrics verify identity at registration and before some care | Not met | Not built; the personal data inventory classes biometrics as never released for research, and none is stored |
| 2.5 | Patient photographs are taken at registration and shown in several places | Partial | As High Priority 2.3 above |
| 2.6 | Patients who have died are clearly and accurately shown as deceased | Partial | Death reports with their own route and audit (`src/controllers/deaths.rs`), a death line in the banner (`death.ts`), and outbound delivery held while a report stands (`tests/outbound_census.rs`). Not reviewed by a clinician |
| 3.1 | The organization monitors for patient identification errors | Partial | Measures M-02 to M-04 are defined in the [registry](measures.md); none is given by the service yet |
| 3.2 | Duplicates, overlays and overlaps are monitored and put right quickly | Partial | Duplicates are caught at registration; merges and unmerges keep both records and their history; link clashes are listed (`/api/patient-links/clashes`). No report of duplicates found after creation (M-03) |

**Tally:** 0 met, 11 partial, 3 not met.

## Test Results Reporting and Follow-Up guide

`SAFER-Guide-8.-Test-Results-Reporting-Final.pdf` (dated August 2024 inside, 34 pages, SHA-256 `673350e0…9732d`, read 2026-12-13): 17 practices.
Results are the first slice of OR-4: filed, versioned and signed off through the API (`src/controllers/results.rs`, the domain's `results.rs`).
**The clinician UI has no results screen**, so every practice about what a clinician sees is not met.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Laboratory test names, values and interpretations are stored as structured data in a standard nomenclature | Partial | Value, unit, reference range and interpretation are separate fields (`ResultRecord`). The test name is the reporting service's text, not a LOINC code |
| 1.2 | Text reports (radiology, pathology) are coded at least normal or abnormal by the interpreting clinician | Partial | `interpretation` holds normal, abnormal or critical, and absent means "said nothing", never normal. It is optional, not required for text reports |
| 2.1 | The EHR tracks every test order's status (collected, received, completed, reported, acknowledged) | Not met | The order state table is designed and tested as pure code (domain `order.rs`, EH-4); nothing calls it |
| 2.2 | The ordering clinician, and any other clinician responsible for follow-up, is identifiable on every test and report | Not met | A result records its performer and the signer; no orderer and no named follow-up clinician |
| 2.3 | Changed or amended results notify the orderer and follow-up clinicians and are clearly flagged | Partial | Every version is kept with its status (amended, corrected, entered in error) and a reason; a sign-off of an older version is refused (409), so a signer cannot miss the change. No notification |
| 2.4 | Written policies make follow-up responsibility unambiguous | Partial | As High Priority 2.4 above |
| 2.5 | Vulnerable workflows for critical results are identified and fail-safe procedures make sure someone responsible receives them | Not met | `critical` is stored; nothing routes it to a person |
| 2.6 | Abnormal results are flagged in a visually distinct way | Not met | The flag is stored; no screen shows results |
| 2.7 | Results are displayed clearly, accessibly and hard to overlook | Not met | No results screen |
| 2.8 | Clinicians can assign surrogates for result notifications or inboxes | Not met | Not built |
| 2.9 | Results and notifications can be forwarded between clinicians | Not met | Not built |
| 2.10 | Laboratory data can be trended and graphed | Not met | Not built for results |
| 2.11 | Results in the inbox can be sorted and filtered by clinically relevant criteria | Not met | No inbox |
| 2.12 | Clinicians can set reminders for themselves and others for follow-up tasks | Partial | Tasks carry due and reminder dates and a reminder sender (`src/controllers/tasks.rs`); not linked to results |
| 3.1 | Acknowledgement of results and follow-up of abnormal results are monitored | Partial | Draft metrics for sign-off delay and unsigned results by age band ([metric registry](../analytics/index.md), AN-4); nothing computes them (AN-5) |
| 3.2 | Results sent to the wrong clinician or never transmitted are monitored and addressed | Partial | Inbound HL7 messages that cannot be applied are kept and counted (M-07, `feed_refusals`). Results arriving by HL7 are not built |
| 3.3 | Decision support based on laboratory results is checked when the laboratory system changes | Not met | No decision support |

**Tally:** 0 met, 7 partial, 10 not met.

## Contingency Planning guide

`SAFER-Guide-2.-Contingency-Planning-Final.pdf` (26 pages, SHA-256 `57610d0a…72654`, read 2026-12-13): 13 practices. Most of this
guide is about the hospital's buildings, people and paper, so most rows are the deployer's. The software's part is backups,
monitoring and an orderly restart of its interfaces.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Disaster recovery plans with hardware duplication, network redundancy and data replication, reviewed every year | Partial | Targets of RPO 5 minutes and RTO 4 hours, with WAL archiving and a timed restore drill ([backup](../../operations/backup/README.md)). Redundant infrastructure and the yearly review are the deployer's |
| 1.2 | A generator and fuel for the EHR in a long power cut | Not met (the deployer's) | |
| 1.3 | Paper forms replace key EHR functions during downtime | Not met | No downtime forms or read-only downtime summary (CA-7, EC-11; the draft [downtime procedure](../../operations/downtime/README.md) says so; [reliability](../../docs/reliability/index.md)) |
| 1.4 | Data and critical configuration are backed up and the backups tested | Partial | As High Priority 1.3 above |
| 1.5 | Accurate patient identification before, during and after downtime | Partial | After downtime, records made elsewhere go through the duplicate check and merge with a reason (Patient Identification 2.1, 2.2 above). No downtime registration procedure |
| 2.1 | Staff are trained and tested on downtime and recovery | Not met | As High Priority 2.8 above |
| 2.2 | Downtime communication does not depend on the EHR's own infrastructure | Not met (the deployer's) | |
| 2.3 | Written downtime and recovery policies keep care and business running | Partial | A draft downtime and recovery procedure: what staff lose, before, during, the recovery order, back-entry, and review ([downtime](../../operations/downtime/README.md), 2026-12-13, H-102). Unreviewed and untested; release rollback ([bad release](../../operations/release/bad-release.md)) and security incident response ([incident response](../../operations/security/incident-response.md)) also exist |
| 2.4 | Users are trained against ransomware | Not met (the deployer's) | As High Priority 2.7 above |
| 2.5 | Interfaces are stopped and restarted in order after downtime | Partial | The HL7 feed answers each message with an acknowledgement, keeps what it refuses, and going live says to go back first on any new refusal ([HL7 going live](../../operations/hl7/going-live.md)); the outbox holds and retries deliveries. No written stop-and-restart order across interfaces |
| 3.1 | A testing, monitoring and audit strategy prevents, detects and manages downtime | Partial | Eleven alert rules, each with a test ([monitoring](../../operations/monitoring/README.md)); a daily audit-chain check ([verify daily](../../operations/audit/verify-daily.md)); load tests. No on-call and no downtime drill |
| 3.2 | Slow response ("functional downtime") is found and handled early | Partial | `EprSlowRequests` alerts on slow requests, the request histogram is labelled by route, and the runbook says how to find the slow route and what to tell staff ([runbook](../../operations/monitoring/runbook.md), a draft no operations lead has reviewed) |
| 3.3 | Unexpected downtime over 24 hours gets an in-depth review (root cause or FMEA) | Not met | The incident response page asks for a review within a month for security incidents only |

**Tally:** 0 met, 7 partial, 6 not met (1.2, 2.2 and 2.4 are the deployer's own). 2.3 moved to partial on 2026-12-13 with the draft downtime procedure.

## System Management guide

`SAFER-Guide-7.-System-Management.pdf` (25 pages, SHA-256 `02db626b…501ee`, read 2026-12-13): 13 practices. This is the guide
closest to what a software project controls.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Enough devices, set up to protect health information inside and outside the setting | Not met (the deployer's) | |
| 1.2 | Physical and technical controls restrict access to patient data, application settings and interface configuration | Partial | Every route passes the policy engine (role, relationship, purpose of use, consent), a census test fails on a route with no policy row, refusals are audited, and break-the-glass is time-boxed and reviewed (`route_census`, [access control](../access-control/index.md)). Settings and interface configuration are files and environment variables on the host, protected by the deployer |
| 1.3 | Current versions of the application, operating system, security tools, interface protocols and vocabularies | Partial | A pinned toolchain, dependency updates and `cargo deny` advisories in CI, with each ignored advisory dated (CQ-45). Clinical vocabularies are not loaded yet, and the deployer runs the host |
| 1.4 | Standard protocols and terminologies for exchange, following national recommendations | Partial | FHIR R4 checked by the HL7 validator in CI, an R5 rendering, HL7 v2 over MLLP with TLS ([interoperability](../interoperability/index.md)). UK Core and US Core are targeted and not claimed (`src/standards.rs`) |
| 1.5 | Each API's data elements, use, storage and owner are documented | Partial | `openapi.json` is checked against every route by a census test, and the CapabilityStatement lists what the FHIR API serves. Who maintains each connected system is the deployer's |
| 2.1 | Data from approved medical devices and wearables is integrated | Not met | Post-1.0 design only ([device readings](../device-readings/index.md)) |
| 2.2 | A separate, visually distinct live environment, apart from build, test and training | Partial | Every page of a deployment that is not `production` carries a heavy notice naming it as not the live system, and one that does not say is never taken for live (H-101, 2026-12-13). The live screens themselves look the same as test ones apart from that notice, and the training overlay is designed and not built ([training overlay](../training-overlay/index.md)) |
| 2.3 | Updates are tested before and after go-live; systems are watched after change; users are told | Partial | As High Priority 2.5 above |
| 2.4 | Interfaces are tested before and after go-live and after updates, for integrity and volume | Partial | HL7 feed tests against a database, a replay-and-compare step before going live ([HL7 going live](../../operations/hl7/going-live.md)), load tests ([performance testing](../performance-testing.md)). Volume for a deployer's real feed is not measured |
| 2.5 | The interface is tested for basic safety and usability for each role and context | Partial | Accessibility checks in end-to-end tests, and per-role access tests. No usability study (AS-4) |
| 2.6 | Testing is clinically authentic, with real-world collaborative scenarios aimed at high-risk concerns | Not met | Tests use synthetic data and engineers' scenarios. The [unsafe case pack](unsafe-cases.md) runs in CI (SM-4), and engineers wrote it too |
| 3.1 | Key configuration and API settings are monitored automatically | Partial | Settings are checked at start (`electronic-patient-record check`, and `EPR_*` at boot), feed health has its own route and alerts. Configuration drift after start is not watched |
| 3.2 | Hardware, software and changes are watched closely after updates for function and data integrity | Partial | Alerts with tests, a daily audit-chain check, and a bad-release procedure ([bad release](../../operations/release/bad-release.md)) |

**Tally:** 0 met, 10 partial, 3 not met (1.1 is the deployer's own). 2.2 moved from not met to partial on 2026-12-13.

## Clinician Communication guide

`SAFER-Guide-1.-Clinical-Communication-Final.pdf` (20 pages, SHA-256 `353092f2…4ab38`, read 2026-12-13): 6 practices.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Secure messaging transmits high-risk information accurately and reliably | Partial | As High Priority 1.4 above |
| 1.2 | Closed-loop referral communication between referrer and specialist, both ways | Partial | A referral is sent, acknowledged or declined, and what came back waits on the sender's worklist (`src/controllers/referrals.rs`, `referral_worklist.rs`); messages that match no referral wait in a queue for a person (`referral_queue.rs`). First slice; no clinician has used it |
| 1.3 | The EHR gathers and sends what is needed for safe transitions of care | Not met | No discharge or transfer summary (EM, M7) |
| 1.4 | The patient portal shows notes, results and secure messages, clearly enough for patients | Partial | A patient's own record page shows their allergies, adjustments, amendment requests and who has looked at their record (`routes/my-record`). No notes, results or messages |
| 2.1 | The inbox is set up to reduce clinician burden | Not met | As High Priority 2.2 above |
| 3.1 | Communication patterns (messages, referrals, portal notifications) can be monitored | Partial | As High Priority 3.3 above |

**Tally:** 0 met, 4 partial, 2 not met.

## Computerized Provider Order Entry with Decision Support guide

`SAFER-Guide-3.-CPOE-Final.pdf` (22 pages, SHA-256 `0d8e8adb…31726`, read 2026-12-13): 8 practices. Order entry and decision
support are not built, so this guide shows the largest gap.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Structured orders as far as possible for medicines, tests, procedures, referrals and transitions | Not met | The order state table is pure, tested code that nothing calls (domain `order.rs`, EH-4). Referrals are structured messages, not orders |
| 1.2 | Allergies to medicines, contrast and latex are structured before ordering; environmental allergens are on the problem list | Partial | Allergies are structured, with category (food, medication, environment, biologic), criticality, status, coded substance and a "no known allergies" statement, versioned and in the banner (`src/allergies.rs`, RC-5). No ordering to come before; environmental allergens are not copied to a problem list |
| 1.3 | Decision-support content is based on current guidance and reviewed by clinicians of several specialties | Not met | No decision support. The nearest rule: task rules stay drafts until a named person approves them (domain `task_rules.rs`) |
| 2.1 | Alerts and reminders are unambiguous, in context, actionable and limited | Not met | As High Priority 2.6 above |
| 2.2 | Ordering and decision support are safe for children, older people and other special populations | Not met | Not built |
| 2.3 | Extra safeguards for high-risk medicines (pharmacy review, supervisor sign-off, double check) can be recorded | Not met | No prescribing or administration (eMAR, EM-2) |
| 2.4 | Referral and transition orders are standard, structured and tracked to completion | Partial | Referrals are tracked to acknowledgement or decline (Clinician Communication 1.2 above). Transitions are not built |
| 3.1 | Key measures of order entry and decision support are defined and watched | Not met | None defined |

**Tally:** 0 met, 2 partial, 6 not met.

## Organizational Responsibilities guide

`SAFER-Guide-5.-Organizational-Responsibilities-Final.pdf` (34 pages, SHA-256 `02b92172…44ba5`, read 2026-12-13): 16 practices.
This guide is about the organization running the EHR, so most rows are the deployer's; the software's part is giving it the
tools.

| # | Practice (shortened from the guide) | This project | Evidence, or what is missing |
| --- | --- | --- | --- |
| 1.1 | Top decision makers commit to a safety culture that includes the EHR | Not met (the deployer's) | As High Priority 1.1 above |
| 1.2 | Staff are named to test, run, monitor and fix the EHR | Not met (the deployer's) | |
| 1.3 | Expert training teams with clinical and technical skills | Not met (the deployer's) | |
| 1.4 | A decision-making structure for EHR safety that includes users | Not met (the deployer's) | |
| 1.5 | Policies, procedures and tools make it easy to report EHR hazards and errors | Partial | A hazard register in the service: anyone with the role raises a hazard, controls are added, only the Clinical Safety Officer retires one and must give evidence, anyone may reopen, and every step is kept (`src/controllers/hazards.rs`, AS-17). No screen for it, and the reporting policy is the deployer's |
| 1.6 | Policies on when and how clinicians may delegate EHR work (orders, reconciliation, notes) | Not met | Roles and proxies exist; delegation of clinical work is not built |
| 1.7 | Users get timely help with hardware, software, decision support and network problems | Not met (the deployer's) | |
| 1.8 | A named person or team for health IT safety | Partial | A `clinical-safety-officer` role in the access policy, with retirement of hazards reserved to it. Nobody is named (OQ-2) |
| 1.9 | Shared responsibility and governance for AI safety | Not met | As High Priority 1.5 above |
| 2.1 | Practising clinicians take part in EHR safety decisions | Not met | No clinician has reviewed this project's hazards, measures or designs; every page says so |
| 2.2 | Qualified trainers give training tailored to each user and job | Not met | Training is researched and the training overlay designed ([training](../training/index.md)); nothing is built |
| 2.3 | Access to the live EHR only after training and a competency check | Not met | Not built |
| 2.4 | Workflow analysis maps administrative and clinical work for safe use | Partial | Clinical workflows and pathway design are written up ([clinical workflows](../clinical-workflows/index.md), [pathway design](../pathway-design.md)); a deployer's own workflow analysis is theirs |
| 2.5 | Organizations and vendors share responsibility for EHR safety concerns | Partial | As High Priority 2.1 above |
| 3.1 | A strategy for finding, measuring, monitoring and mitigating EHR safety risks | Partial | As High Priority 3.1 above |
| 3.2 | Vendors and organizations review high-priority harm events in depth and share the results | Not met | The incident response page covers security incidents only ([incident response](../../operations/security/incident-response.md)); no safety-event review process |

**Tally:** 0 met, 5 partial, 11 not met (1.1, 1.2, 1.3, 1.4 and 1.7 are the deployer's own).

## All eight guides

| Guide | Practices | Met | Partial | Not met |
| --- | --- | --- | --- | --- |
| High Priority Practices | 16 | 0 | 9 | 7 |
| Patient Identification | 14 | 0 | 11 | 3 |
| Test Results Reporting and Follow-Up | 17 | 0 | 7 | 10 |
| Contingency Planning | 13 | 0 | 7 | 6 |
| System Management | 13 | 0 | 10 | 3 |
| Clinician Communication | 6 | 0 | 4 | 2 |
| CPOE with Decision Support | 8 | 0 | 2 | 6 |
| Organizational Responsibilities | 16 | 0 | 5 | 11 |

High Priority's 16 repeat practices from the other seven, so the eight guides hold 87 distinct practices by this count (the
guide says 88; one may have been missed or counted twice in the parsing, not checked). The gaps that recur most: no results
screen, no order entry or decision support, no downtime procedure or summary, no training (an environment notice exists since 2026-12-13), and no
clinician involved yet.

**Not verified:** each row was written from the guide's checklist wording and this repository's files, not from the guide's
implementation advice for each practice, which is longer. No clinician or Clinical Safety Officer reviewed the marks.

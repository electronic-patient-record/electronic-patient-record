# Tutorials

Step-by-step introductions for someone new to the project. Each one was run as written on the date it gives, and says
what it does not show. **Not for clinical use: every tutorial uses made-up people. Never enter real patient data.**

| Tutorial | What you do | You need | Time |
|---|---|---|---|
| [1. Match two records](01-match-two-records/index.md) | Run the patient matcher on example files and read why it decided as it did | Git, Rust | 10 minutes |
| [2. Run the record on your machine](02-run-the-record/index.md) | Start the API, sign-in and the clinician interface with 24 made-up patients, with one command | Git, Rust, Node 26, pnpm, Podman | 10 to 30 minutes |
| [3. A duplicate, a merge, and who did it](03-a-duplicate-and-a-merge/index.md) | Be refused a duplicate registration, register anyway with a reason, merge and unmerge as an administrator, and read it all back from the audit trail as an auditor | Tutorial 2 running, `curl` | 15 minutes |
| [4. Emergency access, and the review that follows](04-emergency-access/index.md) | Be refused a record you have no relationship to, declare an emergency to read it, and review that access as an auditor | Tutorial 3 done | 10 minutes |
| [5. The patient's own view](05-the-patients-own-view/index.md) | Make a sign-in for a patient, tie it to a record as an administrator, and as the patient read your own record and who has looked at it | Tutorial 2 running, `curl` | 10 minutes |
| [6. A patient arrives by HL7 v2](06-a-patient-arrives-by-hl7/index.md) | Turn the HL7 v2 listener on, register and update a patient by message, and see refused messages kept for a person | Tutorial 2's requirements | 10 minutes |

No test runs tutorials 3 to 6: each was run by hand, command by command, on the date it gives. The rules they show
are held by the service's tests (`tests/http_patients.rs`, `tests/break_glass_store.rs`, `tests/audit_chain.rs`, `tests/http_proxy_scopes.rs`, `tests/mllp_feed.rs` and
others); the pages themselves are not.

After these:

- **What is built and what is not:** [implementation status](../../spec/14-implementation-status.md).
- **How the software is meant to work:** the [specification](../../spec/index.md).
- **What must be true before any real use:** [the path to production](../../governance/production-readiness.md). On
  2026-12-10 no line of it is done.
- **Changing the code:** [contributing](../../CONTRIBUTING.md) and the [local checks](../../spec/local-ci.md).
- **Common questions:** the [FAQ](../faq/index.md).

A tutorial that does not work as written is a defect: please
[report it](https://github.com/electronic-patient-record/electronic-patient-record/issues).

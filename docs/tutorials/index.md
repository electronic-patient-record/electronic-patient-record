# Tutorials

Step-by-step introductions for someone new to the project. Each one was run as written on the date it gives, and says
what it does not show. **Not for clinical use: every tutorial uses made-up people. Never enter real patient data.**

| Tutorial | What you do | You need | Time |
|---|---|---|---|
| [1. Match two records](01-match-two-records/index.md) | Run the patient matcher on example files and read why it decided as it did | Git, Rust | 10 minutes |
| [2. Run the record on your machine](02-run-the-record/index.md) | Start the API, sign-in and the clinician interface with 24 made-up patients, with one command | Git, Rust, Node 26, pnpm, Podman | 10 to 30 minutes |

After these:

- **What is built and what is not:** [implementation status](../../spec/14-implementation-status.md).
- **How the software is meant to work:** the [specification](../../spec/index.md).
- **What must be true before any real use:** [the path to production](../../governance/production-readiness.md). On
  2026-12-10 no line of it is done.
- **Changing the code:** [contributing](../../CONTRIBUTING.md) and the [local checks](../../spec/local-ci.md).
- **Common questions:** the [FAQ](../faq/index.md).

A tutorial that does not work as written is a defect: please
[report it](https://github.com/electronic-patient-record/electronic-patient-record/issues).

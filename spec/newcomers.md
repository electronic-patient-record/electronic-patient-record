# The newcomer's path

How someone new tries the project, and what keeps that path working. Written 2026-12-10 after the path was walked from
a fresh database and found broken in three places (below). **Not for clinical use: the path uses made-up people only.**

## What a newcomer is offered

| Step | Where | Needs | Kept working by |
|---|---|---|---|
| Match two records | [Tutorial 1](../docs/tutorials/01-match-two-records/index.md) | Git, Rust | `electronic-patient-record-matcher-with-rust/tests/main/tutorial.rs`: the tutorial's files give the decisions the page states |
| Run the whole record locally | [Tutorial 2](../docs/tutorials/02-run-the-record/index.md), `scripts/try-it.sh` | Git, Rust, Node, pnpm, Podman | `scripts/test_try_it.sh` (what the script refuses); the full run by hand, dated on the page |
| A synthetic dataset | [`operations/sandbox`](../operations/sandbox/README.md) | a running service | `scripts/sandbox/test_load.mjs` |
| Questions | [FAQ](../docs/faq/index.md) | | links checked |
| The public site's tutorial | <https://electronic-patient-record.github.io> | | **nothing**: see NA-4 |

## Rules

1. **A tutorial is run as written before it is committed**, and says the date, the platform and what was not tried. A
   statement of what the reader will see (an output, a decision, a line on a screen) is one the author saw.
2. **Where a test can hold a tutorial to the code, it does.** An example file the page quotes is read by a test.
3. **The local stack is loopback only.** `scripts/try-it.sh` binds every port to `127.0.0.1`, makes up its passwords
   on each run and keeps them in `.try-it/` (ignored by git), keeps sign-in enforced, and sets an audit chain key.
   It refuses to start over an earlier run, and `down` stops only the processes it recorded.
   `compose.dev.yaml` (which publishes PostgreSQL on loopback) is for this and is never layered on a real deployment.
4. **The sandbox is loaded as a real user would write it**: through the API, with sign-in on, by a clinician who is on
   each patient's care team, placed there by a clinical administrator. The loader never turns a check off.
5. **Every page says not for clinical use**, and what it does not show.

## What was broken on 2026-12-10

| Found | Effect on a newcomer | Now |
|---|---|---|
| The sandbox loader, with sign-in on, was refused at the first observation (403): nobody was on the patient's care team | The documented way to get sample data stopped after one patient. It had only ever been run with sign-in off | The loader places the token's holder on each care team with a clinical administrator's token (`EPR_SANDBOX_ADMIN_BEARER`), and says what is missing when refused |
| The Keycloak guide runs the API on the host with `DB_URL=…`, but `compose.yaml` publishes no database port | No database to point the API at without working out a second PostgreSQL | `compose.dev.yaml`; `scripts/try-it.sh` |
| The public site's tutorial says two records with a typing error give `auto_link`; since matcher 0.9.0 they give `review` | The first thing a newcomer runs contradicts the page | Tutorial 1 here is correct and held by a test; the site was corrected in all 52 locales the same day (site commit `d98f57e`), and nothing yet holds it to the matcher (NA-4) |

## Not built

- The full run of `scripts/try-it.sh` is not in CI (it needs Podman, a Rust build and about ten minutes cold): NA-3.
- Tried on macOS with Podman 5 only. Not tried on Linux or Windows, or from a machine with no build cache.
- The tutorials are English only.
- No tutorial for the HL7 v2 feed, the patient's own view, a merge, emergency access, or the mobile apps: NA-5.

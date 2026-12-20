# Contributing

Thank you. You can help with your time, your code, your translations or your
money, and you can help by telling the project what it gets wrong.

## Ways to help

- **Use it and tell us what broke or confused you.** Open an issue with what you
  did, what you expected and what happened. The most useful reports name a page
  or an endpoint.
- **Answer the questions in [`RFC.md`](RFC.md).** Constructive feedback on those
  is as valuable as code.
- **Review as a clinician or clinical safety officer.** Nothing here has had clinical review. Corrections to
  what a screen shows, or to a hazard we missed, are welcome even without code (see
  [`spec/clinical-safety/index.md`](spec/clinical-safety/index.md)).
- **Send a change.** Start with an issue for anything larger than a fix, so the
  work is not wasted.
- **Donate.** No donation channel is set up at the moment. If you or your
  organization want to fund the work, write to the maintainer
  ([MAINTAINERS.md](MAINTAINERS.md)); sponsored features and support
  arrangements are possible, as are custom licence terms ([LICENSE.md](LICENSE.md)).

## Before you send a change

1. **Read the specification** for the area ([`spec/index.md`](spec/index.md)) and
   the item in [`tasks.md`](tasks.md). The specification decides behaviour.
2. **Change the three together.** A material change lands with its specification
   text, its code and its test in one change ([`spec/18-change-control.md`](spec/18-change-control.md)).
3. **Run the checks** for what you touched:
   - Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
     `cargo test` (and `cargo test -- --ignored` against PostgreSQL for the service).
   - Front end: `pnpm run check`, `npx vitest run`, `npx playwright test`.
   - Documents: `python3 scripts/check-links.py` and `scripts/generate-status.sh --check`.
4. **Never weaken a test to make it pass.** If a test is wrong, say why in the
   change.
5. **Say what you did not run.** If you could not run something, say so rather
   than implying it passed.

## Editor setup

Shared settings are in the repository, so format-on-save and debugging work without setting them up.

- **Visual Studio Code:** accept the recommended extensions. Under Run and Debug: the service, one service test by name, the UI, the
  UI's unit tests in the open file, and the service and UI together. Run the task "Test database: start" first; starting the service
  migrates that database. It has login enforced, so signing in needs Keycloak
  ([run the record](docs/tutorials/02-run-the-record/index.md)).
- **RustRover and IntelliJ:** the "Service" run configuration in `.run/`. Run `db migrate` once first (the tutorial says how).
- **Any other editor:** `.editorconfig`. Prettier reads it too, so a change there can reformat the UI.

Keep your own settings in your user settings, not in these files.

## House rules

Code style by language, and which gate holds each rule: [STYLE.md](STYLE.md).

- **Spelling:** Oxford English Dictionary spelling, `-ize` endings ("organization", not "organisation") (NFR-10).
- **Durations in days** are always "calendar days" or "business days", never bare "days" (NFR-11).
- **Words on screen** belong in the locale catalogue, not in a page. A test fails on literal English in a template (NFR-19).
- **Say what is not built.** A backlog item records what it does not do.
- **Keep real personal data out** of code, fixtures, issues and prompts. Use invented names.
- **Licence:** by contributing you agree your contribution is offered on the same terms as the repository ([LICENSE.md](LICENSE.md)).

## Using AI tools

You may. Say so in the pull-request description (which tool, what it did) and be
able to explain the change. See [AI_STATEMENT.md](AI_STATEMENT.md).

## Review

There is one maintainer ([GOVERNANCE.md](GOVERNANCE.md)), so review can take a
while. A small, focused change with its test is merged faster than a large one.

### Review checklist

For the author before sending, and for the reviewer before approving. Each line is a rule the project already holds;
the link says where.

**The change**

- [ ] Specification, code and test change together, and the test fails without the change: say how you saw it fail
      ([`agents/spec-driven-development.md`](agents/spec-driven-development.md)).
- [ ] No guard, census or test was weakened to get green; a test that was wrong says why in the change.
- [ ] The `CHANGELOG.md` entry says what was not done and what was not run or not verified.
- [ ] The gates for what it touches pass: `sh scripts/ci-local.sh --changed` (smoke checks on changed projects), `sh scripts/ci-local.sh --fast`, or the `scripts/gates/*.sh` scripts one by
      one; for Rust that includes the arithmetic gates, which plain `cargo clippy` does not run
      ([`spec/local-ci.md`](spec/local-ci.md)).
- [ ] Generated pages are regenerated where the change needs it (status, `llms.txt`, schema map, requirements trace,
      measures: [AGENTS.md](AGENTS.md)).

**Clinical safety**

- [ ] If it could change what a clinician sees, decides or signs, the hazard log changes in the same commit
      ([`governance/clinical-safety/hazard-log.csv`](governance/clinical-safety/hazard-log.csv)); when unsure, it is clinical.
- [ ] No hazard is set to `accepted` or `closed`: only the Clinical Safety Officer does that.
- [ ] Nothing adds a way to delete or rewrite clinical data; a correction is a new version with a reason.
- [ ] Absent evidence is `null` with a reason, never zero, and a missing field never counts as agreement.
- [ ] Words on screen are in the string tables, and a translation is not called reviewed unless a speaker reviewed it.

**Security and privacy**

- [ ] No real personal data, secret or credential in code, fixtures, logs, issues or prompts.
- [ ] A new route keeps the unversioned `/api` path (`Accepts-version` header, never `/api/v1`) and is in the OpenAPI
      document ([`spec/09-api-surface.md`](spec/09-api-surface.md)).
- [ ] A new dependency is past the project's waiting period and passes `cargo deny` or the UI's audit
      ([`docs/security/policy.md`](docs/security/policy.md)).
- [ ] Containers are built and run with Podman (`Containerfile`, `podman compose`).
- [ ] A change to authentication, authorisation, consent, audit, cryptography, input parsing or secrets also goes
      through the [security review checklist](docs/security/review-checklist.md).

**Words**

- [ ] Spelling and durations follow the house rules above; anything not built is said to be not built.

## Conduct

This project follows the [Contributor Covenant 3.0](CODE_OF_CONDUCT.md).

## Security

Do not report vulnerabilities in public issues; use [SECURITY.md](SECURITY.md).

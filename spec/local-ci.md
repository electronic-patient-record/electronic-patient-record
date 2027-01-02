# Local CI/CD: more of the checking on our own machine (LC)

**Status: a proposal from a research pass (plan.md §26, 2026-11-04). Nothing here is built; no tool was installed or run.** It says how the repository's checks could run
locally first with GitHub as a second, independent witness, and what that does and does not prove. Normative optimization rules (`TO-*`) live in [tests/optimizations/index.md](tests/optimizations/index.md); tasks `LC-1` to `LC-27` live in [`../tasks.md`](../tasks.md).

## Where the checking happens today

| Tier | What runs | Where | Source |
|---|---|---|---|
| 0 | UI lint, `cargo fmt --check`, generated docs, links, only for staged files | the author's machine, on commit | `.githooks/pre-commit` |
| 0b | `scripts/ci-local.sh --smoke` (`--fast`/`--full`/`off` via `EPR_PRE_PUSH_MODE`) for the changed projects, deduplicated across mirror `pushurl`s | the author's machine, on push | `.githooks/pre-push` (LC-5, LC-23) |
| 1 | The gates in AGENTS.md: fmt, clippy, tests, docs, UI lint, check, unit and browser tests | the author's machine, by hand before a push | AGENTS.md "Gates" |
| 2 | Fifteen jobs behind one required check, `ci-ok`; a clean x86-64 Linux machine each time | GitHub Actions on `ubuntu-latest` | `.github/workflows/ci.yml` |
| 3 | The release build on a version tag (see "Releases" below) | GitHub Actions | `.github/workflows/release.yml` |

The pre-commit hook must select the same checks for a matching path anywhere in the staged list, including
when the list exceeds a pipe buffer and the shell has `pipefail` enabled. A moved file selects checks under both its
names, and a deleted file selects them too (RV-64). A failed check blocks the commit.

**Releases (CQ-57).** A tag `vX.Y.Z` stops unless the newest GitHub Actions `ci-ok` check on that commit succeeded.
`scripts/require-ci-ok.sh` reads every page. An incomplete list or a matching run without a usable start time
stops the release because the newest run cannot be established. All matching runs tied at the latest instant
must have completed successfully. Other apps and other check names do not count. There are two images, the API and
the clinician UI (CQ-22, `…/electronic-patient-record-ui`), and all that follows is done for both. **Each platform is built and
started on a machine of its own (LC-28):** `scripts/release-platform.sh build` puts the image in a registry on that runner, starts
it by its digest with a throwaway PostgreSQL and asks whether it is live and refuses a request with no token
(`scripts/smoke-image.sh`), and keeps it; the UI is started with no API and asked for a public page, its user and its health
check (`scripts/smoke-ui-image.sh`). The `image` job joins the two (`release-platform.sh join`), which fails unless the whole
holds exactly the images that were started, by digest; it is then published to GHCR **by digest, with no tag**, and attested. The
kept images pass between jobs as workflow artifacts, which anyone signed in to GitHub can download for a day: they are not
released, and have no tag. **A rehearsal** (`gh workflow run release.yml`) does the same for the version in the source and stops
before it signs in to GHCR, so nothing is published; it does not ask whether CI passed. One job,
`promote`, then tags it, after the FHIR conformance job too (AD-30): the version, `sha-<commit>`, and `major.minor` only for the highest patch of that series
(`scripts/release-tags.sh`). **The tags are worked out when they are given, not when the run begins (CQ-66):** `promote`
fetches every git tag again and takes its turn in a queue of its own for each `major.minor`
(`release-publish.sh promote`), so an older patch whose run finishes after a newer one's leaves `major.minor` on the
newer image. GitHub keeps one waiting job for each queue: a third promotion of one series arriving while one runs and
one waits cancels the one that waited, which then has no tags and is run again by hand. The registry's own tags are
not read. A failure before `promote` leaves no tag. `scripts/test_release.sh` (gate `docs-release`)
checks the scripts and that no other job names the image. Releases 0.2.0 and 0.4.0 were made by the workflow as it was before
LC-28, with arm64 built under emulation (three and four hours) and not started. Not covered: the UI image is not started against the API image; a failure inside `promote` can leave some of the tags, all on
the attested digest, and a failure after it leaves tags with no GitHub release.

Measured 2026-11-04 (one run and the last 200 statuses; the 30-day table is task LC-1): about 40 job-minutes and 11 to 16 minutes by the clock per push; 143 success, 14 failure, 39 cancelled. The repository is public, so
standard hosted minutes are free; the cost is waiting.

**Test counts (CQ-29).** In the [implementation status](14-implementation-status.md), the Rust totals include
tests ignored by default. The service total includes the domain, the PostgreSQL tests and the separate FHIR
validator tests. The generator counts test attributes in source. It does not establish that those tests ran.
A failed or malformed hazard count and missing, duplicated or reversed generation markers must leave the previous page intact.

## Baseline, measured 2026-11-04 (LC-1)

`python3 scripts/ci-baseline.py --runs 200 --job-runs 40` (reads with `gh`; changes nothing). 197 completed runs on `main`, 2026-10-23 to 2026-11-04 (11.9 days, **16.5 runs a day**).

| Outcome | Runs | Share |
|---|---|---|
| success | 144 | 73% |
| failure | 14 | 7% |
| cancelled by a newer push | 39 | 20% |

Successful runs: wall time **median 13.4 min, p90 15.6, max 38.3**. Job minutes per successful run (newest 32): **median 42.3, max 48.7**. At 16.5 runs a day that is about 700 job-minutes a day.

| Job (newest 32 successful runs) | Median min | Max |
|---|---|---|
| Container images build (Podman) | 14.8 | 15.8 |
| CodeQL (rust) | 9.7 | 11.9 |
| API (Postgres 18 tests) | 4.5 | 5.8 |
| API (fmt, clippy, database-free tests) | 4.0 | 6.1 |
| FHIR validator | 2.2 | 6.3 |
| UI (check, unit, browser tests) | 2.1 | 2.8 |
| Coverage floor | 1.9 | 3.5 |
| CodeQL (javascript-typescript) | 1.4 | 1.7 |
| The other eight jobs together | about 3.4 | |

**Reading it.** Two jobs, the container build and CodeQL for Rust, are about 24.5 of the 42.3 job-minutes (58%), and the container build alone sets the wall time. Trimming those (LC-7) or moving them off every push saves more than any speed-up of the Rust tests (LC-8).

**Failures in the newest 40 runs (five jobs, three runs):** the UI type check and the UI image build (2026-11-03 06:04); the database-gated test step three times (2026-11-01 22:01 and 22:46, 2026-11-02 01:33). Each failed in a step that runs our tests or our build, not in checkout, tool install or runner start-up, which is what a platform fault would look like. **I did not read the logs**, so "ours" is an inference from the step names; the other nine failures were outside this window and were not looked at.

**Not measured:** minutes are start to end, not GitHub's per-job rounding up; queue time before a job starts is not in these numbers (it is where a platform slowdown would show); one 38.3-minute wall time was not looked into.

## One command (LC-2, built 2026-11-05; `--smoke` and `--changed` added 2026-12-18, LC-27)

`sh scripts/ci-local.sh --smoke` runs cheap-first smoke checks and stops on the first failure (`--keep-going` overrides):
formatting (`matcher-fmt`, `service-fmt`), checked-arithmetic grep (`service-checked-arithmetic`), UI lint (`ui-lint`),
fast repository document checks, single-pass production clippy/type checks (`matcher-clippy-arithmetic`,
`service-clippy-arithmetic`, `ui-check`), and fast unit/smoke tests (`matcher-test-smoke`, skipping the 7 exhaustive
property/grid loops; `service-test-smoke`, `--workspace --lib` without linking `tests/main.rs` or building `rustdoc`;
`ui-unit`; mobile unit tests when selected). It defers integration test binaries, exhaustive matcher grids, `rustdoc`,
database/browser/container suites and Podman/Postgres script drills to `--fast`, `--full`, and free GitHub Actions CI.

`sh scripts/ci-local.sh --changed [base]` inspects uncommitted working-tree files when dirty (otherwise `HEAD~1..HEAD`,
or `<base>..HEAD` plus working tree when `<base>` or `upstream` is given), selects only the affected local projects
via `scripts/ci-changes.sh --local-projects`, and defaults to `--smoke` when no mode flag (`--smoke`, `--fast`,
`--full`, `--list`) is passed. When nothing changed, it exits 0 without compiling or testing anything.

`sh scripts/ci-local.sh --fast` runs fmt, clippy, the docs, the database-free tests, the UI's lint, type checks and unit tests, and the document checks. `--full` adds the database tests, the UI browser tests, the FHIR validator and both container builds. `--list` names the gates (combinable with `--smoke`, `--fast`, `--changed`).

Measured warm on macOS (`arm64`, 2026-12-18):

| Slice (`sh scripts/ci-local.sh --smoke`) | Wall s | User CPU s | Sys CPU s |
|---|---|---|---|
| `EPR_CI_ONLY=docs` | 3.36 | 2.36 | 0.60 |
| `EPR_CI_ONLY=matcher` | 3.35 | 1.23 | 1.05 |
| `EPR_CI_ONLY=service` | 22.14 | 15.26 | 4.40 |
| `EPR_CI_ONLY=ui` | 23.94 | 34.16 | 5.45 |

It prints a table of gate, result and seconds, keeps each gate's output in `target/ci-local/`, and in `--fast` and `--full` runs every gate even after a failure (`--fail-fast` stops on first failure), so one run shows everything that is wrong. It exits 0 when all passed, 1 when a gate failed, and 2 when a gate could not run. A gate that cannot run says `SKIP` and why, and that fails the run, so nothing is skipped silently. `EPR_CI_ALLOW_SKIP=1` lets it exit 0; the table still shows the skip, and the closing line names each skipped gate and says that this is not a full pass, or that no gate ran (RV-67).

A gate script says that part of itself could not run by exiting 77 with a line `SKIP: why`, and the runner shows that
as `SKIP` too; 77 without the line is a failure (AD-64). `docs-backup-drill` does this where there is neither
PostgreSQL 19 nor Podman: the restore did not run, so the gate is not passed, and in CI the step fails. With Podman and
no PostgreSQL 19, the restore runs in the pinned `postgres:19` image, as it does in CI's docs job.

It bypasses the `kache` compiler cache by default, because kache has served stale libraries and fails under load (`EPR_CI_KEEP_CACHE=1` keeps it). The runner exports an empty `RUSTC_WRAPPER` so a wrapper configured in Cargo cannot reappear when the shell variable is absent. The database gates use a scratch database (LC-4, below).

The `docs-claims` gate reads facts that documents state and the code settles, and fails on a page that says otherwise:
the paths that need no token, and the number of alert rules (RV-69); and the backup runbook's options, tables,
verification fields and integrity key settings, each of which `compose.yaml` passes (AD-55); and that a systemd unit on an `operations/` page keeps `OnFailure=`
under `[Unit]`, where the daily audit check must have one (AD-56). It checks those and no others.

The same gate fails on an audit finding that `tasks.md` does not name (RV-54, `scripts/check-audit-tasks.py`). So a new
report in `docs/audits/` and its task lines go in together. An id (`AD-5`) is named by writing it out: a range names its
two ends only. A report that numbers its findings is taken up by a section of `tasks.md` that links it and says
"finding 3" or "findings 1 to 15". The check reads names, not whether a task is a good one or done.

The `docs-gates` checks include a throwaway repository for `scripts/mutants.sh --in-diff` (QA-2).
Paths in the patch must start at the selected Cargo workspace, including its nested crates. Otherwise
cargo-mutants can report zero matching changes for a modified source file. They also check that the copy of the
service which cargo-mutants builds finds the matcher beside it.

## A scratch database per run (LC-4, built 2026-11-13)

`--full` makes a database for the run, named `epr_ci_<UTC time>_<pid>_<random>_test` (the suffix is what `tests/chaos_api.rs` asks of a database it may write to). It applies `ci/postgres-init/`, runs the migrations as a gate of their own (`service-migrate`: `electronic-patient-record db migrate`), points `DB_URL` at the new database for `service-database`, and drops it when the run ends, after an interrupt too. When `DB_URL` is set it names only the server: its own database is used to create and drop the scratch database, and the run writes nothing to it. When `DB_URL` is not set, a throwaway Postgres 19 is started on a free port (`EPR_CI_PG_PORT` chooses one) and removed after, so two runs no longer meet on port 5544. The functions are in `scripts/scratch-db.sh`.

So two runs at once do not see each other's rows, and a row left in a shared test database cannot fail a run. `scripts/test_scratch_db.sh` checks this: two runs at once on one server with a leftover table in the shared database, then two runs at once with no `DB_URL`. Each run must see only its own row and none of the leftover table, the names must differ, and nothing may be left behind. It is the `scratch-db-test` gate here and a step of CI's `api-db` job. Two broken versions were run against it and both failed: one where every run got the same name, and one that used the shared database.

**The database connection with the hybrid key exchange only** (HO-4, PQ-11). `service-pq-tls-db` starts a throwaway PostgreSQL 19 (`postgres:19-alpine` in Podman, on `EPR_PQ_TLS_PORT`, 5571) with throwaway certificates, TLS 1.3 only, `ssl_groups = 'X25519MLKEM768'` and a `pg_hba.conf` that rejects TCP without TLS. It checks that `openssl s_client` offering only `X25519` is refused in the handshake, then runs `electronic-patient-record db migrate` with `sslmode=verify-full`; the migrations applied prove the service offered the hybrid. It runs in `--full` when Podman answers and in CI's `api-db` job. A copy of the gate with `ssl_groups` widened to `X25519MLKEM768:X25519` failed it, as it should.

**What a newcomer does** (NA-3, 2026-12-11). `try-it` (`--full`, and the nightly CI job of the same name) brings up the try-it stack (`scripts/try-it.sh up`: Podman, a real Keycloak, the real API, the synthetic sandbox, the UI), runs the sign-in browser tests against it (`scripts/try-it-browser.sh`, `tests/e2e-keycloak`: 22 tests, 2 skipped by design), takes it down, then runs every tutorial's commands as written (`scripts/check-tutorials.py --run`). About four minutes warm. It needs ports 1241, 4310, 5599 and 8081, and is skipped when a try-it stack is already up. The browser tests need a new stack each time: a second run on the same one is refused as duplicate registrations.

**Run the database gate by hand only on a new database.** `DB_URL=… sh scripts/gates/service-database.sh` against the long-lived test database of `compose.test.yaml` fails once that database holds enough earlier runs (seen 2026-12-11, about 190 runs, 2,317 patients): a registration is refused as a possible duplicate of an earlier run's patient, and a test that looks for its own emergency grant in the unreviewed list, which is oldest first and cut at its limit, does not find it (`http_roles`, `openapi_responses_roles`, `balp_claim`, `http_aggregates`). CI and `--full` are not affected: each starts from an empty database. By hand, make one named `*_test` on the same server (`podman exec electronic-patient-record-test-db psql -U loco -d postgres -c 'CREATE DATABASE epr_mine_test'`), point `DB_URL` at it, and drop it after; one module at a time can still use the long-lived one (LC-25).

**Two processes on two databases: measured 2026-12-19, off unless asked for (LC-24).** The 356 database tests of the `main` test binary, already
built, run one at a time in one process, or every other test in each of two processes, each with a new database of its own. Three
turns of each, one after the other, on a 16-core laptop that other work was using (load average 12 to 65):

| Turn | One process | Two processes |
|---|---|---|
| 1 | 153 s | 91 s |
| 2 | 131 s | 69 s |
| 3 | 160 s | 57 s |

So the split takes about half the time, and the times include making each database's tables. All the tests passed each time, but for
one that failed by chance and not because of the split (CQ-79). **Not measured:** CI's smaller runner, more than two processes, the other test binaries, and Postgres under
both at once with little memory. 
`EPR_DB_SPLIT=1 sh scripts/gates/service-database.sh` does it, for every test binary. The first half uses the database `DB_URL` names and
the second a scratch one, made on the same server and dropped after, so the role needs `CREATEDB`. The gate counts the tests that ran
against the tests listed and fails when they differ, so a split that drops one is seen. Stopping it stops the tests of both halves.
Neither CI nor `ci-local.sh` sets it: the gain on CI's runner is not known.

**Not done:** a run killed with `kill -9` leaves its scratch database (find them by the `epr_ci_` prefix; nothing sweeps them). The role needs `CREATEDB` on a given server. Two runs at once still share `target/` (cargo makes the second wait), `target/ci-local/` logs (the later run overwrites them), the Playwright port and the container image tags.

## `act` under Podman: started, not finished (LC-9, 2026-12-19)

`act` 0.2.97 reaches Podman through `DOCKER_HOST=unix://$HOME/.local/share/containers/podman/machine/podman.sock` and reads every job in `ci.yml`. **No job
has finished here yet.**

- **The newest job image does not work on this VM.** `ghcr.io/catthehacker/ubuntu:act-latest` is now Ubuntu 26.04, whose `tail` is a rewrite (uutils 0.10.0).
  `act` keeps a job's container alive with `tail -f /dev/null`, and that `tail` stops at once with "Permission denied". The next step then fails with
  "container state improper". The same command run by hand in the image fails in the same way, so the cause is not `act`'s options.
- **`act-24.04` was not tried to the end:** its download had not finished after nine minutes.
- **Use a clone with a branch checked out.** With a detached commit `act` repeats "unable to get git ref".
- **`matcher` needs the `changes` job first,** which asks GitHub for the last green commit. The `workflow_dispatch` event skips that question.
- **`hazard-log` runs only for a labelled pull request,** so it needs an event file.
- **The database job** publishes port 5432, which another project was using here. It was not run.

**Left:** `docs`, `matcher` and `api-db` on `act-24.04`. Pass `--container-daemon-socket -` so that a job cannot reach the Podman socket. Nothing is adopted.

## One definition per gate (LC-3, built 2026-11-15)

Each gate is one script, `scripts/gates/<name>.sh`, named as in `ci-local.sh`'s table. It changes to its own directory, so
it runs the same from anywhere, and both `ci.yml` (`run: sh scripts/gates/<name>.sh`) and `ci-local.sh` call it: 30
scripts. What a gate does can no longer differ between here and CI, though the machine, the tools installed (nextest,
for one) and the environment still can.

`scripts/check-gates.py` (the `docs-gates` gate) reads every `run:` step in `ci.yml`. Each one must call a gate script that
exists, or be listed in the check with its reason:
- **setup:** installing packages, the browser, podman-compose and gitleaks, deciding which jobs run, preparing CI's
  database;
- **GitHub only:** the secret scan, the two pull-request checks, `ci-ok`, the toolchain pin and pnpm audit;
- **CI only:** the two `podman compose` start-up checks, which need a clean runner's free ports.

It also fails when a gate script has no local twin, or a listed step no longer exists, so the list stays true.
`scripts/test_check_gates.sh` adds an inline gate, a call to a missing script and a stale entry to copies of the
workflow, and each fails. CodeQL and cargo deny are GitHub actions with no `run:` step and no local twin; the check
names them.

`ci-local.sh --full` gained the two coverage floors (`coverage-matcher`, `coverage-service`), which only CI ran before.
Since 2026-12-23 CI measures the service with every test and a database (`coverage-service.sh --database`, AD-35); the local run
measures the unit tests. They SKIP without `cargo-llvm-cov` (`cargo-tarpaulin` from 2026-11-17 to 2026-11-29).

Both Rust gates print the `cargo-llvm-cov` version, the floor and the LCOV line totals (AD-45).
Sum the lines hit (`LH`) and lines found (`LF`) across files in the artifact. Counting individual
`DA` entries can give a different denominator. The tool still enforces the floor before rounding.
Each source file must occur once after resolving path aliases, with one pair of nonnegative counts,
`LH <= LF` and a complete record. Reject an empty denominator. Show the five files with the most
uncovered lines (`LF - LH`, ties by path) so that QA-15 can prioritise tests. These figures include
test lines whenever LLVM includes them. They cannot establish production-only coverage.

**Production source lines (QA-15).** Both gates also report the physical Rust lines that LLVM
maps with `DA` in the crate's `src/` and the service's domain crate. Count each mapped line once
and count it as hit when its execution count is positive. Include zero-hit lines and keep production
items after test modules. Exclude test targets, benchmarks, examples, fuzz targets and only the
top-level `#[cfg(test)]` items recognised by the checked-arithmetic gate. Reject repeated lines,
out-of-range lines, unfamiliar test items, missing line data, a crate with no mapped production
lines and sources outside the checkout (including remapped copies). LLVM can attribute expanded code
to the Rust standard library. Only external Rust sources under the active compiler's
`$(rustc --print sysroot)/lib/rustlib/src/rust/library/` qualify for that exception. Validate those
records, retain them in the inclusive totals and list them separately from application code.
In production reporting mode every record with a positive `LF` must contain line data, including
records for the Rust library and test targets.
List project files without line mappings so that omissions are visible.
Report the five largest production gaps separately. This measures mapped lines only. Uninstrumented
code cannot be assessed from LCOV. The existing inclusive LLVM floors and totals still apply.

The coverage builds bypass the kache Rust wrapper even when invoked directly, because its path
remapping can count both the checkout and a second copy under `/src`. Direct runs clear the wrapper when the environment names kache or leaves the choice to Cargo. An explicitly selected alternative wrapper is preserved.

When Homebrew supplies the same Rust version as the repository pin but lacks `llvm-profdata`,
`cargo llvm-cov` can run all tests and then fail to merge profiles. If the pinned rustup toolchain
has `llvm-tools-preview` installed, select its matching utilities for the gate from the repository root.

```sh
compiler=$(rustup which rustc)
llvm_tools="$("$compiler" --print sysroot)/lib/rustlib/$("$compiler" --print host-tuple)/bin"
export LLVM_COV="$llvm_tools/llvm-cov" LLVM_PROFDATA="$llvm_tools/llvm-profdata"
sh scripts/gates/coverage-matcher.sh
```

## Speed spike (LC-8, run 2026-11-15)

**Where the time goes.** In CI's last full run (`d520ab6`) the API container image took **679 s**, a release build from
nothing on every push, and sets the wall time of a code push. Then the database tests (150 s), the FHIR validator (135 s)
and the API's database-free tests (100 s, of which the tests ran about 8 s; the rest builds and links over 50 test
binaries). Locally, a clean debug build of the service with `--timings` took 105 s by the clock and 658 s of compile time
over 554 units at a load of 18 to 29. The largest were `fhir-r5` (48 s), `fhir-r4` (43 s), the service's library test
build (40 s), `aws-lc-sys` (30 s) and `ring`, built twice (15 s each). Both TLS back ends were built then because `sqlx`
pulled `ring` and `reqwest` pulled `aws-lc-rs`. Since `authentication-verifier` 0.9.3 (2026-11-17) `reqwest` takes no
TLS provider of its own and `ring` is the only one, so `aws-lc-sys` and its 30 s were no longer built (they are again since 2026-12-04, PQ-3); these timings were
not re-measured after that change.

**Rebuild after an edit (measured 2026-11-17, one run, load average about 90 from other work on the machine).** After a
one-file change to a controller: the service library alone rebuilt in 109 s; the library and every test program in
240 s, wall clock, of which 83 build units took about 3,560 s of CPU between them, about 44 s for each of the ~80
integration test programs (at the time each file in `tests/` was built and linked separately). The domain
crate split (2026-11-17, [architecture](08-architecture.md)) spares the rules' share of the library; the test programs
accounted for most of that run's cost. See the later LC-15 measurements below. This was a busy machine.

**cargo-nextest: adopted.** It runs the same tests: 117 in the matcher, 553 in the service with the same 182 database
tests left out, and neither project has doc tests, which nextest does not run (`cargo test --doc` follows it anyway).

| Where | `cargo test` | nextest | Load or cache |
|---|---|---|---|
| Matcher, here, warm, three runs | 25 to 41 s | 15 to 22 s | load 18 to 24 |
| Service, here, warm, three runs | 10 to 12 s | 8 s | load 30 to 41 |
| Service in CI, build and run, cold, one run | 262 + 13 s | 274 + 11 s | no cache |
| Service in CI, build and run, warm, two runs | 130 + 9, 128 + 8 s | 105 + 12, 96 + 8 s | cache restored |

CI's API job now uses `cargo nextest run` then `cargo test --doc`. `ci-local.sh`'s `matcher-test` and `service-test`
use them when `cargo-nextest` is installed, and plain `cargo test` when it is not. The matcher's CI job was not
measured and is unchanged. Why the warm nextest build was faster is not known; one cold run showed no difference.

**cargo-nextest for the database tests: measured 2026-11-23, not the default.** The 214 `#[ignore]` database tests, one at a time on one database (a fresh local Postgres 18, warm build): `cargo test` 50 s, nextest 109 s, all 214 passing in both. Nextest starts a process, and the test boots the app, for every test; `cargo test` shares them. So the database gate stays on `cargo test --test-threads=1`, and `EPR_DB_RUNNER=nextest` (with the `database` profile in the service's `.config/nextest.toml`, which keeps one test at a time) is there to try. What nextest would give is isolation: each test in its own process, so a test that sets a process-wide setting cannot reach another. That was to matter for folding the test programs together (LC-15, QA-16 stage 3), but no test file calls `set_var` any more (2026-11-24): each boots its app with its own settings, so the isolation nextest gives is not needed to fold. Not measured: nextest with the database tests in parallel (they share one database, so that needs a database per test), and a cold run.

**mold: not adopted.** In CI, warm, the mold variants built in 123 s on both runs, no faster than `cargo test` and
slower than nextest alone; cold, mold took 325 s against 262 s. On macOS the system linker is used.

**sccache: not tried.** CI already restores the dependency build with `Swatinem/rust-cache` in every Rust job, so
sccache would cache what is already cached. Locally it would replace kache.

**The lever that is left** is the API image, about two thirds of a code push's wall time. A layer cache does not
survive between hosted runs, so it needs either a dependency layer kept in a registry, or the release binary built on
the runner with its cache and copied in. Both change how the image is built: task LC-14.

**Not measured:** two warm samples and one cold sample per variant on hosted runners, whose speed varies by tens of
seconds between identical runs. The spike ran on the branch `spike/lc-8` (workflow `speed-spike.yml`, run 43694245176,
three attempts), which was then deleted.

## A signed local gate record (LC-6, built 2026-11-15)

`sh scripts/ci-local.sh --full`, on a tree whose tracked files match HEAD, ends by writing
`target/ci-local/<commit>.json` and its signature, `<commit>.json.sig` (`scripts/gate-record.sh`). The record holds the
commit and its tree, the number of untracked files, the host's OS and architecture, the versions of rustc, cargo, node,
pnpm, podman, java and python, each gate's result, seconds and note, and `passed`, which is true only when every gate
passed (a run narrowed by `EPR_CI_ONLY`, or with a `SKIP`, never passes). Its `statement` reads:

> Self-attested, not a hosted build. This record says what one machine ran on one commit, signed with its author's
> key; it is not evidence for the hazard log or the safety case (OQ-LC3).

It is signed with git's `user.signingkey` by `ssh-keygen -Y sign` in the namespace `epr-ci-local`, so a signature made
for a commit or for anything else cannot stand in for it. A tracked file that differs from HEAD, or HEAD moving during
the run, writes no record. A failed signing keeps no new record and leaves an earlier one as it was.

`sh scripts/ci-local.sh --verify <commit>` finds the signer in git's `gpg.ssh.allowedSignersFile`, checks the signature,
checks that the record names that commit and its tree and carries the statement, then prints which gates passed.

**Acceptance, run 2026-11-15** on `d520ab6`, the tree clean: all 28 gates passed, the record was written and signed with
the maintainer's key, and `--verify d520ab6` printed "verified, signed by an allowed key; 28 gates, all passed" and the
statement. `scripts/test_gate_record.sh` (the `docs-gate-record` gate and a step of CI's docs job) uses a throwaway key
and repository and checks:
- a record verifies;
- one changed, copied to another commit, or signed by a key not on the list fails;
- a dirty tree is refused;
- a failed run names its gates;
- a signing failure leaves an earlier record verifying.

**Not done:** records stay in `target/`, which is not committed or published. A record shows that the key's holder ran
the gates, not that they would pass on another machine. Whether a record may ever count as safety evidence is OQ-LC3,
for the Clinical Safety Officer; until then it may not.

## CI runs only what a push needs (LC-7, built 2026-11-15)

A `changes` job in `ci.yml` lists the files changed and runs `scripts/ci-changes.sh` on them, which answers five
questions: does Rust need checking, the service's binary (LC-22), the UI, the iOS app, the Android app?

| Job | Runs when |
|---|---|
| Matcher, API, minimum Rust, cargo deny, coverage | Rust |
| API with Postgres, FHIR validator | The service, including the matcher source and manifest it builds |
| UI, pnpm audit | UI |
| iOS app (`mobile-swift`, on `macos-latest`) | iOS app: its directory, its gate scripts, `scripts/fetch-lily.sh` (MP-4) |
| Android app (`mobile-kotlin`) | Android app: its directory, its gate scripts, `scripts/fetch-lily.sh` (MP-4) |
| Container images | The service or UI |
| CodeQL | per language: Rust or UI (a skipped language still starts a runner for a few seconds) |
| Docs, secret scan, toolchain pin, hazard log, `ci-ok` | every push |

Files in a project's directory need that project. The UI's `src/` sets `ui` and `rust` (`service=false`), so the
service's risk and grief censuses run in `api` without running Postgres or FHIR. `scripts/load/` sets `rust` and `service`
and skips mobile runners. The chart trace fixture `scripts/load/chart.json` also sets `ui` (RV-33).
`operations/monitoring/` sets `rust` (skipping DB, FHIR, container and mobile). Documents
need none of the five, except the ones a project's tests read (`SECURITY.md`, `governance/personal-data-inventory.csv`,
`governance/production-readiness.md`, `governance/translation-review.md`, `operations/keycloak/`). Any file the script
does not know, such as a workflow or an unlisted script, sets all five.

With `--local-projects`, `scripts/ci-changes.sh` also prints the local `ci-local.sh` project names (`matcher`, `service`,
`ui`, `swift`, `kotlin`, `docs`) for a set of changed paths, deferring cross-project Rust census checks for UI/matcher-only
changes to GitHub Actions CI so local UI edits do not compile Rust. (`--needs-script-docs` reports whether script
harnesses, hooks, workflows, monitoring or tutorials changed.)

**Locally (MP-4).** `ci-local.sh` knows the projects `swift` and `kotlin`: `mobile-swift-test` and `mobile-kotlin-test` run
in `--fast`, the two builds in `--full`. A machine without Xcode, or without a JDK and the Android SDK, shows those gates
as SKIP with the reason, which fails the run as any skip does. The pre-push hook adds `swift` or `kotlin` when the push
touches that app, its gate scripts or the Lily pin.

**A renamed file counts under both names (RV-64).** Every list of changed paths, in `ci.yml`, `ci-local.sh` and both
hooks, uses `git diff --no-renames`: git's rename detection lists only the new name, so a file moved out of a project
skipped that project's jobs. `scripts/test_ci_changes.sh` fails on a list without the option.

**What a push is compared with.** For a push it is the last commit on the branch whose CI passed, not the commit
before it: a newer push cancels a run in progress (20% of runs, LC-1), and comparing with the previous commit would
then never check the cancelled run's files. For a pull request it is where the branch left its base. A nightly run
(03:17 UTC), a manual run, or a branch with no green commit runs everything. The nightly run catches what no file shows,
such as a new advisory for a locked crate or a changed base image. The concurrency group names the event, so a push
does not cancel the nightly run.

`ci-ok` waits on `changes` as well as every job, and stays the single required check. Its rule is `scripts/ci-ok.py`, a list
of what may pass (AD-4, 2026-12-22): `success`, or `skipped` for a job the `changes` job left out. Any other result fails it,
`abandoned` (a job that never got a runner) and words GitHub adds later included; `changes` itself must succeed, and
must answer `true` or `false` for each project. Its step runs with `set -euo pipefail`, so a `git diff` or a
classifier that fails is not hidden by the `tee` after it (RV-65).

**A failed night is reported (AD-3).** The `nightly-report` job (`scripts/nightly-report.sh`) opens one issue, "The nightly CI
run is failing", names the jobs, comments on it each failed night and closes it when a night passes. The try-it gate runs the
tutorials even when the browser tests before them fail.

**Matcher changes (LC-22, RV-24).** The API and domain build the local matcher so the initial correction reaches FHIR.
The service image copies its manifest and source. Changes to either select the service locally and in CI, including
database, FHIR and image jobs. The matcher's standalone lock file, tests and tutorial do not affect the service build.
The service lock file controls its transitive dependencies.

**Known inputs of the docs job (LC-20, 2026-12-10).** A project's own `CHANGELOG.md`, the generators
(`scripts/generate-*.sh`, `scripts/generate-*.py`) and the docs gates (`scripts/gates/docs-*`) are named in a rule of
their own that sets nothing, above the project directories and the catch-all. Before that a handoff commit (a
changelog, `generate-status.sh` and its output) compiled every project and built both containers.

**Keeping it honest.** `scripts/test_ci_changes.sh` (the `docs-ci-changes` gate and a step of CI's docs job) has fixed
cases, and a census. It finds every file a project's tests or source name outside the project's own directory, as a
`"../path"` literal or a `join("dir/...")` from the repository root, and fails unless a change to that file runs the
project that reads it. It found 10 such files, among them one a hand-made list had missed: a UI test reads the
service's `electronic-patient-record-domain/src/adjustments.rs`. Run with `SECURITY.md` dropped from the list, it failed.

**Measured 2026-11-15.** The documents-only push `792d5dc` ran the docs, secret-scan, toolchain and `changes` jobs, two
CodeQL runners that skipped their steps, and `ci-ok`; the 11 build and test jobs were skipped. It took **0.6
job-minutes and 18 s** of wall time, and `ci-ok` passed. The full run just before it (`3bf1757`, which changed the
workflow, so everything ran) took 35.6 job-minutes and 10.1 min; LC-1's median was 42.3 and 13.4. Over the last 200
commits on `main`, `ci-changes.sh` sorts 22 as documents only (11%), 99 as Rust only, 10 as UI only and 69 as both.
From that run's job times, the saving is about 35 job-minutes on a documents-only push, 3.7 on a Rust-only push (the
UI job, pnpm audit and CodeQL for JavaScript) and about 21 on a UI-only push. That is **about 6.8 job-minutes a push on
average, some 16% of LC-1's median**. The wall time of a code push does not change: the container build still sets
it. The estimate takes one run's job times as typical and the last 200 commits as the future mix.

**Not done:** the census sees only literal paths; a path built at
run time would escape it, and the nightly run is then the backstop.

## A preflight (LC-12, built 2026-11-15)

`sh scripts/ci-local.sh --full` first runs `scripts/preflight.sh`, which checks the traps that have failed a full run
here, reports every one it finds with the command that fixes it, and stops the run with exit 3 before any gate runs.
`EPR_CI_SKIP_PREFLIGHT=1` skips it. `--fast` does not run it: none of its gates meets these traps.

| Check | Fails when | Fix it names |
|---|---|---|
| Browser test port | `PW_PORT` (default 4183) is in use | a free `PW_PORT`, or `lsof` to find what listens |
| Throwaway Postgres port | `EPR_CI_PG_PORT` is set and in use | unset it, or a free port |
| A given Postgres | `DB_URL` names a port on this machine with nothing listening | start that server, or unset `DB_URL` |
| FHIR validator | `java` is on `PATH` and the pinned jar is not cached | `sh scripts/fhir-validator.sh` |
| Podman VM clock | more than 30 s from the host's | `podman machine ssh "sudo date -u -s @$(date -u +%s)"` |
| Podman VM memory | under 16,000 MB | `podman machine set --memory 32768` (stops every container) |
| Podman VM disk | under 20 GB free on `/var` | `podman system prune`, after reading what it lists |

A check whose tool is missing (no `podman`, no `java`) passes, because that gate already shows as `SKIP`. On Linux,
where Podman has no VM, the three VM checks do not run. Redis is not checked: no local gate uses it.

`scripts/test_preflight.sh` breaks each condition on purpose, with a listener it starts holding a port and faked VM
readings, and expects exit 3 and the named fix; a good machine must pass, a macOS-style `java` stub that fails `-version`
must not require the validator jar, and two problems must both be reported. It is
the `docs-preflight` gate and a step of CI's docs job. Run against a preflight whose clock check never fired, it failed
twice. With port 4183 really taken, `--full` stopped in 1 s with the message and exit 3. The whole preflight takes about
1 s on this machine.

Java availability checks in `scripts/ci-local.sh` and `scripts/preflight.sh` run `java -version` rather than relying on
`command -v java` alone (on macOS `/usr/bin/java` is an OS stub that exits non-zero when no JDK is active on `PATH`).
When `JAVA_HOME` is unset and `java -version` fails, `mobile-kotlin-test.sh`, `mobile-kotlin-build.sh` and `have_android`
also check the standard macOS Homebrew (`openjdk`) and Android Studio (`jbr`) JDK locations, matching the existing
`ANDROID_HOME` fallback.

**Not done:** the thresholds (30 s, 16,000 MB, 20 GB) are judgements from the failures seen, not measured limits. The
VM checks were tried only on macOS with `applehv`. A remote `DB_URL` is not checked; the database gates find it.

## A pre-push hook (LC-5, built 2026-11-14; smoke default and ci-changes classifier, LC-23, 2026-12-18)

`.githooks/pre-push` classifies the files changed between the remote's commit (or `merge-base` with `origin/main` for a
new branch) and the local commit via `scripts/ci-changes.sh --local-projects`, adds `docs` whenever commits are pushed,
and runs `sh scripts/ci-local.sh --smoke` by default (`EPR_PRE_PUSH_MODE=smoke|fast|full|off`; `scripts/install-hooks.sh`
installs it with the pre-commit hook). A deleted branch, or a push with no new commits, checks nothing. When the remote's
commit is not in the clone (fetch first), every project is checked. `git push --no-verify` or `EPR_PRE_PUSH_MODE=off`
skips it once.

**Mirror deduplication (LC-23).** Pushing to `origin` across the three configured `pushurl` mirrors (GitHub, GitLab,
CodeFloe) invokes `.githooks/pre-push` once per destination. The hook hashes `mode`, `EPR_SMOKE_SCRIPT_TESTS`,
`EPR_CI_ALLOW_SKIP`, `EPR_CI_KEEP_CACHE`, `HEAD`, `git status --porcelain`, `git diff --binary HEAD`, untracked file
hashes, and `.private-identifiers.local` (when present) into `target/ci-local/pre-push.stamp` alongside the verified
projects (`EPR_PRE_PUSH_NO_CACHE=1` bypasses it). When a subsequent mirror push shares the exact same fingerprint:
- if all needed projects are already stamped, the hook skips the duplicate run;
- if an older mirror needs extra projects, only the missing delta projects run and the union is recorded;
- a failed gate leaves no new stamp, and any working-tree, `HEAD`, or mode change invalidates it.

`ci-local.sh` takes the selection as `EPR_CI_ONLY` (`matcher`, `service`, `ui`, `docs`, space-separated). A gate left
out shows in the table as `off`, so a narrowed run never reads as a whole one, and an unknown project is refused (exit 64).

It checks the working tree, not the pushed commits. With uncommitted changes in a checked project it says so, because
a pass is then about files the push does not carry.

**Acceptance, run 2026-11-14.** A badly formatted function added to the matcher's `src/lib.rs`, with a push of a
commit that touches the matcher: `matcher-fmt` failed (and `matcher-clippy`, on the unused function), and the hook
exited 1 in 55 s. Measured with every project selected and the build caches warm, at a load average of 80: 107 s, of
which the matcher's tests were 50 s. After a dependency change the service's clippy and tests rebuild; that took
about 270 s in the `--full` run of the same day. `scripts/test_pre_push.sh` checks the selection in a throwaway
repository, plus `EPR_CI_ONLY`, and is the `docs-hooks` gate here and a step of CI's docs job. It was run against a
broken hook (an unknown remote commit checking nothing) and failed.

**Not done:** the hook does not stash uncommitted changes, so it can pass on files the push does not carry, or fail on
them. A push of tags alone checks the files the tag's commit brings, like a branch. Nothing measured a cold build on a
fresh clone.

| CI job | Here |
|---|---|
| Matcher, API, UI, docs, FHIR validator, API database tests | The same gates, except that UI unit tests run without the coverage report |
| Minimum Rust (`rust-msrv`, QA-8) | The same gate, in `--full` only (another toolchain's build); it installs the toolchain when missing |
| Container images | Built. **Not** the checks that the API refuses to start with no keys and demands a token |
| `cargo deny`, CodeQL, `pnpm audit`, the secret scan, the coverage floor, the fresh clone, the two hazard-log pull-request checks | GitHub only |


1. **Tier 1 becomes one command and a hook** (`scripts/ci-local.sh --fast` on pre-push; `--full` before a batch of pushes), against a scratch database, with a preflight for the known local traps.
2. **Tier 2 stays on GitHub as the independent check**, trimmed so it does not repeat work that cannot change (path filters, heavy jobs on `main` or nightly).
3. **A local pass is a convenience and a self-attested record, never the release build** and not clinical-safety evidence until OQ-LC3 is answered.
4. **GitHub being down must delay a release, not block it**: a written by-hand release route and a second remote of the source.

## Options considered

The table is in [plan.md §26.3](../plan.md): local gates (do first), one definition per gate (after), trimming GitHub (do), `act` (spike), a self-hosted GitHub runner (**not adopted**), Forgejo with a Podman runner (spike, if a second forge is acceptable), Woodpecker (not assessed), Dagger (defer), faster builds (measure first).

## What a local pass proves, and what it does not

- It proves the gates passed **on that machine, at that commit, with a clean tree** if the record says so. It does not prove they pass on x86-64 Linux, on a fresh clone, with a fresh database or with the pinned tool versions of CI.
- It is **self-attested**: the author runs the script and holds the key. Sources on SLSA say a self-hosted build does not reach Build Level 2 by itself; the project does not claim SLSA.
- The clean-room jobs (`fresh-clone`, `secrets`, `deny`, CodeQL, the container build) stay on GitHub.

## A scan for private identifiers (LC-17, built 2026-12-02)

A public repository holds no private identifiers: no person's name or email address outside the places that must carry one
(the `LICENSE`, `CODEOWNERS`, a commit's author line and a `Co-Authored-By` trailer), no home-directory path, machine or host name,
internal URL, account or tenant id, or personal token. A secret scanner (gitleaks) finds credentials; it does not find these.

1. **A scan before each commit.** `scripts/check-private-identifiers.py` searches the added lines of the staged diff (and, with `--all`, every tracked file) for the patterns in `governance/private-identifiers.txt`: one regular expression per line with a reason above it (a pattern with none is refused). The list holds patterns, never a value that is itself private; a deployment adds its own names to a local,
   untracked file that the script also reads (`.private-identifiers.local`, in `.gitignore`).
2. **Where it runs.** The pre-commit hook runs it on the staged files; `ci-local.sh --fast` runs it as the gate `docs-private-identifiers`
   on the tree; CI runs it as a step of the `docs` job (which `ci-ok` needs). A finding fails and the output names the file, the line and the reason, never the matched text. An allowed match is listed in
   `governance/private-identifiers-allowed.txt` as `path glob | matched text | reason | date`, and a line missing any of the four is refused. Lock files are not scanned. `scripts/test_check_private_identifiers.py` seeds each rule in a scratch repository.
3. **Never weakened to get green.** A pattern is not removed because it matches; the match is removed from the file or listed with a reason.
4. **What it cannot do.** It finds what the list names. A private identifier nobody listed passes. History already pushed is not rewritten by it:
   a finding in history is a decision for the maintainer (a rewrite changes every hash), recorded and not made by the scan.

**Built 2026-12-02:** the script, its test, the list (home paths, email addresses outside reserved example domains, RFC 1918 addresses, internal host names), the allow list, the gate, the hook line and the CI step. The first run over the tree found 54 matches, none a person's name or home path: 24 are the maintainer's published contact address, the rest example addresses, Podman's default bridge and file names; each is listed with a reason. **Not done or not verified:** the list is generic, so a person's name, a host name or an account id that nobody listed passes (they go in the untracked `.private-identifiers.local`, which only the maintainer can fill); git history and commit messages were not scanned; GitHub CI has not run the new step.

## Not adopted

*(Filled by LC-13.)* A self-hosted GitHub runner on the public repository: GitHub says such runners "should almost never be used for public repositories"; the runner still depends on GitHub dispatching jobs, which failed for self-hosted runners on 19 to 20 July 2026; the per-minute fee for self-hosted use is postponed, not cancelled. Reopen if the repository becomes private.

## Not done, not verified

The baseline (LC-1), every spike (LC-8 to LC-10) and every speed-up are unmeasured. Service-container support in `act`, Forgejo and Woodpecker, hosted-runner prices, the licence terms of running CodeQL locally and the effect of arm64 against x86-64 on our tests were not checked.

**Service test programs (LC-15, 2026-12-29).** The [manifest](../electronic-patient-record-service-with-rust/Cargo.toml)
lists three integration targets. `main` shares a process across the ordinary tests, including the feed and login tests.
`metrics` checks the behaviour before authentication is initialised, so it runs separately. `fhir_validator` needs Java
and its own gate. The [target census](../electronic-patient-record-service-with-rust/tests/test_targets.rs) checks every
test file has exactly one home.

**Queue isolation (AD-43, LC-24).** An audit-refusal test can leave an accepted export in the shared queue.
The two workers testing a single claim need a migrated database of their own. The test must still prove that
exactly one worker gets the job, and that only the current, unexpired claim can complete or fail it.
Running the two tests together must give the same result as running them separately.

The following measurements predate this layout.

**Test programs folded, and what it saved (measured 2026-11-24).** The service went from 44 test programs to two at that time (`suite` and `fhir_validator`). After a one-line edit to `src/lib.rs`, rebuilding every test program with the compile-cache wrapper off took 26.3 s wall and 86.8 s CPU, against 28.7 s and 121.3 s with 16 programs earlier the same day (measured at 3 programs; `mllp_feed` has joined the suite since). So the wall-clock saving from the last 13 programs was about 9%, and the CPU saving about 28%: the link is not the whole cost, and the library itself, rebuilt for every test, is most of it. The 273 s figure from 2026-11-23 was a different measurement (a cold rebuild) and is not comparable. Not measured: a cold rebuild of the folded layout, or the effect on `cargo test` startup of one larger program.

## Fingerprint sharing and pure-CPU test speed-ups (LC-26, built 2026-12-18)

Measured on macOS (`arm64`) before and after `LC-26`:

- **Clippy fingerprint sharing (`RCA-ENF-1` in crate roots).** Passing the 16 arithmetic, conversion and allow-attribute `-D` flags only on the CLI in `service-clippy-arithmetic.sh` and `matcher-clippy-arithmetic.sh` invalidated Cargo's fingerprint cache against `service-clippy.sh` and `matcher-clippy.sh` on every consecutive run (`11.24 s` + `13.70 s` real, `3.24 s` user CPU on the service; `43.00 s` + `0.51 s` real on the matcher). Moving those 16 lints into `#![cfg_attr(not(test), deny(...))]` in the library crate roots (`src/lib.rs`, `electronic-patient-record-domain/src/lib.rs`, matcher `src/lib.rs`) and `#![deny(...)]` in the binary entrypoints (`src/bin/main.rs`, matcher `src/main.rs`) keeps tests exempt (`RCA-SCOPE-4`) while letting both clippy gates run with `-D warnings`: warm consecutive runs dropped to **`0.41 s` + `0.41 s` real (`0.23 s` user CPU, zero crates re-checked)** on the service and **`0.24 s` + `0.21 s` real (`0.08 s` user CPU, zero crates re-checked)** on the matcher.
- **`CC`/`CXX` environment stability in `scripts/ci-local.sh`.** Instead of unconditionally exporting `CC=/usr/bin/cc` and `CXX=/usr/bin/c++` (which triggered `cc-rs` `rerun-if-env-changed=CC` rebuilds of native dependencies whenever alternating with shell `cargo` runs), `ci-local.sh` now unsets `CC`/`CXX`/`HOST_CC`/`HOST_CXX` only when they reference `kache`, and originally unset `RUSTC_WRAPPER`. Since 2026-12-28 the runner explicitly clears it (LC-29).
- **Policy matrix test allocations (`electronic-patient-record-domain`).** `policy::tests::invariants_hold_across_the_whole_matrix` exercises all 8,093,952 cells (150,864 allows, now pinned); hoisting `Request` construction outside the inner 4 loops, reusing one `BreakGlass` allocation, borrowing `Obligation::Mask` without cloning a `BTreeSet` per cell, and formatting diagnostic strings lazily cut the warm test from **`13.37 s` (`4.85 s` user CPU, test `11.11 s`)** to **`3.07 s` (`1.24 s` user CPU, test `1.48 s`)**.
- **Matcher test optimization.** Adding `[profile.dev.package."*"] opt-level = 2` and `[profile.test] opt-level = 1` (`overflow-checks = true`) in `electronic-patient-record-matcher-with-rust/Cargo.toml` and checking upper-triangle pairs (`&people[i..]`) in `matching::compare_is_symmetric_over_a_grid` cut warm `matcher-test.sh` from **`53.36 s` (`22.67 s` user CPU)** to **`4.30 s` (`3.55 s` user CPU)** across all 157 tests.
- **Pure non-DOM Vitest suites on Node.** Adding `// @vitest-environment node` to 51 more pure TypeScript unit test files (keeping `hooks-server.test.ts`, `i18n-server.test.ts` and DOM/Svelte suites on `jsdom`) cut `ui-unit.sh --coverage` from **`43.19 s` (`40.54 s` user CPU)** to **`37.56 s` (`26.55 s` user CPU)** with identical 78 passed / 1 skipped files, 882 passed / 2 skipped tests, and 99.45% line / 96.27% branch coverage.
- **Status generator.** Replacing the 122-`grep` subprocess loop in `scripts/generate-status.sh` with a single `awk` pass cut `--check` from **`1.81 s` (`0.45 s` user)** to **`0.87 s` (`0.17 s` user)**.

**Not done:** `opt-level = 1` was not turned on for `[profile.test]` in `electronic-patient-record-service-with-rust/Cargo.toml` (where 450+ dependencies and `fhir-r4`/`fhir-r5` would increase test compile time); `service-database.sh` sharding (`LC-24`) was not measured.

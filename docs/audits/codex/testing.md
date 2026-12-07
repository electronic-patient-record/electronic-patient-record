# Faster test automation

**7 December 2026 · source revision `2364c86d3`**

For local browser debugging, keep a preview of the current build running on a dedicated port. One focused Chromium test fell from **11.68 s to 1.02–1.11 s** with the existing configuration. For hosted CI, start with the change selector. A status-generator and changelog edit recently triggered a **13 min 59 s** run, including both mobile builds, both images and database tests. Speeding up the test bodies alone would leave most of that wait. [Playwright configuration](../../../electronic-patient-record-ui-with-svelte/playwright.config.ts#L30) · [Change-selection job](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47749738053/job/146399593417)

## Where CI spends its time

I compared six consecutive successful pushes to `main` immediately before the dated audit, from 5 to 7 December. Workflow wall time is creation to completion. Each job or step below uses its own start and finish timestamps. Jobs overlap, so their durations cannot be added to predict the wait. [First run](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47515040545) · [Second](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47542373864) · [Third](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47545195218) · [Fourth](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47718137067) · [Fifth](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47747471365) · [Sixth](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47749738053)

| Measurement | Runs | Median | Range |
| --- | ---: | ---: | ---: |
| Whole workflow | 6 | 11 min 48 s | 9 min 18 s–14 min 16 s |
| Rust CodeQL job | 6 | 11 min 04 s | 9 min 00 s–12 min 50 s |
| Build API image step | 6 | 10 min 28 s | 7 min 47 s–12 min 47 s |
| Run database gate step, including Cargo build time | 6 | 3 min 46 s | 2 min 25 s–4 min 10 s |
| Run browser gate step, including production build | 5 | 2 min 55 s | 2 min 38 s–3 min 41 s |

The container job was the longest job on four pushes and Rust CodeQL on two. The UI job was selected on five. This sample measures successful pushes only. It gives no estimate for queue delays, flaky retries or the nightly run.

## Highest return for hosted CI

1. **Give known documentation inputs an explicit rule.** In `31ea7cf04`, the only executable change added `HO` to the task prefixes in `scripts/generate-status.sh`. That script falls through to “run everything”. The service changelog independently selects Rust because its project-directory rule precedes the Markdown rule. Classify these exact paths according to their consumers. Keep the generator check and the release-note checks that read changelogs. Add the actual five-file diff to the classifier fixtures, and keep the unknown-path fallback and the last-green-commit comparison. The later audit-only push, a reference point for the docs path, passed CI in **30 s**. The difference is an opportunity on this class of changes. [Generator check](../../../scripts/gates/docs-status.sh#L5) · [Classifier](../../../scripts/ci-changes.sh#L50) · [Classifier tests](../../../scripts/test_ci_changes.sh#L28) · [Audit-only run](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47804209852)

2. **Separate matcher changes from service binary and image changes.** The matcher 0.10.0 release changed the matcher manifest, lockfile and documentation. Its CI still spent **635 s** building the service image and **225 s** running the service database gate. That image builds the published matcher named in the service lockfile. The service also has source and licence census tests that read the local matcher, so give those tests an explicit route. First replay recent diffs in a classifier test covering a matcher-only release, a service lockfile update, migrations, a cross-project census input, and a workflow change. Keep matcher tests, coverage, MSRV, dependency checks and Rust analysis on changes that require them. A matcher-only optimization can save many runner-minutes while Rust CodeQL still determines wall time. [Matcher release run](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47747471365) · [Image build inputs](../../../electronic-patient-record-service-with-rust/Containerfile#L25) · [Cross-project source census](../../../electronic-patient-record-service-with-rust/tests/risk_field_census.rs#L65) · [Licence census](../../../electronic-patient-record-service-with-rust/tests/licence_files.rs#L28)

3. **Run the existing LC-14 experiment for actual service changes.** The Containerfile copies service sources before its first release compilation. A changed source line invalidates that compile layer. Compare the current Podman build with a reusable dependency layer, keeping the final locked build, migrations, runtime libraries, packs and compose smoke tests. Benchmark the same commit with an empty cache, a warm cache after a source-only edit, and a lockfile change. Record image-step seconds, container-job seconds, and time to `ci-ok`. The median image step was over ten minutes, but a faster image can only save wall time until another required job finishes last. [LC-14 acceptance](../../../tasks.md#L1332) · [Compile layer](../../../electronic-patient-record-service-with-rust/Containerfile#L47) · [Container checks](../../../.github/workflows/ci.yml#L355)

## Faster feedback while editing

**Reuse the UI preview for changes to a browser test.** From the UI directory, build once, start the preview in one terminal and run the focused test in another on the same unused port. Rebuild and restart the preview after changing application source. Keep the CI gate’s fresh build and both theme projects. The measurement used the same checkout, Chromium project, one worker, and “an empty search sends nothing and says why”. One build-and-test run took 11.68 s. The two repeats against the same build took 1.11 s and 1.02 s end to end. No product or configuration edit is needed. [Preview reuse](../../../electronic-patient-record-ui-with-svelte/playwright.config.ts#L30) · [Full browser gate](../../../scripts/gates/ui-browser.sh)

```sh
# Terminal 1, from electronic-patient-record-ui-with-svelte
pnpm run build && pnpm exec vite preview --port 4297 --strictPort

# Terminal 2, from the same directory, with CI unset
PW_PORT=4297 pnpm exec playwright test --project=chromium --workers=1 \
  --grep 'an empty search sends nothing and says why'
```

**Run pure Vitest files under Node.** The suite defaults to jsdom. I compared eight files under both environments with two workers and the same test selection. All **62 tests** passed on each of six runs. End-to-end times were **2.18, 1.62, 1.67 s** for jsdom and **1.32, 0.87, 0.88 s** for Node, alternating the order across pairs. That is a **47% lower median** for these files. Opt the measured files into the Node environment individually, retain jsdom for component and DOM tests, and compare full-suite coverage and test counts before widening the change. This experiment used a local warm dependency installation and omitted coverage. [Vitest default and coverage floors](../../../electronic-patient-record-ui-with-svelte/vite.config.ts#L47)

```sh
# From the UI directory. Repeat with --environment=jsdom.
pnpm exec vitest run --maxWorkers=2 --environment=node \
  tests/unit/{data-age,next-link,axe-route-coverage,translation-register,no-api-error-text,links-use-localize-path,theme-contrast,locales}.test.ts
```

**Pay for local pre-push checks once per verified push.** On this checkout, one `git push origin main` sent the dated audit to four configured destinations and invoked the same docs gates four times. An independent docs-only fast run summed to **26 s** across the 15 gates. Prefer one checked primary push followed by mirroring of that exact commit if the hosting arrangement permits it. If independent local pushes are required, reuse a result only within the same push operation after checking that the tree, tool inputs and required gate set still match. Remotes at different base commits can require different checks. Test that case, a failed primary gate, and a mirror retry before changing the hook. This benefit depends on the clone’s push configuration. [Hook project selection and gate invocation](../../../.githooks/pre-push#L40) · [Hook fixtures](../../../scripts/test_pre_push.sh#L55)

## Next experiment for the database suite

On the matcher release run, the main integration binary alone took **131.07 s for 294 passing database tests** within the 225 s database gate. Try two processes on the same runner after compiling once. Give each process its own initialized scratch database, keep tests serial within each process, and partition the discovered ignored test names by measured duration. Include every database test binary, retain the FHIR validator’s separate gate, and give fixtures that bind ports or start child services independent resources. Compare the union of executed test IDs against the unsharded baseline, then compare elapsed time over repeated identical runs. This experiment can shorten database feedback even on pushes where images or CodeQL finish later. [Measured database job](https://github.com/electronic-patient-record/electronic-patient-record/actions/runs/47747471365/job/146392550759) · [Runner and exclusions](../../../scripts/gates/service-database.sh#L9) · [Scratch database helper](../../../scripts/scratch-db.sh#L60)

The earlier speed study already timed serial nextest at 109 s against 50 s for Cargo on the then-current database suite. The current service manifest also has only three explicit integration targets. Measure isolated database execution before spending time on a runner switch or another round of binary consolidation. [Prior measurements](../../../spec/local-ci.md#L129) · [Current test targets](../../../electronic-patient-record-service-with-rust/Cargo.toml#L129)

Only the focused browser and Vitest improvements above were timed as alternatives. Classifier refinements, image caching, mirror changes and database partitioning are proposals. Adoption should compare the same inputs, record both total runner time and time to the last required check, and account for failures and skipped tests alongside the timing.

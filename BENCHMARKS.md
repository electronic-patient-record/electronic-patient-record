# Benchmarks

## Chart open on 27 December 2026

The [browser trace test](electronic-patient-record-ui-with-svelte/tests/e2e/patients.spec.ts) checks the
[18 requests](scripts/load/chart.json) made for a current record without a photo or amendment requests.
Four start together. The identity response starts the other fourteen.

On a heavily loaded shared laptop, two workers completed 48 opens in the 60-second smoke step, with zero
failed opens. Median latency was 2,309 ms and p95 was 4,157 ms, above the 1,000 ms target. The smoke
profile checked failures only. The database sampler saw 1,001 advisory-lock waits. A high number of
concurrent builds ran on this host, so the run cannot isolate the service's own cost.

The [raw run](scripts/load/results-2026-12-27/chart-smoke.json) used four synthetic patients, no warm-up
and the local release binary built on 24 December. The recorded commit identifies the checkout at measurement
time. The new harness was uncommitted. Reproduce the workload with
`sh scripts/load/run-local.sh --profile smoke --warmup 0 --seconds 60 --seed-patients 4 --scenarios chart-open`.

## Historical measurements with the earlier eight-request chart

**One laptop run on 2026-11-15. Not a capacity claim.** Nothing here says what a deployment can carry; it says what
this build did on one machine, with one client on the same machine. How the numbers are made, and what each one
leaves out, is [performance testing](spec/performance-testing.md). Raw results: `scripts/load/results-2026-11-15/`.

| | |
|---|---|
| Build | release profile of commit `46fdc48` plus the uncommitted harness and benchmarks of the commit that adds this page (no service code differed) |
| Machine | Apple M4 Max, 16 cores, 128 GiB; Postgres 18 from mise on the same host (a throwaway server, not the Podman VM) |
| Service | `sh scripts/load/run-local.sh`: `container-dev` (login off), pool 20 (2 minimum), log level `warn`, hash-chained audit on and unkeyed, a scratch database per run |
| Client | `scripts/load/run.mjs`, Node 26, on the same host |
| Data | 200 seeded patients, each with an allergy and three heart rates, plus whatever the write steps added |

## Load: the standard profile

Each step: 2 s of warm-up, then 10 s counted, three times; the median of the three is shown. Every response was a
success; no request failed.

| Scenario | Workers | Per second | p50 ms | p95 ms | p99 ms | Spread of p95 over the three |
|---|---|---|---|---|---|---|
| Register a patient | 1 | 141 | 6.4 | 11.9 | 24.4 | |
| Register a patient | 8 | 84 | 85.9 | 183.0 | 266.5 | |
| Register a patient | 32 | 90 | 336.6 | 411.8 | 468.8 | 368 to 433 |
| Open a patient's identity record | 1 | 202 | 3.6 | 11.1 | 26.2 | |
| Open a patient's identity record | 8 | 1,198 | 5.7 | 14.6 | 19.2 | |
| Open a patient's identity record | 32 | 1,251 | 21.4 | 46.1 | 58.7 | 45 to 49 |
| Search by family prefix | 1 | 81 | 12.1 | 14.9 | 16.8 | |
| Search by family prefix | 8 | 530 | 13.6 | 25.2 | 36.7 | |
| Search by family prefix | 32 | 701 | 42.9 | 80.7 | 122.1 | 68 to 90 |
| **Chart open** (8 reads side by side) | 1 | 118 | 8.0 | **12.4** | 16.3 | |
| **Chart open** | 8 | 168 | 46.5 | **67.9** | 80.0 | |
| **Chart open** | 32 | 152 | 205.2 | **289.0** | 341.8 | 267 to 373 |
| FHIR Patient read | 1 | 192 | **4.4** | 9.4 | 18.6 | |
| FHIR Patient read | 8 | 860 | **8.1** | 21.0 | 33.2 | |
| FHIR Patient read | 32 | 933 | **32.5** | 47.5 | 53.4 | 45 to 73 |
| FHIR Patient search | 1 | 22 | 40.0 | 119.8 | 185.3 | |
| FHIR Patient search | 8 | 148 | 56.8 | 94.8 | 143.0 | |
| FHIR Patient search | 32 | 266 | 109.3 | **247.7** | 292.6 | 209 to 320 |
| Compare two records | 1 | 332 | 2.8 | 4.5 | 9.6 | |
| Compare two records | 8 | 1,012 | 7.2 | 14.2 | 20.6 | |
| Compare two records | 32 | 1,100 | 28.5 | 41.4 | 54.8 | 40 to 47 |
| Record a vital sign | 1 | 266 | 3.5 | 6.2 | 8.2 | |
| Record a vital sign | 8 | 961 | 8.0 | 13.6 | 22.2 | |
| Record a vital sign | 32 | 3,346 | 9.3 | 12.8 | 22.7 | 12 to 38 |
| Record an allergy | 1 | 402 | 2.5 | 2.8 | 3.0 | |
| Record an allergy | 8 | 992 | 3.5 | 28.8 | 104.8 | |
| Record an allergy | 32 | 202 | 149.6 | 346.2 | 398.4 | 236 to 374 |

**Against NFR-2** (`scripts/load/budgets.json`): chart open p95 is within 1 s at every level (289 ms at 32 workers);
search p95 is within 200 ms at every level (81 ms at 32). **Two budgets broke at 32 workers:** FHIR read p50 was
32.5 ms against 10 ms (it met it at 1 and 8 workers), and FHIR search p95 was 248 ms against 200 ms. NFR-2 names no
load, so the harness holds every budget at every level; whether 32 clients at once is the case NFR-2 means is open.

## Load: one core, 2 GiB and a 3G link

**One run on 2026-12-19 (QA-6). Not a capacity claim.** `sh scripts/load/low-resource.sh`: the service's own image, built from
`f00b2411a`, and PostgreSQL 19 together in one Podman pod held to one CPU and 2 GiB, on the Apple M4 Max above. First with the client close by,
then over a link of 1,600 kbit/s down, 768 up and 300 ms for a round trip, shared by every worker. Each link had a new database of 200 patients. The steps are
10 s, three times, and the median is shown. Raw results: `scripts/load/results-2026-12-19/`.

| Scenario | Workers | Per second, near | p50 ms, near | p95 ms, near | Spread of p95 | p50 ms, 3G | p95 ms, 3G | Spread of p95 |
|---|---|---|---|---|---|---|---|---|
| Register a patient | 1 | 223 | 4 | 6 | 5 to 7 | 320 | 333 | 327 to 335 |
| Register a patient | 4 | 294 | 13 | 20 | 16 to 20 | 321 | 334 | 328 to 339 |
| Open a patient's identity record | 1 | 249 | 4 | 5 | 5 to 6 | 324 | 352 | 338 to 358 |
| Open a patient's identity record | 4 | 528 | 4 | 46 | 42 to 47 | 322 | 338 | 336 to 363 |
| Search by family prefix | 1 | 60 | 16 | 20 | 20 to 21 | 325 | 334 | 334 to 336 |
| Search by family prefix | 4 | 69 | 83 | 93 | 93 to 94 | 325 | 335 | 333 to 537 |
| Chart open (8 reads side by side) | 1 | 73 | 9 | 41 | 38 to 44 | 347 | 364 | 364 to 381 |
| Chart open (8 reads side by side) | 4 | 77 | 56 | 81 | 80 to 82 | 344 | 364 | 354 to 371 |
| FHIR Patient read | 1 | 222 | 4 | 6 | 6 to 6 | 321 | 328 | 325 to 399 |
| FHIR Patient read | 4 | 385 | 5 | 53 | 53 to 54 | 321 | 470 | 370 to 529 |
| FHIR Patient search | 1 | 57 | 17 | 24 | 20 to 25 | 330 | 471 | 343 to 624 |
| FHIR Patient search | 4 | 67 | 84 | 93 | 92 to 94 | 328 | 398 | 339 to 508 |
| Compare two records | 1 | 306 | 3 | 5 | 5 to 6 | 322 | 347 | 334 to 370 |
| Compare two records | 4 | 1078 | 3 | 7 | 7 to 11 | 323 | 653 | 519 to 1398 |
| Record a vital sign | 1 | 269 | 3 | 6 | 5 to 7 | 326 | 522 | 484 to 568 |
| Record a vital sign | 4 | 336 | 10 | 30 | 26 to 39 | 323 | 594 | 456 to 602 |
| Record an allergy | 1 | 140 | 6 | 14 | 13 to 15 | 323 | 497 | 391 to 539 |
| Record an allergy | 4 | 633 | 4 | 23 | 14 to 40 | 330 | 527 | 414 to 637 |

- **No request failed** (148,478 near, 3,899 over 3G) and nothing was killed for memory. The database held at most 791 MiB, page cache included,
  and the service 33 MiB.
- **Near, every p95 was under 100 ms,** inside NFR-2's times for chart open and search. FHIR read p50 was within its 10 ms.
- **One core is used up early by searches and by opening a chart:** four workers got little more done than one (search 69 a second against 60).
- **Over 3G the link is nearly all of the wait.** A request takes a little over the 300 ms round trip, so search cannot meet NFR-2's 200 ms there,
  whatever the service does. Chart open's p95 was 364 ms, inside 1 s.
- **Not explained:** some 3G steps had a p95 of 470 to 650 ms, among them `compare`, which was quick near. Each has only 84 to 369 requests, and the machine had other work (load average 8 to 15).

**Not done and not verified:** a slow processor (this is one core of a fast laptop, and a small clinic's will be slower), a slow disk, the UI in a browser over
the link, login, TLS, lost packets, the HL7 feed, the mix, a longer run, and more patients than the run made.

## Load: stress, soak and the pool

- **Stress** (the mix, workers doubling, one 10 s run each): p95 stayed under the 1 s budget up to 32 workers
  (706 ms) and broke it at 64 (1,149 ms), where the run stopped. No request failed. Throughput did not rise with
  workers past 4 (132 a second at 4, 80 to 144 from 8 to 64), and moved about from level to level.
- **Soak** (the mix, open loop at 50 a second, 3 minutes in 30 s windows, not the profile's 10): 9,000 requests,
  none failed or dropped, p95 12.9 ms; the last window's p95 was 1.06 times the first's, so no drift showed in 3
  minutes. A 10 minute or longer soak was not run.
- **Pool size** (register, then read, at 32 workers, one 10 s run each, a fresh database each time):

| Pool | Register per second | Register p95 ms | Read per second | Read p95 ms |
|---|---|---|---|---|
| 5 | 194 | 233.0 | 249 | 241.6 |
| 20 | 324 | 210.4 | 1,857 | 25.5 |
| 50 | 323 | 155.3 | 1,867 | 21.0 |

  Reads need more than 5 connections; past 20 neither rate moved. Registration was faster here than in the
  standard run (324 against 90 a second) on a fresh, smaller database after a shorter run. The difference is not
  explained and was not investigated.

## The audit lock (CQ-18): first database-side evidence

`run-local.sh` sampled `pg_stat_activity` five times a second during each run. In the standard run, of 35,000
samples of busy sessions, **29,300 (84 percent) were waiting on `Lock advisory`**, the audit chain's lock; 4,700
were running. The stress, soak and pool runs show the same order (`*-waits.txt` beside the results). With a pool
of 50 more sessions waited on the lock than with 20, and no more work was done.

This moves CQ-18 from a hypothesis towards a finding: most of the database's time under load is spent queueing for
the one lock. **Still not shown:** a run with the append taken out, and which scenarios' sessions hold or wait (the
samples are not labelled by request). Two numbers do not fit a simple story and are recorded as they are: recording
a vital sign reached 3,346 a second at 32 workers, faster than any other write, while recording an allergy fell
from 992 a second at 8 workers to 202 at 32. Both are audited; why they differ was not looked into.

**The first CI run** (a manual run of the nightly `performance` job, run 43715476603 on `105142a`, a GitHub-hosted
runner, one repeat per step, latency recorded not checked) did not show that split: a vital sign 667 and an allergy
708 a second at 32 workers. So the laptop's split is more likely noise than a property of either write. The runner
showed the lock the same way: 9,796 of 11,074 busy-session samples (88 percent) waited on `Lock advisory`. Its chart
open p95 at 32 workers was 442 ms, and its FHIR search p95 at 32 was 472 ms. Its numbers are in the run's
`load-<commit>` artefact, not in this repository.

**The first scheduled nightly** (run 43856537675 on `231daf3`, 2026-11-16 11:18 UTC; the schedule fired hours after
its cron time, as GitHub's do) passed: no failure in any step. Every step was slower than the first CI run, by 15 to
60 percent in p95 and 16 to 50 percent in rate: chart open p95 at 32 workers 540 ms (was 442), FHIR search 637 ms
(was 472), register 103 a second (was 129). The runner's CPU differed (AMD EPYC 9V74, where the first had a 9V45), and
the code differed (the theme control and axa 0.14's outbox columns, neither in the path of a read). A slowdown this
even across every scenario looks like the machine, but one run on each cannot tell the two apart; this is why CI
records latency and does not check it. Two steps moved much more than the rest: FHIR read p95 at 8 and 32 workers
(17 to 84 ms, 61 to 228 ms) and recording a vital sign at 32 (55 to 186 ms). Not investigated; a second nightly will
say whether they repeat. The lock again: 9,627 of 11,072 busy-session samples (87 percent) on `Lock advisory`.

## Benchmarks (criterion, one process, no database)

`cargo bench` with 1 s of warm-up and 3 s of measurement per benchmark; the middle of criterion's interval.

| Matcher | Time | | Service | Time |
|---|---|---|---|---|
| Fold a name ("Smith" / a Welsh name) | 194 ns / 536 ns | | Audit row digest (unkeyed SHA-256) | 1.40 µs |
| Soundex | 170 ns | | Policy decision (3 cases) | 7.6 to 24.4 ns |
| National number check | 204 ns | | Parse a registration body | 850 ns |
| Compare two records (6 shapes) | 3.2 to 7.8 µs | | Validate a registration | 252 ns |
| Score against 50 candidates | 315 µs | | Compare with the site's rules | 6.1 µs |
| Score against 1,000 candidates | 6.77 ms | | Parse an HL7 v2 registration | 13.6 µs |
| | | | Record a request's duration | 52 ns |

The service's own work per request is microseconds; the request times above are milliseconds. The time goes to the
database and the lock, not to this code. Scoring a register of 1,000 takes 6.8 ms, which matters only if a search
ever returns that many (it returns at most 50).

## Not done and not verified (this run)

- Everything in [performance testing § not done](spec/performance-testing.md#not-done-and-not-verified): a thin
  chart, no typeahead, login off, no order sign, one client on the same host, a guessed mix.
- One standard run (three repeats per step), one stress, one 3 minute soak, one pool sweep. The spreads above show
  p95 moving by up to half between repeats at 32 workers: treat differences under about 30 percent there as noise.
- The tree was dirty (the harness itself, not the service), so `dirty` is true in the JSON.
- The database ran on the same host as the service, not in the Podman VM the 2026-10-30 run used, so the two runs
  do not compare directly.
- One CI run, read above; the scheduled nightly run has not happened yet.

## The 2026-10-30 run
**One laptop run on 2026-10-30, kept for comparison. Not a capacity claim.** Nothing here says what a deployment can carry; it says what
this build did once, on one machine, with one client on the same machine.

| | |
|---|---|
| Build | release profile of commit `fdcd091` plus uncommitted working-tree changes (OS-9, OS-4) |
| Machine | Apple M4 Max, 16 cores; Postgres 18 in a Podman VM with 8 CPUs and 12 GiB |
| Service | `container-dev` profile: login off, pool 2 to 20, JSON logs at debug level, hash-chained audit on |
| Client | `scripts/load/measure.mjs` (Node 26, `fetch`; replaced by `scripts/load/run.mjs` on 2026-11-15, in git history), on the same host; raw numbers in `scripts/load/results-2026-10-30.json` |
| Data | 200 seeded patients plus whatever the write steps added (about 5,400 in total); 10 seconds per step |

### Results

| Step (every request is audited) | Concurrency | Per second | p50 ms | p95 ms | p99 ms |
|---|---|---|---|---|---|
| Register a patient | 1 | 177 | 4.5 | 11.9 | 18.9 |
| Register a patient | 8 | 166 | 32.3 | 110.7 | 158.5 |
| Register a patient | 32 | 194 | 164.5 | 191.0 | 203.4 |
| Open a patient by id | 1 | 97 | 9.6 | 18.9 | 26.9 |
| Open a patient by id | 8 | 722 | 9.3 | 22.4 | 40.1 |
| Open a patient by id | 32 | 698 | 42.8 | 65.4 | 99.2 |
| Search by family prefix | 1 | 182 | 4.5 | 13.2 | 19.9 |
| Search by family prefix | 8 | 863 | 7.7 | 19.8 | 36.6 |
| Search by family prefix | 32 | 730 | 35.9 | 91.4 | 132.1 |

Every response was a success (201 or 200); no errors.

### What it shows

- **Audited writes do not scale with concurrency.** Throughput stays between 166 and 194 a second from 1 to 32
  clients while latency grows in proportion, which is what one global lock would produce. The audit chain takes one
  advisory lock per append (`audit.rs`, CQ-18). **This is consistent with the lock being the limit, not proof:** the
  run did not take the lock out, did not look at Postgres wait events and did not vary the pool size. CQ-18's decision
  still waits on that experiment.
- **Reads and searches scale to about 8 clients** and then flatten at 700 to 860 a second on this machine.
- **Against the targets in `spec/07` NFR-2:** "open a patient by id" has a p95 of 18.9 ms at one client and 65 ms at
  32, but that is one identity record, not a chart (no encounters, results or medicines exist yet), so the 1 s chart
  target is **not measured**. "Search" at 13 ms p95 is a database prefix search, not the typeahead index the target
  describes, so the 200 ms target is **not measured** either. FHIR read p50 was not run, and neither was order sign.

### Not done and not verified

- No database-side evidence: no `pg_stat_activity` wait events, no pool-size sweep, no run with the audit append
  removed. The lock is a hypothesis.
- One client process on the same machine as the service and the database VM; the client may be part of the limit.
- Debug-level JSON logging was on, which costs throughput; a production profile would differ.
- Ten seconds per step, one run, no warm-up step, no variance: treat differences under about 15 percent as noise.
- No run on a CI machine, nothing recurring, and no regression gate. The OS-5 acceptance asks for a run on pushes to
  `main`; that is not built.
- Roughly 5,400 patients, not the 1 million of `plan.md` §6.6; no clinical data exists to load.
- No Redis, no authentication, no TLS and no reverse proxy in the path.
- `scripts/load/measure.mjs` is gone; `sh scripts/load/run-local.sh --profile standard` is the nearest run now.

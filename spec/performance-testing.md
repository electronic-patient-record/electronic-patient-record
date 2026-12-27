# Performance testing: load tests and benchmarks

Status: built 2026-11-15 (OS-5, SF-2). How this repository measures speed, what the numbers are for, and what they
are not. Results go in [BENCHMARKS.md](../BENCHMARKS.md); targets are [NFR-2](07-non-functional-requirements.md).

**No number here is a capacity claim.** A run says what one build did on one machine, once. What a deployment can
carry depends on its hardware, its database, its network and its users, none of which this repository has.

The CLI rejects nonpositive durations, rates and window sizes before contacting the service. Repeat, concurrency and seed counts are positive integers. Zero warm-up is valid. An open-loop window must schedule at least one request.

## Two kinds of measurement

| | Benchmarks | Load tests |
|---|---|---|
| What | One function, in a loop, in one process | The running service, over HTTP, with its database |
| Tool | criterion 0.8 (`benches/` in the matcher and the service) | `scripts/load/run.mjs` (Node 26, no dependencies) |
| Answers | Did this code get slower? Which part of a request costs what? | What latency does a user see, and where does it break? |
| Database | None | A scratch PostgreSQL 19 database, made and dropped per run |

### Benchmarks

- **Matcher** (`electronic-patient-record-matcher-with-rust/benches/matcher.rs`): name folding (four names, from
  ASCII to Welsh and accented), transliteration, Soundex, nicknames, partial dates, postcodes, phone numbers, the
  national number and IHI checks (valid and invalid), one comparison in six shapes (identical, a typo, a nickname
  with no identifier, a conflicting identifier, a different person, a sparse record), and one record scored against
  1, 50 and 1,000 candidates. 50 is the most the service's search returns.
- **Service** (`electronic-patient-record-service-with-rust/benches/service.rs`): the work each request does
  outside the database. The audit row's digest (unkeyed SHA-256, computed inside the chain's lock, CQ-18), the
  policy decision in three cases (moved to the domain crate on 2026-11-17, below), parsing and validating a
  registration, a comparison with the site's rules, an observation's validation and flag (also moved), an HL7 v2
  registration parsed, and the request-duration histogram. Added
  2026-11-17: the audit digest under a key (HMAC-SHA-256, as a production deployment computes it) and the keyed
  fingerprint that replaces an HL7 control id (IH-3); a patient's consents reduced for one disclosure, with 1, 10 and
  50 active consents (SE-2, also moved); and the rest of an HL7 message's work outside the database: its message time (IH-5), the
  masked shape a log line may show (IH-4), the acknowledgement for an accepted and a kept message and a long `MSA-3`
  (IH-2), ten pipelined MLLP frames taken from one read, and a feed's health judged (IH-8).
- **Domain rules** (`electronic-patient-record-service-with-rust/electronic-patient-record-domain/benches/domain.rs`,
  2026-11-17): the benchmarks of pure domain rules, moved from the service so that changing one rebuilds only the
  domain crate: the policy decision in three cases, a patient's consents with 1, 10 and 50 active consents, and an
  observation's validation and flag; and the task rules (TL-3): the rules file checked as it loads with 1, 10 and 50
  rules, what one event would create (the dry run) over 1, 10 and 50 rules, a due date 60 working days on across a
  holiday season, and one late reminder's decision. A first run under heavy load (load average 37) gave about 3 µs to
  check one rule and 0.7 ms for 50: the duplicate check compares every pair, so the time grows faster than the
  count; a site file is expected to hold tens of rules, read once at start. Run it with
  `cargo bench -p electronic-patient-record-domain --bench domain`.
- `cargo bench --bench <name>` measures. `cargo bench --bench <name> -- --test` runs each benchmark once without
  measuring: that is the gate (`matcher-bench`, `service-bench`, which runs the domain benchmarks too), so a benchmark that no longer builds or panics
  fails. `cargo clippy --all-targets` compiles them on every push.
- criterion keeps its last result in `target/criterion/`, so a second run on the same machine prints the change.
  That comparison is the regression check for benchmarks. It is local only: no stored baseline is kept in the
  repository, since another machine's numbers would not compare.

### Load tests

`scripts/load/run.mjs` drives the service; `scripts/load/run-local.sh` builds a release binary, makes a scratch
database (`scripts/scratch-db.sh`), migrates it, starts the service with login off (`APP_ENV=container-dev`) on a
free port with log level `warn` and a pool of 20, runs the harness, and removes it all after.

**Scenarios.** Each is one thing a user or a system does, timed end to end. Every request the service answers is
audited, so every scenario also measures the audit chain.

| Scenario | Requests |
|---|---|
| `register` | `POST /api/patients`: validation, the duplicate check, the write, the audit row |
| `read` | `GET /api/patients/{id}` |
| `search` | `GET /api/patients?family=` by prefix, at most 50 back |
| `chart-open` | Open a current chart with no photo or amendments. Start death status, adjustments, treatment refusals and identity together. A successful identity read starts allergies and the mounted sections immediately, even if a banner request is pending. Time all reads through the last response. The [request list](../scripts/load/chart.json) is checked against a browser trace. |
| `fhir-read` | `GET /fhir/R4/Patient/{id}` |
| `fhir-search` | `GET /fhir/R4/Patient?family=` |
| `compare` | `POST /api/patients/compare`: the matcher and an audit row |
| `record-observation` | `POST /api/patients/{id}/observations` (a heart rate) |
| `record-allergy` | `POST /api/patients/{id}/allergies` |
| `hl7-register` | An HL7 v2 A28 for a new patient over MLLP: read, matched, created, audited, answered `AA` (only with `--mllp`) |
| `hl7-update` | An A08 changing the phone of a patient the feed registered: matched, the order check (IH-5), updated, `AA` (only with `--mllp`) |
| `mixed` | A mix by weight: chart-open 30, search 20, read 15, fhir-read 10, record-observation 10, register 5, record-allergy 5, compare 5. **A guess, not a measured clinic**: no usage data exists |

**The HL7 feed.** `run-local.sh` opens the listener on a free loopback port (`EPR_MLLP_BIND`, 64 connections,
agent `mllp:load`; `EPR_LOAD_MLLP=0` leaves it off) and passes `--mllp host:port`; without it the `hl7-*` scenarios
are left out of the default list, and naming one is refused. Connections are pooled and reused, as a sender keeps
one open. The listener closes a connection silent for `EPR_MLLP_IDLE_SECONDS` (60), which the standard profile's
earlier scenarios outlast; a closed connection is dropped from the pool and a new one opened, and a send on it is
refused at once rather than left waiting. `AA` is a success; `AE`, `AR` or no answer is a failure. Seeding registers a fifth as many feed patients as
REST ones (at least one) for `hl7-update`. Message times are now, to the second, so the order check applies every
update. NFR-2 names no feed target, so the budget is no failures only. The feed's messages are not in `mixed`.

**Data.** Before the timed steps the harness registers synthetic patients (`Load<stamp><letters>`, birth dates
spread so the duplicate check refuses none, no identifier). Each birth date is distinct (for up to 19,200 patients) and
its day is 13 to 28, so none reads as another with day and month swapped: the duplicate check looks for that swap
(AG-12), and two synthetic names that share `Load<stamp>` score high enough to be refused (HO-1, 2026-12-09). Each synthetic patient also has its own national number, valid by modulus 11 and different for every patient, in the REST registration and in the HL7 PID-3, so two records whose birth dates come round again are a non-match to the duplicate check (HO-1, 2026-12-11: the nightly run of 2026-12-10 refused every HL7 registration at one worker, after more than 19,200 patients). The compare scenario sends records with no national number, so it still measures the matcher's whole path. `hl7-update` never has two messages in flight for one patient: the feed refuses the second by design (a lost version race, or a message stamped a second earlier arriving later, IH-5), as a real feed sends one patient's messages in order. Each seeded patient comes with an allergy and three observations, so a chart
has something in it. A refused seed stops the run with exit 3: numbers about refusals would mean nothing.

**Two ways to drive load.**

- *Closed loop* (`--concurrency`): N workers, each sending its next request when the last one answers. It shows
  what the service sustains. When the service slows, so does the load, which hides queueing.
- *Open loop* (`--rate`): requests sent at a fixed rate whatever the service does. Each latency runs from when the
  request was due, not when it was sent, so a stall is charged to every request it delayed (no coordinated
  omission). Past `maxInFlight` (1024) a due request is not sent; it counts as dropped and failed.

**Profiles.**

| Profile | What | Checks |
|---|---|---|
| `smoke` | Every scenario at 2 workers for 3 s, 20 patients | Failures only |
| `standard` | Every scenario at 1, 8 and 32 workers, 10 s each after 2 s of warm-up, three times (the median, with the spread of p95), 200 patients | Failures and latency |
| `stress` | `mixed` with workers doubling from 1 to 256, stopping at the first level that breaks a budget | Failures and latency |
| `low-resource` | Every scenario at 1 and 4 workers, 10 s each after 2 s of warm-up, three times, 200 patients | Failures only |
| `soak` | `mixed` open loop at 50 a second for 10 minutes in 30 s windows | Failures, and drift: the last window's p95 within 1.5 times the first's |

**The low-resource target** (QA-6, the [equity rule](02-scope.md)). `sh scripts/load/low-resource.sh` puts the service's image and PostgreSQL 19 in one
Podman pod held to one CPU and 2 GiB for the two together, and runs the `low-resource` profile twice, each time on a new database: `near`, with no added
delay, and `3g`, through `scripts/load/slow-link.mjs`. That is a relay that holds all connections to one shared link of 1,600 kbit/s down, 768 up and 300 ms for
a round trip, the figures WebPageTest has used for "3G". It needs no change to the machine's network, and does not model lost packets, jitter, TCP's
slow start or TLS. The target fails when a request fails or the kernel kills a process for memory; it prints the most memory each container held.
`EPR_LOW_IMAGE` uses an image already built. The figures are in [`BENCHMARKS.md`](../BENCHMARKS.md).

**Budgets** (`scripts/load/budgets.json`). From NFR-2: `chart-open` p95 ≤ 1 s, `search` and `fhir-search` p95
≤ 200 ms, `fhir-read` p50 ≤ 10 ms; `mixed` p95 ≤ 1 s with at most 1 percent failures; every other scenario no
failures. A budget applies at every concurrency a run uses, since NFR-2 names no load. The harness divides total failures by total requests without rounding, including across repeats and windows. A failure is a 4xx or 5xx
answer, or none. A registration that answers 201 without a JSON body containing a nonempty string id counts as `invalid-registration`, even after seeding. `--no-latency-budgets` checks failures only, whatever the profile.

**Regression.** `--baseline <earlier run.json>` compares step by step and fails a step whose p95 grew, or whose rate
fell, by more than `--tolerance` (default 0.15, about the noise of one laptop run).

**Output.** A table on standard output and, with `--out`, a JSON file carrying the statement that it is one run on
one machine, the commit and whether the tree was dirty, the host (OS, CPU, cores, memory), Node's version, the
settings, every step, the budget checks, drift and the comparison. Exit 0 passed; 1 a budget, drift or regression
failed; 2 a usage error; 3 the service could not be reached or refused the seeding.

### Where the time goes when patients are registered at once (AC-12, 2026-12-24)

A registration holds one lock for the whole service from before its duplicate check until it is committed, so that two
registrations of one person cannot both find nobody (CQ-7). Measured with timers in a copy of the release build that was
not kept: 60,000 patients whose surnames come round about as often as real ones (the commonest 903 times), 40 connections, 10
seconds at each step. Means in milliseconds, for registrations that were carried out:

| At once | Registered or refused a second | Waiting for the lock | Finding candidates | Scoring them | Write, audit row and commit |
|---|---|---|---|---|---|
| 1 | 37 | 0.6 | 4.2 | 0.29 | 7.6 |
| 8 | 99 | 78 | 3.3 | 0.30 | 5.6 |
| 32 | 18 | 1,412 | 12 | 0.40 | 34 |

- **The wait is the queue.** What is done under the lock takes 9 to 13 ms at 1 and at 8. More at once wait longer and are not
  registered faster.
- **The matcher is not the reason.** Scoring is 1 to 3 % of what is done under the lock, and at most 4 ms, for 200 candidates.
  Splitting each name into its parts once, in place of once for each comparison, could save less than that, so the matcher was
  left as it is.
- **The lock stays.** Nothing here comes near a rate at which people register patients by hand. Loading many patients at once
  would meet it: they are registered one after another.
- **The figures are rough.** The machine was busy with other work (a load average above 40), which is most of the difference
  between 8 and 32: an earlier run gave 5, 58 and 35 a second. The shares hold in both runs; the rates are not to be quoted as
  the service's.

## Where each runs

| | Every push | `ci-local.sh --full` | Nightly CI (`performance` job) |
|---|---|---|---|
| Harness tests (`docs-load-harness`: statistics, both loops, budgets, baseline, options, whole runs against a fake service) | yes | yes (`--fast` too) | yes (docs job) |
| Benchmarks compile (`clippy --all-targets`) | yes | yes | yes |
| Benchmarks run once (`matcher-bench`, `service-bench`) | no | yes | yes |
| Load smoke (`service-load-smoke`) | no | yes | yes |
| Low-resource target (`scripts/load/low-resource.sh`) | no | no | no: run by a person |
| Standard load run, kept as an artefact | no | no | yes, failures checked, latency recorded not checked |

Latency is not a gate anywhere in CI: a GitHub-hosted runner shares its machine, and its numbers would fail and
pass by chance. Latency budgets are checked by a person running `standard` or `stress` on a known machine and
recording it in `BENCHMARKS.md`.

## Not done and not verified

- **Chart open is still thin.** The 8 reads return little: no encounters, medicines or notes exist yet, so the 1 s
  target is measured against a chart much smaller than a real one.
- **Search is not a typeahead.** It is a prefix search in the database; the typeahead index NFR-2 describes does not
  exist. Search is also over a few thousand synthetic patients, not the 1 million of `plan.md` §6.6.
- **Login is off.** Token verification, the request limits (which count only a token subject) and the role views
  are not in the path; nor are TLS, a reverse proxy, Redis or the UI's backend-for-frontend.
- **Order sign (NFR-2, p95 ≤ 2 s) is not measured:** no orders exist.
- **One client process,** on the same host as the service and the database, may itself be part of the limit.
- **The mix is a guess** with no usage data behind it.
- **The audit lock (CQ-18) is still a hypothesis.** The harness can show that audited writes flatten; it does not
  look at database wait events or run without the append.
- **The HL7 feed is plain TCP on loopback** in the load run: no TLS, no client certificates, one sender's rules.
- **The 2026-11-17 benchmarks and the `hl7-*` scenarios have not been measured yet**: they were checked to run, while
  other builds were using the machine; `BENCHMARKS.md` has no numbers for them.
- **No stored baseline.** `--baseline` needs a run from the same machine; none is kept in the repository.

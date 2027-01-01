# Monitoring: alert rules

Prometheus alert rules for the service's `GET /metrics` figures (QI-53). **Not for clinical use.** Every threshold is
a starting point for the deployer; none was measured or reviewed. The service serves its figures only when
`EPR_METRICS` is `1` or `true`, with no token, so scrape it on an internal network only.

| File | What it is |
| --- | --- |
| [`alerts.yml`](alerts.yml) | Fourteen rules in five groups: whether the service answers, the audit trail, the HL7 feed, the outbox, the service |
| [`runbook.md`](runbook.md) | What to look at first, and what to tell staff, for each alert (a draft; a test fails if an alert has no section) |
| [`alerts.test.yml`](alerts.test.yml) | promtool unit tests on synthetic series: each of the fourteen rules fires when it should, and the ones with a wait or a threshold not before |

## What fires, and why it matters

- **EprDown**, **EprNotScraped** (critical): the service does not answer, or nothing called `epr` is watched. The scrape job
  must have the name `epr`. When the service stops, its figures go, and every other alert about it falls silent or clears.
- **EprServerErrors** (critical): more than 5 percent of requests are answered with a server error, or not answered (499).
- **EprAuditAppendFailing** (critical): an audit row failed to be written, so an access may be unrecorded.
- **EprUnauditedRefusals** (warning): refusals that could not be audited (authentication failures, the service down).
- **EprFeedCritical**, **EprFeedWarning**, **EprFeedHealthUnknown**: the HL7 feed's own judgement of its health
  (IH-8). Unknown for 30 minutes is a warning, because no data is not "healthy".
- **EprFeedRefusals** (warning): refused messages wait for a person in `/admin/feed`; until then the change they
  carried is not in the record.
- **EprOutboxStuck**, **EprOutboxBacklog**: events another system has not received.
- **EprRateLimiterOverflowed**: request limits were not enforced for some requests.
- **EprLockoutsRising** (info) and **EprSlowRequests** (warning).

The daily audit-chain check is a separate script with its own exit codes (`scripts/audit-verify-check.sh`, QA-3);
alert on its exit status from the scheduler that runs it.

## Checking the rules

With Podman, from this directory:

```sh
podman run --rm -v "$PWD":/rules:ro -w /rules --entrypoint /bin/promtool quay.io/prometheus/prometheus:v3.16.0@sha256:9332054523223e2ddc18d8101799d54a4a8d823b030c53216f063a6c117773cd check rules alerts.yml
podman run --rm -v "$PWD":/rules:ro -w /rules --entrypoint /bin/promtool quay.io/prometheus/prometheus:v3.16.0@sha256:9332054523223e2ddc18d8101799d54a4a8d823b030c53216f063a6c117773cd test rules alerts.test.yml
```

Both printed `SUCCESS` on 2026-12-13, and with fourteen rules on 2026-12-23, and raising the audit rule's threshold made the second fail. The gate
`docs-alert-rules` (`scripts/gates/docs-alert-rules.sh`) runs both, in CI's docs job and in `scripts/ci-local.sh` when
Podman answers (it says SKIP otherwise). A Rust test,
`tests/alert_rules.rs` in the service, runs with the service's tests and fails if a rule names a figure the service
does not serve.

## Not done

- No Alertmanager routing, no notifier, no dashboard (QI-52). Who is woken for a critical alert is the deployer's.
- No rule has been tried against a running service's figures.

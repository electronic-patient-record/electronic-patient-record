# Checking the audit trail every day (QA-3)

**NOT FOR CLINICAL USE.** No deployment runs this yet. It was tried on the development stack of
[tutorial 2](../../docs/tutorials/02-run-the-record/index.md) on 2026-12-12, with a row altered on purpose (below).

The audit trail is hash-chained with a keyed MAC, and `GET /api/audit/verify` recomputes the chain
([audit](../../spec/audit/index.md)). Nothing asks it on its own. [`scripts/audit-verify-check.sh`](../../scripts/audit-verify-check.sh)
asks it once, records the answer, and exits by what it found, so a scheduler can raise an alarm.

## What it needs

- `EPR_API`: the service's base address.
- `EPR_AUDIT_TOKEN_COMMAND`: a command that prints a bearer token whose holder has the `auditor` role. Each check is
  an access to the audit log and writes its own audit row in that holder's name, so use an identity kept for this job,
  not a person's. **Not tried:** a Keycloak service account (client credentials). The service checks that a token's
  `email` claim, when it has one, is verified; whether a service account's token is accepted, and with which role
  mapping, has to be tried before you rely on it. The integration tokens of the API cannot be used: they carry the
  `integrator` role only.
- `EPR_AUDIT_VERIFY_LOG`: the file the result is appended to, one line per run.
- `EPR_AUDIT_VERIFY_TIMEOUT` (optional, seconds, default 600): how long the script waits. Verification reads every
  row, so it takes longer as the trail grows. **The service ends the request first:** after 60 s in production, and
  this route has no longer limit of its own (the export routes do). A trail that takes longer to verify then gives no
  verdict (exit 3). `REQUEST_TIMEOUT_SECONDS` on the service raises the limit, for every route.

The token goes to `curl` on its standard input, never on a command line. The log line holds the time, the HTTP status
and the answer, which has row counts, audit row ids and digests, and no patient data.

## Exit codes, and what to do

| Exit | Answer | Meaning | Do |
|---|---|---|---|
| 0 | 200 | The chain is intact | Nothing. Keep the `head` from the log line (below) |
| 1 | 409 | A row was altered, removed or added: `first_broken_id` and `reason` say where | A security incident: [incident response](../security/incident-response.md). Do not restore over the database; keep it as evidence. A changed `EPR_INTEGRITY_MAC_KEY` is answered this way too ([backup runbook](../backup/README.md)): still investigate, and do not assume that is the cause |
| 2 | 424 | Some rows could not be checked: their key is not held (`key-not-held`) | A key problem, not tampering. Configure the missing key (`EPR_INTEGRITY_MAC_KEY`, or `EPR_INTEGRITY_MAC_KEYS_RETIRED` for an old one), then run again |
| 3 | anything else, or none | No verdict: no token, the service unreachable, a refusal (401, 403), or a failure (5xx) | Find out why the check could not run. An unchecked day is not a clean day |

Alert on every exit but 0. Two days of exit 3 in a row means the chain has gone unchecked for two days.

## Scheduling it

With systemd, a service and a timer (paths are examples):

```ini
# /etc/systemd/system/epr-audit-verify.service
[Unit]
Description=Check the audit trail's hash chain
# OnFailure= names the unit that raises your alarm. systemd reads it only here, under [Unit].
OnFailure=epr-alert@%n.service

[Service]
Type=oneshot
Environment=EPR_API=https://epr.example
Environment=EPR_AUDIT_VERIFY_LOG=/var/log/epr/audit-verify.log
Environment=EPR_AUDIT_TOKEN_COMMAND=/etc/epr/auditor-token
ExecStart=/bin/sh /opt/epr/scripts/audit-verify-check.sh

# /etc/systemd/system/epr-audit-verify.timer
[Timer]
OnCalendar=*-*-* 02:30:00 UTC
Persistent=true

[Install]
WantedBy=timers.target
```

Not run under systemd: no machine with it was at hand, so `systemd-analyze verify` has not been run on these units,
and `epr-alert@.service`, which raises the alarm, is yours to write.

With cron, `MAILTO` mails the error output of a failing run:

```text
30 2 * * * cd /opt/epr && sh scripts/audit-verify-check.sh
```

## What a clean answer does not show

A keyed chain cannot be edited and recomputed without the key, but **removing the newest rows is not detected** unless
a `head` published earlier is given back as a checkpoint (`?checkpoint_id=…`, see the answer's `assurance`). Keep
the log where the database's owner cannot write, so its `head` values can serve as that checkpoint. This script does
not pass a checkpoint yet. A clean chain shows integrity, not that every access was logged (measure M-16 in
[clinical safety measures](../../spec/clinical-safety/measures.md)).

## The drill, 2026-12-12

On the tutorial 2 stack, with `dev.auditor` from tutorial 3:

1. The check answered 200 and exited 0.
2. As the database owner, the triggers on one partition were disabled, the `agent` of row 6 was changed, and the
   triggers enabled again (the append-only triggers stop anyone who cannot do that).
3. The check answered 409 (`"first_broken_id":6`, `"reason":"digest of row 6 does not match its content"`) and
   exited 1.

A run with no token (the environment not loaded) exited 3 and logged `none`. The 424 answer and an unreachable service
were tried only against the stub service of [`scripts/test_audit_verify_check.sh`](../../scripts/test_audit_verify_check.sh),
which runs in the `docs-backup-drill` gate.

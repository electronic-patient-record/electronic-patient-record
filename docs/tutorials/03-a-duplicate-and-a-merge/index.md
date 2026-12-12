# Tutorial 3: a duplicate, a merge, and who did it

In this tutorial you try to register a person who is already there, see the service refuse and say why, register
them anyway with a reason, merge the two records as an administrator, separate them again, and then read all of it
back from the audit trail as an auditor.

**Not for clinical use. Development only.** Made-up people on your own machine. It follows
[tutorial 2](../02-run-the-record/index.md): the stack from `sh scripts/try-it.sh up` must be running.

Run as written on 2026-12-11 on macOS with Podman 5: every command block below was taken from this page and run in
order on a new stack, and the answers quoted are the ones it gave (ids and times differ on yours). **Not tried:** Linux,
Windows, the same steps in the browser.

## What you need

The running stack of tutorial 2, `curl`, and a terminal at the repository root. Load the passwords the stack made:

```sh
set -a; . ./.try-it/env; set +a
API=http://127.0.0.1:1241
```

A token lasts a few minutes. Each step below fetches a new one, so you can stop and come back.

## Step 1: try to register someone who is already there

Ada Sandboxalder is one of the 24 made-up patients. Find her, and keep her id:

```sh
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
ADA=$(curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=SandboxAlder" | tr '{' '\n' | grep '"identifiers":\[$' | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)
echo "$ADA"
```

Now register a person with the same name and birth date, and no national health number:

```sh
curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' "$API/api/patients" \
  -d '{"patient":{"names":[{"family":"SandboxAlder","given":["Ada"]}],"birth_date":"1930-01-01","identifiers":[],"addresses":[],"telecom":[]}}'
```

The answer is **409 Conflict**, and nothing was written. It begins:

```text
{"type":"about:blank","title":"Conflict","status":409,"detail":"possible duplicate; resend with override_reason to register anyway","candidates":[{"conflict_codes":[{"code":"no_shared_identifier"}],"conflicts":["no verified identifier is shared, so a person must decide"],"decision":"review",…
```

Things to notice:

- **The service found the record that is already there** and shows it in `candidates`, with a score for each field
  and what was missing ("sex unknown on one or both records"). Missing is never counted as agreement.
- **The decision is `review`, not `auto_link`.** The name and the birth date agree completely, and that is not
  enough: without a verified identifier that both records carry, a person must decide. Twins share a family name and
  a birth date.

## Step 2: register anyway, with a reason

Sometimes the person at the desk knows better. The same request with `override_reason` is accepted, and the reason is
kept:

```sh
SECOND=$(curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' "$API/api/patients" \
  -d '{"patient":{"names":[{"family":"SandboxAlder","given":["Ada"]}],"birth_date":"1930-01-01","identifiers":[],"addresses":[],"telecom":[]},"override_reason":"Tutorial: a second record made on purpose"}' \
  | sed -n 's/^{"id":"\([^"]*\)".*/\1/p')
echo "$SECOND"
```

There are now two records for one made-up person: a duplicate.

## Step 3: merge them, as the right person

A clinician may not merge records:

```sh
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' \
  "$API/api/patients/$ADA/merge" -d "{\"source\":\"$SECOND\",\"reason\":\"Tutorial: the same person registered twice\"}"
```

```text
403
```

A clinical administrator may. The record in the path survives; `source` is merged into it. The reason is required:

```sh
ADMIN=$(sh scripts/keycloak-dev-token.sh dev.admin)
curl -s -H "authorization: Bearer $ADMIN" -H 'content-type: application/json' \
  "$API/api/patients/$ADA/merge" -d "{\"source\":\"$SECOND\",\"reason\":\"Tutorial: the same person registered twice\"}"
```

```text
{"id":"…","version":1,"author":"…","reason":"Tutorial: the same person registered twice","source":"…","target":"…","status":"active","match_score":1.0,"match_decision":"review","recorded_at":"…"}
```

Read the record that was merged away:

```sh
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients/$SECOND" | tr ',' '\n' | grep replaced_by
```

```text
"replaced_by":"…"
```

Things to notice:

- **Nothing was moved or deleted.** The merge is a link between two records, with who made it, why, and what the
  matcher said at the time. The old record is still there and says which record replaced it.
- **The matcher is asked again at the merge.** Two records it calls a non-match (two different national health
  numbers, say) cannot be merged, whatever the administrator believes.

## Step 4: separate them again

A merge can be wrong. Because nothing was moved, it can be undone, with a reason:

```sh
curl -s -H "authorization: Bearer $ADMIN" -H 'content-type: application/json' \
  "$API/api/patients/$ADA/unmerge" -d "{\"source\":\"$SECOND\",\"reason\":\"Tutorial: separated again\"}"
```

The answer is the same link at version 2, with `"status":"reversed"`. Version 1 is kept.

## Step 5: read it back as an auditor

The two development users cannot read the audit trail. Make a third, with the `auditor` role, and ask as them:

```sh
sh scripts/keycloak-dev-user.sh dev.auditor auditor
AUDITOR=$(sh scripts/keycloak-dev-token.sh dev.auditor)
curl -s -H "authorization: Bearer $AUDITOR" "$API/api/audit?patient=$ADA" | tr '{' '\n' | grep -c '"resource":"PatientLink"'
```

```text
2
```

Those are the merge and the unmerge, each with the administrator's id, the time, the link and what the matcher had
decided. Read the whole answer to see every read and write of Ada's record since the stack started, the loader's
included. A clinician who asks the same question is refused (403).

Then ask whether the trail itself has been tampered with:

```sh
curl -s -H "authorization: Bearer $AUDITOR" "$API/api/audit/verify"
```

```text
{"archive_rows":0,"assurance":"keyed: a row cannot be edited or removed and the chain recomputed without the key. Removing the newest rows is not detected unless you supply a checkpoint published earlier (`head` in a previous answer, stored where the database's owner cannot write).","checkpoint_confirmed":false,"head":{"digest":"…","id":…},"intact":true,"keyed":true,"rows":…}
```

Things to notice:

- **Every row is chained to the one before it**, with a key the database does not hold. The answer says what that
  proves and what it does not: someone who can delete the newest rows is caught only if you kept an earlier `head`
  somewhere they cannot write.
- **The audit trail is append-only in the database itself.** Triggers refuse an update or a delete, whoever asks.

## What this does not show

- The same steps in the clinician interface.
- A review queue of likely duplicates: there is none. A person has to find the pair.
- What follows a merge: today allergies, consent and identity are read across merged records; other kinds of entry
  must each be taught to, and the [hazard log](../../../governance/clinical-safety/hazard-log.csv) (H-020) says so.
- Real identity proofing. A national health number here is only checked for its form.

Next: [tutorial 4, emergency access and its review](../04-emergency-access/index.md).

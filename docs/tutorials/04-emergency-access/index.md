# Tutorial 4: emergency access, and the review that follows

In this tutorial a clinician with no relationship to a patient is refused the record, declares an emergency to read
it, and an auditor then reviews that access. Some call this "break the glass".

**Not for clinical use. Development only.** Made-up people on your own machine. It follows
[tutorial 3](../03-a-duplicate-and-a-merge/index.md), and uses the second record and the auditor made there.

Run as written on 2026-12-11 on macOS with Podman 5, straight after tutorial 3 on the same stack: every command block
was taken from this page and run in order. **Not tried:** Linux, Windows, the same steps in the browser.

## What you need

The stack of tutorial 2, and tutorial 3 done: `$SECOND` is the id of the record you registered there, and
`dev.auditor` exists. In a new terminal, set them again:

```sh
set -a; . ./.try-it/env; set +a
API=http://127.0.0.1:1241
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
[ -n "${SECOND:-}" ] || SECOND=$(curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=SandboxAlder" | tr '{' '\n' | grep '"identifiers":\[\]' | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)
echo "$SECOND"
```

## Step 1: no relationship, no record

`dev.clinician` is on the care team of the 24 sandbox patients. They registered the second record, and that gives
them no relationship to it. Ask for its allergies:

```sh
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients/$SECOND/allergies"
```

```text
{"type":"about:blank","title":"Forbidden","status":403,"detail":"forbidden","break_glass_offer":true}
```

The refusal says nothing about what the record holds. `break_glass_offer` says that this person, in this role, may
declare an emergency.

## Step 2: declare an emergency

The declaration needs a reason and three answers, each the declarer's own word: what is at risk, how soon, and
whether the patient can be asked. "Not known" is an answer; a blank reason is refused.

```sh
curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' "$API/api/patients/$SECOND/break-glass" \
  -d '{"reason":"","emergency":{"threat":"life","time_to_harm":"minutes","can_be_asked":"no"}}'
```

```text
{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"the record was refused","errors":["a reason of 1 to 500 characters is required"]}
```

With a reason:

```sh
GRANT=$(curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' "$API/api/patients/$SECOND/break-glass" \
  -d '{"reason":"Tutorial: unconscious on arrival, allergies needed before a drug is given","emergency":{"threat":"life","time_to_harm":"minutes","can_be_asked":"no"}}' \
  | sed -n 's/^{"id":"\([^"]*\)".*/\1/p')
echo "$GRANT"
```

The grant lasts four hours, for this clinician and this patient only, and is not extended by asking again.

## Step 3: read the record

```sh
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients/$SECOND/allergies"
```

```text
{"allergies":[],"statement":null,"summary":{"state":"not-recorded"},"amendment_notices":{}}
```

The record opens. Notice the answer: `not-recorded`, not "none". Nobody has said this person has no allergies.

## Step 4: the review

Every emergency access waits for someone else to review it. The reviewer is an auditor, and must say that the purpose
is audit:

```sh
AUDITOR=$(sh scripts/keycloak-dev-token.sh dev.auditor)
curl -s -H "authorization: Bearer $AUDITOR" -H 'x-purpose-of-use: audit' "$API/api/break-glass/reviews/count"
```

```text
{"overdue":0,"unreviewed":1}
```

`GET $API/api/break-glass/reviews` lists them with the reason and the answers given. What was read under the grant is
in the audit trail, marked:

```sh
curl -s -H "authorization: Bearer $AUDITOR" "$API/api/audit?patient=$SECOND&break_glass=true" | tr '{' '\n' | grep -c '"break_glass":true'
```

```text
2
```

Those are the declaration and the read of the allergies. Record the verdict, with a note:

```sh
curl -s -H "authorization: Bearer $AUDITOR" -H 'x-purpose-of-use: audit' -H 'content-type: application/json' \
  "$API/api/break-glass/reviews/$GRANT" -d '{"outcome":"appropriate","note":"Tutorial: the reason fits an emergency"}' | tr ',' '\n' | grep outcome
```

```text
"outcome":"appropriate"
```

A second verdict on the same grant is refused (409, "already reviewed"). A clinician cannot review at all (403), and
the service's own description says the person who declared the emergency may not review it, whatever their role;
that last was not tried here.

## What this does not show

- The same steps in the clinician interface.
- What a grant lifts: here it stood in for the missing relationship. What it does to an entry with a security label
  was not tried, and what the three answers should change is an open question (OQ-PI8).
- Telling the patient or a privacy officer: no message was looked for, and this tutorial saw none.
- A verdict of "inappropriate". Since 2026-12-23 it ends the access at once, and the clinician may declare the emergency
  again, which is reviewed again. It was not run here; what else follows is for people.

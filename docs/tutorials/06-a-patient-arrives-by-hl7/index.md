# Tutorial 6: a patient arrives by HL7 v2

In this tutorial another system registers a patient by sending an HL7 v2 message, you find that patient in the record,
send an update, and see what happens to messages the record will not take: they are kept for a person.

**Not for clinical use. Development only.** Made-up people on your own machine. It follows
[tutorial 2](../02-run-the-record/index.md), with one difference: the stack must be started with the listener on.

Run as written on 2026-12-11 on macOS with Podman 5: every command block below was taken from this page and run in
order on a new stack, and the answers quoted are the ones it gave (ids and times differ on yours). **Not tried:** Linux,
Windows, TLS on the port, a real sending system.

## What you need

Tutorial 2's requirements. The feed is off unless it is given an address, so stop the stack if it is running, and
start it with one:

```sh
sh scripts/try-it.sh down
EPR_MLLP_BIND=127.0.0.1:2575 sh scripts/try-it.sh up
set -a; . ./.try-it/env; set +a
API=http://127.0.0.1:1241
```

The port speaks MLLP, the usual way to carry HL7 v2: no sign-in and no encryption. That is why it listens on this
machine only, and refuses to start on any other address unless told to.

## Step 1: ask what a message would do

The messages are in `operations/hl7/samples`, a segment a line. This one registers Ann Sample:

```sh
cat operations/hl7/samples/a28-register.hl7
```

```text
MSH|^~\&|REG|CLINIC|EPR|HOSP|20261117090000||ADT^A28^ADT_A05|{{control}}|P|2.5
EVN|A28|20261117090000
PID|1||{{mrn}}^^^LOCAL~9434765919^^^NHS^NH||Sample^Ann^Marie||19800314|F|||1 Test Street^^Testtown^^TT1 1TT||01632960001
```

A clinical administrator can ask what it would do, and nothing is kept:

```sh
ADMIN=$(sh scripts/keycloak-dev-token.sh dev.admin)
MSG=$(node -e 'const m=require("fs").readFileSync(process.argv[1],"utf8").trimEnd().split("\n").join("\r").replaceAll("{{control}}","DRY-1").replaceAll("{{mrn}}","T-1001"); console.log(JSON.stringify({message:m}))' operations/hl7/samples/a28-register.hl7)
curl -s -H "authorization: Bearer $ADMIN" -H 'content-type: application/json' "$API/api/feed/dry-run" -d "$MSG" | tr ',' '\n' | grep would
```

```text
"would":"created"}
```

## Step 2: send it

`scripts/hl7/send.mjs` fills in a new control id, sends the message and prints the answer:

```sh
node scripts/hl7/send.mjs --mrn T-1001 operations/hl7/samples/a28-register.hl7
```

```text
a28-register.hl7	1	AA	
```

`AA` is HL7's "accepted". Find the patient as a clinician:

```sh
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=Sample" | tr '{[' '\n\n' | grep -E 'author|value|family'
```

```text
"author":"mllp:adt-feed","drill":false,"id":"…","patient":
"system":"urn:hl7v2:LOCAL","value":"T-1001"},
"system":"https://fhir.nhs.uk/Id/nhs-number","value":"9434765919"}],"names":
"family":"Sample","given":
"system":"phone","value":"01632960001"}]},"version":1}]}
```

Things to notice:

- **The author is the feed**, a name the deployment sets. It is never taken from the message.
- **The sender's own number is kept beside the national one**, each under its own system, so the next message about
  this patient finds the same record.

## Step 3: an update, and the same update again

```sh
node scripts/hl7/send.mjs --mrn T-1001 operations/hl7/samples/a08-update.hl7
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=Sample" | tr '{[' '\n\n' | grep -E 'postal|phone|version'
```

```text
a08-update.hl7	1	AA	
"postal_code":"TT1 1TT"},
"postal_code":"TT1 2TT"}],"birth_date":"1980-03-14","id":"…","identifiers":
"system":"phone","value":"01632960001"},
"system":"phone","value":"01632960002"}]},"version":2}]}
```

The new address and phone were **added**; the old ones are still there. The update message carried no national
number, and the record kept its own: an update never blanks what a message leaves out. Send the same update again:

```sh
node scripts/hl7/send.mjs --mrn T-1001 operations/hl7/samples/a08-update.hl7
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=Sample" | tr ',' '\n' | grep '"version"'
```

```text
a08-update.hl7	1	AA	
"version":2}]}
```

Accepted, and still version 2: a repeat of what is held writes nothing.

## Step 4: messages the record will not take

A national number that fails its check, and a message type the feed does not handle:

```sh
node scripts/hl7/send.mjs operations/hl7/samples/bad-national-number.hl7 operations/hl7/samples/oru-not-handled.hl7
```

```text
bad-national-number.hl7	1	AR	kept for review by a person; do not resend; National health number fails the modulus 11 check
oru-not-handled.hl7	1	AR	kept for review by a person; do not resend; message type ORU\S\R01 is not handled (ADT\S\A01, A04, A08, A28, A31)
```

`AR` is "rejected", and the words tell the sender not to try again: nothing was created, and the message is kept.
A clinical administrator sees the queue:

```sh
curl -s -H "authorization: Bearer $ADMIN" "$API/api/feed/refusals" | tr '{' '\n' | grep -o '"kind":"[a-z]*"\|"reasons":\[[^]]*\]'
```

```text
"kind":"conflict"
"reasons":["National health number fails the modulus 11 check"]
"kind":"unsupported"
"reasons":["message type ORU^R01 is not handled (ADT^A01, A04, A08, A28, A31)"]
```

A clinician who asks for the queue is refused (403): a kept message holds a person's details.

Things to notice:

- **A refused message is not lost.** It waits for a person, who reads it, acts, and marks it resolved
  (`POST /api/feed/refusals/{id}/resolve`, not run here).
- **The reason names the field, never its value.** The bad number itself is only in the stored message.
- **A new patient who may already be here is refused too**, and kept, says
  [the feed's page](../../../operations/hl7/README.md); that was not run here. The feed never decides that two people
  are one; [tutorial 3](../03-a-duplicate-and-a-merge/index.md) shows a person deciding.

## What this does not show

- TLS and sender certificates on the port: [the feed's page](../../../operations/hl7/README.md) describes them.
- Working the queue in the interface, and resolving a refusal.
- A report of death (`a08-death.hl7`), admissions and the other samples.
- A real sending system. Every one differs, and [going live with a feed](../../../operations/hl7/going-live.md) has
  never been used.
- Anything but patient identity: no results, orders or documents arrive this way.

When you have finished, `sh scripts/try-it.sh down` stops the stack and the listener with it.

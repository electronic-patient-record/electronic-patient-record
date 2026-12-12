# Tutorial 5: the patient's own view

In this tutorial you make a sign-in for a patient, tie it to one record as an administrator (and see why that needs a
reason), and then, as the patient, read your own record and the list of everyone who has looked at it.

**Not for clinical use. Development only.** Made-up people on your own machine. It follows
[tutorial 2](../02-run-the-record/index.md): the stack from `sh scripts/try-it.sh up` must be running. It does not
need tutorials 3 and 4.

Run as written on 2026-12-11 on macOS with Podman 5: every command block below was taken from this page and run in
order on a new stack, and the answers quoted are the ones it gave (ids and times differ on yours). **Not tried:** Linux,
Windows, the same steps in the browser (the interface has a "My record" page), a proxy such as a parent.

## What you need

The running stack of tutorial 2, `curl`, Node (tutorial 2 needs it already), and a terminal at the repository root:

```sh
set -a; . ./.try-it/env; set +a
API=http://127.0.0.1:1241
```

## Step 1: a sign-in that is nobody yet

Make a user with the `patient` role, and ask what records are theirs:

```sh
sh scripts/keycloak-dev-user.sh dev.patient patient
PATIENT=$(sh scripts/keycloak-dev-token.sh dev.patient)
curl -s -H "authorization: Bearer $PATIENT" "$API/api/me/patients"
```

```text
{"records":[]}
```

None. A patient cannot search either:

```sh
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $PATIENT" "$API/api/patients?family=SandboxAlder"
```

```text
403
```

Having the role is not enough. Somebody has to say which record this person is.

## Step 2: an administrator ties the sign-in to a record

The sign-in is known to the service by the `sub` in its token. Read it, and find Ada Sandboxalder's record:

```sh
SUB=$(node -e 'console.log(JSON.parse(Buffer.from(process.argv[1].split(".")[1],"base64url")).sub)' "$PATIENT")
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
ADA=$(curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=SandboxAlder" | tr '{' '\n' | grep '"identifiers":\[$' | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)
echo "$SUB is to be $ADA"
```

Only a clinical administrator records who is the patient. First, with no reason:

```sh
ADMIN=$(sh scripts/keycloak-dev-token.sh dev.admin)
curl -s -H "authorization: Bearer $ADMIN" -H 'content-type: application/json' "$API/api/patients/$ADA/relationships" \
  -d "{\"relationship\":{\"subject\":\"$SUB\",\"kind\":\"self\",\"status\":\"active\"}}"
```

```text
{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"the record was refused","errors":["reason: say how this person's identity was checked; it is required for a self or proxy relationship"]}
```

The service cannot know that the person at the desk is Ada. A person checks, and must say how:

```sh
curl -s -H "authorization: Bearer $ADMIN" -H 'content-type: application/json' "$API/api/patients/$ADA/relationships" \
  -d "{\"relationship\":{\"subject\":\"$SUB\",\"kind\":\"self\",\"status\":\"active\"},\"reason\":\"Tutorial: photo identity seen at the desk\"}" | tr ',' '\n' | grep kind
```

```text
"kind":"self"
```

Things to notice:

- **Nobody gives themselves access.** The patient cannot make this link, and neither can a clinician.
- **The reason is kept, and nothing checks it.** It is the administrator's word. This is the weakest step of the
  whole flow, and the [hazard log](../../../governance/clinical-safety/hazard-log.csv) (H-011) says so: no second
  person approves a link.

## Step 3: read your own record

```sh
curl -s -H "authorization: Bearer $PATIENT" "$API/api/me/patients" | tr ',' '\n' | grep -E '"family"|"relationship"'
```

```text
"names":[{"family":"SandboxAlder"
"relationship":"self"}]}
```

To read a part of the record, the patient says why they ask: the purpose is `patient-access`. Without it the request
is refused, because the default purpose is one for staff:

```sh
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $PATIENT" "$API/api/patients/$ADA/allergies"
curl -s -H "authorization: Bearer $PATIENT" -H 'x-purpose-of-use: patient-access' "$API/api/patients/$ADA/allergies" | tr ',' '\n' | grep substance | head -1
```

```text
403
"allergy":{"substance":"Penicillin"
```

Another patient's record stays closed, whatever purpose is given:

```sh
OTHER=$(curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=SandboxBirch" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $PATIENT" -H 'x-purpose-of-use: patient-access' "$API/api/patients/$OTHER"
```

```text
403
```

## Step 4: who has looked at my record

```sh
curl -s -H "authorization: Bearer $PATIENT" "$API/api/me/patients/$ADA/access-log" | tr '{' '\n' | grep '"what":"care relationships"' | head -1
```

```text
"at":"…","break_glass":false,"by":"staff","did":"created","id":…,"organisations":[],"purpose":"operations","refused":false,"roles":["clinical-admin"],"what":"care relationships"},
```

That line is the administrator tying the sign-in to the record, a moment ago. Read the whole answer: every read and
write since the stack started is there, the patient's own included (`"by":"you"`), and the one refused request of
step 3 (`"refused":true`).

Things to notice:

- **Staff are shown by role, not by name.** The patient sees that a clinical administrator or a clinician acted, when,
  for what purpose, and whether it was an emergency access; not who. Whether a patient should see names is a
  decision for each deployment and is not built.
- **It says what was touched, never what it contained.** "record", "identity record", "care relationships".
- **It comes from the audit trail** of [tutorial 3](../03-a-duplicate-and-a-merge/index.md), so it cannot be edited.

## What this does not show

- The "My record" page of the interface.
- A proxy: a parent or an attorney, with terms that say what they may read and until when.
- How a real patient would sign in. That is the identity provider's work, and proving that an account belongs to a
  patient is the deployment's.
- Asking for a correction, or recording a refusal of treatment, as the patient.
- Ending the link: an administrator ends it with a new version, and the patient's access ends with it. Not run here.

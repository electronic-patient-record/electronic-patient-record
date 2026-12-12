# Tutorial 7: exploring the API

In this tutorial you find your way around the REST API with `curl`: where the list of routes is, what a refusal
looks like, why a read names its purpose, and how to send a create safely twice. It is for someone who will write a
client, or wants to read the service's answers before the code.

**Not for clinical use. Development only.** Made-up people on your own machine.

Run as written on 2026-12-12 on macOS with Podman 5, on the stack of tutorial 2: every command block was taken from
this page and run in order. **Not tried:** Linux, Windows.

## What you need

The stack of [tutorial 2](../02-run-the-record/index.md) running. In a terminal at the repository root:

```sh
set -a; . ./.try-it/env; set +a
API=http://127.0.0.1:1241
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
```

## Step 1: the list of routes

Every route the service serves is in its OpenAPI document, made from the code (a test fails when the committed copy,
[`openapi.json`](../../../electronic-patient-record-service-with-rust/openapi.json), falls behind). Each protected
route names the policy resource and action that decide who may call it:

```sh
curl -s -H "authorization: Bearer $TOKEN" "$API/api/openapi.json" | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const p=JSON.parse(s).paths["/api/patients/{id}"].get;console.log(p["x-epr-resource"]+" "+p["x-epr-action"])})'
```

```text
PatientIdentity Read
```

The document describes error bodies, not request or success bodies: it is an inventory, not a contract, so a client
cannot be generated from it yet ([API surface](../../../spec/09-api-surface.md#openapi-document-os-7)). There is no version
in the path: the version is a request header, `Accepts-version`, and today there is one version and the header is
not read.

## Step 2: what a refusal looks like

Every refusal on `/api` is an [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457) problem, served as
`application/problem+json`. Without a token:

```sh
curl -s "$API/api/patients?family=SandboxAlder"
```

```text
{"type":"about:blank","title":"Unauthorized","status":401,"detail":"missing authorization header"}
```

`title` is the standard reason for the status; `detail` is the service's own words. A record that is not there, or
an id that is not an id, gets the same answer, so a refusal never says which:

```sh
NOPE=not-an-id
curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients/$NOPE"
```

```text
{"type":"about:blank","title":"Not Found","status":404,"detail":"not found"}
```

A record that breaks a rule is refused with every reason at once, in English (`errors`) and as stable codes
(`error_codes`, one per reason in the same order) that a client can put in its reader's language:

```sh
curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' "$API/api/patients" -d '{"patient":{"names":[{"given":["Ex"]}],"birth_date":"1990-02-30"}}'
```

```text
{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"the record was refused","error_codes":["family_name_required","birth_date_invalid"],…}
```

## Step 3: a read names its purpose

A read of a patient may say why it is made, in `X-Purpose-Of-Use`; the access check and the audit row use it. A
value the service does not know is refused rather than ignored:

```sh
ADA=$(curl -s -H "authorization: Bearer $TOKEN" "$API/api/patients?family=SandboxAlder" | tr '{' '\n' | grep '"identifiers":\[$' | sed -n 's/.*"id":"\([^"]*\)".*/\1/p' | head -1)
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $TOKEN" -H 'x-purpose-of-use: treatment' "$API/api/patients/$ADA"
curl -s -H "authorization: Bearer $TOKEN" -H 'x-purpose-of-use: shopping' "$API/api/patients/$ADA"
```

```text
200
{"type":"about:blank","title":"Bad Request","status":400,"detail":"unknown X-Purpose-Of-Use"}
```

Which purposes a role may use, and what each one opens, is in [access control](../../../spec/access-control/index.md);
[tutorial 5](../05-the-patients-own-view/index.md) uses `patient-access`.

## Step 4: sending a create twice, safely

A network can lose the answer to a create that was saved. Send the create with an `Idempotency-Key` and send it
again, unchanged, with the same key: the second is a replay of the first answer, marked `Idempotent-Replayed`, and
nothing is written twice.

```sh
K=tutorial-7-$(date +%s)
B='{"patient":{"names":[{"family":"SandboxExplorer","given":["Ira"]}],"birth_date":"1968-03-11"}}'
for i in 1 2; do
  curl -s -o /dev/null -D - -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' -H "idempotency-key: $K" "$API/api/patients" -d "$B" | grep -iE '^(HTTP|idempotent-replayed)' | tr -d '\r'
done
```

```text
HTTP/1.1 201 Created
idempotent-replayed: true
```

The same key with a different body is refused, because the first may already be saved:

```sh
curl -s -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' -H "idempotency-key: $K" "$API/api/patients" -d '{"patient":{"names":[{"family":"SandboxExplorer","given":["Ivy"]}],"birth_date":"1968-03-11"}}'
```

```text
{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"this Idempotency-Key was used for a different request","code":"idempotency_key_reused"}
```

Run on a stack that already holds this record, the first create is refused instead as a possible duplicate (409);
`sh scripts/try-it.sh down` and `up` give a fresh one. A key lasts 24 hours and belongs to the person who sent it. The clinician interface does this for every form
([API surface](../../../spec/09-api-surface.md#idempotent-creates-of-1)).

## What this does not show

- Request and success bodies: they are not in the OpenAPI document yet; the service's tests and the specification
  hold them.
- The FHIR interface beyond `metadata` (tutorial 2): its refusals are FHIR `OperationOutcome` resources, not
  problems.
- Paging and limits of lists, rate limits (429), and integration tokens for a system rather than a person.
- A second API version: none exists, so `Accepts-version` is not read.

When you have finished, `sh scripts/try-it.sh down` stops the stack and **deletes its data**.

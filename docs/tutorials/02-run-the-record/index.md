# Tutorial 2: run the record on your machine

In this tutorial you start the whole system on one machine with 24 made-up patients, sign in as a clinician, open a
record, and call the API. One command does the setup; the last section lists what it runs, so you can do each step by
hand.

**Not for clinical use. Development only.** Everything listens on `127.0.0.1` only, over plain HTTP, with a
development Keycloak. Never enter real patient data, and never put this stack on a network.

Run as written on 2026-12-10 on macOS with Podman 5, from a warm build (about 40 seconds; a first build of the API
takes several minutes). **Not tried:** Linux, Windows, or a machine with no Rust build cache. A test
(`scripts/test_try_it.sh`) covers what the script refuses; the full run is done by hand.

## What you need

- [Git](https://git-scm.com/), [Rust](https://rustup.rs/) (the repository pins the version), Node 26 and
  [pnpm](https://pnpm.io/), `curl` and `openssl`.
- [Podman](https://podman.io/), running (`podman machine start` on macOS), for PostgreSQL 19 and Keycloak.
- These ports free on `127.0.0.1`: 5599 (PostgreSQL), 8081 (Keycloak), 1241 (the API), 4310 (the interface).

## Step 1: start it

```sh
git clone https://github.com/electronic-patient-record/electronic-patient-record.git
cd electronic-patient-record
sh scripts/try-it.sh up
```

It prints five steps and then where to sign in, with two users and a password it made up for this run:

```text
Ready. NOT FOR CLINICAL USE: made-up patients only, on this machine only.

  Open       http://127.0.0.1:4310   (use 127.0.0.1, not localhost)
  Sign in    dev.clinician   password …   (a clinician, on every sandbox patient's care team)
             dev.admin       password …   (a clinical administrator)
```

The passwords are kept in `.try-it/env`, which git ignores. `sh scripts/try-it.sh status` says what is running.

## Step 2: sign in and find a patient

1. Open <http://127.0.0.1:4310>. Use `127.0.0.1`, not `localhost`: the development sign-in allows only that address.
2. Choose **Sign in**, and sign in as `dev.clinician`.
3. Choose **Patients**. In **Family name** type `Sandbox` and choose **Search**. The search matches the start of the
   family name, so all 24 made-up patients are listed, from `SandboxAlder, Ada`.
4. Choose **Open** beside `SandboxAlder, Ada`.

## Step 3: read the record

The top of the page is the patient banner. For Ada it reads:

```text
SANDBOXALDER, Ada
Born: 1930-01-01 · Age: 96 years
Needs: none recorded. This does not mean there are none.
National health number: 999 100 0003
Allergies: Penicillin
```

Things to notice, because they are the project's rules:

- **Absent is never "none".** Where nothing is recorded the page says so, and says that this does not mean there is
  nothing. Open a patient with no allergy recorded (`SandboxBirch, Ben`) and read the allergy line.
- **The banner shows the record as stored**, not what is being typed into a form.
- **Vital signs** lists a heart rate and a temperature, each with where it sits in the range given, when it was
  measured and when it was written. The loader dates them an hour and two hours back, so each says "late entry".
  Record another with **Record a vital sign**, then choose **Correct** on it: the earlier version is kept, and
  **History** shows both. Nothing in the clinical record is deleted.

## Step 4: see access control work

1. Sign out, and sign in as `dev.admin` (a clinical administrator).
2. Find `SandboxAlder, Ada` again. The administrator can read who the patient is, and is refused the clinical
   sections: they are not on Ada's care team. The page says it is not shown, never that there is nothing.

A clinician reads and writes a patient's clinical record only when on that patient's care team (or after declaring
emergency access, which is reviewed). Only a clinical administrator records who is on a care team. The loader put
`dev.clinician` on all 24.

## Step 5: call the API

The API enforces sign-in. Get a token for the development user, using the password from step 1:

```sh
export DEV_USER_PASSWORD=…          # as printed by try-it.sh
TOKEN=$(sh scripts/keycloak-dev-token.sh dev.clinician)
curl -s -H "authorization: Bearer $TOKEN" 'http://127.0.0.1:1241/api/patients?family=SandboxAlder'
```

The same patient through the FHIR R4 interface, with the `id` from that answer:

```sh
curl -s -H "authorization: Bearer $TOKEN" http://127.0.0.1:1241/fhir/R4/Patient/<id>
curl -s -H "authorization: Bearer $TOKEN" http://127.0.0.1:1241/fhir/R4/metadata
```

`metadata` is the CapabilityStatement: it lists what the FHIR interface does, and says no conformance is claimed.
Every route is in [`openapi.json`](../../../electronic-patient-record-service-with-rust/openapi.json). With no token
every route except the health checks answers 401.

## Step 6: stop it

```sh
sh scripts/try-it.sh down
```

This stops the two processes the script started, removes its two containers, and **deletes the data**.

## If something goes wrong

| What you see | Why, and what to do |
|---|---|
| `port … is in use` | Another program holds the port. Set `EPR_TRY_PG_PORT`, `EPR_TRY_API_PORT` or `EPR_TRY_UI_PORT` (3000, 4310 or 5173 only); Keycloak's 8081 is fixed |
| `.try-it exists` | An earlier run is still there. Run `sh scripts/try-it.sh down` |
| Sign-in returns to an error page | The address bar says `localhost`. Use `127.0.0.1` |
| The API answers 401 `InvalidSignature` or `ExpiredSignature` to a fresh token | The Podman machine's clock has drifted (after sleep). `podman machine ssh "sudo date -u -s @$(date -u +%s)"` |
| Time fields cannot be typed in; only "Now" works | The stack runs with no site time zone, because `EPR_SITE_TIME_ZONE` was set and empty. Leave it unset for Europe/London, or name another zone (`EPR_SITE_TIME_ZONE=Europe/Paris`). Set it empty only to see that case |
| `could not find a matching machine for connection`, or `unknown machine state` (macOS) | `podman compose` cannot ask the Podman machine for its socket, though `podman ps` works. Point compose at the socket directly: `export DOCKER_HOST="unix://$(ls "$TMPDIR"/podman/*-api.sock)"`, then run the command again |
| A step failed | The logs are in `.try-it/`: `api.log`, `ui.log`, `migrate.log`, `ui-build.log` |

## What the script runs

Each step by hand, from the repository root. `compose.dev.yaml` publishes the stack's PostgreSQL on `127.0.0.1`, so
that an API run on this machine can use it; `compose.yaml` alone publishes no database port.

```sh
export POSTGRES_PASSWORD=… KEYCLOAK_ADMIN_PASSWORD=… DEV_USER_PASSWORD=…     # any throwaway values
export EPR_DEV_PG_PORT=5599

# 1. PostgreSQL 19 and Keycloak
podman compose -f compose.yaml -f compose.dev.yaml --profile keycloak up -d --wait postgres keycloak

# 2. The API, on this machine (the API refuses a plain-HTTP Keycloak that is not on loopback)
cd electronic-patient-record-service-with-rust
export DB_URL=postgres://epr:$POSTGRES_PASSWORD@127.0.0.1:5599/electronic_patient_record
export EPR_REQUIRE_AUTH=true EPR_SITE_TIME_ZONE=Europe/London EPR_INTEGRITY_MAC_KEY=$(openssl rand -hex 32)
export EPR_KEYCLOAK_URL=http://127.0.0.1:8081 EPR_KEYCLOAK_REALM=epr EPR_KEYCLOAK_AUDIENCES=epr-api
export EPR_KEYCLOAK_ROLE_MAP_FILE=$PWD/../operations/keycloak/role-map.json
cargo run -- db migrate
cargo run -- start --binding 127.0.0.1        # leave running; continue in another terminal, same variables
cd ..

# 3. Two development users
sh scripts/keycloak-dev-user.sh dev.clinician clinician
sh scripts/keycloak-dev-user.sh dev.admin clinical-admin

# 4. The synthetic sandbox
EPR_SANDBOX_BEARER=$(sh scripts/keycloak-dev-token.sh dev.clinician) \
EPR_SANDBOX_ADMIN_BEARER=$(sh scripts/keycloak-dev-token.sh dev.admin) \
  node scripts/sandbox/load.mjs --yes-this-is-a-sandbox --url http://127.0.0.1:1241

# 5. The clinician interface
cd electronic-patient-record-ui-with-svelte && pnpm install --frozen-lockfile && pnpm run build
EPR_ENVIRONMENT=local EPR_ALLOW_INSECURE_COOKIE=1 EPR_API_URL=http://127.0.0.1:1241 \
EPR_OIDC_ISSUER=http://127.0.0.1:8081/realms/epr EPR_OIDC_CLIENT_ID=epr-web EPR_PUBLIC_URL=http://127.0.0.1:4310 \
  pnpm exec vite preview --host 127.0.0.1 --port 4310 --strictPort
```

More on each part: [Keycloak for development](../../../operations/keycloak/README.md), the
[sandbox](../../../operations/sandbox/README.md), the [service](../../../electronic-patient-record-service-with-rust/README.md)
and the [interface](../../../electronic-patient-record-ui-with-svelte/README.md).

## What this did not show

- **Nothing about production.** No TLS, no second factor, no backups, a development identity provider, an API built
  without optimisation. [The path to production](../../../governance/production-readiness.md) lists what a real
  deployment needs; none of it is done.
- **Most of an electronic patient record is not built**: no notes, orders, medications, results feed or scheduling.
  [Implementation status](../../../spec/14-implementation-status.md) says exactly what is.
- The HL7 v2 feed, the patient's own view (**My record**), merging two records and emergency access are built and are
  not covered here.

Back to the [tutorials](../index.md).

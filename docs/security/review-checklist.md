# Security review checklist

For a change that touches authentication, authorization, consent, audit, cryptography, input parsing, secrets, or a
new path that needs no token: the kinds of change the [security policy](policy.md#4-secure-development) says need a
test that fails without them. Use it with the general [review checklist](../../CONTRIBUTING.md#review-checklist). Each
line is a rule the project already holds; the test or file named is where it is held. It adds no rule of its own, and
it is not a penetration test or an audit (none has been done: [policy section 11](policy.md#11-not-done)).

## Any security-relevant change

- [ ] A test fails without the change, and for the parts that matter most the author broke the code on purpose and saw
      the test fail; the changelog says so.
- [ ] Nothing was made to pass by weakening a guard, a census or an allow-list; an exception is recorded with a reason
      and an expiry ([policy section 9](policy.md#9-exceptions)).
- [ ] The changelog says what was not done and not verified.

## A new or changed route

- [ ] It has a policy entry and an authentication decision: `electronic-patient-record-service-with-rust/tests/route_census.rs` fails otherwise.
- [ ] It is in the OpenAPI document with the roles that may call it (`openapi_census.rs`,
      `openapi_responses_roles.rs`), on the unversioned `/api` path.
- [ ] A read about a patient asks for a purpose of use and is decided with the care relationship and consent
      ([access control](../../spec/access-control/index.md); `purpose_sweep.rs`).
- [ ] Where saying "refused" would tell that a record exists, it answers `404`, not `403`.
- [ ] Each access, allowed or refused, writes an audit row, and a write whose audit row fails is refused
      (`audit_coverage.rs`).
- [ ] Hostile input gets a refusal, never a `500` with internals: the seeded sweep (`chaos_api.rs`) covers the route.

## Data in logs, errors and metrics

- [ ] No personal data or clinical value in a log line, an error text, a metric or an audit row's detail
      (`http_log_privacy.rs`; for the HL7 feed, the marker tests in `mllp_feed.rs`).
- [ ] No new cookie or browser storage unless it is listed on the privacy page (`tests/unit/privacy.test.ts` in the UI).

## Tokens, keys and secrets

- [ ] No secret, key or token in the repository, a fixture or a test; test keys are made when the test runs.
- [ ] A new secret reaches the service through its environment or a file, has no usable default, and a missing or
      wrong one stops the service starting.
- [ ] Token checks keep signature, issuer, audience and expiry (`keycloak_guard.rs`); a token that cannot be
      verified is refused.

## The record and the audit trail

- [ ] No path deletes or rewrites clinical data or an audit row; the database triggers stand
      (`audit_immutable.rs`), and a migration adds no delete.

## The UI

- [ ] The Content Security Policy and security headers are unchanged or stricter (`tests/unit/security-headers.test.ts`);
      no inline `style=""` and no new script source.
- [ ] The proxy still refuses paths outside `/api`.

## Dependencies

- [ ] A new direct dependency is named with why in its commit, is past the cooldown, and passes `cargo deny` or
      `pnpm audit`; an advisory carried has a reason and an expiry (`advisory_expiry.rs`).

## Not covered here

Penetration testing, a threat model per change, and anything about a deployment (TLS, disks, keys at rest, backups):
those are the deployer's ([policy section 10](policy.md#10-what-a-deployer-must-do)).

## 9. API Surface

| Path | Method | Status |
|---|---|---|
| `/_health/live`, `/_health/ready`, `/_health/startup` | GET | `axa` built-ins; public. `/_health/ready` asks the database as a named check, reuses an answer for a few seconds, and on failure answers 503 as an RFC 9457 problem (`application/problem+json`, `code` `not_ready`) that still carries `"ok": false` and `"failed": ["database"]`. Since `axa` 0.6, an unmatched path, a wrong method and an extractor's rejection are problems too, quoting nothing the caller sent: a 404's `detail` is the fixed `Resource was not found`, and a 405 has none (`tests/http_patients.rs`) |
| `/_dependencies` | GET | Public. Says what is down (PX-5): `{"ok": false, "checked": ["database", "keycloak"], "degraded": ["keycloak"]}`. **Always 200:** it reports and refuses nothing, so a stopped key service never takes the API out of a load balancer, which `/_health/ready` would. `checked` holds the database and each key service this deployment configures (`keycloak`, `paseto-keys`), so one that is not configured never reads as up. One answer is reused for 5 seconds and one round runs at a time, passed or failed, with 2 seconds for each dependency. A key service is asked by opening a TCP connection, which shows it is listening and no more. `paseto-keys` is also degraded while the API holds no usable key from it (RV-49). Labels only: an address or an error's text goes to the log |
| `/api/patients/compare` | POST | built; body `{a, b}` of `Patient`; returns `MatchResult` |
| `/api/patients/confirm` | POST | built (DR-20); body `{family, given, birth_date, identifier}`, the last as `system\|value`; answers `{"result": "match", "id", "site_time_zone", "site_time_zone_set"}` or `{"result": "no_match"}` and nothing else. See [adding what you may not read](patient-refusal-of-disclosure-of-records/index.md#adding-what-you-may-not-read) |
| `/api/patients`, `/api/patients/{id}` | CRUD | planned (ID-3) |
| `/api/audit` | GET | planned (AU-2) |
| `/fhir/R4/metadata` | GET | built; a CapabilityStatement whose resource types and interactions are generated from the mounted routes (parses as FHIR R4); the notes and search parameters on each are written by hand |
| `/fhir/R5/metadata`, `/fhir/R5/Patient`, `/fhir/R5/Patient/{id}`, `/fhir/R5/AllergyIntolerance`, `/fhir/R5/Condition`, `/fhir/R5/Condition/{id}`, `/fhir/R5/Observation`, `/fhir/R5/Flag`, `/fhir/R5/DeviceAssociation`, `/fhir/R5/Device/{id}` | GET | built (IO-16); a read-only R5 view derived from the R4 answer (implants as `DeviceAssociation` with each `Device` included, written as R5 directly: OM-8; after a merge a `Device` or `Condition` read by its id, in R4 and R5, is of the surviving record, as in a search), base R5 with no UK Core or US Core claim; see [interoperability](interoperability/index.md) "FHIR R5" |
| `/fhir/R4/{Type}` and `/{id}`, `_history`, `$everything`, `$export`, `Patient/$match`, `$summary` | | planned (RC-, IO-) |
| `/.well-known/smart-configuration` | GET | planned (IO-2) |

All routes except the three probes require a valid bearer token (built). Tests keep the mounted FHIR routes and the CapabilityStatement equal (IO-1): the route list is generated, and `the_capability_statement_lists_exactly_the_mounted_routes` (and `…_at_its_date` for R5, whose resource list is generated the same way since 2026-12-18), `…_notes_name_exactly_the_mounted_types_that_have_any` and `…_lists_the_search_parameters_the_code_reads` check the generator and the hand-written part.

### Referrals (CA-3)

`GET`/`POST /api/patients/{id}/referrals`, `GET …/referrals/{referral_id}` (every version, oldest first) and `POST …/referrals/{referral_id}/events` (`{event, expected_version, note}`). Resource `Referral`: clinician, nurse and allied health read, send and step; the patient and a proxy only read; every other role is refused by the route gate. The state table (`electronic-patient-record-domain/src/referral.rs`) decides which event follows which; a refused step is 422, a stale `expected_version` is 409, an id under another patient is a miss. The sender of a referral acts as the referrer and any other permitted subject as the recipient (OQ-PC2, assumed): the referrer can only request a cancellation, and only another subject confirms it. Each version also carries `next`: the events the state table allows from that state, with who sends each and whether it needs a note (empty in an end state), so a screen holds no copy of the table. Audit rows carry ids, versions, states and the role, never the reason, the question or a note.

### Inbound referral messages and their queue (PC-2)

`POST /api/referral-messages` (`{referral_ref?, event?, note?, message}`) is an outcome, decline or interim note from a recipient system. It moves the referral it names, or is queued; the answer is 200 either way (`{result: "moved", referral, version, state}` or `{result: "queued", queue_id, kind}`) and never repeats the message. A queued message has one of three kinds: `no-id`, `unknown-id`, `refused-by-table` (the state table, the wrong sender, a missing note or an unknown event). `GET /api/referral-queue/count`, `GET /api/referral-queue` (open entries, no text) and `GET /api/referral-queue/{id}` (with the note and message as received) and `POST /api/referral-queue/{id}/clear` (`{how: "matched" | "dismissed", referral_id?, reason}`; a hand match records the link and changes nothing in the referral; once only, 409 after). Resource `ReferralQueue`: **assumed, awaiting the maintainer (OQ-PC4)**: the integrator role sends, the clinical administrator reads and clears; no care relationship applies. Audit rows carry ids, kinds, states and the way a message was cleared, never the message, a note or a reason.

### Overdue checks of a need (PX-2, OQ-PX2)

**Drill records on a list across patients (EC-10, H-033).** Every entry of `GET /api/tasks`, `/api/referrals/worklist`, `/api/watch-list` (active and lapsed), `/api/overdue-reviews`, `/api/disclosure-reviews`, `/api/death-reports` and `/api/break-glass/reviews` has `drill`: `true` when the patient is a drill or test record. These lists hold pointers and no name, so nothing else on them would say so. The entry is marked and not left out: leaving it out would hide a real patient registered as a drill by mistake, and an exercise would have no tasks to do. If the flag cannot be read, the whole request fails. The counts beside the lists include drill entries, and a drill entry takes one of the list's places.

`GET /api/disclosure-reviews` lists every disclosure outside that the patient was not told of (`told` is `no` or `not-yet`), not entered in error, whose day to look again (`review_on`) is today or before on the site's day (`EPR_SITE_TIME_ZONE`, as for tasks and the watch list), across patients, oldest day first, up to 50 (`{items: [{disclosure_id, patient_id, version, review_on, told}], limit, more}`), and `GET /api/disclosure-reviews/count` gives `{open}`. For the clinical administrator only (resource `DisclosureReviews`, OM-4, H-090). Ids and days, never what went, to whom or why; each look is audited with the count.

`GET /api/overdue-reviews` lists every active need whose date to check has passed on the site's day, across patients, oldest date first, up to 50 (`{items: [{adjustment_id, patient_id, version, review_by, contact_held}], limit, more, accountable_role}`), and `GET /api/overdue-reviews/count` gives `{open}`. For the on-duty clinician only. Ids and dates, never a code, note or reason. [Overdue checks](reasonable-adjustments/index.md#overdue-checks-across-patients).

### Patient merge decisions (CQ-52)

`POST /api/patients/{id}/merge` returns 201 with the link and `conflict_codes` from the decision made inside the
merge transaction. Each entry has the matcher's stable `code` and any fields explaining it. An empty list means
that the matcher reported no conflicts. A review can have a score of 1.0. Use `match_decision` to distinguish it
from an automatic link. A non-match still returns 422 with its conflict codes. Link history and unmerge responses
omit the codes because the store retains only the score and decision.

`GET /api/patient-links/clashes` (a clinical administrator; CQ-46) reads the merged groups, up to 500 a call, and lists each pair of records in one group whose verified national identifiers differ (`{clashes: [{survivor, records, conflict_codes}], groups, limit, next}`; `?after=` takes the `next` of the answer before). Ids and codes only, and it changes nothing: such a group was joined before merges refused it, and a person separates it.

### Reports of a death that wait (BV-9, OQ-BV4)

`GET /api/death-reports` lists every report still at `reported`, oldest first, up to 50 (`{items: [{assertion_id, patient_id, version, reported_at}], limit, more, accountable_role, site_time_zone}`), and `GET /api/death-reports/count` gives `{open}`. For clinicians, nurses, clinical administrators and the on-duty clinician. A pointer: no reason, source, reporter or date. See [death assertions](bereavement/death-assertion.md#who-is-told-and-who-is-accountable).

### The referrer's worklist (PC-2, assumed: OQ-PC5)

`GET /api/referrals/worklist` lists the referrals the caller sent that wait for them (`{items: [{referral_id, patient_id, version, state, why, recorded_at, waiting_since}], limit, more, untimed, site_time_zone}`), longest waiting first, with no recipient, reason, question or note; `GET /api/referrals/worklist/count` is `{open}`; `POST /api/referrals/{referral_id}/acknowledge` (`{version}`) says the sender has seen that version: 200 once, 409 for a stale version or a repeat, 404 for a referral the caller did not send, 422 when the current state does not wait. A referral also waits when it has gone quiet for longer than the configured period for its priority (`EPR_REFERRAL_TIMEOUTS`, no default; PC-3, assumed OQ-PC3): `why` is `no-response` (still `requested`, or a cancellation asked for and not confirmed, `cancel-requested`; PC-4) or `no-outcome` (`accepted`, `appointment-booked` or `interim-report`). Such an item cannot be acknowledged (422) and leaves the list when the referral moves. The list answers `untimed: {no_response: [...], no_outcome: [...]}`, the priorities with no period, so a screen can say that a referral of that priority will not appear. A referral waits as a reply (`why: reply`) when its current version is declined, redirected, no-show, deferred, information-requested, interim-report or completed and that version is not acknowledged; a later version is a new item. Resource `ReferralWorklist` (clinician, nurse, allied health): no care relationship is checked at the list, because it holds only the caller's own referrals and no text; the referral itself opens through `/api/patients/{id}/referrals`, which applies the full record-level decision. Audit rows carry ids, counts and versions.

`GET /api/tasks?team=<role>` lists a team's open tasks from rules (TL-3), due first, up to 200 (`{team, items: [Task with reminded_on and rule_source], limit, more, site_time_zone}`; `rule_source` is where the rule version that made the task comes from, or null when the running rules do not hold it (OM-1); `reminded_on` is the latest day the reminder sender, `EPR_TASK_REMINDER_MINUTES`, reminded it, or null); each task is a pointer (patient, rule and version, the rule's own title, due day, reminders, the source's kind and id), with no clinical text. `POST /api/tasks/{task_id}/close` (`{expected_version, status: done|cancelled, reason}`, a reason of 1 to 500 characters) closes one: 200 with the task, 409 for a stale version, 422 for a blank reason or a task already closed, 404 for no task. `POST /api/tasks/dry-run` (`{event, facts, day?}`) answers what the service's rules would make for that event on the site's calendar, drafts included as `approved: false`, each planned task with its rule's `source` (author, evidence, evidence_on, population, limits, predictive; OM-1), and writes nothing but its audit row; a fact the event does not carry, or a day that is not `YYYY-MM-DD`, is a 422. Resource `Tasks`: any member of staff lists and closes; a clinician, the on-duty clinician and the Clinical Safety Officer run the dry run (Read). **Assumed, awaiting the maintainer (OQ-TL3):** a team is a role, and only a caller who holds the team's role lists or closes its tasks (403 otherwise, audited). No care relationship is checked at the list; the record opens through the patient's routes.

`POST /api/tokens` (`{name, description?, scopes, expires_in_days}`) issues an integration token (TL-1): 201 with the token, **shown this once** and never again, and its metadata, with `Cache-Control: no-store`; 409 when the name was ever used (a name is the token's audit agent and is never reused); 422 for a name that is not 2 to 64 lowercase letters, digits and `-`, a life outside 1 to 365 days, or a scope that is not one the integrator role holds (`patient-identity:search`, `patient-identity:create`, `patient-identity:update`, `death-assertion:create`, `referral-queue:create`). `GET /api/tokens` lists every token's metadata, newest first (`{tokens, scopes}`), never the token or its hash. `POST /api/tokens/{token_id}/description` (`{expected_version, description}`) changes the only thing that can change; `POST /api/tokens/{token_id}/revoke` (`{expected_version, reason}`) is final, and a revoked token takes no further change (422). Resource `ApiToken`: **assumed, awaiting the maintainer (OQ-TL4):** the clinical administrator, any of whom may revoke any token. A system signs in with `Authorization: Bearer epr_<id>_<secret>`: it acts as `token:<name>` (the audit agent) with the integrator role, and may do only what that role allows and a scope names (403 otherwise, audited); a token can never manage tokens. A malformed, unknown, expired or revoked token is one 401 with the same body; a database that cannot be reached is a 503. Its last use is recorded at most once a minute. **Write-only secrets (TL-11):** a secret the service holds is in one answer only, the one that makes it; no other answer, the idempotency store or the audit trail holds it, and the OpenAPI census refuses a secret-named field (`secret`, `password`, `passphrase`, `token`, `hash`, `salt`, `credential`, `key`, as a whole word of the field's name) in any response schema except `IssuedToken.token`.

### Lists that are cut short (PR-1)

The feed-refusal list, the break-glass review list and the referral queue list return the oldest 50, a `limit`, and `more`: the store fetches one row beyond the limit and `more` is `true` when it arrives (audit search answers `truncated` the same way). The break-glass and feed screens say the list is cut when `more` is true; the referral queue has no screen yet. A screen talking to an older service that sends no `more` treats a full list as cut. The field is added; no field is renamed. The "showing 50 of N" wording from the proposal is not built: the screens say "this is the oldest {n}, more are waiting". A queue shown oldest first hides the newest entry once 50 are waiting, so this is a safety rule for the queues and a courtesy for the rest.

### Idempotent creates (OF-1)

A `POST` under `/api` may carry `Idempotency-Key: <1 to 255 visible ASCII characters>`, run by `axa-idempotency`
(since 2026-11-07), except `POST /api/patients/confirm` and `POST /api/patients/{id}/break-glass`, whose answers hold only for now (the second gives a repeated request the grant that is open, RV-18), and a route whose answer holds a secret shown once (`POST /api/tokens`, TL-11): keeping that
answer for a replay would store the secret in clear, so there the header is not read, and a retry is a new request (for
a token, a 409 because the name is taken; revoke it and issue another). The request runs once per (token subject, key), whatever the caller's roles and scopes: these are kept beside the key, and a retry by a caller who has since lost one is 403 with `already_written: true` and nothing of the first answer (RV-48). A retry with the same method, path, query and body
returns the first answer, its status, body and content headers, with `Idempotent-Replayed: true`, and writes nothing;
the replay is audited (resource `IdempotentReplay`) and is refused (500) if that row cannot be written. The same key
with a different method, path, query or body is 422 `idempotency_key_reused`. A key whose first request is still
running is 409 `idempotency_in_progress`, with `Retry-After` set to how long the first has run so far, in whole
seconds rounded up (at least 1, at most the time left on its hold; since `axa-idempotency` 0.2.1), and one whose first
request ran but whose answer could not be kept is 409 `idempotency_answer_not_kept`. A run holds its key for the key's whole life, so a request that may have written and
then crashed, or could not keep its answer, is a 409 on retry, never a second write. A key that is not well formed is
400 `idempotency_key_invalid`; a body over 1 MiB with a key is 413. Only a `2xx` or `3xx` is kept: a refusal or
failure releases the key so the corrected request can use it. Keys are per subject and expire after 24 hours
(`axa_idempotency`, swept hourly); the kept answer can hold patient data, so it is the one place a copy of a record is
kept outside the append-only tables, and it is the only table here that deletes. If the key cannot be checked the
request is refused (503 `idempotency_unavailable`), not run unguarded, and the service does not start without the
table. A request without the header behaves as before. `/fhir/` creates and other methods are not covered. Hazard
H-043.

Without a key, a write that makes a new entry stores a second one when it is sent twice; every other write is stored once, because a
version, a lock or a rule stops the second. `tests/sent_twice.rs` holds the list of the first kind (`REPEATS`), sends every write that
it can twice at once to prove it, and fails when a new route is in neither list. `tests/unkeyed_writes.rs` fails when a screen sends one
of them without a key.

### Explicit updates and list limits (TL-13, H-060)

Updates are whole new versions. There is no `PATCH` route. If one is added, it must distinguish an absent field (keep
the old value) from `null` (clear it), and an array supplied by the caller replaces the old array; it never appends
implicitly. The OpenAPI census requires a future PATCH operation to state those semantics.

Every array schema in the OpenAPI document states `maxItems`. A smaller domain limit wins (for example, 16 integration
token scopes and 20 hazard evidence items); otherwise the limit is **1,000**. Before any handler can append a version,
middleware walks a JSON request recursively and refuses an array over 1,000 with 422, `field` (a dotted path),
`max_items` and an English error that repeats the field and limit. It returns no submitted value. Smaller domain limits
continue to be checked by their domain rule. This is a structural guard, not a promise that every response page contains
1,000 items: list endpoints may state and enforce smaller page sizes.

### Export jobs (OF-4)

A large export is queued, encrypted, expires and is logged (decided 2026-12-09). `POST /api/audit/exports` takes the audit export's criteria and `format`, and answers 202 with a job (`id`, `state`, `requested_at`, `expires_at`) and its address in `Content-Location`. `GET /api/audit/exports/{id}` says where it stands; once `ready` it gives `rows`, `truncated`, `next_before`, `bytes` and `sha256`. `GET /api/audit/exports/{id}/file` serves the file while it is ready: 409 before, 410 after it fails or expires. A job is seen only by whoever asked for it (404 for anyone else), and with no export key set the request answers 404, not offered. The synchronous `GET /api/audit/export` stays, capped at 10,000 rows. Bulk Data `$export` (IO-4) is to use the same jobs.

### A write while disclosure is refused (AD-13)

A patient's refusal of disclosure closes a kind of record to reading and does not stop a write (decided by the maintainer 2026-12-23, OQ-DR14):
this is the record of the organisation that gives the care. Whoever could write still can, under `/api` and `/fhir`, and the
refusal opens nothing: role, purpose and care relationship are asked as before. After a write that succeeded, the service decides
whether the caller could **read** that kind of record. If the refusal closes it, the answer under `/api` has only `id`,
`patient_id`, `version`, `state`, `status`, `author` and `recorded_at`, those it had, and `"withheld": "refusal-of-disclosure"`.
Under `/fhir` it has no body, and the `ETag` says the version. The status is the same, so a client knows that the write was made.
When the decision cannot be made, the answer is cut in the same way. A FHIR update that sends `deceased` is refused whether or not
it is right, so that a death cannot be learnt by guessing. `POST …/printed` says what somebody had on the screen, so it is refused
as a read is. An entry is changed by the id its writer gives, and one that a security label hides from their role is still a
404. Closing a task answers its id, version and status only. A keyed create sent again is a 403 with `already_written: true`, and so is a keyed closing of a task that was done before the refusal (RV-17).
A read that only the refusal closes is a 403 with `may_write: true` for staff who treat the patient and may record that kind, so that
a screen can keep its form; anyone else gets the plain 403. Where the patient's identity is refused, it is for whoever may record an entry.
**Telling the patient (DR-13).** A consent that refuses something may say `writing_explained`: `yes`, `no` or `not-said` (when absent, as
for every record from before): whether the patient was told that it closes looking, and that staff who treat them can still write. It
decides nothing. On a consent that refuses nothing it is a 422.
**Written unseen (H-108).** A version written while the refusal kept its writer from reading that kind is marked by the service, in the
transaction of its audit row, in the append-only table `unseen_writes`; the writer neither asks for the mark nor can stop it. A read of
one patient's record then has `written_unseen: true` on that entry, and on the statement that there are no allergies; under `/fhir/R4` and
`/fhir/R5` the resource has the `meta.tag` `written-unseen` (`urn:epr:record-kind`). The mark is on that version only: a later change by
somebody who can read clears it. It is kept under the record that the entry is on, so undoing a merge leaves it with the entry. A
`Condition` or a `Device` read by its own id has the tag as well, and so does the `AllergyIntolerance` that states no known allergies,
which now has a `meta.versionId` (RV-12, RV-13). `epr_unseen_writes_total{kind}` counts them. Messages from a feed are not marked, nor are labels,
photos, sign-offs and suspicions. **Not said yet:** in lists across patients, exports, events and HL7 messages.
Whoever may not read the allergies and states that there are none is not told how many there are: the statement is kept, and the summary
puts an active allergy above it.
`tests/refusal_writes.rs` and `tests/refusal_census.rs` drive every write route. **Not covered:** a refused change can still hint at what is
there, such as the version number of that statement. What a blind write costs is hazard H-108, and what is still lost is H-107.
A shared record, where the patient's choice about additions would apply, does not exist here.

### Error bodies

Every refusal and failure is built by `api_error::ApiError`, never by hand (`tests/error_census.rs`):

- On `/api`: an [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457) problem, served as `application/problem+json` and built with `axa::problem::Problem`: `{"type": "about:blank", "title": reason, "status": code, "detail": message}`. `title` is the status's standard reason; the service's own wording is in `detail`. A field a client acts on sits beside them as an extension (`current_version`, `replaced_by`, `break_glass_offer`, `may_write`, `already_written`, `candidates`, `candidates_cut`, `retry_after_seconds`). An extension may not be named `type`, `title`, `status`, `detail` or `instance`: `Problem` drops it. `instance` is not sent.
- A refused record is a 422 problem with `detail` `the record was refused` and the extension `errors`: `[reason, …]`. A refused patient (create or update) also carries `error_codes`, one stable code per reason in the same order (`family_name_required`, `birth_date_invalid`, `birth_date_in_future` (after tomorrow at the site, RV-60), `national_number_placeholder`, `national_number_check_digit`, `identifier_incomplete`, and on update `temporary_identity_reason_required`), so a client can say it in the reader's language; `errors` stays the English text.
- `GET /api/audit/verify` is not an error answer: its 424 is a report whose `error` member is `key-not-held`, and it stays `application/json`.
- On `/fhir/`: an `OperationOutcome` with one issue, served as `application/fhir+json`. The issue codes are `login`,
  `forbidden`, `not-found`, `conflict`, `invalid` and `exception`.
- The authentication (401) and route-gate (403) middleware answer the same way, by path, and never as plain text.
- A criterion of the wrong type on the audit routes (`outcome=x`, `checkpoint_id=x`) is the same problem 400 as a bad date, not the framework's plain text.
- A body or path value the handler cannot read on `/api` is answered by `axa::extract`: 400 `bad_request` for a body that is not JSON, 415 `unsupported_media_type` for one not sent as JSON, 422 `unprocessable_entity` for one of the wrong shape, each with a `detail` saying what was wrong and quoting nothing the caller sent (`tests/http_patients.rs`). The FHIR routes do not use these: a FHIR refusal is an `OperationOutcome`.
- A 500 says `internal error`. The cause is logged and never sent.

### API versioning

**`ETag` and `If-Match` (PR-6, OQ-PR1 decided 2026-12-09).** The body field `expected_version` stays. Beside it, a route whose request body takes `expected_version` also takes `If-Match: W/"<version>"` (or `"<version>"`): the service puts it into the body, so a stale one is the route's own 409. A body that names a different `expected_version` is 422, and so is one that is there and is not a whole number (a string, `null`, a fraction): only an absent field is filled in (AC-8), `If-Match` on a route that changes no version is 422, and `*`, a list of tags or anything that is not a whole version from 1 is 422: a precondition is never ignored. The answer to a versioned change carries `ETag: W/"<version>"`. `GET /api/patients/{id}`, the one read that answers a single versioned record, carries `ETag: W/"<version>-<digest>"`, where the digest (16 hex characters of SHA-256) covers the whole answer: the read says more than the record's version (merge status, the photo), and axa answers 304 to any `If-None-Match` that holds the answer's tag, so a tag of the version alone let a merge go unseen (H-105). `If-Match` takes that read tag too, and only its version counts. Which routes take it is read from the OpenAPI document, so the two cannot drift (`src/rest_versions.rs`). The OpenAPI document describes `If-Match` on each of those routes and the `ETag` on their answers. Every versioned change answers 200 with the record and its `ETag` but one: ending a suspicion (`POST …/suspicion/outcome`) answers 201 with the suspicion's whole history, whose new version is `current.version`, so it carries no `ETag` (pinned by `rest_versions::tests`). `If-None-Match` on that read is answered 304 only while the whole answer is the same. A FHIR read is never answered 304: a FHIR Patient's tag must be its bare version, and its answer says more (`link`, `active` after a merge), so `If-None-Match` is dropped on `/fhir/` before axa's stack sees it, and the CapabilityStatement says `conditionalRead: not-supported`. Not built: an `ETag` on lists. Tests: `rest_versions::tests` (3), `tests/http_rest_versions.rs` (Postgres; one test sends each versioned route an `If-Match` that disagrees with its body).

The REST API lives at `/api` and is versioned by a request header, `Accepts-version`, never by the path. Do **not**
add `/api/v1`, `/api/v2` or any other version segment to a route. A new version of a route changes behaviour behind the
same path, chosen by the header.

- The header carries the version the client was written for. Naming the values and the default (what a request with no
  header gets) is part of the first change that needs a second version; until then there is one version and the header
  is not read.
- A version the server does not know is refused, not silently served as another one.
- The route table, the census test and the audit `resource_ref` use the unversioned path, so one route has one policy
  entry whatever its version.
- `/fhir/R4` is not this API's version: `R4` is the FHIR release the endpoints implement, fixed by that standard's
  base-URL convention. A different FHIR release would be a separate mount, not an API version.

**Not built:** reading the header, the list of versions, and the refusal of an unknown one. This is the rule, not code.

### OpenAPI document (OS-7)

`GET /api/openapi.json` (authenticated, the same policy row as `/fhir/R4/metadata`) and the committed copy
[`openapi.json`](../electronic-patient-record-service-with-rust/openapi.json) list every served path and method with its
authentication requirement and, for protected routes, the policy resource and action (`x-epr-resource`,
`x-epr-action`). The document is **derived** from `controllers::all_routes()` and `routes::TABLE`, never written by
hand, and `tests/openapi_census.rs` fails when the committed copy is stale, a served route is missing, a public route
lacks its marker, or a path carries a version segment.

**A change that breaks a caller is refused (QA-7).** `tests/openapi_breaks.rs` compares the document the code produces with the committed copy from the caller's side: what may be sent may only widen, and what comes back may only be promised more firmly (a new word in a closed list of an answer is a break). `EPR_BLESS=1` blesses a change that only adds; a break is listed and needs `EPR_BLESS=break`, and a line in the changelog. It sees only what the document says: a new refusal, a role that may no longer call, or a field whose meaning changed is not seen, and nor are the FHIR bodies, which the document does not describe.

**It describes error bodies only** (`components.schemas.Error`, `ErrorList`, `OperationOutcome`, referenced by every 401 and 403; unit tests check real `ApiError` bodies against the required keys and that every reference resolves). It does not describe any request body or success response, so a client cannot be generated from it; it is an inventory of the surface, not a contract. FHIR shapes are in `/fhir/R4/metadata`. The exceptions are `GET /metrics` (200 text, 404, 500), the patient's own routes (`GET /api/me/patients` and its `access-log`, JSON or CSV), the feed refusal routes, the audit routes (search, export, verify), the break-glass routes, the hazard routes, the merge, unmerge and links routes, the photo routes, the allergy-statement route (`PUT …/allergy-statement`), the amendment routes (list, ask, step), the death assertion routes (answer, list, report, step), the consent and relationship routes (list, create, update), the observation routes (list, create, update, versions), the referral routes (list, history, send, step), the inbound referral message and referral queue routes, the allergy routes (`GET`/`POST …/allergies`, `PUT …/allergies/{allergy_id}`) and the patient identity routes, `POST /api/patients`, `PUT /api/patients/{id}`, `GET /api/patients/{id}` and `GET /api/patients`: `Patient`, `Stored`, `CreatePatient`, `UpdatePatient`, `PatientView`, `PatientSearchResults` and the two 409 bodies are described, and unit tests compare their property names with the fields the real types serialise and read. Other body schemas are open work (OS-7).


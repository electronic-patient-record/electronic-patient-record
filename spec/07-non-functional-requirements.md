## 7. Non-Functional Requirements

Targets, not measurements. Nothing here has been measured yet. Where the field stands on each is in
[`benchmark.md`](benchmark.md) (2026-10-30): NFR-2 has first numbers but not for a chart or a typeahead ([BENCHMARKS.md](../BENCHMARKS.md), OS-5), NFR-3's stateless tier is true of the UI only when `EPR_SESSION_REDIS_URL` is set
(OS-8, built, not run behind two replicas), NFR-6's request limit is built per process only (OS-2), NFR-8's OTLP is not built and waits on OQ-OS4, though a labelled request-duration histogram is served at `/metrics` (OS-6).

- **NFR-1 Safety.** Hazard log before shipping (DCB0129 shape); no automatic patient link on missing evidence.
- **NFR-2 Performance.** Chart open p95 ≤ 1 s; patient search/typeahead p95 ≤ 200 ms; order sign p95 ≤ 2 s; FHIR
  read p50 ≤ 10 ms. How these are measured, and the budgets the load harness checks them with, is
  [performance testing](performance-testing.md); results are in [BENCHMARKS.md](../BENCHMARKS.md). Order sign has no
  scenario: no orders exist.
- **NFR-3 Availability.** 99.9%; stateless app tier; PostgreSQL replication; RPO ≤ 5 min, RTO ≤ 4 h; restoration within 72 h
  (proposed HIPAA rule). Downtime snapshot ([plan](../plan.md) §6.5).
- **NFR-4 Accessibility.** WCAG 2.2 AA; axe on every page; keyboard-only operation of critical tasks. **Themes:** the UI uses the browser's light/dark setting, which an in-app control (follow this device, light, dark) can override for that browser; the light and the dark theme each pass WCAG 2.2 AA, checked on every page in both; other themes may fall short, but only when the user chooses one, never by default, and the way back to a passing theme stays readable in every theme ([UI spec, themes](../electronic-patient-record-ui-with-svelte/spec/index.md#themes-th-1); TH-1, required 2026-11-15; light, dark and the control are built and checked, no other theme exists). **Mobile viewability** is part of it: reflow at 320 CSS pixels, touch targets, and a patient banner that stays whole on a phone ([mobile viewability](mobile-viewability.md); proposed 2026-11-04, nothing built).
- **NFR-5 i18n.** Ten locales, `<language>-<region>` names ([locales](locales.md)); times UTC with the user's zone at the edge.
- **NFR-6 Security.** Login enforced by default; TLS 1.2+ (prefer 1.3); AES-256 at rest; MFA; per-tenant keys;
  no secrets in code or images; non-root containers; cargo-deny, SBOM, ZAP.
  **Request limits (OS-2, first slice).** Every authenticated request counts against its token subject in a
  fixed one-minute window held in the process: `EPR_RATE_LIMIT_PER_MINUTE` (default 1200, about 20 a second) for
  everything, and `EPR_RATE_LIMIT_COMPARE_PER_MINUTE` (default 120) for `POST /api/patients/compare`, the call
  that scores a candidate against the register, and `POST /api/patients/confirm`, which a person could guess with
  (DR-20). A value outside 1 to 1,000,000 stops the service starting. Past a
  limit the answer is 429 with `Retry-After` (seconds to the end of the window), as a problem under `/api` and an
  `OperationOutcome` under `/fhir`. Every counted answer carries `RateLimit-Limit`, `RateLimit-Remaining` and
  `RateLimit-Reset`. The counting is `axa-ratelimit` (since 2026-11-07), one limiter per class keyed by the token
  subject, which it holds only as a keyed hash. When its table of 100,000 subjects is full, a new subject is let
  through uncounted, never refused, and counted in `epr_rate_limit_overflowed_total`. The first refusal of a subject in
  a window is an audit row (`Execute`, outcome 4, `denied: rate-limit`, no body); the others are only counted in
  `epr_rate_limited_total`, so a flood cannot become a flood of audit writes. A limit is a refusal a clinician could
  meet, so the defaults sit far above clinical use (a test counts a minute of five requests a second and a compare
  every two seconds, and neither trips; the window is fixed, so every minute counts alike) and the hazard is H-039.
  **Tracing refusals (CQ-17).** The first refusal in a window, for either a subject limit or an address lockout,
  carries the refused request's cleaned or generated id in `detail.request_id`. This id helps join the row to a log
  line. A caller can supply or repeat an id, so it proves neither identity nor uniqueness.
  **Lockout by client address (OS-2, since 2026-11-09).** Off unless `LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT` is set. When
  it is, a client address that has been answered that many `401`s in a fixed 15-minute window is refused every
  request (but `/_health/live`, `/_health/ready` and `/_health/startup`) until the window ends: 429 with `Retry-After`, as a problem
  under `/api` and an `OperationOutcome` under `/fhir`, before authentication runs, so a locked-out client's token is
  not checked. Only a `401` counts, so a client that presents a valid token is never slowed. The address is the one
  `axa` resolved through `TRUSTED_PROXIES`, an IPv6 address counted by its `/64`; the counting is `axa-ratelimit`'s
  `lock_out_failures`, which holds an address only as a keyed hash, and a new address that finds its table of
  100,000 full is let through uncounted and counted in `epr_rate_limit_overflowed_total`. A value outside 1 to
  1,000,000 stops the service starting. The first refusal of an address in a window is an audit row (`Execute`,
  outcome 4, `denied: lockout`, the address under the row's origin); every refusal is counted in
  `epr_lockouts_total`. It is off by default because, unless `TRUSTED_PROXIES` lists the UI's server, every user
  behind it is one address, and a few expired tokens would lock out every clinician at once (H-049). Since
  2026-11-09 the UI's server sends the browser's address as the one `X-Forwarded-For` entry and never passes on one
  the browser sent. Turn the lockout on only where the address is a person's: `TRUSTED_PROXIES` lists the UI's
  server, and nothing a browser can reach the service from. `compose.yaml` does so: its network has the fixed subnet
  `10.89.240.0/24`, the UI container the fixed address `10.89.240.250`, and the API `TRUSTED_PROXIES` that one
  address, never the subnet (a request to the published port `1241` arrives from inside it).
  **Not built:** a limit on all requests keyed by client address (the service sits behind the UI's server, so the
  address is one caller for everybody); a sign-in lockout (sign-in is the identity provider's, not this service's); a store
  shared between replicas (each replica counts alone, so N replicas allow N times the limit); per-route limits other
  than compare; a way to lift a limit for one subject without a restart (the limiter can, but nothing calls it).
- **NFR-7 Auditability.** Append-only audit, tamper-evident; reads included. **When a write's audit row cannot be written, the write is refused** ([audit](audit/index.md)).
- **NFR-8 Observability.** `tracing` JSON logs, Prometheus metrics, OTLP.
- **NFR-9 Determinism.** Matching is pure and total; every score has a breakdown.
- **NFR-10 Usability.** SUS ≥ 75 in summative tests; click and time budgets per critical task; alert override rate tracked.
- **NFR-13 Time zones.** An organisation, its clinicians and its patients may each be in different time zones ([time zones](time-zones.md)). Not met: the service has one site zone.
- **NFR-12 Support only.** No score, rank or priority computed here may reduce what a patient is offered, hide a patient from a list or delay their care; a score asks a person to look. A tripwire test fails when a migration names a column like `score`, `rank`, `deprioritise`, `suppress`, `withhold` or `overbook` without a written reason. It reads names, not behaviour, so it is not proof (PA-3).
- **NFR-14 Peak load at go-live.** Before a site starts, the service meets NFR-2 at the busiest hour that site has recorded, its emergency department included, with the extra reading and searching of a first week added. The site gives its figures; the test is run on the deployment it will use. Not met: the only load figures are one laptop run ([BENCHMARKS.md](../BENCHMARKS.md)), and no emergency department function is built.
- **NFR-11 Supply chain.** Pinned toolchain; Dependabot; licences allow-listed; SBOM on release.

### 7.1 Degraded mode: when the service is slow or cannot be reached (VC-4)

**Partly built, and no clinician has read it.** An outage is not one state. Each row says what a clinician is told, because the
danger is a page that looks normal and is not (H-016, H-102).

| State | What the clinician must see | Today |
|---|---|---|
| **Slow** | That it is still working, and after a few seconds that it is slow. Never an empty list while waiting | The proxy gives the service 30 seconds and then says that it failed. Nothing says "slow" before that |
| **A read fails with the record open** | The record stays, with the time it was read and an alert that it may not be current | Built on the record page and "my record" (EC-12) |
| **One part fails and the rest works** | That part says that it could not be read. Never "none" | Built for lists whose answer is not what was expected (CQ-32) |
| **A write gets no answer** | "It is not known whether this was saved", and a retry that cannot save it twice | Built for creates that carry an idempotency key, and for the words (CQ-44) |
| **The service answers and its database does not** | The service is down, and when to try again. A write was not kept | 503 with `Retry-After`; the health answer names what is down (PX-5) |
| **Reads work and writes do not** | "You can read and not write", on every page, before anyone has typed a page of notes | **Not built.** There is no read-only mode |
| **The service cannot be reached** | What to use instead, on a page that does not need it | **Not built.** No snapshot exists (CA-7, [design](downtime-snapshot/index.md)) |
| **It is back** | That it is back, since when, and what was recorded on paper is still to be entered | **Not built** in the screens. The [procedure](../operations/downtime/README.md) covers it on paper |

1. **The words name the state and what to do,** and not a code. The same state has the same words on every page.
2. **Unsaved text is not lost** when a write fails. The page keeps it and says that it is only on this screen.
3. **Nothing is shown from memory as if it were current.** A copy always carries its time.
4. **A slow safety check does not pass silently.** If the duplicate check, an allergy or a refusal could not be read, the page says
   that it was not checked, and the person decides.
5. **Planned downtime is announced on the screen beforehand,** with the start and the expected end (not built).

**Questions from public audits, answered for this project.** In September 2024 the United States Veterans Affairs inspector general
reported on 826 major incidents of one record system over about three and a half years, some 1,909 hours in all
([report 22-03591-231](https://www.oversight.gov/sites/default/files/documents/reports/2024-10/VAOIG-22-03591-231.pdf), known here from a search summary and press coverage; the
report was not read).

| Its finding, as a question | Here |
|---|---|
| Were the downtime procedures agreed before the system went live? (There, they were signed more than three years after.) | A [draft](../operations/downtime/README.md) exists and nobody has agreed it. [Going live](15-roadmap.md) needs it agreed first |
| Is there a backup system that clinicians have been trained to use? | No |
| Does everyone know the procedure? | No. There is no exercise and no training |
| Are incidents ranked and notified the same way each time? | No. The [runbook](../operations/monitoring/runbook.md) lists alerts for an operator and has no words for telling clinicians |
| Can the site see the supplier's incident data as it happens? | The metrics and health answers are the site's own. How a host would share its data is not written |
| Do reports afterwards have enough detail to learn from? | No form for one exists |
| Are changes kept from causing incidents? | Tests and a [release checklist](../operations/release/checklist.md), used on no real site |

**OQ-5 stays open.** This section covers reading less and saying so. Entering data with no connection is a separate decision and is
not assumed here.


# Aggregate reporting: anonymous counts for audits, returns and the law (AR-1)

**Built 2026-12-10, first slice. NOT FOR CLINICAL USE.** The threshold, the rounding and the measures are an engineer's
first draft; no privacy officer, Caldicott Guardian, data protection officer or lawyer has reviewed them (OQ-AR1).

Related: [Roles and assignments](roles-and-assignments.md), [Access control and consent](index.md), [Audit](../audit/index.md).

## What it is for

Some readers need figures about the service as a whole and never about a person: an auditor of the organisation, a
regulator or government body, a statutory return, a jurisdiction's legal reporting duty, the organisation's own
reporting. Giving them the `auditor` role would show them the audit trail, which names patients and staff. They get a
role of their own instead.

## The role, the resource and the purpose

- **Role `aggregate-reporter`.** It may read one resource, `Aggregates`, and nothing else: no patient, record,
  identifier, FHIR resource, audit row, export or write. No other role may read `Aggregates`, so holding it beside
  another role never mixes a count with a record.
- **Purpose `reporting`.** The only purpose the role may claim, and no other role may claim it. A request from the
  role under any other purpose is refused (403).
- **Resource `Aggregates`** is not clinical: no patient is named in it or reachable through it.

The permissions are in `electronic-patient-record-domain/src/policy.rs` and the committed
`access_table.csv`; the policy tests check that the role reads only `Aggregates`, only under `reporting`, and that
no other role reads it.

## The route

`GET /api/aggregates` with `X-Purpose-Of-Use: reporting` answers:

```json
{
  "measures": [
    { "name": "patients-on-record", "value": 12345 },
    { "name": "break-glass-grants-last-12-months", "value": null,
      "reason": "suppressed: a small number could identify a person" }
  ],
  "suppressed_below": 11,
  "rounded_to": 5
}
```

The measures, each one whole-service count (`aggregates_store.rs`):

| Name | What is counted |
|---|---|
| `patients-on-record` | Current patient records |
| `patients-registered-last-12-months` | First versions of patient records in the last 12 months |
| `audited-requests-last-30-days` | Audit rows in the last 30 days, including archived rows as for the refused count (AD-42) |
| `refused-requests-last-30-days` | Audit rows with a refused outcome in the last 30 days |
| `break-glass-grants-last-12-months` | Emergency access grants in the last 12 months |
| `disclosures-outside-last-12-months` | Disclosures outside the organisation first recorded in the last 12 months; one since marked entered in error is not counted (AD-62) |

A drill or test record (EC-10) is not a patient: neither it, nor an emergency grant on it, nor a disclosure from it is
counted. The two counts of requests are of the service's use, so requests made in a drill are in them. Until 2026-12-18
drill records were counted.

No measure is broken down by anything about a person (age, sex, place, condition), since a breakdown multiplies the
small cells that identify people.

## Small numbers

`electronic-patient-record-domain/src/aggregates.rs` decides what is shown:

- **Zero is shown as zero**: nothing happened, and that tells nothing about a person.
- **1 to 10 are suppressed**: `value` is `null` with a `reason`, never zero, since absent evidence is never zero.
- **11 and more are rounded to the nearest 5** across the full range of unsigned 64-bit counts. 11 and 12 show as 10.
  The largest count and the two below it all show as the largest count, which is a multiple of 5. Rounding reduces
  precision but cannot rule out identification by comparing reports.

A negative database count fails the report with the measure's name. Only a measured zero may produce zero. If a
rounded result cannot be represented, the measure is null with a reason. The exact count is never a fallback.

**A total and its parts (RD-4).** `show_parts` in the same file shows a total beside the parts it is made of. When a
part is suppressed and the suppressed parts together count fewer than 11, the smallest part still shown is hidden too
("shown, it would let a suppressed count be worked out from the total"), and so on; when nothing is left to hide, the
total goes. So the total less the shown parts never leaves one small count. A true zero part stays shown. Held by tests
for cohorts of 0, 1 and 10 and by a differencing attempt over every mix of three parts from a set of sizes; seen failing
with the second suppression turned off. No route uses it yet, since no measure is broken down.

Rules differ by place and by use (a small-number rule in one country's official statistics is not another's), so these
values are a placeholder to be set per deployment once reviewed (OQ-AR1).

## Audit

Each look is an audit row: resource `Aggregates`, the purpose, the measures' names, and no patient.

## The screen

`/aggregates` in the clinician UI shows the measures in a table, a suppressed count as "Not shown (a small number)",
and the rule as the API reports it. The page declares the `reporting` purpose itself, as "My record" declares patient
access, so the staff purpose choice is not offered there. A refused role is told so, and nothing reads as a count. The
wording is machine-written and unreviewed in every locale.

## Clinical risk

H-093: an aggregate that identifies a person, or the role reaching more than aggregates.

## Not built, not verified

- No breakdowns, periods chosen by the reader, trends, exports or scheduled returns.
- The threshold and rounding are fixed in code, not set per deployment.
- A patient with two records, one merged into the other, is counted twice in `patients-on-record`: it counts records.
- Differencing across measures (two counts whose difference is small) is not prevented beyond rounding.
- No check that a deployment gives the role only to people who should hold it; the identity provider decides.
- The measures were not compared with any real statutory return.

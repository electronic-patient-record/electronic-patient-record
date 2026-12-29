# Device readings (EM-11 design, first part)

**Post-1.0, nothing built.** Bedside devices (monitors, pumps, ventilators) send readings through a gateway, as HL7 v2
ORU or FHIR. This page holds the design EM-11 will be built from. Its first rule comes from the Welsh Intensive Care
Information System, which charts device-captured vital signs and calculated scores ([Wales](../wales/index.md),
WL-10). Whether any of it is a medical device under the rules where it is used is OQ-6, and it is not decided here.

## A device reading counts once a clinician validates it (WL-10)

A reading from a device is held as the device sent it, with its **source kept**: the device (its identifier, type and
model, and the gateway it came through), the **capture time** the device stamped, and the time the service received it.
The capture time is the reading's time, never the receipt time, so a reading that arrives late or in a batch stays where
it belongs on the chart. Until a clinician **validates** it, a reading is shown as device-captured and unvalidated,
apart from validated values, and it **does not count toward any score** (NEWS2 or another early-warning score, a fluid
balance, a calculated index) or trigger an alert that a validated value would. Validation names the clinician and the
time, and may cover a set of readings over a stated period (an hour of a chart) rather than one at a time. A clinician
may instead **reject** a reading as an artefact (a probe off, a line flushed, the patient moving), with a reason; the
rejected reading stays in the record, never deleted, and never counts. A clinician who disagrees with a value records
their own observation, which names the device reading it replaces; the device's value is never edited. This is the
RC-11 rule (readings tagged by source stay out of flowsheets and scores until accepted) applied to bedside devices.

**What the record lacks for it today.** An `Observation` (`electronic-patient-record-domain/src/observations.rs`) holds a code, a value or an absent
reason, a unit and ranges. It has no source, no device, no capture time apart from the version's recorded time, and no
validated or rejected state. EM-11 and RC-11 add them; no score is computed anywhere yet, so nothing counts an
unvalidated reading today.

## An average names its inputs (OM-10)

**Built 2026-12-08, the rule** (`derived_average.rs` in the domain crate), **and 2026-12-18, a route, off by default** (below). No store and no screen. A derived
value, such as the average of a week of home blood pressure readings, carries everything needed to recompute it:

1. **The readings used**, by id, in time order, and **the readings dropped**, each with why: `missing` (no value; it is
   never counted as zero), `not-finite`, `time-not-readable`, or `first-day` where the rule discards the first day.
2. **The rule and its version** (`id@version`), with where it comes from (OM-1's source attributes). A change to what a
   rule counts is a new version.
3. **No value with a reason** when the readings fall on too few days (`too-few-days`), never a smaller average.
4. **Days are distinct local dates in the site's zone.** Version 2 of `nice-ng136-home-blood-pressure` counts
   each date once, even when a clock change crosses midnight and an earlier date appears again. The first day
   is the date of the earliest usable reading by instant. Every reading on that date is discarded. The input
   order does not change the answer. Version 1 counted consecutive runs of dates and could overcount days.

The first rule is NICE NG136's home blood pressure monitoring: readings on at least 4 days, the first day's discarded,
the mean of the rest ([NICE NG136, recommendations](https://www.nice.org.uk/guidance/NG136/chapter/Recommendations),
read 2026-12-08). Systolic and diastolic are averaged by a call each. The rule does not check that two readings a day
were taken a minute apart, seated, morning and evening: that is in its `limits`. Ambulatory monitoring (at least 14
waking readings) is not a rule yet.

**The route (2026-12-18).** `GET /api/patients/{id}/observations/average?rule=&readings=` averages the readings the caller
names, under the rule the caller names. An observation does not say where it was taken, so the service cannot tell a home
reading from a clinic one: it chooses none, guesses no rule, and says in every answer that where and how the readings
were taken was not checked (`not_checked`). A reading that is not this patient's, was entered in error or is of another
quantity refuses the whole request with a line for each (422), since an average of the others would be of other
readings than those asked for. Each reading used is named with its version, so a later correction shows. The mean is not
rounded, and nothing is stored.

**It is off unless the deployment sets `EPR_CALCULATORS=true`**, and then the service warns at start-up: a calculated
value is kept behind a switch until somebody has assessed whether it is a medical device where it is used (OQ-6,
plan.md). The project has made no such assessment. Off, the route answers 404 and says why.

## Not decided

- How long an unvalidated reading may wait before it is flagged as unvalidated on a handover (a unit's policy).
- Whether a validated set can be unvalidated, and who may do it.
- Charting intervals, device protocols and which gateway (the WICIS sources found none, see the Wales page).
- Whether this is a regulated medical device function (OQ-6).

No clinician, intensive care nurse or device engineer has read this page.

# Time zones

**Requirement (NFR-13, from the maintainer, 2026-12-05).** Nothing may assume that a deployment, its clinicians and its patients share one time zone.

- **An organisation may be in multiple time zones.** Examples: global companies, worldwide nonprofits, multinational agencies, nomad workers.
- **Clinicians and patients may be in multiple time zones**, the same as each other or not. Examples: travel medicine, tourism health care, cross-border treatments.

**Status: not met, and not designed.** This page records the requirement, what the code does today and what is left to decide.

## What the code does today (read 2026-12-05)

| Where | Zone used | With several zones |
|---|---|---|
| Setting (`site.rs`) | One `EPR_SITE_TIME_ZONE` for the whole service; unset or blank is UTC for counting and showing, and no time can be typed (CQ-48) | There is nowhere to say that a clinic, team, clinician or patient is elsewhere |
| Banner age, task due days, referral suspicion due days | The calendar day in that one zone; one list of holidays | An age or a due day may be a day out; another place's holidays are not skipped |
| "Not in the future", for a date of death and the day a refusal of treatment was made or confirmed | The day in that one zone, since 2026-12-23 (AD-8); before, the day in UTC, so a correct entry just after midnight in summer time was refused. A time is judged against now, with five minutes for a clock that is fast (AD-28) | A place in a later zone may have its day refused |
| The first and last day of a consent, of one of its provisions, and of a care relationship; a proxy's last day | **The zone that the person recording it chose**, kept with the days, since 2026-12-23 (AD-9, decided by the maintainer). Nothing is chosen for them, and days in force with no zone are refused. Recorded before that, the days are UTC's, and the page says so | Each is right in its own zone. Whoever records it must choose the right one, and nothing checks that it is where the patient or the place of care is |
| Feed health windows (day, evening, weekend) | That one zone | A feed from elsewhere is judged by the wrong working day |
| Some times shown (break-glass, "no known allergies", refused HL7 messages) | That one zone, with UTC beside it | The zone named may be neither the reader's nor the place of care |
| The patient's access log | The reader's own zone | |
| Every typed time (vital signs, asking now, decision ability, a withdrawal heard, a point of suspicion) | The site's zone, named in the label (XP-18); with none set, nothing can be typed (CQ-48); every field also offers "Now", sent as the UTC instant; if the zone changes while a form is open, the moment meant is kept and shown on the new clock, never read again in the new zone (CQ-61); both since 2026-12-05 | A clinician elsewhere who types their own clock records another instant |

This list is from reading for where the site's zone and typed times are used. It is not a full audit of every time shown, of the FHIR and HL7 paths, or of the matcher's dates.

## What follows from the requirement (proposed by the author, not decided)

1. **An instant is kept as an instant**, and the zone it was entered or observed in is kept beside it where a person needs to know the local time (a dose, a symptom's onset, a time of death).
2. **A zone belongs to a place, a person or a piece of work**, not to the deployment.
3. **A calendar day says whose day it is**: age, due days, "today's" list, holidays.
4. **A time is never shown or accepted without its zone being clear** to the person reading or typing it.
5. **No zone is assumed.** Where it is not known, the page says so rather than meaning UTC. Decided and built for typed times (CQ-48, 2026-12-05); counting and showing still use UTC when unset.
6. A change of zone (travel, or a clock change) never reorders the record or changes what happened first.

## To decide

- **OQ-TZ1.** Which zone does each calendar rule follow: the patient's, the place of care's, or the responsible team's? Age, due days and medication times may differ. (clinical lead, Clinical Safety Officer) **Answered in part 2026-12-23 by the maintainer:** the days of a consent and of a care relationship are in the zone that the practitioner recording them states. The rest is open.
- **OQ-TZ2.** In which zone is a typed time read, and how does the form say so, when clinician and patient are in different zones? (clinical lead)
- **OQ-TZ3.** How are places and their zones and holidays listed, and who keeps them? (maintainer, operations)

Cross-border care also raises which law applies and where data may be held. Those are separate questions ([compliance](12-compliance.md)) and are not answered here.

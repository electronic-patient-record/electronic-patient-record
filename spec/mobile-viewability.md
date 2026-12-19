# Mobile viewability

**A direction from the author's instruction of 2026-11-04 (plan.md §27). Nothing here is built.** The record must be readable and usable on a phone, not only on a ward workstation:
community, home-visit and mental-health staff, and clinicians on call, work from a phone or small tablet.

## What the UI has today (checked 2026-11-04, by reading the code)

- `src/app.html` sets `<meta name="viewport" content="width=device-width, initial-scale=1">`; `src/app.css` has one media query (dark mode). A search of `src/` for breakpoints, `@media` widths and the word "mobile" found nothing else.
- Playwright runs one project, `chromium` with `Desktop Chrome`; no phone-sized viewport is tested. `axe` runs on that desktop size only.
- Tables (patients list, compare, new, vitals) are `<table>`s. Whether they scroll sideways at 320 px was **not tested**.
- The idempotency key on every create (OF-1) already makes a retried write safe, which a phone on a poor connection needs.

## Requirements (proposed)

1. **Reflow at 320 CSS pixels** with no two-dimensional scrolling (WCAG 1.4.10 Reflow; 320 CSS px is 1280 px at 400% zoom), so the same pages serve a phone and a zoomed desktop.
2. **Touch targets** at least 24 by 24 CSS pixels, or enough spacing (WCAG 2.2 criterion 2.5.8, Level AA). Primary actions (save, acknowledge, sign) larger; the common 44 px guidance is a design choice to confirm, not a WCAG rule.
3. **The patient banner never scrolls away or truncates identity.** Name, date of birth and the identifier stay visible on a phone, compact but whole; a long name wraps rather than cuts. Wrong-patient error is the project's first hazard (H-001) and a small screen raises it.
4. **Safety information is not the first thing dropped.** Allergies, alerts and unreviewed results are never hidden behind a "more" control on a small screen without a visible count.
5. **Tables become stacked rows** at narrow widths (a row is a card with labelled values) rather than scrolling sideways; the same data, the same order.
6. **A shared or lost device is a threat.** Idle lock (the UI has `idle.ts`), no record data in push notifications, nothing from the record kept in local storage beyond the session, remote sign-out. Details belong to the [MFA plan](../governance/mfa-plan.md) and the [data flow](../governance/data-flow.md).
7. **Poor or no signal** (a home visit, a rural clinic): read the downtime snapshot and queue writes with their idempotency keys; whether offline entry is needed is OQ-5 and stays open. See [poor or no signal](#poor-or-no-signal-xp-4-design-note-2026-12-12-unreviewed).
8. **Camera and location are optional** and asked for only when used (a wound photo reuses the patient photo path; location is not recorded without a stated purpose).

## Tests (proposed)

Add Playwright projects for a phone (for example `Pixel 7`) and a small iPhone; run `axe` and a "no horizontal scroll at 320 px" check on the banner, patient list, record page and referral screens; fail on a truncated banner. Real-device checks by hand before any release, since an emulator does not show a real touch keyboard or a notch.

## What breaks at 320 px (XP-1, measured 2026-11-25)

The interface's own browser tests run on two phones (`playwright.mobile.config.ts`: a Pixel 7 at 320 by 640 in Chromium, an iPhone SE at 320 by 568 in WebKit), and each place where a test runs axe is also measured (`tests/e2e/mobile.ts`). 83 places on each phone, in populated screens with invented records; 246 of 250 tests pass. **Not a gate and not in CI** until XP-2 passes.

**Since then (XP-3, the same day):** the first row is answered by the strip below. **And XP-2, the same day:** nothing scrolls sideways at 320 px any more in the 83 places, the message as received wraps, and links have 24 px or more; selects in WebKit are still 23 px, as that browser sets. The two tests that still fail on the iPhone SE are the last row.

| What | Where | Measured | Reason |
|---|---|---|---|
| **The banner covers the page** (H-070) | Every patient page, 53 places on each phone | It stays at the top and takes **41 to 86 % of the phone's height (median 65) and 50 to 97 % of the iPhone SE's (median 73)**. On the iPhone SE "Save changes" is under it and cannot be pressed | Sticky, and as tall as its content: identity, allergies, needs, notices. A desktop at 400 % zoom is about 320 by 256, so it must be worse there; that was not measured. It meets rule 3 below and breaks the page |
| Sideways scrolling | Vital signs trend on the patient page | 43 px | A table of four columns with no reflow |
| Sideways scrolling | Feed queue, with a message open | 131 px; on the Pixel "Close this entry" cannot be pressed | The message as received does not wrap |
| Sideways scrolling | Patient search results | 6 px | A table of results |
| Small targets | "Back to search", "Open the summary", "Open the patient", "Back to the patient", "Open" in results, "Privacy" | 18 or 19 px high | Links on a line of their own with no padding. WCAG 2.5.8 allows a smaller target with space around it, which was not worked out |
| Small targets | Every select, in WebKit only | 23 px high | The browser's own size |
| Not a fault of the page, or not known | Forced colours; the photo upload's size, in WebKit | 2 tests fail | WebKit has no `forced-color-adjust`; the photo's bytes are not given to the test by that browser (believed, not checked on a phone) |

**Nothing was cut off in the banner** at 320 px in any place, and it was in sight at the end of every page but a patient's own record. Axe found nothing at 320 px in any place. Not seen: the pages no test opens, landscape, a tablet, a real device, a screen reader on a phone, and a long name or a long list of allergies, which make the banner taller.

## The strip (XP-3, 2026-11-25, unreviewed)

On a window under 640 px wide or 480 px high the banner scrolls with the page, and a strip stays at the top: the name, birth date and an identifier (the national number, or the other one) whole and never cut; in words, a drill, a reported or confirmed death, a failed look for one, a temporary identity or a merge; and the allergies. **Every allergy is named that is marked high risk, or whose risk was not stated or not assessed, however many there are** (the maintainer's answers to OQ-XP2: what is life-critical, and the identifier; an unknown risk is not a low one); of those recorded as low risk a long list is cut to what fits 60 characters, with the number left out (`Penicillin (high risk), Latex (high risk), Trimethoprim, +5`). The text of a reaction is not read; "not recorded", "not shown to you" and "could not be loaded" are never shortened. What gets the focus or is jumped to stops below it. A screen reader is given the banner and not the strip. On a larger window nothing changed. Rule 3 above is met for the strip and not for the whole banner, and what else is life-critical is not agreed (OQ-XP2). On an iPhone SE "Save changes" can be pressed again.

Measured at 320 by 640, 320 by 568 and 640 by 320 on one machine: 13 to 15 % of the height for an ordinary record, and 30 to 34 % for a crowded one (a long name, 8 allergies, a drill, a reported death and a temporary identity). **Fonts differ between machines**: on CI's the crowded strip was 47 % before the notices were put on one line, so the test allows 25 and 50 %, and a real phone may differ again. With no risk stated for seven of its eight allergies, so that all are named, the crowded strip was 41 % of the iPhone SE's height, and the test allows 60.

## Tables and targets (XP-2, 2026-11-25)

On a window under 640 px wide the search results, the comparison, the possible duplicate and the vital signs trend are cards: a row is a card and each cell says what it is, in the same order. It is still a table to a screen reader (the roles are written out, as some browsers drop them with the layout), and a cell's name is its value alone. The privacy table scrolls in its own region, as before. Wherever a browser test runs axe, the page is now also looked at 320 px wide: it must not scroll sideways, and no link on its own, button or summary may be under 24 px high.

## Poor or no signal (XP-4, design note, 2026-12-12, unreviewed)

A home visit, a rural clinic, a lift, a basement ward. This note says what the UI does today when the connection drops, what reading and writing without a connection would need, and why OQ-5 and OQ-MV1 stay open. Nothing here is built.

**Today (read from the code).** There is no service worker and nothing from the record is kept in the browser (requirement 6), so with no signal nothing can be read. A request that fails shows "The request failed. Do not assume that it was done, or that there is nothing to show." (`strings.ts`, `error`). A create carries an idempotency key made when the form opens (`idempotency.ts`, OF-1, H-043). If the answer is lost the form keeps that key and the instant it first sent as "Now" (`SentNow`, HO-6, H-087), so pressing save again when the signal returns cannot store the record twice and does not change its time. The patient page shows when it was last read (EC-12). That is the whole of today's support: a clinician can retry, by hand, a form still open on the screen.

**Reading without signal: the downtime snapshot (CA-7).** The planned answer for reading is a read-only snapshot per location (active patients' summaries, medicines, allergies), not a cache of whatever pages were opened. A cache shows what one person happened to look at, possibly days ago, with nothing to say what is missing; a snapshot has a defined content and a time. What it needs before it is built:

- Its age on every page and its content stated ("active patients of this ward at 06:00"), never presented as the current record (EC-12, H-016).
- It breaks requirement 6 (nothing from the record kept on the device), so it needs its own decision, encryption at rest, a short life, and a wipe at sign-out or idle lock. On a phone this is OQ-MP4.
- Allergies and alerts in it must say they may be out of date; an absent allergy in a snapshot is "not known at 06:00", never "none" (the project's rule that missing evidence is not agreement).

**Writing without signal: a queue (CA-8, the spike that answers OQ-5).** The design keeps writes append-only so a later queue can merge them (plan §6.5). Facts that bound any queue, from what exists:

- **The key's life bounds the queue.** The API keeps a key's answer for 24 hours (`axa_idempotency`, swept hourly; spec/09). A write that was sent, whose answer was lost, and that is sent again after 24 hours can be stored twice: the first may have landed and its key is gone. So a queued write must be sent within that window, or the window made longer for queued writes, or a write past it is shown to the clinician to check against the record instead of being sent. This is the first design constraint for CA-8.
- **Two times.** A queued observation keeps the time it was taken (the clinical time, as "Now" does today); the record also shows when the service received it. A reading taken at 10:00 and arriving at 16:00 must not appear as the latest at 16:00 without both times shown, or an early-warning score or a trend is read wrong.
- **Stale writes are refused, not merged.** Updates send the version they were based on (`expected_version`), so one based on a record that changed while offline is refused. A queue must bring each refusal back to the clinician who wrote it, with what changed; a refusal that only a log sees is a lost entry.
- **Not sent is visible.** Every queued item says "not sent yet" until the service answers, on the screen where it was written and at sign-out; until it is sent, nobody else sees it (a colleague, the next shift, a pharmacist). Signing out, or a device lost, with items still queued is a hazard of its own.
- **Not every write may wait.** A break-the-glass grant, a consent change, a patient merge and a signature decide what others can see or do; they are made only with a connection. Observations, notes and tasks are the candidates.

**Hazards to write before either is built:** a snapshot read as current; an allergy absent from a snapshot read as no allergy; a queued entry nobody else can see; a queued entry stored twice after its key expired; a late reading shown as the latest. None is in the hazard log yet, because nothing is built.

**OQ-5 and OQ-MV1: not settled here, and why.** Both are the maintainer's: they turn on which sites deploy first (a community team or a care home needs offline work far more than a hospital ward on hospital Wi-Fi), which no one has named. The recommendation stands: phones and tablets from 320 CSS px; the read-only snapshot (CA-7) first; no queued writes in 1.0 (plan §6.5); the CA-8 spike, with the constraints above, before any decision to queue.

## Field conditions (VC-9)

A screen that works at a desk can fail in a lift, at 3 a.m. or in one hand. These are acceptance criteria for the mobile
work (XP-1 to XP-4, MP and CA-7), each to be tried on a real phone, in the place, by someone who does the job. Figures
marked * are proposals for a site to change, with no measurement behind them.

| Condition | Accepted when |
|---|---|
| **A Wi-Fi blackspot**: the signal goes while a record is open | What is on the screen stays, with the time it was read. The page says the connection is lost within 10 seconds*. Nothing typed is lost. Nothing is shown as saved until the service has answered |
| **The signal comes back** | The page says so and reads the record again before anything can be signed. If the record changed meanwhile, the person is told before their entry is sent |
| **An entry sent as the signal went** | Trying again makes one entry and not two (the idempotency key), and the person is told which happened |
| **Moving between access points** | Walking the length of a ward with a record open does not sign the person out or lose an entry |
| **Out of hours**: something fails at night | The page names who to call, from the site's own setting, and works without the record. With nothing set it says that no number is set |
| **A nurse with one hand free** | Finding a patient, reading allergies and the last vital signs, and entering one set of vital signs each take no pinch, no sideways scroll and no double tap, and the main button is within a thumb's reach |
| **Gloves, sunlight, a dim ward** | The same tasks are done with gloves on, outdoors and in the dark theme |

**Which tasks come first.** What a nurse does standing at a bed: find the patient, check who they are, read allergies and
alerts, read and enter vital signs, see what is due. Pages read at a desk (the audit log, the hazard register, reports) come
last.

**Sync target.** Version 1.0 queues no writes (plan §6.5), so this is for reading only. After the signal returns, an open page
shows the current record within 30 seconds*. A downtime snapshot on a device is never older than the site's setting
(OQ-DS3), and always shows its age. A target for queued writes waits for the decision on offline entry (OQ-5, OQ-MV1).

**Today:** the patient page, summary and emergency sheet show when they were read and warn when that is old, and a repeated
create makes one entry. None of the rows above has been tried on a phone in a real place, and no setting holds a number to
call.

## Not done, not verified

One screen was changed (the strip) and no real phone was used (emulated), and the 24 px and 320 px values come from secondary summaries of WCAG 2.2, to be checked against the W3C pages. Tasks: `XP-1` to `XP-4`. The poor-signal note (XP-4) is a design only: no snapshot, queue or offline reading exists, and its 24-hour bound was read from spec/09 and the code, not tried with a lost connection.

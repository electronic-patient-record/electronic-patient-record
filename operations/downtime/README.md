# Downtime and recovery: a draft procedure

**NOT FOR CLINICAL USE. A draft written by the project for a deployer to adapt; no clinician, operations lead or Clinical
Safety Officer has reviewed it.** It answers SAFER Contingency Planning 1.3, 1.5, 2.3 and 2.5
([SAFER Guides](../../spec/clinical-safety/safer-guides.md)) as far as this software can, and says plainly where it cannot.
Hazard H-102 (an outage leaves clinicians without what the record holds) is open until the downtime snapshot exists.

## What staff lose when the record is down

Everything. There is **no downtime snapshot** yet (task CA-7): no read-only copy of allergies, adjustments, refusals of
treatment or anything else that opens while the service is stopped. Until there is, a deployer must decide where staff
look instead (another system, the last printed summary, the patient), and say so in their own procedure.

## Before a planned downtime

1. Tell every ward and service desk the start, the expected end, and who to call, by a channel that does not depend on
   this system (SAFER 2.2).
2. Print what the deployer's procedure says to print for current inpatients. This software has no batch print; each
   patient's summary prints from its page.
3. Tell the senders of HL7 feeds: they keep unacknowledged messages and resend them, if their system does so; ask.
4. Take a backup and note its time ([backup](../backup/README.md)).

## During a downtime

- Record care on paper, with the **time it happened**, the person, and the patient's full name, date of birth and
  national health number. Paper forms are the deployer's; this project provides none.
- Register a new patient on paper only. Do not invent temporary numbers that look like real ones.
- If only this UI is down and the API is up, nothing changes for other systems; if the database is down, the HL7 feed
  refuses nothing and acknowledges nothing, and senders queue (H-058 covers a late message arriving out of order).

## After a downtime: recovery, in this order

1. **Check the record before anyone writes to it.** Run the audit chain check (`GET /api/audit/verify`,
   `scripts/audit-verify-check.sh`); after a restore from backup, also the restore checks in [backup](../backup/README.md).
2. **Interfaces next, one at a time.** Let the HL7 feed take the senders' queued messages, and watch
   `/api/feed/health` and the refusal queue at `/admin/feed` until the queue is empty and the feed is healthy
   ([HL7 going live](../hl7/going-live.md) says what a new kind of refusal means). Then let the outbox drain
   (EprOutboxBacklog, [runbook](../monitoring/runbook.md)); list anything stuck with
   [`outbox-stuck.sql`](../data-checks/outbox-stuck.sql).
3. **Then patients registered on paper.** Register each one through the normal form, so the duplicate check runs; a
   possible match goes to a person, never an automatic link.
4. **Then back-entry of care.** Every entry keeps **when it was typed**. An **allergy** can also say when it was found:
   tick "Recorded after it happened", give the time from the paper, and choose "Written on paper during a downtime"
   (CA-9); the list then shows **when it was found**, that it was entered later, and why. It does not show when it was
   typed: the API returns that as `recorded_at`, for the latest version, and this screen does not show it. The time is read on the **site's clock**, which the field names, not the
   device's; a time in the hour the clocks went back asks which of the two it was. It needs `EPR_SITE_TIME_ZONE` to be set: without
   it no time can be given, so set it before relying on this procedure. A **refusal of treatment**, a **need (adjustment)**, **who speaks for a person**, a **watch list** entry and a **referral** can do the same. Give a referral the time it was made on paper: its wait for an answer, and any due day that counts from the referral, count from then, so one typed late can be overdue at once. The
   other records **cannot yet**: for those,
   keep the paper as the source for the time and say in the entry's text, where the form has one, that it was recorded on
   paper during a downtime. Most urgent first: allergies, then refusals of treatment and adjustments.
5. **Tell staff the system is back**, and what was back-entered and what was not.

## After a downtime over 24 hours

Review it in depth (SAFER Contingency Planning 3.3): the timeline, what staff could not see, what was back-entered late
or not at all, and what is changed as a result. No review form exists here yet; keep the review with the incident record
([incident response](../security/incident-response.md)).

## Not built, and why it matters

- The downtime snapshot (CA-7): the largest gap; without it, staff have nothing from this record during an outage.
- A late-entry time on the **screens** for records other than allergies, refusals of treatment, needs, who speaks for a person, the watch list, referrals and conditions in relatives (CA-9). Over the API, assessments take one too; they have no screen. The rest have a clinical time of their own, such as when a vital sign was measured.
- The downtime snapshot itself: designed in [`spec/downtime-snapshot/index.md`](../../spec/downtime-snapshot/index.md), not built (CA-7, H-104).
- Batch printing, paper forms, and a test of this procedure (SAFER 2.1 asks for staff to be trained and tested on it).

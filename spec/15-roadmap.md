## 15. Roadmap

| M | Name | Exit criterion |
|---|---|---|
| M0 | Scaffold | Monorepo, CI green, chapters drafted (this milestone; partly done, see 14) |
| M1 | Identity | Matcher with corpus; patient CRUD/search/`$match`; merge/unmerge; audit on every access; registration UI |
| M2 | Record core | Append-only store; problems, allergies, medications, vitals; summary and banner; FHIR read/search/history |
| M3 | Security | Policy engine; break-the-glass; labels; access log; RLS; ZAP clean |
| M4 | Documentation | Notes, templates, addenda, copy-forward provenance, forms, flowsheets, NEWS2 |
| M5 | Orders and results | CPOE, order sets, HL7 v2 ORU, results inbox, CDS Hooks |
| M6 | Interop and apps | SMART 2.2, CapabilityStatement, Bulk, IPS, Inferno (g)(10) in CI |
| M7 | Care and access | Care pathways and plans first (CA-2), then encounters/ADT, referrals as pathway steps, scheduling, portal, downtime snapshot |
| M8 | Assurance | Hazard log complete; NISTIR 7804 test (SUS ≥ 75); DTAC/DPIA drafts; load test; 1.0 candidate |

**Directions of 2026-11-04 (XP-1 to XP-14, plan.md §27; not yet placed on a milestone).** Mobile viewability starts now because it touches screens already built; setting profiles and specialty packs follow CA-1 and CA-2; clinician pathway design follows the pathway model (M7); homomorphic-encryption analysis is post-1.0 and a spike first.

**Directions of 2026-11-04 (VC, SM, MT, DX, PM, TO, QA, RA, PI, HM, VW; plan.md §28 to §31; not yet placed on a milestone).** Two items are time-sensitive: DX-8 is cheapest before more clinical tables exist, and PI-1 must precede SE-4.

**After 1.0: emergency triage.** Manchester Triage System work (`TR-1` to `TR-13` in `tasks.md`, plan.md §15) is not
on a milestone. It needs the Encounter and vitals work of M2 and M7, and the pack interface may take more than one
triage system but only one is planned. Decided 2026-10-23 (OQ-T2, OQ-T4). TR-1 (licence) must finish before any
content is built.

## Going live at a site (VC-5)

**No site is planned, and the software is not for clinical use.** This is what a first site would have to do, so that it is
asked for early. Other systems' go-lives went wrong in ways that repeat: a system live before it was ready, orders lost in a
queue nobody watched, staff slower for months ([System C](system-c/index.md), [Oracle Health](oracle-cerner/index.md)).

1. **In stages, one at a time.** One place and a few functions first. Each stage has a hold point with written answers and
   one named person who decides ([roll-out record](../governance/clinical-safety/roll-out-record-template.md)). Use is recorded
   for each site and function and never as one word, "live" ([readiness](../governance/production-readiness.md)).
2. **Known defects are shared before anyone starts.** Everyone who will use it gets one list in plain words: what is wrong,
   what to do instead, and what is not built. It is given out again when it changes. A defect found by the supplier and not
   told is worse than one that is known.
3. **Moved records are reconciled.** Every record moved is counted out and in. Every refusal is listed with its reason, and a
   sample chosen by the site is compared by a clinician against the old system. Unexplained differences stop the stage. The old
   record stays readable. Import is not built (DX-1), so today nothing can be moved.
4. **The busiest hour is tried first** (NFR-14), and then the same hour with the system down.
5. **A slow start is planned, not hoped against.** Clinics are booked lighter and more staff are on the rota for the first
   weeks. The site measures how long common tasks take before and after, and says beforehand what would make it stop.
6. **Going back stays possible** until the stage is accepted: who can order it, how long it takes, and what happens to what was
   written meanwhile, which is kept and never deleted.
7. **Someone answers at every hour**, and can reach a person able to change the software. This project has nobody on call.

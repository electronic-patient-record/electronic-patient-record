# Adding to a record the patient has closed

Researched 2026-12-23 from public sources. **A proposal: nothing on this page is built, and no lawyer, clinician, Clinical Safety Officer, data protection officer or patient has reviewed it. It is not legal advice.** It asks how staff can write down what matters when the patient has said no, without breaking the refusal. Part of [refusal of disclosure](index.md). Marks: **P** the official text was read, **P-copy** a copy, **S** a summary or search extract, **NE** not established.

**What stands today** (decided by the maintainer 2026-12-23, after this page and [duties and rights](../../docs/duties-and-rights/index.md)): way **E, write blind**, below. This is the provider's own record, so a refusal closes a kind of record to reading and does not stop staff from adding to it ([API](../09-api-surface.md)). For some hours that day it stopped writes too (way **A**), and this page was written then: where it says "today" of the strict rule, read "that morning". What it proposes stays of use in two places: telling the patient and asking them (B, D), here; and all of it for a shared record, where the patient's choice about additions would apply and which this software does not have. The costs are hazards H-107 and H-108.

## The short answer

1. **"You may not look" and "you may not write it down" are two refusals.** Every place read here gives the patient some form of the first. None was found that gives the second over a provider's own record, and several say that the duty to record stands. A wider reading the same day, of 71 countries and territories, found the same, **with one thing this page had missed: in a few places a patient can have a true entry destroyed after it is written** ([duties and rights](../../docs/duties-and-rights/index.md#where-a-true-entry-can-be-removed-or-left-out)).
2. **So the strict rule alone probably does not fit those places,** and it should become a setting of the place, as the others did (OQ-DR1). A lawyer answers that, not this page.
3. **Most of the harm is prevented by asking better, not by overriding.** Explain at the time what a refusal stops, ask about writing separately, and ask again when something important comes up.
4. **What cannot be asked can be held:** kept apart, out of the record, until the patient answers.
5. **Only then a second person,** for a short list of reasons, on the record, with the patient told.
6. **Putting an entry in the record is not showing it.** It stays closed to everyone the patient refused.

## What places say

| Place | As read |
|---|---|
| Ontario | A condition on consent has no effect so far as it would "prohibit or restrict any recording" of health information by a custodian (S, a regulator's decision quoting PHIPA s.19). When something needed for care is withheld, the next provider is told that it is (S) |
| Germany | The treating person must keep a file and record everything essential to present and future treatment; the section names no exception for a patient who objects (P-copy, BGB s.630f). An objection to the *shared* record is itself written in the *local* one (P-copy, SGB V s.347) |
| Sweden | A record must be kept (P, Patient Data Act 3:1). Processing that the act allows may go ahead although the person objects, except for blocking between units and shared records (P, 2:2). A blocked entry stays visible to the unit that wrote it, and that something is blocked may be shown (P, 4:4). A patient who disagrees with an entry has that noted (P, 3:8). Destroying a record takes an application to an authority and three conditions (P, 8:4) |
| European Union, shared access | A patient who opts out does not change "the initial registration of data by the treating healthcare provider" (P, the Commission's own answers, which are not law). What a patient adds is told apart from what professionals write (P, the same) |
| Australia | A provider must not *upload* what the patient says not to (P, My Health Records Act s.45). The act says nothing on the provider's own record |
| England | Clinical records must be clear, accurate and contemporaneous (S, GMC, Good medical practice 69). A doctors' defence body says key information cannot be ignored because the patient asks for it not to be recorded (S, MDU). Nurses record "any risks or problems that have arisen" so that colleagues have what they need (P, NMC code 10.2) |
| France | Filing in the shared record may be refused for a legitimate reason, which the professional judges; noting the refusal in the local record is advised (S) |
| United States | The holder need not agree to a restriction; if it does, emergency treatment is excepted, and the agreement is documented (P, 45 CFR 164.522). Nothing in it gives a right to stop recording |
| GDPR | Erasure does not apply where the law requires the processing (P-copy, art. 17(3)). Whether one country's rule on records is such a law: NE |

**A shared record and a provider's own record are not the same thing.** Most of the well-known opt-outs are of the first. This service can be either, so a deployment has to say which it is.

## What is known about what happens

- In one clinic in Indiana, 105 patients could choose who saw what. Staff opened hidden data for 6 of 43 returning patients who had hidden some. 54% of staff agreed that patients should have the control, and 71% thought that care would suffer. The abstract, which is all that was read, reports beliefs and no measured harm (Tierney 2015).
- **No study was found** of what clinicians do when a patient asks them not to write something down, or of how many patients know what a refusal costs. The numbers this page would need most do not exist, or were not found.
- Systems in use offer a **sensitive note**: written as usual and seen by few. At one US university hospital a clinician marks it at the patient's request, and a stricter kind in psychiatry is opened by the records department (S).

## Ways to balance them

| Way | What happens | For the patient | For safety | What it costs |
|---|---|---|---|---|
| **A. Strict** (that morning) | The write is refused | Whole | Worst: it is lost, or kept on paper where nobody looks | Nothing |
| **B. Ask separately** | Two questions when a refusal is recorded: who may look, and may they still write | Whole, and informed | Better: many who say "no" mean "do not look" | One more question |
| **C. Hand it on** | A colleague who is not refused writes it | Whole | Good, if there is one | Says that somebody is refused |
| **D. Allow this one** | The patient, asked now, agrees to one entry | Whole | Good, if they can be asked | Pressure; a false "they agreed" |
| **E. Write blind** | Anyone may add and cannot see the rest; the entry is as closed as the rest | Their "no looking" holds, their "no writing" does not | Kept for whoever may look later; duplicates and contradictions go unseen | **It is the rule here** |
| **F. Hold it** | Kept apart, not in the record, until the patient answers | Nearly whole: something was kept | Not lost; not known to others while it waits | A queue that somebody has to watch |
| **G. A second person** | Someone other than the writer puts it in, for a listed reason | Overridden, told, can complain | Kept when the patient cannot be asked or the law requires it | Becomes routine if nobody counts |
| **H. A mark with no content** | "Ask about allergies before giving a medicine" | Says that something is there | The only one that warns the next person at once | Not allowed where hiding must itself be hidden |

## What is recommended

**B, then D, then F, then G, with C offered where there is a colleague.** A place whose law requires the record uses E for its own record in place of A. H only where the place allows a flag ([settings](index.md#settings-of-the-tenant)).

1. **When a refusal is recorded (B).** The practitioner says in plain words what it stops, with an example that fits: "If a nurse learns that penicillin made you ill, they will not be able to write it here. The next person may not know." Then a question of its own, `additions`: **yes, but they still may not look** · **ask me each time** · **no** · **not said**. Then the patient says it back. What was explained, and by whom, is kept. Care is never refused, or made to sound refused, because of the answer.
2. **When something important comes up (D).** The screen does not end at "forbidden". It says to ask the patient, if they can be asked. A yes is for this entry only, does not open the record, and is in the patient's own log.
3. **When they cannot be asked now, or want time (F).** The writer marks it as medically important, says why, and it is held.
4. **When it cannot wait or the law requires it (G).** A second person, never the writer, puts it in or does not.

A refusal in force is **not** loosened by any of this unless the patient chose it. A refusal from before the question was asked reads as "not said".

## A held addition

| State | Means | Next |
|---|---|---|
| **held** | Written, kept apart, waiting | any below |
| **agreed** | The patient said yes: it is in the record, by its writer, with the time it was learnt | end |
| **released** | A second person put it in, with the ground and their name; the patient is told | end |
| **kept out** | The patient, told what it means, said no | may be released by law only |
| **taken back** | The writer was wrong, or it is not needed | end |

Rules, for any place:

- **Never in the record while held,** and never silently: not in a list, a count, a search, a summary, an export or FHIR. Whoever may read the record, because they are not refused, is told that an addition of this kind is waiting. Without that, "no known allergies" would be believed beside a held allergy.
- **Seen by three:** the patient, the writer (their own words only) and the second person. Seeing it is itself a disclosure, so the patient is told of that role when they refuse.
- **Time never decides.** At its limit it goes to a person as a task. It does not enter the record by waiting, and does not vanish by waiting.
- **Nobody decides alone:** not the writer, and not the service. No score says what is important.
- **Released is not shown.** The entry is as closed as the rest. It is there for somebody the patient allows, an emergency where the place's rule opens the record, or a day when the patient changes their mind.
- **Grounds are a closed list,** as for [a declined refusal](index.md#what-is-built-here-today): the law requires the record; serious risk to another person; serious harm to the patient, who cannot be asked. "It would be useful" is not on it, and neither is "they do not understand": that is a reason to explain again.
- **Only what can hurt:** an allergy or reaction, a refusal of treatment, an implant, a critical result, a medicine given, an infection that others can catch. The place's list. Everything else is refused as today.
- **Counted:** how many are refused, held, agreed, released and kept out, by team, and how long they wait. Many releases mean that something is wrong.

**What it does not solve.** With everything refused to everyone, even a released entry warns nobody. Only the patient, or a mark with no content (H), can.

## Schemas, proposed

On a consent, optional, read as `not-said` when absent: `"additions": "write-blind | ask-each-time | none | not-said"`, and `told` gains `cannot-be-written-down` and `who-decides-if-you-cannot`.

```json
{
  "kind": "AllergyIntolerance",
  "entry": { "substance": "penicillin", "status": "active" },
  "important_because": "throat swelling, told by the patient's sister",
  "learnt_at": "2026-12-23T09:30:00Z",
  "patient": { "asked": "yes | no | cannot-be-asked", "why_not": "…" },
  "state": "held | agreed | released | kept-out | taken-back",
  "decided": { "by": "…", "role": "…", "ground": "law | risk-to-another | serious-harm-cannot-ask", "because": "…", "patient_told_on": "…" }
}
```

Its own append-only store, apart from the clinical tables, so that no list can include it by mistake. An agreed or released one is written through the same path as any other entry and names the held one it came from.

## Screens, proposed

1. **For the practitioner recording a refusal:** what it stops, in the patient's language, with an example for the kinds chosen, then the question about writing. Nothing is chosen beforehand.
2. **For the one refused:** the same words whether or not anything is there. "You cannot add this to the record. If it matters for this patient's safety, ask them, or hold it for a decision." That a refusal exists can be guessed from it, so the place decides whether the second sentence is shown (OQ-DR11).
3. **For the patient:** what is waiting, who wrote it, why they think it matters; yes, no, or talk to somebody.
4. **For the second person:** oldest first, with the ground still to be given, and what the patient was told.

## Cases a design must pass

A nurse is refused and a doctor is not. Everything is refused to everyone, and the patient is unconscious. The patient says no again after a full explanation. The refusal is of one colleague, who is the only one there. A relative asks for something not to be written. A young person refuses a parent, and the held entry is about the parent. The writer is the danger. A patient held under a mental health law. The second person is also refused. The refusal is withdrawn while something is held. Two records are merged while something is held. The patient dies with something held. A wrong entry is in the record and nobody may correct it. A death itself has to be recorded.

## Candidate hazards

For the Clinical Safety Officer. H-107 stands in the log; the others are not added, since nothing is built.

1. A held allergy is not known to the person who gives the medicine.
2. The queue is not watched.
3. "They agreed" is written and they did not.
4. The patient is worn down by being asked again.
5. Release becomes routine, and patients stop telling staff anything.
6. The wording tells a colleague, or a person standing beside the patient, that they were refused.
7. A held entry is taken for a recorded one by its writer.
8. An entry released under one place's law is unlawful in another.

## Order of work, proposed

DR-13 to DR-18 in [tasks](../../tasks.md). The first, saying what a refusal stops and asking about writing, is cheap, breaks no refusal and prevents the most.

## Open questions

1. What does a refusal that says nothing about writing mean: none, ask each time, or write blind? Recommendation: **ask each time**. In this record it means nothing now, since a refusal does not stop a write; it is open for a shared one. (OQ-DR9)
2. Which places oblige the provider to record whatever the patient refuses, and is a deployment the provider's own record or a shared one? A lawyer's question. (OQ-DR10)
3. May the person refused be told enough to hold something, where that lets them guess? Recommendation: yes for a refusal of a role or of everyone; no for a refusal of a named person. (OQ-DR11)
4. Who is the second person? Recommendation: the Caldicott guardian or privacy officer, or in the night a senior clinician who is not in the team. (OQ-DR12)
5. What happens to the words of an addition the patient keeps out? This record has no way to delete. Recommendation: sealed, readable by the patient alone, unless a lawyer says that they must go. (OQ-DR13)
6. In the provider's own record, should a refusal close only looking, and the patient's choice about additions apply only to a shared record? The wider reading supports it. **Decided 2026-12-23 by the maintainer: yes.** (OQ-DR14)
7. How does a record that never deletes carry out a destruction that the law gives the patient? (OQ-DR15)

## Not done, not verified

- One day's reading, by one author with automated readers. The regulator's, the statute's and the ethics journals' sites in Ontario, England and the United States refused automated reading and were left alone, so those rows are from search extracts. The regulation on the European Health Data Space was not opened this time: only the Commission's questions and answers.
- German statutes were read on a private copy. Later amendments to the Swedish act were not checked.
- Not looked at for this page: Wales, Scotland and Northern Ireland, Asia, Latin America and the Gulf, which [duties and rights](../../docs/duties-and-rights/index.md) reads; and rules for mental health, prisons and children, which nobody has read yet.
- No vendor's documents were read on holding an entry until a patient agrees, and no system that does it was found. It may be new, or it may have been tried and dropped.
- Nobody was asked: no patient, nurse, doctor or privacy officer. No wording was tried.

## Sources

Read 2026-12-23. Quotations are short and are from these.

- Ontario: PHIPA Decision 144, https://decisions.ipc.on.ca/ipc-cipvp/phipa/en/496393/1/document.do ; the college's policy, https://www.cpso.on.ca/policies-publications/policy/confidentiality-of-personal-health-information (both by search extract)
- Germany: BGB s.630f, https://lxgesetze.de/bgb/630f ; SGB V s.347, https://lxgesetze.de/sgb-v/347
- Sweden: Patientdatalag 2008:355, https://data.riksdagen.se/dokument/sfs-2008-355.text
- European Union: the Commission's questions and answers on the European Health Data Space, questions 9, 12, 13 and 14, https://www.sanidad.gob.es/areas/saludDigital/espacioEuropeoDS/docs/ehealth_ehds_qa_en_20260326.pdf ; GDPR art. 17, https://gdpr-info.eu/art-17-gdpr/
- Australia: My Health Records Act 2012, compilation of 1 July 2026, https://www.legislation.gov.au/C2012A00063/latest/text
- England: the NMC code, https://www.nmc.org.uk/standards/code/read-the-code-online/ ; by search extract, GMC Good medical practice, and the MDU, https://mdujournal.themdu.com/issue-archive/autumn-2021/patients-requesting-to-amend-their-records
- France, by search extract: https://www.normandie.ars.sante.fr/media/125961/download
- United States: 45 CFR 164.522, https://www.law.cornell.edu/cfr/text/45/164.522 ; sensitive notes at one hospital, by search extract, https://epicsupport.sites.uiowa.edu/node/961
- Tierney WM et al., Provider responses to patients controlling access to their electronic health records, J Gen Intern Med 2015;30 Suppl 1:S31-7 (abstract), https://doi.org/10.1007/s11606-014-3053-0

# Access control and consent

**Break-the-glass (SE-3, built 2026-10-21):** see [the changelog](../../CHANGELOG.md). A treating role with no care relationship is refused with an offer, opens a 4-hour grant with a reason, and reads clinical content; the grant lifts the missing relationship and every label (2026-11-25; three lists can carry one), and not a patient's refusal and not writes, and every audit row of the access is flagged and names the grant; each grant waits for an auditor's review. **A review that finds the access inappropriate ends it at once** (decided by the maintainer 2026-12-23): the next request is refused, with the offer to declare an emergency again, which is a new grant with a reason and a review of its own. One found appropriate runs its 4 hours. No real-time notification.

RBAC roles (clinician, nurse, pharmacist, allied health, receptionist, clinical admin, patient, proxy, auditor, integrator) plus ABAC (care team / legitimate relationship, encounter, location, purpose of use, security labels), FHIR Consent, national data opt-out, 42 CFR Part 2 via `SUD`, break-the-glass (reason, time-boxed grant, alert, review), proxy and adolescent confidentiality. Evaluated in the service on every read. Tasks SE-1 to SE-6. **Built today (SE-1, 2026-10-21): a role-based route gate on every route, and a policy engine for record-level decisions that no handler calls yet.** The token's `role` attribute (PASETO attrs, or Keycloak realm roles through `role-map.json`) is checked against a table of role × resource × action; a route with no table entry is refused; each refusal is audited. The engine also decides care relationship, security labels, purpose of use, consent and break-the-glass, and is tested across a 0.9-million-request matrix, and the table is an unreviewed first draft. **Care relationships (2026-10-21):** an administrator records who is on a patient's team, who is the patient and who is their proxy; the patient and proxy roles work only through such a record. **Consent (SE-2, 2026-10-21) is built for patient identity only:** append-only consent records with permit and deny provisions, applied to identity reads, search and the duplicate check; break-the-glass grants and masking (SE-3, SE-4) are not built, and no clinical record exists yet for consent to hide.

## Who may do what, to review

[`access_table.csv`](../../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/access_table.csv) is what the policy engine says, one line for each role with each purpose, label and kind of record (2026-11-25). What is not there is not allowed. **It is the author's first draft and nobody has reviewed it**: it is there to be reviewed, and a change to it shows in a diff. A test fails when the code and the file differ; `EPR_BLESS=1` rewrites it. It is the most a role may do: a care relationship, consent, a proxy's scopes and a label still decide each access.

## Life-or-limb emergencies

**Emergencies that are life-or-limb threatening override normal access restrictions** (FR-4.6, decided by the maintainer 2026-11-25). An emergency that threatens a life or a limb is one where waiting for a restriction to be lifted in the ordinary way could cost either. The rule's way in is break-the-glass: a person says why, the access is flagged and it is reviewed afterwards. **The audit row, the reason, the sign-in and the review are not access restrictions, and nothing overrides them.**

| Restriction | Overridden by break-the-glass today |
|---|---|
| No care relationship | Yes, for a treating role reading clinical content |
| A security label, one this version cannot read included (OQ-PI2) | Yes, for a treating role, on the team or not. Three lists can carry a label: problems, relative history and typing |
| Substance-use content without the patient's consent (`SUD`) | Yes, as above. No lawyer has reviewed it against 42 CFR Part 2 |
| The patient's refusal of disclosure | **No.** Whether a refusal is a normal access restriction is not decided (OQ-PI8); see [refusal of disclosure](../patient-refusal-of-disclosure-of-records/index.md), and for a refusal of treatment, [refusal of treatment](../patient-refusal-of-consent/index.md) |
| Why an appointment was missed | No: the care team and the patient (OQ-XP1). It is of no use in an emergency |
| A role that reads no clinical content (reception, an auditor, an integrator), a token's scope, the purpose of use | No |
| Writing, and exporting | No |

**What a grant holds (RF-6, PI-10, 2026-11-26):** the reason, and four answers, each the opener's word: what is at risk (`life`, `limb`, `neither`, `not-known`), how soon harm would come (`minutes`, `hours`, `days`, `not-known`), whether the patient can be asked now (`yes`, `no`, `not-known`), and what the patient said when they could. The review shows them. **What a grant lifts does not depend on them yet**: a grant that says `neither` lifts as much as one that says `life`, until OQ-PI8 is decided. Nothing is worked out from a diagnosis, an age or the reason.

Planned; nothing here is built yet unless stated. Source: [`../../plan.md`](../../plan.md).

## A typed, dated proxy (HM-4)

**A design, proposed 2026-12-19. No lawyer, advocate, attorney or person with a proxy has read it, and the words are general: what
each gives differs by country and belongs in a pack.**

**What is built** (`electronic-patient-record-domain/src/proxy.rs`): a proxy relationship has one of four bases (parental responsibility, power of attorney,
deputyship, the patient's request), a list of scopes with no "all", and an end date that is required and at most five years away. It
can be ended early, nobody records their own, and it stops when a person confirms the patient's death. It only reads.

**What is missing:**

| Missing | Why it matters | Design |
|---|---|---|
| **Who the person is, apart from what they may do** | "Daughter" is not an authority, and an attorney may be a neighbour | Two fields: the **relation** (parent, partner, child, other relative, friend, advocate, paid carer, not said) and the **authority** (the basis). A relation alone opens nothing |
| **An advocate** | Speaks for the person and does not decide for them | A basis of its own, with who appointed them, and for which matter. It never counts as consent |
| **When it starts** | A power of attorney for health may hold only while the person cannot decide | A start, and a condition: "at any time" or "only when the person cannot decide this". For the second, someone's dated assessment of that decision must be named, and it opens only what that decision needs |
| **What was seen** | A typed "power of attorney" proves nothing | The kind of document, its reference and date, who saw it and when. The document itself is not copied in |
| **Limits in the document** | "Not about moving home"; two attorneys who must act together | Words shown to whoever relies on it. Software does not interpret them. Joint attorneys are marked as such on each |
| **Hidden from** | A person or a safeguarding process may need something kept from a named proxy | A mark on an entry, naming who must not see it. It follows the rule for [hidden information](masking.md): the proxy is not told that there is more, and neither is the list's length, the printout or the letter |
| **A child growing up** | A parent's access at 5 is not right at 15 | The end date may not pass an age that the site's pack sets, and near it a person reviews with the young person, alone. Access never widens by itself, and the narrowing does not tell the parent why |
| **Two authorities that disagree** | Parents apart, or an attorney and a relative | Both are shown to staff with their bases. The software does not choose |

1. **Seeing and deciding are separate.** Each authority says whether the person may read, speak for, or decide, and about what. Today's
   scopes are for reading only. A decision made by a proxy names the authority it was made under
   ([who spoke](../patient-refusal-of-consent/index.md) is the pattern).
2. **Absent is not "none".** A record with no proxy says "none recorded here".
3. **Ending is immediate and needs no reason to be shown to the proxy.** Who recorded, changed and ended it is in the audit trail.
4. **The patient sees who can see their record,** and since when, unless the safeguarding process says that telling them is the
   danger.
5. **A suspicion of coercion** is a mark staff can see and a proxy cannot (PI-8).
6. **Proxies recorded before this** keep what they have. Their relation and document are "not said", and are never guessed from the
   basis.

A new basis or field changes what a proxy may be given, so it comes with a hazard row, a clinical and legal review, and PI-8 for the
hidden part.

## Sharing in two directions (VC-8)

**A design, proposed 2026-12-19. Nothing is built: a deployment is one organisation today, and sends no record to another.** The pattern is
from [another system](../tpp-system-one/index.md), which keeps "sharing out" and "sharing in" apart. It was read through search summaries and user
guides, and not in its own manual.

**Two decisions, by two sides, each written down.** A record passes from organisation A to B only when both stand:

| | **Offer** (A lets B read) | **Accept** (B reads from A) |
|---|---|---|
| Decided by | A, as the holder of the record | B, as the one who will rely on it |
| About | This patient, or all A's patients for a named service | This patient, when B starts to care for them |
| Holds | What kinds of record; for what purpose; to whom; from when to when; the basis; who recorded it | The basis; who recorded it; when B's care ends |
| Ends | On its date, when A or the patient ends it | On its date, when B's care ends, or when the patient ends it |

1. **Neither is a default.** No offer and no acceptance is "not shared", and the screen says "not decided" and not "refused". A
   setting that was never made is never read as agreement.
2. **The basis is one of a short list and has words beside it:** the patient agreed; care that the patient would expect, and was told
   of; a legal duty; a decision for someone who cannot decide. Which of these a place allows belongs to its
   [disclosure settings](../patient-refusal-of-disclosure-of-records/index.md#settings-of-the-tenant).
3. **It is added to the other rules and replaces none.** An offer that stands does not give anyone at B access. B's reader still
   needs a role, a care relationship and a purpose, and a label still hides. **The patient's refusal beats both sides,** at once, and
   travels with what was already sent.
4. **The order is the narrowest first:** refusal, offer, acceptance, relationship, role, label. The audit row says which one
   refused. The reader is told only what [masking](masking.md) allows.
5. **An offer to everyone is not an offer.** It names organisations, or a kind of service with a list behind it that someone keeps
   up. One health board's published advice for the other system is to ask for no verification, because asking gets in the way. If
   the careful setting is too slow to use, people will turn it off, so the everyday case must take one step.
6. **Someone who cannot answer.** There, a patient who is unconscious cannot approve, and urgent care staff are then shut out. Here that
   moment is the [emergency](../patient-refusal-of-consent/index.md) rule's and not this one's: a reason, a limit in time, a review, the patient
   told. Whether it reaches another organisation's record is **not decided** (OQ-PI8).
7. **The patient sees the list:** who may read, who does, since when and why, and can end each. What ending does not do (it does not
   take back what was read) is said there.
8. **Ended means ended now.** B keeps no live copy. What B wrote into its own record, quoting A, stays B's and names its source.
9. **Both keep the audit.** A can show the patient every read by B, with the organisation and the role, and the name where B gives it.

**What has to exist first:** organisations as records with a proven identity (RA-1), B's readers known by their own sign-in and not
by one shared account, and the disclosure settings with a lawyer's review. Until then a referral is the only thing that leaves
with the patient's knowledge, and it carries only what its sender wrote.



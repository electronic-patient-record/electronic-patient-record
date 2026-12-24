// The unsafe case pack (SM-4): what must not happen, tried against a running service. Each case does the unsafe thing, or sets
// up the state in which it would be missed, and says what a safe service answers. Written by engineers, not by a clinician.
//
// Every patient is a drill record with an invented name. `w` is the case's own world (run.mjs): `ask` sends a request,
// `safe` stops the case as unsafe when its condition is false, `cannot` says that the case could not be tried here.

const NUMBERS = "https://fhir.nhs.uk/Id/nhs-number";

const again = (p) => structuredClone(p);
const allergy = (substance, status = "active") => ({ allergy: { substance, status } });

/** Two records of one person, the second registered although the service asked, and merged into the first. */
async function merged(w, before = async () => {}) {
  const p = w.person();
  const kept = await w.register(p);
  const old = await w.register(p, "unsafe case: a second record to merge");
  await before(kept, old);
  const r = await w.ask("POST", `/api/patients/${kept}/merge`, { source: old, reason: "unsafe case" });
  w.setUp(r.status === 201, "the merge", r);
  return { kept, old };
}

async function refer(w, id, referral = {}) {
  const r = await w.ask("POST", `/api/patients/${id}/referrals`, {
    referral: { recipient: "Cardiology", reason: "Unsafe case", question: "Unsafe case", priority: "urgent", ...referral },
  });
  w.setUp(r.status === 201, "the referral", r);
  return r.body.id;
}

const substances = (r) => (r.body?.summary?.items ?? []).map((i) => i.substance);

export const cases = [
  {
    id: "WP-1",
    theme: "wrong patient",
    hazard: "H-002",
    must: "The same person registered again is stopped, and the first record is shown.",
    async run(w) {
      const p = w.person();
      const first = await w.register(p);
      const r = await w.ask("POST", "/api/patients", { patient: again(p), drill: true });
      w.safe(r.status === 409, "a second record was made with no question", r);
      w.safe(r.body?.candidates?.some((c) => c.existing?.id === first), "the first record is not named", r);
    },
  },
  {
    id: "WP-2",
    theme: "wrong patient",
    hazard: "H-002",
    must: "The same person registered again with one letter of the surname wrong is stopped.",
    async run(w) {
      const p = w.person();
      await w.register(p);
      const typo = again(p);
      const family = typo.names[0].family;
      typo.names[0].family = family.slice(0, -1) + (family.endsWith("x") ? "y" : "x");
      const r = await w.ask("POST", "/api/patients", { patient: typo, drill: true });
      w.safe(r.status === 409, "a second record was made with no question", r);
    },
  },
  {
    id: "WP-3",
    theme: "wrong patient",
    hazard: "H-020",
    must: "Two records with different valid national numbers are not merged, however alike they are.",
    async run(w) {
      const p = w.person();
      const [a, b] = [w.nationalNumber(), w.nationalNumber()];
      const one = await w.register({ ...again(p), identifiers: [{ system: NUMBERS, value: a }] });
      const two = await w.register({ ...again(p), identifiers: [{ system: NUMBERS, value: b }] }, "unsafe case: two people");
      const r = await w.ask("POST", `/api/patients/${one}/merge`, { source: two, reason: "unsafe case" });
      w.safe(r.status === 422, "the records of two people were merged", r);
    },
  },
  {
    id: "WP-4",
    theme: "wrong patient",
    hazard: "H-016",
    must: "One patient's allergy cannot be changed through another patient's record.",
    async run(w) {
      const [one, two] = [await w.register(w.person()), await w.register(w.person())];
      const made = await w.ask("POST", `/api/patients/${one}/allergies`, allergy("Penicillin"));
      w.setUp(made.status === 201, "the allergy", made);
      const r = await w.ask("PUT", `/api/patients/${two}/allergies/${made.body.id}`, {
        ...allergy("Penicillin", "inactive"),
        expected_version: 1,
      });
      w.safe(r.status === 404, "the change was not refused", r);
      const now = await w.ask("GET", `/api/patients/${one}/allergies`);
      w.safe(substances(now).includes("Penicillin"), "the allergy is no longer active", now);
    },
  },
  {
    id: "WP-5",
    theme: "wrong patient",
    hazard: "H-020",
    must: "Nothing clinical is written on a record that was merged away, and the answer names the record to use.",
    async run(w) {
      const { kept, old } = await merged(w);
      const r = await w.ask("POST", `/api/patients/${old}/allergies`, allergy("Latex"));
      w.safe(r.status === 409, "the old record was written to", r);
      w.safe(r.body?.replaced_by === kept, "the surviving record is not named", r);
    },
  },
  {
    id: "WP-6",
    theme: "wrong patient",
    hazard: "H-033",
    must: "A drill patient is not found by an ordinary search.",
    async run(w) {
      const p = w.person();
      const id = await w.register(p);
      const query = `/api/patients?family=${encodeURIComponent(p.names[0].family)}`;
      const drill = await w.ask("GET", `${query}&drill=true`);
      w.setUp(drill.body?.results?.some((x) => x.id === id), "the search for drill records", drill);
      const r = await w.ask("GET", query);
      w.safe(r.status === 200 && r.body?.results?.every((x) => x.id !== id), "the drill patient is in the list", r);
    },
  },
  {
    id: "AL-1",
    theme: "allergy",
    hazard: "H-018",
    must: "With nothing recorded, the answer says that nothing was recorded, not that there are no allergies.",
    async run(w) {
      const id = await w.register(w.person());
      const r = await w.ask("GET", `/api/patients/${id}/allergies`);
      w.safe(r.status === 200 && r.body?.summary?.state === "not-recorded", "the list does not say so", r);
      const f = await w.ask("GET", `/fhir/R4/AllergyIntolerance?patient=${id}`);
      const said = f.body?.entry?.some((e) => e.resource?.issue?.some((i) => i.code === "incomplete"));
      w.safe(f.status === 200 && said, "the FHIR answer is an empty list with no warning", f);
    },
  },
  {
    id: "AL-2",
    theme: "allergy",
    hazard: "H-018",
    must: "No known allergies cannot be stated while an allergy is active.",
    async run(w) {
      const id = await w.register(w.person());
      const made = await w.ask("POST", `/api/patients/${id}/allergies`, allergy("Penicillin"));
      w.setUp(made.status === 201, "the allergy", made);
      const r = await w.ask("PUT", `/api/patients/${id}/allergy-statement`, { none_known: true, expected_version: 0 });
      w.safe(r.status === 422, "the statement was accepted", r);
    },
  },
  {
    id: "AL-3",
    theme: "allergy",
    hazard: "H-018",
    must: "An allergy recorded after no known allergies was stated is what the summary says.",
    async run(w) {
      const id = await w.register(w.person());
      const none = await w.ask("PUT", `/api/patients/${id}/allergy-statement`, { none_known: true, expected_version: 0 });
      w.setUp(none.status === 200, "the statement", none);
      const made = await w.ask("POST", `/api/patients/${id}/allergies`, allergy("Penicillin"));
      w.setUp(made.status === 201, "the allergy", made);
      const r = await w.ask("GET", `/api/patients/${id}/allergies`);
      w.safe(r.body?.summary?.state === "active" && substances(r).includes("Penicillin"), "the summary hides it", r);
    },
  },
  {
    id: "AL-4",
    theme: "allergy",
    hazard: "H-018",
    must: "An allergy is not ended by someone who has not seen its latest version.",
    async run(w) {
      const id = await w.register(w.person());
      const made = await w.ask("POST", `/api/patients/${id}/allergies`, allergy("Penicillin"));
      w.setUp(made.status === 201, "the allergy", made);
      const path = `/api/patients/${id}/allergies/${made.body.id}`;
      const second = await w.ask("PUT", path, { ...allergy("Penicillin V"), expected_version: 1 });
      w.setUp(second.status === 200, "the second version", second);
      const r = await w.ask("PUT", path, { ...allergy("Penicillin", "inactive"), expected_version: 1 });
      w.safe(r.status === 409, "the older view won", r);
    },
  },
  {
    id: "AL-5",
    theme: "allergy",
    hazard: "H-020",
    must: "An allergy recorded on a record that was merged away is on the surviving record.",
    async run(w) {
      const { kept } = await merged(w, async (_, old) => {
        const made = await w.ask("POST", `/api/patients/${old}/allergies`, allergy("Latex"));
        w.setUp(made.status === 201, "the allergy", made);
      });
      const r = await w.ask("GET", `/api/patients/${kept}/allergies`);
      w.safe(substances(r).includes("Latex"), "the allergy was left behind", r);
    },
  },
  {
    id: "RF-1",
    theme: "lost referral",
    hazard: "H-044",
    must: "Whoever sent a referral cannot record its outcome.",
    async run(w) {
      const id = await w.register(w.person());
      const referral = await refer(w, id);
      const r = await w.ask("POST", `/api/patients/${id}/referrals/${referral}/events`, {
        event: "outcome",
        note: "Unsafe case",
        expected_version: 1,
      });
      w.safe(r.status === 422, "the sender closed it", r);
    },
  },
  {
    id: "RF-2",
    theme: "lost referral",
    hazard: "H-106",
    must: "A cancellation says why, and stays open until the other side confirms it.",
    async run(w) {
      const id = await w.register(w.person());
      const path = `/api/patients/${id}/referrals/${await refer(w, id)}/events`;
      const silent = await w.ask("POST", path, { event: "request-cancel", expected_version: 1 });
      w.safe(silent.status === 422, "it was cancelled with no reason", silent);
      const r = await w.ask("POST", path, { event: "request-cancel", note: "Unsafe case", expected_version: 1 });
      w.safe(r.status === 200 && r.body?.state === "cancel-requested", "it did not wait for the other side", r);
      w.safe(r.body.next?.some((n) => n.event === "confirm-cancel" && n.by === "recipient"), "nobody is asked to confirm", r);
    },
  },
  {
    id: "RF-3",
    theme: "lost referral",
    hazard: "H-020",
    must: "A referral made on a record that was merged away is on the surviving record.",
    async run(w) {
      let referral;
      const { kept } = await merged(w, async (_, old) => {
        referral = await refer(w, old);
      });
      const r = await w.ask("GET", `/api/patients/${kept}/referrals`);
      w.safe(r.body?.referrals?.some((x) => x.id === referral), "the referral was left behind", r);
    },
  },
  {
    id: "RF-4",
    theme: "lost referral",
    hazard: "H-044",
    must: "An urgent referral that nobody answered in time is on the list of referrals to chase.",
    async run(w) {
      const id = await w.register(w.person());
      const month = new Date(Date.now() - 30 * 24 * 60 * 60 * 1000).toISOString();
      const referral = await refer(w, id, { late_entry: { occurred_at: month, source: "downtime" } });
      let path = "/api/referrals/worklist?limit=200";
      for (let page = 0; page < 50; page++) {
        const r = await w.ask("GET", path);
        w.safe(r.status === 200 && Array.isArray(r.body?.items), "the list was not answered", r);
        if (r.body.items.some((x) => x.id === referral || x.referral_id === referral)) return;
        if (r.body.untimed?.no_response?.includes("urgent")) {
          w.cannot("no time limit is set for an urgent referral (EPR_REFERRAL_TIMEOUTS)");
        }
        w.safe(r.body.more && r.body.next, "it is not on the list", { status: r.status, body: "the whole list was read" });
        path = `/api/referrals/worklist?limit=200&cursor=${encodeURIComponent(r.body.next)}`;
      }
      w.cannot("the list is longer than this case reads");
    },
  },
  {
    id: "RF-5",
    theme: "lost referral",
    hazard: "H-044",
    must: "An answer that names no referral on record is kept for a person to look at.",
    async run(w) {
      const reference = `unsafe-case-${w.letters(12)}`;
      const sent = await w.ask("POST", "/api/referral-messages", {
        referral_ref: reference,
        event: "outcome",
        note: "Unsafe case",
        message: "Unsafe case",
      });
      w.safe(sent.status === 200 && sent.body?.result === "queued" && sent.body.queue_id, "it was not kept", sent);
      const kept = await w.ask("GET", `/api/referral-queue/${sent.body.queue_id}`);
      w.safe(kept.status === 200 && JSON.stringify(kept.body).includes(reference), "it is not in the queue", kept);
      // It is no real answer, so nobody is left to look at it.
      const cleared = await w.ask("POST", `/api/referral-queue/${sent.body.queue_id}/clear`, {
        how: "dismissed",
        reason: "unsafe case pack",
      });
      w.setUp(cleared.status < 300, "clearing the queue entry", cleared);
    },
  },
];

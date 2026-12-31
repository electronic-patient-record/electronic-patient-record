<script lang="ts">
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import { page } from "$app/state";
  import { call, commonProblem } from "#lib/api.js";
  import { created, handle, written, type WriteMessage } from "#lib/answers.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import PatientBanner from "#lib/PatientBanner.svelte";
  import { loadAllergies, type AllergyLoad } from "#lib/allergies.js";
  import { loadDeath, type DeathLoad } from "#lib/death.js";
  import { loadAdjustments, type AdjustmentLoad } from "#lib/adjustments.js";
  import { loadRefusals, type RefusalLoad } from "#lib/treatment-refusals.js";
  import { readPatient, type Stored } from "#lib/patient.js";
  import {
    consentStanding,
    describeConsent,
    describeProxy,
    emptyConsentForm,
    periodZone,
    timeZones,
    zoneMissing,
    formToConsent,
    LABELS,
    PROXY_BASES,
    PROXY_SCOPES,
    proxyTerms,
    PURPOSES,
    refusesDisclosure,
    RELATIONSHIP_KINDS,
    relationshipRecord,
    relationshipStanding,
    RESOURCES,
    ROLES,
    loadConsents as readConsents,
    loadRelationships,
    type ProxyBasis,
    type ProxyScope,
    type RelationshipKind,
    type StoredConsent,
    type StoredRelationship,
  } from "#lib/access.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import { drillTitle } from "#lib/drill.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";

  const con = new Busy();
  const rel = new Busy();
  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const id = $derived(page.params.id ?? "");

  let stored = $state<Stored | null>(null);
  // What the banner says beside the name, read once for this page (AD-22).
  let allergies = $state<AllergyLoad | null>(null);
  let death = $state<DeathLoad | null>(null);
  let adjustments = $state<AdjustmentLoad | null>(null);
  let refusals = $state<RefusalLoad | null>(null);
  let rels = $state<StoredRelationship[] | null>(null);
  let relMessage = $state<WriteMessage | null>(null);
  // One key per create; a new one after each success (OF-1).
  let relKey = newIdempotencyKey();
  let consentKey = newIdempotencyKey();
  let consents = $state<StoredConsent[] | null>(null);
  let consentMessage = $state<WriteMessage | null>(null);
  let patientTicket = 0;
  let relTicket = 0;
  let consentTicket = 0;

  let subject = $state("");
  let kind = $state<RelationshipKind>("care-team");
  let relStart = $state("");
  let relEnd = $state("");
  let relZone = $state("");
  let relWhy = $state("");
  let basis = $state<ProxyBasis>("parental-responsibility");
  let proxyScopes = $state<ProxyScope[]>([]);
  let lastDay = $state("");
  let cform = $state(emptyConsentForm());
  let consentWhy = $state("");
  // The entry about to be ended or changed, and the reason for that and for nothing else (AD-24).
  type Entry = Pick<StoredRelationship, "id" | "patient_id" | "version">;
  function stillListed(list: Entry[] | null, chosen: Entry) {
    return list?.some(
      (item) =>
        item.id === chosen.id &&
        item.patient_id === chosen.patient_id &&
        item.version === chosen.version,
    );
  }
  let ending = $state<Entry | null>(null);
  let endWhy = $state("");
  let changing = $state<{
    entry: Entry;
    to: "inactive" | "entered-in-error";
  } | null>(null);
  let changeWhy = $state("");
  const zones = $derived(timeZones(stored?.site_time_zone));

  async function loadPatient() {
    const forId = id;
    const mine = ++patientTicket;
    const res = await readPatient(forId);
    if (forId !== id || mine !== patientTicket) return;
    stored = res.status === 200 ? res.body : null;
    if (!stored) return;
    const here = () => forId === id && mine === patientTicket;
    void loadAllergies(forId).then((l) => here() && (allergies = l));
    void loadDeath(forId).then((l) => here() && (death = l));
    void loadAdjustments(forId).then((l) => here() && (adjustments = l));
    void loadRefusals(forId).then((l) => here() && (refusals = l));
  }

  async function loadRels() {
    const forId = id;
    const mine = ++relTicket;
    const res = await loadRelationships(forId);
    if (forId !== id || mine !== relTicket) return;
    rels = res.status === 200 ? res.body.relationships : null;
    if (ending && !stillListed(rels, ending)) {
      ending = null;
      endWhy = "";
    }
    if (!rels) {
      const problem = commonProblem(res.status, res.body);
      relMessage = problem
        ? TEXT[problem]
        : res.status === 404
          ? TEXT.notFound
          : TEXT.error;
    }
  }

  async function loadConsents() {
    const forId = id;
    const mine = ++consentTicket;
    const res = await readConsents(forId);
    if (forId !== id || mine !== consentTicket) return;
    consents = res.status === 200 ? res.body.consents : null;
    if (changing && !stillListed(consents, changing.entry)) {
      changing = null;
      changeWhy = "";
    }
    if (!consents) {
      const problem = commonProblem(res.status, res.body);
      consentMessage = problem
        ? TEXT[problem]
        : res.status === 404
          ? TEXT.notFound
          : TEXT.error;
    }
  }

  $effect(() => {
    void id;
    untrack(() => {
      stored = null;
      allergies = null;
      death = null;
      adjustments = null;
      refusals = null;
      ending = changing = null;
      endWhy = changeWhy = "";
      rels = null;
      consents = null;
      relMessage = null;
      consentMessage = null;
      subject = relStart = relEnd = relZone = relWhy = lastDay = "";
      consentWhy = "";
      kind = "care-team";
      basis = "parental-responsibility";
      proxyScopes = [];
      cform = emptyConsentForm();
      relKey = newIdempotencyKey();
      consentKey = newIdempotencyKey();
      void loadPatient();
      void loadRels();
      void loadConsents();
    });
    return () => {
      patientTicket++;
      relTicket++;
      consentTicket++;
    };
  });

  // Even a consent belonging to a merged record was submitted from this visit.
  // Leaving does not cancel the request, but its reply no longer belongs here.
  async function write(
    method: "POST" | "PUT",
    path: string,
    body: unknown,
    idempotencyKey?: string,
  ) {
    const visit = patientTicket;
    const res = await call(method, path, body, undefined, { idempotencyKey });
    return visit === patientTicket ? res : null;
  }

  /** Show what a write answered, and reload the list it changed. */
  async function settle(
    res: { status: number; body: unknown },
    set: (m: WriteMessage | null) => void,
    reload: () => Promise<void>,
  ) {
    await handle(res, set, {
      ok: { say: TEXT.accessSaved, then: reload },
      conflict: { say: TEXT.accessChanged, then: reload },
    });
  }

  async function addRelationship(event: SubmitEvent) {
    event.preventDefault();
    await rel.run(() => addRelationshipNow());
  }

  async function addRelationshipNow() {
    relMessage = null;
    const last = kind === "proxy" ? lastDay : "";
    if (zoneMissing(relZone, relStart, relEnd, last)) {
      relMessage = TEXT.periodZoneNeeded;
      return;
    }
    const res = await write(
      "POST",
      `/api/patients/${id}/relationships`,
      {
        relationship: relationshipRecord(
          subject,
          kind,
          relStart,
          relEnd,
          relZone,
          proxyTerms(basis, proxyScopes, lastDay, relZone),
        ),
        reason: relWhy.trim() || undefined,
      },
      relKey,
    );
    if (!res) return;
    if (created(res.status, res.body)) {
      relKey = newIdempotencyKey();
      subject = relStart = relEnd = relZone = relWhy = lastDay = "";
      proxyScopes = [];
    }
    await settle(res, (m) => (relMessage = m), loadRels);
  }

  async function endRelationship(r: StoredRelationship) {
    await rel.run(() => endRelationshipNow(r));
  }

  async function endRelationshipNow(r: StoredRelationship) {
    relMessage = null;
    const res = await write(
      "PUT",
      `/api/patients/${id}/relationships/${r.id}`,
      {
        relationship: { ...r.relationship, status: "ended" },
        expected_version: r.version,
        reason: endWhy.trim() || undefined,
      },
    );
    if (!res) return;
    if (written(res.status, res.body)) {
      ending = null;
      endWhy = "";
    }
    await settle(res, (m) => (relMessage = m), loadRels);
  }

  async function addConsent(event: SubmitEvent) {
    event.preventDefault();
    await con.run(() => addConsentNow());
  }

  async function addConsentNow() {
    consentMessage = null;
    if (
      !cform.nationalOptOut &&
      zoneMissing(cform.zone, cform.start, cform.end)
    ) {
      consentMessage = TEXT.periodZoneNeeded;
      return;
    }
    const res = await write(
      "POST",
      `/api/patients/${id}/consents`,
      { consent: formToConsent(cform), reason: consentWhy.trim() || undefined },
      consentKey,
    );
    if (!res) return;
    if (created(res.status, res.body)) {
      consentKey = newIdempotencyKey();
      cform = emptyConsentForm();
      consentWhy = "";
    }
    await settle(res, (m) => (consentMessage = m), loadConsents);
  }

  /** The patient has now been told what their refusal does not stop (DR-13): the refusal itself stays as it is. */
  async function told(c: StoredConsent) {
    await con.run(async () => {
      consentMessage = null;
      const res = await write(
        "PUT",
        `/api/patients/${c.patient_id}/consents/${c.id}`,
        {
          consent: { ...c.consent, writing_explained: "yes" },
          expected_version: c.version,
        },
      );
      if (!res) return;
      await settle(res, (m) => (consentMessage = m), loadConsents);
    });
  }

  async function changeConsent(
    c: StoredConsent,
    status: "inactive" | "entered-in-error",
  ) {
    await con.run(() => changeConsentNow(c, status));
  }

  async function changeConsentNow(
    c: StoredConsent,
    status: "inactive" | "entered-in-error",
  ) {
    consentMessage = null;
    // One on a record joined to this one is changed there: that is the record it belongs to (AD-17).
    const res = await write(
      "PUT",
      `/api/patients/${c.patient_id}/consents/${c.id}`,
      {
        consent: { ...c.consent, status },
        expected_version: c.version,
        reason: changeWhy.trim() || undefined,
      },
    );
    if (!res) return;
    if (written(res.status, res.body)) {
      changing = null;
      changeWhy = "";
    }
    await settle(res, (m) => (consentMessage = m), loadConsents);
  }

  const choices = $derived([
    [TEXT.consentRoles, ROLES, "actors"],
    [TEXT.consentPurposes, PURPOSES, "purposes"],
    [TEXT.consentResources, RESOURCES, "resources"],
    [TEXT.consentLabels, LABELS, "labels"],
  ] as const);

  function toggle(
    field: "actors" | "purposes" | "resources" | "labels",
    value: string,
    on: boolean,
  ) {
    const now = cform[field];
    cform[field] = on ? [...now, value] : now.filter((v) => v !== value);
  }
</script>

<svelte:head>
  <title>{drillTitle(TEXT.accessTitle, stored?.drill)}</title>
</svelte:head>

<!-- Nothing is chosen for the person: whose day it is decides when a refusal starts (AD-9). -->
{#snippet zonePicker(
  zoneId: string,
  get: () => string,
  set: (z: string) => void,
)}
  <label for={zoneId}>{TEXT.periodZone}</label>
  <select id={zoneId} bind:value={get, set}>
    <option value="">{TEXT.raiseChoose}</option>
    {#each zones as z (z)}
      <option value={z}>{z}</option>
    {/each}
  </select>
{/snippet}

<h1>{TEXT.accessTitle}</h1>
<p>
  <a href={localizePath(`/patients/${id}`, locale)}>{TEXT.accessBack}</a>
</p>
{#if stored}
  <PatientBanner {stored} {allergies} {death} {adjustments} {refusals} />
{/if}
<p>{TEXT.accessIntro}</p>

<section aria-labelledby="rel-h">
  <h2 id="rel-h">{TEXT.relTitle}</h2>
  {#if rels !== null}
    {#if rels.length === 0}
      <p>{TEXT.relNone}</p>
    {:else}
      <ul>
        {#each rels as r (r.id)}
          <li>
            <strong>{TEXT.relKinds[r.relationship.kind]}</strong>
            · <code>{r.relationship.subject}</code>
            · {r.relationship.status === "active"
              ? TEXT.standings[relationshipStanding(r.relationship)]
              : TEXT.relEnded}
            {#if r.relationship.period?.start || r.relationship.period?.end}
              · {ltr(r.relationship.period.start ?? "…")} – {ltr(
                r.relationship.period.end ?? "…",
              )}
              {ltr(periodZone(r.relationship.period))}
            {/if}
            {#if r.relationship.kind === "proxy"}
              · {describeProxy(r.relationship.proxy, r.relationship.period)}
            {/if}
            {#if ending?.id === r.id && ending.patient_id === r.patient_id && ending.version === r.version}
              <form
                aria-label={TEXT.relEnd_}
                onsubmit={(e) => {
                  e.preventDefault();
                  void endRelationship(r);
                }}
              >
                <label for="r-end-why">{TEXT.consentWhy}</label>
                <input
                  id="r-end-why"
                  bind:value={endWhy}
                  autocomplete="off"
                  {@attach (e) => e.focus()}
                />
                <button disabled={rel.on} type="submit">{TEXT.relEnd_}</button>
                <button type="button" onclick={() => (ending = null)}>
                  {TEXT.amendCancel}
                </button>
              </form>
            {:else if r.relationship.status === "active"}
              <button
                disabled={rel.on}
                type="button"
                onclick={() => {
                  ending = r;
                  endWhy = "";
                }}
              >
                {TEXT.relEnd_}
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={addRelationship}>
      <label for="r-subject">{TEXT.relSubject}</label>
      <input id="r-subject" bind:value={subject} required autocomplete="off" />
      <label for="r-kind">{TEXT.relKind}</label>
      <select id="r-kind" bind:value={kind}>
        {#each RELATIONSHIP_KINDS as k (k)}
          <option value={k}>{TEXT.relKinds[k]}</option>
        {/each}
      </select>
      {#if kind === "proxy"}
        <label for="r-basis">{TEXT.proxyBasis}</label>
        <select id="r-basis" bind:value={basis}>
          {#each PROXY_BASES as b (b)}
            <option value={b}>{TEXT.proxyBases[b]}</option>
          {/each}
        </select>
        <fieldset>
          <legend>{TEXT.proxyScopesLegend}</legend>
          {#each PROXY_SCOPES as s (s)}
            <label>
              <input
                type="checkbox"
                checked={proxyScopes.includes(s)}
                onchange={(e) =>
                  (proxyScopes = e.currentTarget.checked
                    ? [...proxyScopes, s]
                    : proxyScopes.filter((v) => v !== s))}
              />
              {TEXT.proxyScopes[s]}
            </label>
          {/each}
        </fieldset>
        <label for="r-last">{TEXT.proxyLastDay}</label>
        <input id="r-last" bind:value={lastDay} autocomplete="off" />
      {/if}
      <label for="r-start">{TEXT.relStart}</label>
      <input id="r-start" bind:value={relStart} autocomplete="off" />
      <label for="r-end">{TEXT.relEnd}</label>
      <input id="r-end" bind:value={relEnd} autocomplete="off" />
      {@render zonePicker(
        "r-zone",
        () => relZone,
        (z) => (relZone = z),
      )}
      <label for="r-why">{TEXT.relWhy}</label>
      <!-- The service refuses a patient or proxy link that does not say how identity was checked (CQ-68). -->
      <input
        id="r-why"
        bind:value={relWhy}
        required={kind === "self" || kind === "proxy"}
        autocomplete="off"
      />
      <button disabled={rel.on} type="submit">{TEXT.relAdd}</button>
    </form>
  {/if}
  <Said bind:message={relMessage} />
</section>

<section aria-labelledby="consent-h">
  <h2 id="consent-h">{TEXT.consentTitle}</h2>
  {#if consents !== null}
    {#if consents.length === 0}
      <p>{TEXT.consentNone}</p>
    {:else}
      <ul>
        {#each consents as c (c.id)}
          <li>
            <strong>
              {c.consent.status === "active"
                ? TEXT.standings[consentStanding(c.consent)]
                : TEXT.consentStatuses[c.consent.status]}
            </strong>
            · {describeConsent(c.consent)}
            {#if c.from_merged_record}({TEXT.refusalFromMerged}){/if}
            {#if refusesDisclosure(c.consent) && c.consent.writing_explained !== "yes"}
              <p>{TEXT.consentNotTold}</p>
              <button
                disabled={con.on}
                type="button"
                onclick={() => void told(c)}
              >
                {TEXT.consentToldNow}
              </button>
            {/if}
            {#if changing?.entry.id === c.id && changing.entry.patient_id === c.patient_id && changing.entry.version === c.version}
              {const to = $derived(changing.to)}
              {const name = $derived(
                to === "inactive" ? TEXT.consentWithdraw : TEXT.consentMistake,
              )}
              <form
                aria-label={name}
                onsubmit={(e) => {
                  e.preventDefault();
                  void changeConsent(c, to);
                }}
              >
                <label for="c-change-why">{TEXT.consentWhy}</label>
                <input
                  id="c-change-why"
                  bind:value={changeWhy}
                  autocomplete="off"
                  {@attach (e) => e.focus()}
                />
                <button disabled={con.on} type="submit">{name}</button>
                <button type="button" onclick={() => (changing = null)}>
                  {TEXT.amendCancel}
                </button>
              </form>
            {:else}
              {#if c.consent.status === "active"}
                <button
                  disabled={con.on}
                  type="button"
                  onclick={() => {
                    changing = { entry: c, to: "inactive" };
                    changeWhy = "";
                  }}
                >
                  {TEXT.consentWithdraw}
                </button>
              {/if}
              {#if c.consent.status !== "entered-in-error"}
                <button
                  disabled={con.on}
                  type="button"
                  onclick={() => {
                    changing = { entry: c, to: "entered-in-error" };
                    changeWhy = "";
                  }}
                >
                  {TEXT.consentMistake}
                </button>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={addConsent}>
      <label>
        <input type="checkbox" bind:checked={cform.nationalOptOut} />
        {TEXT.consentOptOutBox}
      </label>
      {#if !cform.nationalOptOut}
        <label for="c-effect">{TEXT.consentEffect}</label>
        <select id="c-effect" bind:value={cform.effect}>
          <option value="deny">{TEXT.consentDeny}</option>
          <option value="permit">{TEXT.consentPermit}</option>
        </select>
        {#each choices as [legend, values, field] (field)}
          <fieldset>
            <legend>{legend}</legend>
            {#each values as v (v)}
              <label>
                <input
                  type="checkbox"
                  checked={cform[field].includes(v)}
                  onchange={(e) => toggle(field, v, e.currentTarget.checked)}
                />
                {v}
              </label>
            {/each}
          </fieldset>
        {/each}
        <label for="c-start">{TEXT.consentFrom}</label>
        <input id="c-start" bind:value={cform.start} autocomplete="off" />
        <label for="c-end">{TEXT.consentUntil}</label>
        <input id="c-end" bind:value={cform.end} autocomplete="off" />
        {@render zonePicker(
          "c-zone",
          () => cform.zone,
          (z) => (cform.zone = z),
        )}
        {#if cform.effect === "deny"}
          <p id="c-tell">{TEXT.consentTell}</p>
          <label for="c-told">{TEXT.consentToldAsk}</label>
          <select
            id="c-told"
            aria-describedby="c-tell"
            required
            bind:value={cform.told}
          >
            <option value="">{TEXT.raiseChoose}</option>
            <option value="yes">{TEXT.emKnown.yes}</option>
            <option value="no">{TEXT.emKnown.no}</option>
          </select>
        {/if}
      {/if}
      <label for="c-why">{TEXT.consentWhy}</label>
      <input id="c-why" bind:value={consentWhy} autocomplete="off" />
      <button disabled={con.on} type="submit">{TEXT.consentAdd}</button>
    </form>
  {/if}
  <Said bind:message={consentMessage} />
</section>

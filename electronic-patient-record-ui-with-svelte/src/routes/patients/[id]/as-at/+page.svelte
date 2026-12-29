<script lang="ts">
  // What the record said at a past time (EH-2, EH-15, H-068; UNREVIEWED wording): for looking into what was stored, never
  // for treating. The warning is always there, every list is headed with its time, and the lists are apart from the
  // patient's own page. Conditions in relatives are read only when asked for, as there (H-067).
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { allergyLine, bannerAllergies } from "#lib/allergies.js";
  import { loadAllergies, type AllergyLoad } from "#lib/allergies.js";
  import {
    adjustmentDetail,
    adjustmentName,
    loadAdjustments,
    type AdjustmentLoad,
  } from "#lib/adjustments.js";
  import {
    leftOutText,
    loadAdjustmentsAt,
    loadAllergiesAt,
    loadImplantsAt,
    loadObservationsAt,
    loadProblemsAt,
    loadReferralsAt,
    loadRefusalsAt,
    loadRelativesAt,
  } from "#lib/as-at.js";
  import { Busy } from "#lib/busy.svelte.js";
  import DataAge from "#lib/DataAge.svelte";
  import { noAnswer, staleLists, wouldLose } from "#lib/data-age.js";
  import { loadDeath, type DeathLoad } from "#lib/death.js";
  import { drillTitle } from "#lib/drill.js";
  import { TEXT } from "#lib/i18n.js";
  import { implantFullLine } from "#lib/implants.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import PastList from "#lib/PastList.svelte";
  import PatientBanner from "#lib/PatientBanner.svelte";
  import {
    patientReadProblem,
    readPatient,
    type Stored,
  } from "#lib/patient.js";
  import { detailText, problemText } from "#lib/problem-list.js";
  import { referralFullLine } from "#lib/referrals.js";
  import { relativeLine, withheldText } from "#lib/relative-history.js";
  import SiteTimeInput from "#lib/SiteTimeInput.svelte";
  import {
    loadRefusals,
    refusalText,
    type RefusalLoad,
  } from "#lib/treatment-refusals.js";
  import { typedInstant, vitalFullLine } from "#lib/vitals.js";

  type Answer<T extends (...a: never[]) => unknown> = Awaited<ReturnType<T>>;

  const busy = new Busy();
  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const id = $derived(page.params.id ?? "");

  // Today's, for the banner only.
  let stored = $state<Stored | null>(null);
  let allergies = $state<AllergyLoad | null>(null);
  let death = $state<DeathLoad | null>(null);
  let adjustments = $state<AdjustmentLoad | null>(null);
  let refusals = $state<RefusalLoad | null>(null);
  let message = $state<string | null>(null);
  // When it was read, and whether the last try to read it again got no answer (EC-12).
  let lastRead = $state<Date | null>(null);
  let againFailed = $state(false);

  let wall = $state("");
  let instant = $state("");
  // The time asked for, and what came back for it.
  let asked = $state<string | null>(null);
  let pastAllergies = $state<Answer<typeof loadAllergiesAt> | null>(null);
  let pastRefusals = $state<Answer<typeof loadRefusalsAt> | null>(null);
  let pastImplants = $state<Answer<typeof loadImplantsAt> | null>(null);
  let pastNeeds = $state<Answer<typeof loadAdjustmentsAt> | null>(null);
  let pastProblems = $state<Answer<typeof loadProblemsAt> | null>(null);
  let pastVitals = $state<Answer<typeof loadObservationsAt> | null>(null);
  let pastReferrals = $state<Answer<typeof loadReferralsAt> | null>(null);
  let pastRelatives = $state<Answer<typeof loadRelativesAt> | null>(null);
  let relativesAsked = $state(false);

  const zone = $derived(stored?.site_time_zone ?? "UTC");
  const entryZone = $derived(
    stored?.site_time_zone_set
      ? (stored.site_time_zone ?? undefined)
      : undefined,
  );

  // An answer for another patient (CQ-6, H-016), or for a time asked before, is dropped.
  let patientTicket = 0;
  let ticket = 0;

  function clear() {
    ticket++;
    asked = null;
    pastAllergies = pastRefusals = pastImplants = null;
    pastNeeds = pastProblems = pastVitals = null;
    pastReferrals = pastRelatives = null;
    relativesAsked = false;
  }

  const todays = (forId: string) =>
    Promise.all([
      loadAllergies(forId),
      loadDeath(forId),
      loadAdjustments(forId),
      loadRefusals(forId),
    ]);
  const pastLists = (forId: string, at: string) =>
    Promise.all([
      loadAllergiesAt(forId, at),
      loadRefusalsAt(forId, at),
      loadImplantsAt(forId, at),
      loadAdjustmentsAt(forId, at),
      loadProblemsAt(forId, at),
      loadObservationsAt(forId, at),
      loadReferralsAt(forId, at),
    ]);
  function showPast(all: Awaited<ReturnType<typeof pastLists>>) {
    [
      pastAllergies,
      pastRefusals,
      pastImplants,
      pastNeeds,
      pastProblems,
      pastVitals,
      pastReferrals,
    ] = all;
  }

  // Refresh the banner and the requested time together, including relatives
  // only if the reader opened them. A patient denial clears both immediately.
  async function readAgain() {
    const forId = id;
    const mine = ++patientTicket;
    const minePast = ticket;
    const at = asked;
    const pending = Promise.all([
      todays(forId),
      at ? pastLists(forId, at) : null,
      at && pastRelatives ? loadRelativesAt(forId, at) : null,
    ]);
    const res = await readPatient(forId);
    if (mine !== patientTicket) return;
    if (res.status !== 200 && !noAnswer(res.status))
      return unavailable(res.status, res.body);
    const [now, past, relatives] = await pending;
    if (mine !== patientTicket || minePast !== ticket) return;
    const current = [allergies, death, adjustments, refusals] as const;
    const previous = [
      pastAllergies,
      pastRefusals,
      pastImplants,
      pastNeeds,
      pastProblems,
      pastVitals,
      pastReferrals,
    ] as const;
    if (
      noAnswer(res.status) ||
      wouldLose(current, now) ||
      (past && wouldLose(previous, past)) ||
      (relatives && wouldLose([pastRelatives], [relatives]))
    ) {
      [allergies, death, adjustments, refusals] = staleLists(current, now);
      if (past) showPast(staleLists(previous, past));
      if (relatives) [pastRelatives] = staleLists([pastRelatives], [relatives]);
      againFailed = true;
      return;
    }
    stored = res.body;
    [allergies, death, adjustments, refusals] = now;
    if (past) showPast(past);
    if (relatives) pastRelatives = relatives;
    lastRead = new Date();
    againFailed = false;
  }

  function clearPage() {
    clear();
    lastRead = null;
    againFailed = false;
    stored = allergies = death = adjustments = refusals = null;
    wall = instant = "";
  }

  function unavailable(status: number, body: unknown) {
    clearPage();
    message = TEXT[patientReadProblem(status, body)];
  }

  async function load() {
    const forId = id;
    const mine = ++patientTicket;
    clearPage();
    message = TEXT.loading;
    const res = await readPatient(forId);
    if (mine !== patientTicket) return;
    if (res.status !== 200) return unavailable(res.status, res.body);
    message = null;
    stored = res.body;
    lastRead = new Date();
    const now = await todays(forId);
    if (mine === patientTicket) [allergies, death, adjustments, refusals] = now;
  }

  $effect(() => {
    void id;
    untrack(() => void load());
  });

  async function show() {
    clear();
    const when = typedInstant(wall, entryZone, instant);
    if ("problem" in when) {
      message = when.problem;
      return;
    }
    message = null;
    const mine = ticket;
    asked = when.at;
    const all = await pastLists(id, when.at);
    if (mine === ticket) showPast(all);
  }

  async function showRelatives(at: string) {
    const mine = ticket;
    relativesAsked = true;
    const res = await loadRelativesAt(id, at);
    if (mine === ticket) pastRelatives = res;
  }

  const a = $derived(pastAllergies?.status === 200 ? pastAllergies.body : null);
  const f = $derived(pastRefusals?.status === 200 ? pastRefusals.body : null);
  const i = $derived(pastImplants?.status === 200 ? pastImplants.body : null);
  const n = $derived(pastNeeds?.status === 200 ? pastNeeds.body : null);
  const p = $derived(pastProblems?.status === 200 ? pastProblems.body : null);
  const v = $derived(pastVitals?.status === 200 ? pastVitals.body : null);
  const s = $derived(pastReferrals?.status === 200 ? pastReferrals.body : null);
  const r = $derived(pastRelatives?.status === 200 ? pastRelatives.body : null);
  const leftOut = $derived([
    ...new Set(
      [a, f, i, n, p, v, s, r].flatMap((answer) => answer?.left_out ?? []),
    ),
  ]);
</script>

<svelte:head>
  <title>{drillTitle(TEXT.asTitle, stored?.drill)}</title>
</svelte:head>

<h1>{TEXT.asTitle}</h1>
<p>
  <a href={localizePath(`/patients/${id}`, locale)}>{TEXT.summaryBack}</a>
</p>
<p class="past" role="note"><strong>{TEXT.asWarning}</strong></p>
<p class="print-only">{TEXT.asNotPrinted}</p>
<p role="status">{message ?? ""}</p>

{#if stored}
  {#if lastRead}
    <DataAge
      {lastRead}
      failed={againFailed}
      {zone}
      busy={busy.on}
      onagain={() => void busy.run(readAgain)}
    />
  {/if}
  <PatientBanner {stored} {allergies} {death} {adjustments} {refusals} />

  <form
    class="no-print"
    onsubmit={(e) => {
      e.preventDefault();
      void busy.run(show);
    }}
  >
    <SiteTimeInput
      id="as-at-time"
      label={TEXT.asWhen}
      zone={entryZone}
      bind:value={wall}
      bind:instant
      past
    />
    <button type="submit" disabled={busy.on}>{TEXT.asShow}</button>
  </form>

  {#if asked}
    {const at = $derived(asked)}
    <PastList
      id="past-allergies-h"
      name={TEXT.allergiesTitle}
      at={a?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastAllergies?.status ?? null}
      notes={a && a.summary.state !== "active"
        ? [bannerAllergies({ status: 200, data: a }, zone).text]
        : []}
      lines={(a?.allergies ?? []).map((e) => ({
        id: e.id,
        text: allergyLine(e),
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-refusals-h"
      name={TEXT.emRefusals}
      at={f?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastRefusals?.status ?? null}
      lines={(f?.refusals ?? []).map((e) => ({
        id: e.id,
        text: refusalText(e.refusal),
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-implants-h"
      name={TEXT.summaryImplants}
      at={i?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastImplants?.status ?? null}
      lines={(i?.implants ?? []).map((e) => ({
        id: e.id,
        text: implantFullLine(e),
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-needs-h"
      name={TEXT.adjustmentTitle}
      at={n?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastNeeds?.status ?? null}
      lines={(n?.adjustments ?? []).map((e) => ({
        id: e.id,
        text: `${adjustmentName(e)} · ${adjustmentDetail(e, zone)}`,
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-problems-h"
      name={TEXT.summaryElsewhereItems.problems}
      at={p?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastProblems?.status ?? null}
      notes={p ? [withheldText(p)] : []}
      lines={(p?.entries ?? []).map((e) => ({
        id: e.id,
        text: `${problemText(e.record)} · ${p ? detailText(e.record, p) : ""}`,
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-vitals-h"
      name={TEXT.vitalsTitle}
      at={v?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastVitals?.status ?? null}
      lines={(v?.observations ?? []).map((e) => ({
        id: e.id,
        text: vitalFullLine(e, zone),
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    <PastList
      id="past-referrals-h"
      name={TEXT.referralsTitle}
      at={s?.as_at ?? at}
      {zone}
      patientId={stored.id}
      status={pastReferrals?.status ?? null}
      notes={s ? [TEXT.asReferralNote] : []}
      lines={(s?.referrals ?? []).map((e) => ({
        id: e.id,
        text: referralFullLine(e, zone),
        changed: e.changed_since,
        patient: e.patient_id,
      }))}
    />
    {#if relativesAsked}
      <PastList
        id="past-relatives-h"
        name={TEXT.summaryElsewhereItems.relatives}
        at={r?.as_at ?? at}
        {zone}
        patientId={stored.id}
        status={pastRelatives?.status ?? null}
        notes={r ? [withheldText(r)] : []}
        lines={(r?.entries ?? []).map((e) => ({
          id: e.id,
          text: relativeLine(e.record),
          changed: e.changed_since,
          patient: e.patient_id,
        }))}
      />
    {:else}
      <p class="no-print">
        {TEXT.summaryElsewhereItems.relatives}:
        <button type="button" onclick={() => void showRelatives(at)}>
          {TEXT.rhOpen}
        </button>
      </p>
    {/if}
    {#if leftOut.length > 0}
      <section class="no-print" aria-labelledby="past-left-out-h">
        <h2 id="past-left-out-h">{TEXT.asLeftOut}</h2>
        <ul>
          {#each leftOut as word (word)}
            <li>{leftOutText(word)}</li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
{/if}

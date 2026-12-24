<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import DataAge from "#lib/DataAge.svelte";
  import { noAnswer, wouldLose } from "#lib/data-age.js";
  import PrintNote from "#lib/PrintNote.svelte";
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { commonProblem } from "#lib/api.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import { siteWhenText } from "#lib/access-log.js";
  import {
    allergyLine,
    loadAllergies,
    type AllergyLoad,
  } from "#lib/allergies.js";
  import { loadDeath, type DeathLoad } from "#lib/death.js";
  import { loadImplants, type ImplantLoad } from "#lib/implants.js";
  import ImplantsGlance from "#lib/ImplantsGlance.svelte";
  import { loadAdjustments, type AdjustmentLoad } from "#lib/adjustments.js";
  import { loadRefusals, type RefusalLoad } from "#lib/treatment-refusals.js";
  import ProblemsGlance from "#lib/ProblemsGlance.svelte";
  import { loadProblems, type ProblemLoad } from "#lib/problem-list.js";
  import PatientBanner from "#lib/PatientBanner.svelte";
  import { readPatient, type Stored } from "#lib/patient.js";
  import { latestReadings, sectionsFor } from "#lib/summary.js";
  import { drillTitle } from "#lib/drill.js";
  import { TEXT } from "#lib/i18n.js";
  import {
    assessmentText,
    loadObservations,
    noticeText,
    valueText,
    vitalName,
    type VitalsLoad,
    writtenText,
  } from "#lib/vitals.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  // OM-2: the sections in order. No care-setting layout is loaded yet, so this is the default; a layout that
  // names a pinned section would be refused whole and the default shown.
  const sections = sectionsFor(null);
  const id = $derived(page.params.id);

  let stored = $state<Stored | null>(null);
  let allergies = $state<AllergyLoad | null>(null);
  let vitals = $state<VitalsLoad | null>(null);
  let death = $state<DeathLoad | null>(null);
  let adjustments = $state<AdjustmentLoad | null>(null);
  let refusals = $state<RefusalLoad | null>(null);
  let implants = $state<ImplantLoad | null>(null);
  let problems = $state<ProblemLoad | null>(null);
  let loading = $state(true);
  // When it was read, and whether the last try to read it again got no answer (EC-12).
  let lastRead = $state<Date | null>(null);
  let againFailed = $state(false);
  const busy = new Busy();
  let message = $state<string | null>(null);

  // The page is reused when the address moves to another patient: every answer is checked against
  // the patient now on screen before it is used (CQ-6, hazard H-016).
  let ticket = 0;

  const lists = (forId: string) =>
    Promise.all([
      loadAllergies(forId),
      loadObservations(forId),
      loadDeath(forId),
      loadAdjustments(forId),
      loadRefusals(forId),
      loadImplants(forId),
      loadProblems(forId),
    ]);
  function show([a, v, d, n, r, i, p]: Awaited<ReturnType<typeof lists>>) {
    allergies = a;
    vitals = v;
    death = d;
    adjustments = n;
    refusals = r;
    implants = i;
    problems = p;
  }

  // Read again, everything stays on screen until every answer is there, and after it when one that was shown has none
  // now: a lost connection must not take an allergy off the page.
  async function readAgain() {
    const forId = id ?? "";
    const mine = ++ticket;
    const [res, all] = await Promise.all([readPatient(forId), lists(forId)]);
    if (mine !== ticket) return;
    const before = [
      allergies,
      vitals,
      death,
      adjustments,
      refusals,
      implants,
      problems,
    ];
    if (noAnswer(res.status) || wouldLose(before, all)) {
      againFailed = true;
      return;
    }
    // Access has ended, or the record is not there: the page says which, and shows nothing of it.
    if (res.status !== 200) return load();
    stored = res.body;
    show(all);
    lastRead = new Date();
    againFailed = false;
  }

  async function load() {
    const forId = id ?? "";
    const mine = ++ticket;
    stored = null;
    lastRead = null;
    againFailed = false;
    allergies = null;
    vitals = null;
    death = null;
    adjustments = null;
    refusals = null;
    implants = null;
    problems = null;
    message = null;
    loading = true;
    const res = await readPatient(forId);
    if (mine !== ticket) return;
    loading = false;
    const common = commonProblem(res.status, res.body);
    if (common) message = TEXT[common];
    else if (res.status === 404) message = TEXT.notFound;
    else if (res.status !== 200) message = TEXT.error;
    else {
      stored = res.body;
      lastRead = new Date();
      const all = await lists(forId);
      if (mine === ticket) show(all);
    }
  }

  $effect(() => {
    void id;
    untrack(() => void load());
  });

  const siteZone = $derived(stored?.site_time_zone ?? "UTC");
  const latest = $derived(
    vitals?.observations ? latestReadings(vitals.observations) : [],
  );
</script>

<svelte:head>
  <title>{drillTitle(TEXT.summaryTitle, stored?.drill)}</title>
</svelte:head>

{#if id}
  <PrintNote
    patientId={id}
    page="summary"
    version={stored?.version ?? null}
    zone={stored?.site_time_zone ?? "UTC"}
  />
{/if}

<h1>{TEXT.summaryTitle}</h1>
<p>
  <a href={localizePath(`/patients/${id}`, locale)}>{TEXT.summaryBack}</a>
</p>

{#if loading}
  <p role="status" aria-busy="true">{TEXT.loading}</p>
{/if}
{#if message}
  <p role="alert">{message}</p>
{/if}

{#if stored}
  {#if lastRead}
    <DataAge
      {lastRead}
      failed={againFailed}
      zone={siteZone}
      busy={busy.on}
      onagain={() => void busy.run(readAgain)}
    />
  {/if}
  {#each sections as section (section)}
    {#if section === "banner"}
      <PatientBanner {stored} {allergies} {death} {adjustments} {refusals} />
    {:else if section === "allergies"}
      <section aria-labelledby="sum-allergies-h">
        <h2 id="sum-allergies-h">{TEXT.summaryAllergies}</h2>
        {#if allergies === null}
          <p role="status">{TEXT.loading}</p>
        {:else if allergies.status === 403}
          <p>{TEXT.allergyNotShown}</p>
        {:else if allergies.status !== 200 || !allergies.data}
          <p role="alert">{TEXT.allergyLoadFailed}</p>
        {:else}
          {const data = $derived(allergies.data)}
          {const standing = $derived(
            data.allergies.filter(
              (a) => a.allergy.status !== "entered-in-error",
            ),
          )}
          {#if standing.length === 0}
            <p>{TEXT.allergyNone}</p>
          {:else}
            <ul>
              {#each standing as a (a.id)}
                <li>
                  {allergyLine(a)}
                  {#each data.amendment_notices?.[a.id] ?? [] as n, i (i)}
                    <p role="note">{noticeText(n)}</p>
                  {/each}
                </li>
              {/each}
            </ul>
          {/if}
        {/if}
      </section>
    {:else if section === "implants"}
      <ImplantsGlance {implants} headingId="sum-implants-h" />
    {:else if section === "problems"}
      <ProblemsGlance
        {problems}
        patientId={stored.id}
        headingId="sum-problems-h"
      />
    {:else if section === "vitals"}
      <section aria-labelledby="sum-vitals-h">
        <h2 id="sum-vitals-h">{TEXT.summaryVitals}</h2>
        {#if vitals === null}
          <p role="status">{TEXT.loading}</p>
        {:else if vitals.status === 403}
          <p>{TEXT.summaryVitalsNotShown}</p>
        {:else if vitals.status !== 200 || !vitals.observations}
          <p role="alert">{TEXT.summaryVitalsFailed}</p>
        {:else if latest.length === 0}
          <p>{TEXT.summaryVitalsNone}</p>
        {:else}
          <p>{TEXT.summaryVitalsNote}</p>
          <ul>
            {#each latest as o (o.id)}
              <li>
                {vitalName(o.code)} · {valueText(o)} · {assessmentText(o)} ·
                <time datetime={o.effective_at}>
                  {siteWhenText(o.effective_at, siteZone)}
                </time>
                · {writtenText(o, siteZone)}
                {#each vitals.notices[o.id] ?? [] as n, i (i)}
                  <p role="note">{noticeText(n)}</p>
                {/each}
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {:else if section === "elsewhere"}
      <!-- Two lists, because they say different things (AG-5): what the system can hold and this page does not show, and
           what it has no place for. `tests/unit/summary.test.ts` holds each to the service's routes. -->
      <section aria-labelledby="sum-elsewhere-h">
        <h2 id="sum-elsewhere-h">{TEXT.summaryElsewhere}</h2>
        <p>{TEXT.summaryElsewhereNote}</p>
        <ul>
          {#each Object.entries(TEXT.summaryElsewhereItems) as [key, name] (key)}
            <!-- Two have a screen (EH-15), so the note above is not true of them. -->
            {#if key !== "relatives" && key !== "problems"}
              <li>{name}</li>
            {/if}
          {/each}
        </ul>
        <!-- A layout may hide the problem list: then it is named here, so that its absence is never "none". -->
        {#each ["problems", "relatives"] as const as key (key)}
          {#if key === "relatives" || !sections.includes("problems")}
            <p>
              <a href={localizePath(`/patients/${id}`, locale)}>
                {TEXT.summaryElsewhereItems[key]}
              </a>: {TEXT.rhElsewhere}
            </p>
          {/if}
        {/each}
      </section>
    {:else if section === "not-kept"}
      <section aria-labelledby="sum-notkept-h">
        <h2 id="sum-notkept-h">{TEXT.summaryNotKept}</h2>
        <p>{TEXT.summaryNotKeptNote}</p>
        <ul>
          {#each Object.values(TEXT.summaryNotKeptItems) as name (name)}
            <li>{name}</li>
          {/each}
        </ul>
      </section>
    {/if}
  {/each}
{/if}

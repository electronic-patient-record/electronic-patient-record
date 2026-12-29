<script lang="ts">
  // Adding to the record of a patient who refuses that it is shown (DR-20, H-107, H-108; UNREVIEWED wording). No search
  // finds them, so the patient says who they are and the service answers match or no match. Nothing of the record is
  // shown here but what the reader may read anyway: only what they typed themselves. The record's id and what was typed
  // stay in this page's memory, never in its address or in the browser's storage.
  import AdjustmentsSection from "#lib/AdjustmentsSection.svelte";
  import AllergySection from "#lib/AllergySection.svelte";
  import AskingNowSection from "#lib/AskingNowSection.svelte";
  import DecisionAbilitySection from "#lib/DecisionAbilitySection.svelte";
  import ImplantsSection from "#lib/ImplantsSection.svelte";
  import PatientFields from "#lib/PatientFields.svelte";
  import ProblemListSection from "#lib/ProblemListSection.svelte";
  import ReferralsSection from "#lib/ReferralsSection.svelte";
  import RefusalSection from "#lib/RefusalSection.svelte";
  import RelativeHistorySection from "#lib/RelativeHistorySection.svelte";
  import SpeakersSection from "#lib/SpeakersSection.svelte";
  import VitalsSection from "#lib/VitalsSection.svelte";
  import WatchListSection from "#lib/WatchListSection.svelte";
  import { page } from "$app/state";
  import { loadAdjustments, type AdjustmentLoad } from "#lib/adjustments.js";
  import {
    bannerAllergies,
    loadAllergies,
    type AllergyLoad,
  } from "#lib/allergies.js";
  import { commonProblem, mayWrite } from "#lib/api.js";
  import { Busy } from "#lib/busy.svelte.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import {
    confirmPatient,
    emptyForm,
    nationalNumberDigits,
    nationalNumberDisplay,
    readPatient,
    type PatientForm,
  } from "#lib/patient.js";
  import {
    bannerRefusals,
    loadRefusals,
    type RefusalLoad,
  } from "#lib/treatment-refusals.js";

  interface Matched {
    id: string;
    zone: string;
    /** The zone a typed time is read in; none when the operator set none (CQ-48). */
    entryZone?: string;
    typed: PatientForm;
    /** This reader may read the record, so it is opened and not written blind. */
    readable: boolean;
  }

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const busy = new Busy();
  let form = $state(emptyForm());
  let message = $state<string | null>(null);
  let matched = $state<Matched | null>(null);
  let allergies = $state<AllergyLoad | null>(null);
  let refusals = $state<RefusalLoad | null>(null);
  let adjustments = $state<AdjustmentLoad | null>(null);
  let session = 0;
  const reloadTicket: Record<string, number> = {};
  $effect(() => () => {
    session++;
  });

  async function check(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(checkNow);
  }

  async function checkNow() {
    message = null;
    const typed = { ...form };
    if (
      ![typed.family, typed.given, typed.birthDate, typed.nationalNumber].every(
        (part) => part.trim(),
      )
    ) {
      message = TEXT.auMissing;
      return;
    }
    const at = ++session;
    const res = await confirmPatient(typed);
    if (at !== session) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      message = TEXT[problem];
      return;
    }
    // A garbled answer has no body, and is no answer (CQ-32).
    if (res.status !== 200 || !res.body) {
      message = res.status === 400 ? TEXT.auMissing : TEXT.error;
      return;
    }
    if (res.body.result === "no_match") {
      message = TEXT.auNoMatch;
      return;
    }
    const { id, site_time_zone, site_time_zone_set } = res.body;
    const read = await readPatient(id);
    if (at !== session) return;
    if (read.status !== 200 && !mayWrite(read.status, read.body)) {
      message = TEXT[commonProblem(read.status, read.body) ?? "error"];
      return;
    }
    matched = {
      id,
      typed,
      zone: site_time_zone,
      entryZone: site_time_zone_set ? site_time_zone : undefined,
      readable: read.status === 200,
    };
    if (!matched.readable)
      await Promise.all([
        reloadAllergies(),
        reloadRefusals(),
        reloadAdjustments(),
      ]);
  }

  /** Read again for the patient on the page; an answer that comes after they were left is dropped. */
  async function again<T>(
    kind: string,
    load: (id: string) => Promise<T>,
    keep: (loaded: T) => void,
  ) {
    const id = matched?.id;
    if (!id) return;
    const at = session;
    const mine = (reloadTicket[kind] = (reloadTicket[kind] ?? 0) + 1);
    const loaded = await load(id);
    if (at === session && mine === reloadTicket[kind] && matched?.id === id)
      keep(loaded);
  }
  const reloadAllergies = () =>
    again("allergies", loadAllergies, (l) => (allergies = l));
  const reloadRefusals = () =>
    again("refusals", loadRefusals, (l) => (refusals = l));
  const reloadAdjustments = () =>
    again("adjustments", loadAdjustments, (l) => (adjustments = l));

  /** Nothing of the last patient is left on the page. */
  function another() {
    session++;
    matched = allergies = refusals = adjustments = message = null;
    form = emptyForm();
  }
</script>

<svelte:head><title>{TEXT.auTitle}</title></svelte:head>

<h1>{TEXT.auTitle}</h1>
<p><a href={localizePath("/patients", locale)}>{TEXT.backToSearch}</a></p>

{#if !matched}
  <p>{TEXT.auHint}</p>
  <form onsubmit={check}>
    <PatientFields
      bind:form
      prefix="au"
      only={["family", "given", "birthDate", "nationalNumber"]}
    />
    <button type="submit" disabled={busy.on}>{TEXT.auCheck}</button>
  </form>
{/if}

<div aria-live="polite">
  {#if message}<p role="alert">{message}</p>{/if}
  {#if matched}
    <p role="status"><strong>{TEXT.auMatch}</strong></p>
    <h2>{TEXT.auTyped}</h2>
    <dl>
      <dt>{TEXT.family}</dt>
      <dd><bdi>{matched.typed.family}</bdi></dd>
      <dt>{TEXT.given}</dt>
      <dd><bdi>{matched.typed.given}</bdi></dd>
      <dt>{TEXT.birthDate}</dt>
      <dd>{ltr(matched.typed.birthDate)}</dd>
      <dt>{TEXT.nationalNumber}</dt>
      <dd>
        {ltr(
          nationalNumberDisplay(
            nationalNumberDigits(matched.typed.nationalNumber),
          ),
        )}
      </dd>
    </dl>
    <button type="button" onclick={another}>{TEXT.auAnother}</button>
  {/if}
</div>

{#if matched?.readable}
  <p>
    {TEXT.auReadable}
    <a href={localizePath(`/patients/${matched.id}`, locale)}>{TEXT.open}</a>
  </p>
{:else if matched}
  {const { id: patientId, zone: siteZone, entryZone } = $derived(matched)}
  {#key patientId}
    {#if allergies && (allergies.data || allergies.may_write)}
      <AllergySection
        {entryZone}
        {patientId}
        data={allergies.data}
        onchange={reloadAllergies}
      />
    {:else if allergies}
      <!-- No banner here to say it: a form that is missing without a word reads as one that is not needed (RV-5). -->
      <p role="alert">
        {TEXT.bannerAllergies}: {bannerAllergies(allergies, siteZone).text}
      </p>
    {/if}
    <VitalsSection {entryZone} {patientId} {siteZone} />
    <ProblemListSection {patientId} {siteZone} />
    <ReferralsSection {entryZone} {patientId} {siteZone} />
    <WatchListSection {entryZone} {patientId} {siteZone} />
    <AdjustmentsSection
      {entryZone}
      {patientId}
      {siteZone}
      load={adjustments}
      onchange={reloadAdjustments}
    />
    {#if refusals && (refusals.data || refusals.may_write)}
      <RefusalSection
        {entryZone}
        {patientId}
        data={refusals.data}
        onchange={reloadRefusals}
      />
    {:else if refusals && bannerRefusals(refusals).show}
      <p role="alert">
        {TEXT.bannerRefusals}: {bannerRefusals(refusals).text}
      </p>
    {/if}
    <AskingNowSection {entryZone} {patientId} {siteZone} />
    <DecisionAbilitySection {entryZone} {patientId} />
    <SpeakersSection {entryZone} {patientId} />
    <ImplantsSection {patientId} />
    <RelativeHistorySection {entryZone} {patientId} {siteZone} />
  {/key}
{/if}

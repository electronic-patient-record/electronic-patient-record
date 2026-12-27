<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import DataAge from "#lib/DataAge.svelte";
  import { noAnswer, wouldLose } from "#lib/data-age.js";
  import NationalNumbers from "#lib/NationalNumbers.svelte";
  import ImplantsGlance from "#lib/ImplantsGlance.svelte";
  import PrintNote from "#lib/PrintNote.svelte";
  // The emergency sheet (RF-7): every refusal of treatment on the record, in large type, one key from the record, and
  // printable. What is refused and what is accepted, when it applies, who said it and when, its form and where the paper
  // is, any doubt and any withdrawal heard. "None recorded" is never "none", and a list that could not be read is louder
  // than an empty one. Below them, the implants in place with their MRI status (OM-8, decided 2026-12-09), loaded on
  // their own so that a failure there never hides a refusal. The wording is the author's and UNREVIEWED, and the page
  // says so.
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { siteWhenText } from "#lib/access-log.js";
  import { commonProblem } from "#lib/api.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import {
    NATIONAL_NUMBER_SYSTEM,
    nationalNumbers,
    readPatient,
    type Stored,
  } from "#lib/patient.js";
  import {
    loadRefusals,
    type ListedRefusal,
    type RefusalLoad,
  } from "#lib/treatment-refusals.js";
  import { drillTitle } from "#lib/drill.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { lateEntryText } from "#lib/allergies.js";
  import { loadImplants, type ImplantLoad } from "#lib/implants.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const id = $derived(page.params.id);
  let printNote = $state<ReturnType<typeof PrintNote> | undefined>();

  let stored = $state<Stored | null>(null);
  let loadedAt = $state<Date | null>(null);
  // The last try to read it again got no answer, so what is shown is from before (EC-12).
  let againFailed = $state(false);
  const busy = new Busy();
  let refusals = $state<RefusalLoad | null>(null);
  let implants = $state<ImplantLoad | null>(null);
  let message = $state<string | null>(null);
  // The page is reused when the address moves to another patient (CQ-6, H-016).
  let ticket = 0;

  function clear() {
    stored = null;
    loadedAt = null;
    refusals = null;
    implants = null;
    message = null;
    againFailed = false;
  }

  // Read again, the sheet stays as it is until the answer is there, and after it when there is none: a lost
  // connection must not take a refusal off the screen.
  async function load(again = false) {
    const forId = id ?? "";
    const mine = ++ticket;
    if (!again) clear();
    const [p, r, i] = await Promise.all([
      readPatient(forId),
      loadRefusals(forId),
      loadImplants(forId),
    ]);
    if (mine !== ticket) return;
    if (
      again &&
      (noAnswer(p.status) || wouldLose([refusals, implants], [r, i]))
    ) {
      againFailed = true;
      return;
    }
    clear();
    const common = commonProblem(p.status);
    if (common) message = TEXT[common];
    else if (p.status === 404) message = TEXT.notFound;
    else if (p.status !== 200) message = TEXT.error;
    else {
      stored = p.body;
      loadedAt = new Date();
    }
    refusals = r;
    implants = i;
  }

  $effect(() => {
    void id;
    untrack(() => void load());
  });

  // Those that stand first, then those in doubt, then those withdrawn; none entered in error.
  const rank = { stands: 0, doubted: 1, withdrawn: 2 } as const;
  const shown = $derived(
    refusals?.status === 200 && refusals.data
      ? refusals.data.refusals
          .filter((r) => r.refusal.state !== "entered-in-error")
          .sort(
            (a, b) =>
              rank[a.refusal.state as keyof typeof rank] -
              rank[b.refusal.state as keyof typeof rank],
          )
      : [],
  );

  const name = $derived.by(() => {
    const n = stored?.patient.names[0];
    return [n?.family?.toUpperCase(), (n?.given ?? []).join(" ")]
      .filter(Boolean)
      .join(", ");
  });
  const national = $derived(nationalNumbers(stored?.patient).length > 0);
  const other = $derived(
    stored?.patient.identifiers.find(
      (i) => i.system !== NATIONAL_NUMBER_SYSTEM,
    ),
  );
  const known = (k: string | undefined) =>
    k ? ((TEXT.emKnown as Record<string, string>)[k] ?? k) : TEXT.emNotSaid;
  const form = (r: ListedRefusal["refusal"]) => {
    const f = r.form;
    if (!f) return TEXT.emNotSaid;
    return [
      `${TEXT.emWritten}: ${known(f.written)}`,
      `${TEXT.emSigned}: ${known(f.signed)}`,
      `${TEXT.emWitnessed}: ${known(f.witnessed)}${f.witnesses ? ` (${f.witnesses})` : ""}`,
      `${TEXT.emSeen}: ${(TEXT.emSeenWords as Record<string, string>)[f.seen] ?? f.seen}`,
    ].join(" · ");
  };
</script>

<svelte:head>
  <title>{drillTitle(TEXT.emTitle, stored?.drill)}</title>
</svelte:head>

<div class="emergency">
  {#if id}
    <PrintNote
      bind:this={printNote}
      patientId={id}
      page="emergency"
      version={stored?.version ?? null}
      zone={stored?.site_time_zone ?? "UTC"}
    />
  {/if}
  <h1>{TEXT.emTitle}</h1>
  <p role="note">{TEXT.emUnreviewed}</p>
  <p class="no-print">
    <a href={localizePath(`/patients/${id}`, locale)}>{TEXT.summaryBack}</a>
    ·
    <button type="button" disabled={!stored} onclick={() => printNote?.print()}>
      {TEXT.emPrint}
    </button>
  </p>

  {#if message}
    <p role="alert">{message}</p>
  {/if}

  {#if stored}
    {#if stored.drill}
      <p class="loud" role="alert">{TEXT.bannerDrill}</p>
    {/if}
    {#if stored.replaced_by}
      <p class="loud" role="alert">{TEXT.bannerMerged}</p>
    {/if}
    <p class="who">
      <strong>{name || TEXT.notAvailable}</strong>
      · {TEXT.bannerBorn}: {ltr(stored.patient.birth_date ?? "") ||
        TEXT.bannerNoBirthDate}
      · {TEXT.bannerNationalNumber}: {#if national}<NationalNumbers
          patient={stored.patient}
        />{:else}{TEXT.bannerNone}{/if}
      {#if other}
        · {TEXT.bannerOtherId}: {ltr(`${other.system} ${other.value}`)}
      {/if}
    </p>
    {#if loadedAt}
      <DataAge
        lastRead={loadedAt}
        failed={againFailed}
        zone={stored.site_time_zone ?? undefined}
        busy={busy.on}
        onagain={() => void busy.run(() => load(true))}
      />
    {/if}
    {#if stored.patient.temporary_identity}
      <p class="loud" role="alert">{TEXT.bannerTemporaryIdentity}</p>
    {/if}

    <section aria-labelledby="em-refusals-h">
      <h2 id="em-refusals-h">{TEXT.emRefusals}</h2>
      {#if refusals === null}
        <p role="status" aria-busy="true">{TEXT.loading}</p>
      {:else if refusals.status === 403 && refusals.offer}
        <p class="loud" role="alert">
          {TEXT.emLoadFailed}
          <a href={localizePath(`/patients/${id}`, locale)}>
            {TEXT.summaryBack}
          </a>
        </p>
      {:else if refusals.status === 403}
        <p role="alert">{TEXT.emNotShown}</p>
      {:else if refusals.status !== 200 || !refusals.data}
        <p class="loud" role="alert">{TEXT.emLoadFailed}</p>
      {:else if refusals.data.summary.state === "none-recorded"}
        <p>{TEXT.emNoneRecorded}</p>
      {:else}
        {#each shown as r (r.id)}
          {const x = $derived(r.refusal)}
          <article class={{ loud: x.state !== "withdrawn" }}>
            <h3>{x.treatment}</h3>
            <p>
              <strong>
                {(TEXT.emStates as Record<string, string>)[x.state]}
              </strong>
              {#if x.kind}· {(TEXT.emKinds as Record<string, string>)[
                  x.kind
                ]}{/if}
              {#if x.identity === "uncertain"}· {TEXT.refusalIdentityUncertain}{/if}
              {#if r.from_merged_record}· {TEXT.refusalFromMerged}{/if}
            </p>
            <dl>
              <dt>{TEXT.emAccepts}</dt>
              <dd>{x.accepts ?? TEXT.emNotSaid}</dd>
              <dt>{TEXT.emCircumstances}</dt>
              <dd>{x.circumstances ?? TEXT.emNotSaid}</dd>
              <dt>{TEXT.emLifeAtRisk}</dt>
              <dd>
                {x.if_life_at_risk
                  ? (TEXT.emLifeWords as Record<string, string>)[
                      x.if_life_at_risk
                    ]
                  : TEXT.emNotSaid}
              </dd>
              <dt>{TEXT.emSaidBy}</dt>
              <dd>
                {x.said_by
                  ? (TEXT.emSaidByWords as Record<string, string>)[x.said_by]
                  : TEXT.emNotSaid}
                {#if x.power_seen}· {TEXT.emPowerSeen}: {known(
                    x.power_seen,
                  )}{/if}
              </dd>
              <dt>{TEXT.emMadeOn}</dt>
              <dd>{ltr(x.made_on ?? "") || TEXT.emNotKnown}</dd>
              <dt>{TEXT.emConfirmedOn}</dt>
              <dd>{ltr(x.confirmed_on ?? "") || TEXT.emNotKnown}</dd>
              <dt>{TEXT.emForm}</dt>
              <dd>{form(x)}</dd>
              <dt>{TEXT.emKept}</dt>
              <dd>{x.form?.kept ?? TEXT.emNotSaid}</dd>
              {#if x.doubt}
                <dt>{TEXT.emDoubt}</dt>
                <dd>{x.doubt}</dd>
              {/if}
              {#if x.withdrawal}
                <dt>{TEXT.emWithdrawal}</dt>
                <dd>
                  {(TEXT.emHow as Record<string, string>)[x.withdrawal.how]}
                  · {x.withdrawal.noticed_by} · {siteWhenText(
                    x.withdrawal.at,
                    stored.site_time_zone ?? undefined,
                  )}
                </dd>
              {/if}
              {#if x.late_entry}
                <!-- Written down after it was told (CA-9): both times, never one for the other. -->
                <dt>{TEXT.allergyLateWhen}</dt>
                <dd data-testid="late-entry">{lateEntryText(x.late_entry)}</dd>
              {/if}
            </dl>
          </article>
        {/each}
      {/if}
    </section>

    <ImplantsGlance {implants} headingId="em-implants-h" loud />
  {/if}
</div>

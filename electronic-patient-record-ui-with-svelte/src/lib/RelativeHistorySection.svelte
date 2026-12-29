<script lang="ts">
  // Conditions in relatives (EH-3, EH-15; UNREVIEWED wording). Closed until the reader opens it, and nothing is read before
  // that: an entry can tell of an adoption, a donor or a parentage, so it is not put on the screen of someone who came for
  // something else. Every entry starts with the relative (H-067). A relative is never named. An entry is recorded, changed with
  // a reason, or marked entered in error (a clinician's act: the API refuses anyone else).
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { call, commonProblem, mayWrite } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import EntryHistory from "./EntryHistory.svelte";
  import EntryLabels from "./EntryLabels.svelte";
  import { newIdempotencyKey } from "./idempotency.js";
  import { TEXT } from "./i18n.js";
  import {
    askGestational,
    buildRelative,
    emptyRelative,
    ENVIRONMENTS,
    findingText,
    GENETIC,
    GESTATIONAL,
    hasLine,
    LINES,
    PRESENCES,
    RELATIVE_RECORD,
    relativeFormOf,
    relativeLine,
    RELATIVES,
    relativeText,
    SOURCES,
    withheldText,
    type RelativeList,
    type StoredRelative,
  } from "./relative-history.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
    entryZone = undefined,
    siteZone = "UTC",
  }: {
    patientId: string;
    refresh?: string | null;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
    siteZone?: string;
  } = $props();
  let ticket = 0;
  let visit = 0;

  let open = $state(false);
  let loaded = $state<RelativeList | null>(null);
  let loadProblem = $state<string | null>(null);
  let message = $state<WriteMessage | null>(null);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);

  let form = $state(emptyRelative());
  // The entry being changed, and the one being marked entered in error: one at a time.
  let changing = $state<StoredRelative | null>(null);
  // Written down after it was told (CA-9).
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  let idempotencyKey = newIdempotencyKey();

  let marking = $state<{ id: string; version: number } | null>(null);
  let why = $state("");

  const pregnancy = $derived(askGestational(form.genetic, form.line));

  function settle() {
    form = emptyRelative();
    changing = null;
    marking = null;
    why = lateWhen = lateInstant = "";
    late = false;
    lateSource = "downtime";
    idempotencyKey = newIdempotencyKey();
  }

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await call(
      "GET",
      `/api/patients/${forId}/relative-history`,
      undefined,
      undefined,
      { shape: RELATIVES },
    );
    if (forId !== patientId || mine !== ticket || !open) return;
    unseen = mayWrite(res.status, res.body);
    if (res.status === 200 && res.body) {
      loaded = res.body;
      loadProblem = null;
      if (
        marking &&
        !res.body.entries.some(
          (e) =>
            e.id === marking!.id &&
            e.version === marking!.version &&
            e.record.status !== "entered-in-error",
        )
      ) {
        marking = null;
        why = "";
      }
    } else if (unseen) {
      loaded = loadProblem = null;
      marking = null;
    } else {
      loaded = null;
      marking = null;
      loadProblem =
        res.status === 403 || res.status === 401
          ? TEXT[commonProblem(res.status) ?? "error"]
          : TEXT.wsUnreadable;
    }
  }

  function close() {
    visit++;
    ticket++;
    open = false;
    unseen = false;
    loaded = null;
    loadProblem = message = null;
    settle();
  }

  $effect(() => () => {
    visit++;
    ticket++;
  });

  // Replacing the props for an access refresh need not change the patient.
  const forPatient = $derived(patientId);
  // Another patient: closed, with nothing of the last one left on the page.
  $effect(() => {
    void forPatient;
    untrack(close);
  });
  // Emergency access was opened or ended: an open list is read again.
  $effect(() => {
    void refresh;
    untrack(() => {
      if (!open) return;
      loaded = null;
      loadProblem = null;
      unseen = false;
      void load();
    });
  });

  async function record() {
    message = null;
    const built = buildRelative(form);
    if ("problem" in built) {
      message = built.problem;
      return;
    }
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : null;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const atVisit = visit;
    const forId = patientId;
    const res = await call(
      "POST",
      `/api/patients/${forId}/relative-history`,
      {
        record: {
          ...built.record,
          ...(lateEntry ? { late_entry: lateEntry.entry } : {}),
        },
      },
      undefined,
      { idempotencyKey },
    );
    if (atVisit !== visit) return;
    await answered(res);
  }

  /**
   * Say what came of a write, and read the list. A change that somebody else forestalled keeps what was typed, over the
   * version it was typed against, so sending it again is refused again (RV-6).
   */
  async function answered(res: {
    status: number;
    body: unknown;
  }): Promise<void> {
    await handle(res, (m) => (message = m), {
      ok: {
        say: TEXT.rfSaved,
        then: async () => {
          settle();
          await load();
        },
      },
      conflict: {
        say: TEXT.rfChanged,
        then: async () => {
          if (marking) settle();
          await load();
        },
      },
    });
  }

  /** A new version of `s`: the change in the form, or that it was entered in error. */
  async function change(listed: StoredRelative) {
    // The version the form was filled from, not a newer one that the list now shows (RV-6).
    const s = changing ?? listed;
    message = null;
    const built = changing
      ? buildRelative(form, s.record)
      : { record: { ...s.record, status: "entered-in-error" } };
    if ("problem" in built) {
      message = built.problem;
      return;
    }
    if (!why.trim()) {
      message = TEXT.rfWhyNeeded;
      return;
    }
    const atVisit = visit;
    const forId = patientId;
    const res = await call(
      "PUT",
      `/api/patients/${forId}/relative-history/${s.id}`,
      {
        record: built.record,
        expected_version: s.version,
        reason: why.trim(),
      },
    );
    if (atVisit !== visit) return;
    await answered(res);
  }
</script>

{#snippet fields(id: string, coded: boolean)}
  <label for="{id}-genetic">{TEXT.rhGenetic}</label>
  <select id="{id}-genetic" bind:value={form.genetic}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each GENETIC as o (o)}<option value={o}>
        {TEXT.rhGeneticWords[o]}
      </option>{/each}
  </select>
  {#if hasLine(form.genetic)}
    <label for="{id}-line">{TEXT.rhLine}</label>
    <select id="{id}-line" bind:value={form.line}>
      <option value="" disabled>{TEXT.anChoose}</option>
      {#each LINES as o (o)}<option value={o}>
          {TEXT.rhLineWords[o]}
        </option>{/each}
    </select>
  {/if}
  {#if pregnancy !== "no"}
    <label for="{id}-gestational">{TEXT.rhGestational}</label>
    <select id="{id}-gestational" bind:value={form.gestational}>
      <option value="" disabled={pregnancy === "required"}>
        {pregnancy === "required" ? TEXT.anChoose : TEXT.rhNotStated}
      </option>
      {#each GESTATIONAL as o (o)}<option value={o}>
          {TEXT.rhGestationalWords[o]}
        </option>{/each}
    </select>
  {/if}
  <label for="{id}-environment">{TEXT.rhEnvironment}</label>
  <select id="{id}-environment" bind:value={form.environment}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each ENVIRONMENTS as o (o)}<option value={o}>
        {TEXT.rhEnvironmentWords[o]}
      </option>{/each}
  </select>
  <label for="{id}-sex">{TEXT.rhSex}</label>
  <select id="{id}-sex" bind:value={form.sex}>
    <option value="">{TEXT.rhNotStated}</option>
    <option value="female">{TEXT.sexes.female}</option>
    <option value="male">{TEXT.sexes.male}</option>
  </select>
  <label for="{id}-member">{TEXT.rhMember}</label>
  <input
    id="{id}-member"
    type="number"
    min="1"
    max="20"
    step="1"
    bind:value={form.member}
  />
  <label for="{id}-condition">{TEXT.rhCondition}</label>
  <input
    id="{id}-condition"
    readonly={coded}
    aria-describedby={coded ? `${id}-coded` : undefined}
    maxlength="120"
    bind:value={form.condition}
    autocomplete="off"
  />
  {#if coded}<p id="{id}-coded">{TEXT.plCodedTitle}</p>{/if}
  <label for="{id}-presence">{TEXT.rhPresence}</label>
  <select id="{id}-presence" bind:value={form.presence}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each PRESENCES as o (o)}<option value={o}>
        {TEXT.rhPresenceWords[o]}
      </option>{/each}
  </select>
  {#if form.presence === "present"}
    <label for="{id}-onset">{TEXT.rhOnsetAge}</label>
    <input
      id="{id}-onset"
      type="number"
      min="0"
      max="130"
      step="1"
      bind:value={form.onsetAge}
    />
  {/if}
  <label for="{id}-source">{TEXT.rhSource}</label>
  <select id="{id}-source" bind:value={form.source}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each SOURCES as o (o)}<option value={o}>
        {TEXT.rhSourceWords[o]}
      </option>{/each}
  </select>
{/snippet}

<section aria-labelledby="relatives-h">
  <h2 id="relatives-h">{TEXT.summaryElsewhereItems.relatives}</h2>
  <p role="note">{TEXT.rhIntro}</p>
  <button
    type="button"
    aria-expanded={open}
    onclick={() => {
      if (open) close();
      else {
        open = true;
        void load();
      }
    }}
  >
    {TEXT.rhOpen}
  </button>
  {#if loadProblem}
    <p role="status"><strong>{loadProblem}</strong></p>
  {:else if loaded}
    {const hidden = $derived(withheldText(loaded))}
    {#if hidden}<p><strong>{hidden}</strong></p>{/if}
    {#if loaded.entries.length === 0}
      <p>{TEXT.anNone}</p>
    {:else}
      <ul>
        {#each loaded.entries as s (s.id)}
          <li>
            <strong>{relativeText(s.record)}</strong> · {findingText(s.record)}
            {#if s.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
            <WrittenUnseen of={s} />
            {#if s.record.late_entry}
              <p data-testid="late-entry">
                {lateEntryText(s.record.late_entry)}
              </p>
            {/if}
            {#if s.record.status === "entered-in-error"}
              · {TEXT.anEnteredInError}
            {/if}
            {#key s.version}
              <EntryHistory
                {patientId}
                kind="relative-history"
                id={s.id}
                shape={RELATIVE_RECORD}
                line={relativeLine}
                {siteZone}
              />
            {/key}
            <EntryLabels
              {patientId}
              kind="relative-history"
              id={s.id}
              labels={s.labels ?? []}
              say={(m) => (message = m)}
              onchange={load}
              {siteZone}
            />
            {#if s.record.status !== "entered-in-error"}
              <button
                type="button"
                onclick={() => {
                  settle();
                  message = null;
                  changing = s;
                  form = relativeFormOf(s.record);
                }}
              >
                {TEXT.plChange}
              </button>
              <button
                type="button"
                onclick={() => {
                  settle();
                  message = null;
                  marking = { id: s.id, version: s.version };
                }}
              >
                {TEXT.rfError}
              </button>
              {#if changing?.id === s.id || (marking?.id === s.id && marking.version === s.version)}
                <form
                  onsubmit={(e) => {
                    e.preventDefault();
                    void busy.run(() => change(s));
                  }}
                >
                  {#if changing}
                    {@render fields("rh-change", !!s.record.coding)}
                  {/if}
                  <label for="rh-why">
                    {changing ? TEXT.plWhy : TEXT.rfErrorWhy}
                  </label>
                  <input
                    id="rh-why"
                    maxlength="500"
                    autocomplete="off"
                    bind:value={why}
                  />
                  <button type="submit" disabled={busy.on}>
                    {TEXT.rfSaveChange}
                  </button>
                  <button type="button" onclick={settle}>
                    {TEXT.rfCancel}
                  </button>
                </form>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else if unseen}
    <WriteUnseen />
  {/if}
  {#if loaded || unseen}
    {#if !changing && !marking}
      <h3>{TEXT.rhRecord}</h3>
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void busy.run(record);
        }}
      >
        {@render fields("rh", false)}
        <label>
          <input type="checkbox" bind:checked={late} />
          {TEXT.allergyLate}
        </label>
        {#if late}
          <SiteTimeInput
            id="rh-late-when"
            label={TEXT.allergyLateWhen}
            zone={entryZone}
            past
            bind:value={lateWhen}
            bind:instant={lateInstant}
          />
          <label for="rh-late-source">{TEXT.allergyLateSource}</label>
          <select id="rh-late-source" bind:value={lateSource}>
            {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
              <option value={k}>{v}</option>
            {/each}
          </select>
        {/if}
        <button type="submit" disabled={busy.on}>{TEXT.rhRecord}</button>
      </form>
    {/if}
  {/if}
  <Said bind:message />
</section>

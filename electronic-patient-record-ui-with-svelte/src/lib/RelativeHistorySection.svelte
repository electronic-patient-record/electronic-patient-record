<script lang="ts">
  // Conditions in relatives (EH-3, EH-15; UNREVIEWED wording). Closed until the reader opens it, and nothing is read before
  // that: an entry can tell of an adoption, a donor or a parentage, so it is not put on the screen of someone who came for
  // something else. Every entry starts with the relative (H-067). A relative is never named. An entry is recorded, or marked
  // entered in error (a clinician's act: the API refuses anyone else).
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { call, commonProblem, errorsIn } from "./api.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import { TEXT } from "./i18n.js";
  import {
    askGestational,
    ENVIRONMENTS,
    findingText,
    GENETIC,
    GESTATIONAL,
    hasLine,
    LINES,
    PRESENCES,
    RELATIVES,
    relativeText,
    SOURCES,
    withheldText,
    type Genetic,
    type Gestational,
    type Line,
    type RelativeList,
    type RelativeRecord,
    type StoredRelative,
  } from "./relative-history.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
    entryZone = undefined,
  }: {
    patientId: string;
    refresh?: string | null;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
  } = $props();
  let ticket = 0;

  let open = $state(false);
  let loaded = $state<RelativeList | null>(null);
  let loadProblem = $state<string | null>(null);
  let message = $state<string | null>(null);

  let genetic = $state<Genetic | "">("");
  let line = $state<Line | "">("");
  let gestational = $state<Gestational | "">("");
  let environment = $state<RelativeRecord["environment"] | "">("");
  let sex = $state<"" | "female" | "male">("");
  let member = $state<number | null>(null);
  let condition = $state("");
  let presence = $state<RelativeRecord["presence"] | "">("");
  let onsetAge = $state<number | null>(null);
  let source = $state<RelativeRecord["source"] | "">("");
  // Written down after it was told (CA-9).
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  let idempotencyKey = newIdempotencyKey();

  let marking = $state<string | null>(null);
  let why = $state("");

  const pregnancy = $derived(askGestational(genetic, line));

  function clearForm() {
    genetic = line = gestational = environment = sex = presence = source = "";
    member = onsetAge = null;
    condition = lateWhen = lateInstant = "";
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
    if (res.status === 200 && res.body) {
      loaded = res.body;
      loadProblem = null;
    } else {
      loaded = null;
      loadProblem =
        res.status === 403 || res.status === 401
          ? TEXT[commonProblem(res.status) ?? "error"]
          : TEXT.wsUnreadable;
    }
  }

  function close() {
    ticket++;
    open = false;
    loaded = null;
    loadProblem = message = marking = null;
    why = "";
    clearForm();
  }

  // Another patient: closed, with nothing of the last one left on the page.
  $effect(() => {
    void patientId;
    untrack(close);
  });
  // Emergency access was opened or ended: an open list is read again.
  $effect(() => {
    void refresh;
    untrack(() => {
      if (open) void load();
    });
  });

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => recordNow());
  }

  async function recordNow() {
    message = null;
    const unanswered = [
      [genetic, TEXT.rhGenetic],
      [hasLine(genetic) ? line : "set", TEXT.rhLine],
      [pregnancy === "required" ? gestational : "set", TEXT.rhGestational],
      [environment, TEXT.rhEnvironment],
      [condition.trim(), TEXT.rhCondition],
      [presence, TEXT.rhPresence],
      [source, TEXT.rhSource],
    ]
      .filter(([v]) => v === "")
      .map(([, label]) => label);
    if (unanswered.length > 0) {
      message = TEXT.rfUnanswered.replace("{fields}", unanswered.join(", "));
      return;
    }
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : null;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const res = await call(
      "POST",
      `/api/patients/${patientId}/relative-history`,
      {
        record: {
          genetic,
          ...(hasLine(genetic) ? { line } : {}),
          ...(pregnancy !== "no" && gestational ? { gestational } : {}),
          environment,
          ...(sex ? { sex } : {}),
          ...(member === null ? {} : { member }),
          condition: condition.trim(),
          presence,
          ...(presence === "present" && onsetAge !== null
            ? { onset_age: onsetAge }
            : {}),
          source,
          status: "recorded",
          ...(lateEntry ? { late_entry: lateEntry.entry } : {}),
        },
      },
      undefined,
      { idempotencyKey },
    );
    if (await answered(res)) clearForm();
  }

  /** The service's answer to a write, as the message to show; true when it was saved. */
  async function answered(res: {
    status: number;
    body: unknown;
  }): Promise<boolean> {
    const common = commonProblem(res.status, res.body);
    const reasons = errorsIn(res.body);
    if (common) message = TEXT[common];
    else if (res.status === 200 || res.status === 201) {
      message = TEXT.rfSaved;
      await load();
      return true;
    } else if (res.status === 409) {
      marking = null;
      message = TEXT.rfChanged;
      await load();
    } else if (res.status === 422 && reasons) message = reasons;
    else message = TEXT.error;
    return false;
  }

  async function markError(event: SubmitEvent, s: StoredRelative) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      if (!why.trim()) {
        message = TEXT.rfWhyNeeded;
        return;
      }
      const res = await call(
        "PUT",
        `/api/patients/${patientId}/relative-history/${s.id}`,
        {
          record: { ...s.record, status: "entered-in-error" },
          expected_version: s.version,
          reason: why.trim(),
        },
      );
      if (await answered(res)) {
        marking = null;
        why = "";
      }
    });
  }
</script>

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
    {@const hidden = withheldText(loaded)}
    {#if hidden}<p><strong>{hidden}</strong></p>{/if}
    {#if loaded.entries.length === 0}
      <p>{TEXT.anNone}</p>
    {:else}
      <ul>
        {#each loaded.entries as s (s.id)}
          <li>
            <strong>{relativeText(s.record)}</strong> · {findingText(s.record)}
            {#if s.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
            {#if s.record.late_entry}
              <p data-testid="late-entry">
                {lateEntryText(s.record.late_entry)}
              </p>
            {/if}
            {#if s.record.status === "entered-in-error"}
              · {TEXT.anEnteredInError}
            {:else}
              <button
                type="button"
                onclick={() => {
                  marking = s.id;
                  why = "";
                  message = null;
                }}
              >
                {TEXT.rfError}
              </button>
              {#if marking === s.id}
                <form onsubmit={(e) => markError(e, s)}>
                  <label for="rh-why">{TEXT.rfErrorWhy}</label>
                  <input id="rh-why" bind:value={why} autocomplete="off" />
                  <button type="submit" disabled={busy.on}>
                    {TEXT.rfSaveChange}
                  </button>
                  <button type="button" onclick={() => (marking = null)}>
                    {TEXT.rfCancel}
                  </button>
                </form>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <h3>{TEXT.rhRecord}</h3>
    <form onsubmit={record}>
      <label for="rh-genetic">{TEXT.rhGenetic}</label>
      <select id="rh-genetic" bind:value={genetic}>
        <option value="" disabled>{TEXT.anChoose}</option>
        {#each GENETIC as o (o)}<option value={o}>
            {TEXT.rhGeneticWords[o]}
          </option>{/each}
      </select>
      {#if hasLine(genetic)}
        <label for="rh-line">{TEXT.rhLine}</label>
        <select id="rh-line" bind:value={line}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each LINES as o (o)}<option value={o}>
              {TEXT.rhLineWords[o]}
            </option>{/each}
        </select>
      {/if}
      {#if pregnancy !== "no"}
        <label for="rh-gestational">{TEXT.rhGestational}</label>
        <select id="rh-gestational" bind:value={gestational}>
          <option value="" disabled={pregnancy === "required"}>
            {pregnancy === "required" ? TEXT.anChoose : TEXT.rhNotStated}
          </option>
          {#each GESTATIONAL as o (o)}<option value={o}>
              {TEXT.rhGestationalWords[o]}
            </option>{/each}
        </select>
      {/if}
      <label for="rh-environment">{TEXT.rhEnvironment}</label>
      <select id="rh-environment" bind:value={environment}>
        <option value="" disabled>{TEXT.anChoose}</option>
        {#each ENVIRONMENTS as o (o)}<option value={o}>
            {TEXT.rhEnvironmentWords[o]}
          </option>{/each}
      </select>
      <label for="rh-sex">{TEXT.rhSex}</label>
      <select id="rh-sex" bind:value={sex}>
        <option value="">{TEXT.rhNotStated}</option>
        <option value="female">{TEXT.sexes.female}</option>
        <option value="male">{TEXT.sexes.male}</option>
      </select>
      <label for="rh-member">{TEXT.rhMember}</label>
      <input
        id="rh-member"
        type="number"
        min="1"
        max="20"
        step="1"
        bind:value={member}
      />
      <label for="rh-condition">{TEXT.rhCondition}</label>
      <input
        id="rh-condition"
        maxlength="120"
        bind:value={condition}
        autocomplete="off"
      />
      <label for="rh-presence">{TEXT.rhPresence}</label>
      <select id="rh-presence" bind:value={presence}>
        <option value="" disabled>{TEXT.anChoose}</option>
        {#each PRESENCES as o (o)}<option value={o}>
            {TEXT.rhPresenceWords[o]}
          </option>{/each}
      </select>
      {#if presence === "present"}
        <label for="rh-onset">{TEXT.rhOnsetAge}</label>
        <input
          id="rh-onset"
          type="number"
          min="0"
          max="130"
          step="1"
          bind:value={onsetAge}
        />
      {/if}
      <label for="rh-source">{TEXT.rhSource}</label>
      <select id="rh-source" bind:value={source}>
        <option value="" disabled>{TEXT.anChoose}</option>
        {#each SOURCES as o (o)}<option value={o}>
            {TEXT.rhSourceWords[o]}
          </option>{/each}
      </select>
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
  {#if message}<p role="status">{message}</p>{/if}
</section>

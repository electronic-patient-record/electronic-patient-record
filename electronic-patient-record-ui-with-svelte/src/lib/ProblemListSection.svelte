<script lang="ts">
  // The problem list (EH-1, EH-15; UNREVIEWED wording and rules). How sure the author was comes first on every line, the
  // current problems that nobody confirmed stand under their own heading, and an empty or partial list never reads as
  // none (H-066). A problem is recorded, changed, or marked entered in error; each change is a new version with a reason.
  import { untrack } from "svelte";
  import { handle, type WriteMessage } from "./answers.js";
  import { call, mayWrite, offersBreakGlass } from "./api.js";
  import { Busy } from "./busy.svelte.js";
  import EntryHistory from "./EntryHistory.svelte";
  import EntryLabels from "./EntryLabels.svelte";
  import { newIdempotencyKey } from "./idempotency.js";
  import { TEXT } from "./i18n.js";
  import {
    buildProblem,
    CERTAINTIES,
    detailText,
    emptyProblem,
    formOf,
    groupName,
    groupOf,
    GROUPS,
    listProblem,
    loadProblems,
    PROBLEM_RECORD,
    problemText,
    SEVERITIES,
    statusesFor,
    type ProblemList,
    type StoredProblem,
  } from "./problem-list.js";
  import { withheldText } from "./relative-history.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  let {
    patientId,
    refresh = null,
    siteZone = "UTC",
  }: {
    patientId: string;
    refresh?: string | null;
    siteZone?: string;
  } = $props();

  const busy = new Busy();
  let ticket = 0;
  let loaded = $state<ProblemList | null>(null);
  let loadProblem = $state<string | null>(null);
  // Emergency access could lift the refusal; the page offers it.
  let glass = $state(false);
  let message = $state<WriteMessage | null>(null);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);
  let form = $state(emptyProblem());
  // The entry being changed, and the one being marked entered in error: one at a time.
  let changing = $state<StoredProblem | null>(null);
  let marking = $state<string | null>(null);
  let why = $state("");
  let idempotencyKey = newIdempotencyKey();

  // A problem cannot be its own cause. The service follows the chain and refuses a loop.
  const possibleCauses = $derived(
    (loaded?.entries ?? []).filter(
      (e) => e.record.status !== "entered-in-error" && e.id !== changing?.id,
    ),
  );

  function settle() {
    changing = marking = null;
    why = "";
    form = emptyProblem();
    idempotencyKey = newIdempotencyKey();
  }

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadProblems(forId);
    if (forId !== patientId || mine !== ticket) return;
    loaded = res.status === 200 ? res.body : null;
    unseen = mayWrite(res.status, res.body);
    loadProblem = loaded || unseen ? null : listProblem(res.status);
    glass = res.status === 403 && offersBreakGlass(res.body);
  }

  // Replacing the props for an access refresh need not change the patient.
  const forPatient = $derived(patientId);
  // Another patient: nothing of the last one is left on the page.
  $effect(() => {
    void forPatient;
    untrack(() => {
      message = null;
      settle();
    });
  });
  // Read for this patient, and again when emergency access is opened or ends.
  $effect(() => {
    void patientId;
    void refresh;
    loaded = null;
    unseen = false;
    loadProblem = null;
    glass = false;
    untrack(() => void load());
  });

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
      // What was typed stays, over the version it was typed against, so sending it again is refused again (RV-6).
      conflict: {
        say: TEXT.rfChanged,
        then: async () => {
          if (marking) settle();
          await load();
        },
      },
    });
  }

  async function save() {
    message = null;
    const built = buildProblem(form, changing?.record);
    if ("problem" in built) {
      message = built.problem;
      return;
    }
    if (changing && !why.trim()) {
      message = TEXT.rfWhyNeeded;
      return;
    }
    const base = `/api/patients/${patientId}/problems`;
    await answered(
      changing
        ? await call("PUT", `${base}/${changing.id}`, {
            record: built.record,
            expected_version: changing.version,
            reason: why.trim(),
          })
        : await call("POST", base, { record: built.record }, undefined, {
            idempotencyKey,
          }),
    );
  }

  async function markError(s: StoredProblem) {
    message = null;
    if (!why.trim()) {
      message = TEXT.rfWhyNeeded;
      return;
    }
    await answered(
      await call("PUT", `/api/patients/${patientId}/problems/${s.id}`, {
        record: { ...s.record, status: "entered-in-error" },
        expected_version: s.version,
        reason: why.trim(),
      }),
    );
  }
</script>

{#snippet fields(id: string, coded: boolean)}
  <label for="{id}-title">{TEXT.plTitleField}</label>
  <input
    id="{id}-title"
    maxlength="200"
    autocomplete="off"
    readonly={coded}
    aria-describedby={coded ? `${id}-coded` : undefined}
    bind:value={form.title}
  />
  {#if coded}<p id="{id}-coded">{TEXT.plCodedTitle}</p>{/if}
  <label for="{id}-certainty">{TEXT.plCertainty}</label>
  <select id="{id}-certainty" bind:value={form.certainty}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each CERTAINTIES as c (c)}
      <option value={c}>{TEXT.plCertaintyWords[c]}</option>
    {/each}
  </select>
  <label for="{id}-status">{TEXT.plStatus}</label>
  <select id="{id}-status" bind:value={form.status}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each statusesFor(form.certainty) as o (o)}
      <option value={o}>{TEXT.plStatusWords[o]}</option>
    {/each}
  </select>
  <label for="{id}-onset">{TEXT.plOnset}</label>
  <input id="{id}-onset" autocomplete="off" bind:value={form.onset} />
  {#if form.status !== "" && form.status !== "active"}
    <label for="{id}-abated">{TEXT.plAbated}</label>
    <input id="{id}-abated" autocomplete="off" bind:value={form.abated} />
  {/if}
  <label for="{id}-severity">{TEXT.plSeverity}</label>
  <select id="{id}-severity" bind:value={form.severity}>
    <option value="">{TEXT.rhNotStated}</option>
    {#each SEVERITIES as s (s)}
      <option value={s}>{TEXT.plSeverityWords[s]}</option>
    {/each}
  </select>
  <label for="{id}-site">{TEXT.plBodySite}</label>
  <input
    id="{id}-site"
    maxlength="200"
    autocomplete="off"
    bind:value={form.bodySite}
  />
  <label for="{id}-cause">{TEXT.plCause}</label>
  <select id="{id}-cause" bind:value={form.dueTo}>
    <option value="">{TEXT.rhNotStated}</option>
    {#each possibleCauses as e (e.id)}
      <option value={e.id}>{problemText(e.record)}</option>
    {/each}
    {#if form.dueTo && !possibleCauses.some((e) => e.id === form.dueTo)}
      <!-- Recorded, and not on the list this reader is given: kept unless the reader chooses another. -->
      <option value={form.dueTo}>{TEXT.plCauseMissing}</option>
    {/if}
  </select>
{/snippet}

<section aria-labelledby="problems-h">
  <h2 id="problems-h">{TEXT.summaryElsewhereItems.problems}</h2>
  <p role="note">{TEXT.plIntro}</p>
  {#if loadProblem}
    <!-- Not a live region: it is there when the page opens, and a status is for what an action did (AD-3). -->
    <p>
      <strong>{loadProblem}</strong>
      {#if glass}{TEXT.glassWouldShow}{/if}
    </p>
  {:else if loaded}
    {const all = $derived(loaded)}
    {const hidden = $derived(withheldText(loaded))}
    {#if hidden}<p><strong>{hidden}</strong></p>{/if}
    {#if loaded.entries.length === 0}<p>{TEXT.anNone}</p>{/if}
    {#each GROUPS as g (g)}
      {const entries = $derived(
        all.entries.filter((e) => groupOf(e.record) === g),
      )}
      {#if entries.length > 0}
        <h3 id="problems-{g}">{groupName(g)}</h3>
        <ul aria-labelledby="problems-{g}">
          {#each entries as s (s.id)}
            <li>
              <strong>{problemText(s.record)}</strong> · {detailText(
                s.record,
                all,
              )}
              {#if s.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
              <WrittenUnseen of={s} />
              {#key s.version}
                <EntryHistory
                  {patientId}
                  kind="problems"
                  id={s.id}
                  shape={PROBLEM_RECORD}
                  line={(r) => `${problemText(r)} · ${detailText(r, all)}`}
                  {siteZone}
                />
              {/key}
              <EntryLabels
                {patientId}
                kind="problems"
                id={s.id}
                labels={s.labels ?? []}
                say={(m) => (message = m)}
                onchange={load}
                {siteZone}
              />
              {#if g !== "error"}
                <button
                  type="button"
                  onclick={() => {
                    settle();
                    message = null;
                    changing = s;
                    form = formOf(s.record);
                  }}
                >
                  {TEXT.plChange}
                </button>
                <button
                  type="button"
                  onclick={() => {
                    settle();
                    message = null;
                    marking = s.id;
                  }}
                >
                  {TEXT.rfError}
                </button>
                {#if changing?.id === s.id || marking === s.id}
                  <form
                    onsubmit={(e) => {
                      e.preventDefault();
                      void busy.run(() =>
                        marking === s.id ? markError(s) : save(),
                      );
                    }}
                  >
                    {#if changing}{@render fields(
                        "pl-change",
                        !!s.record.coding,
                      )}{/if}
                    <label for="pl-why">
                      {changing ? TEXT.plWhy : TEXT.rfErrorWhy}
                    </label>
                    <input
                      id="pl-why"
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
    {/each}
  {:else if unseen}
    <WriteUnseen />
  {/if}
  {#if loaded || unseen}
    {#if !changing && !marking}
      <h3>{TEXT.plRecord}</h3>
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void busy.run(save);
        }}
      >
        {@render fields("pl", false)}
        <button type="submit" disabled={busy.on}>{TEXT.plRecord}</button>
      </form>
    {/if}
  {/if}
  <Said bind:message />
</section>

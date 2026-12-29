<script lang="ts">
  // Assessments under versioned forms (WL-3, H-052): each with the questions it was made on, whether the form is approved,
  // and a newer version when there is one; recording one; and marking one entered in error. An answer is never changed.
  // Nothing is chosen beforehand. A 403 or a failed load says so, never "none".
  import { Busy } from "#lib/busy.svelte.js";
  import { siteWhenText } from "./access-log.js";
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { call } from "./api.js";
  import {
    answerWords,
    blank,
    buildAssessment,
    formKey,
    loadAssessments,
    newestForms,
    offered,
    type AssessmentLoad,
    type Filled,
    type StoredAssessment,
  } from "./assessments.js";
  import { ltr, TEXT } from "./i18n.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";

  let {
    patientId,
    siteZone = "UTC",
    refresh = null,
    entryZone = undefined,
  }: {
    patientId: string;
    siteZone?: string;
    refresh?: unknown;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
  } = $props();

  const busy = new Busy();
  let res = $state<AssessmentLoad | null>(null);
  let message = $state<WriteMessage | null>(null);
  const forms = $derived(newestForms(res?.data?.forms ?? []));
  let chosen = $state("");
  const form = $derived(forms.find((f) => formKey(f) === chosen));
  let filled = $state<Record<string, Filled>>({});
  // Done earlier and typed now (CA-9).
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  // One key per assessment, so that a lost answer and a second press do not record it twice (OF-1).
  let idempotencyKey = newIdempotencyKey();
  let marking = $state<{ id: string; version: number } | null>(null);
  let why = $state("");

  let ticket = 0;
  let visit = 0;
  async function load() {
    const mine = ++ticket;
    const forId = patientId;
    const loaded = await loadAssessments(forId);
    if (mine !== ticket || forId !== patientId) return;
    res = loaded;
    if (
      marking &&
      !loaded.data?.assessments.some(
        (a) =>
          !a.entered_in_error &&
          a.id === marking?.id &&
          a.version === marking?.version,
      )
    ) {
      marking = null;
      why = "";
    }
  }
  // Another patient: nothing typed for the one before may be sent for this one.
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    visit++;
    clear();
    marking = null;
    why = "";
    message = null;
    return () => {
      visit++;
      ticket++;
    };
  });
  $effect(() => {
    void patientId;
    void refresh;
    res = null;
    marking = null;
    why = "";
    void load();
  });

  function clear() {
    chosen = "";
    filled = {};
    late = false;
    lateWhen = lateInstant = "";
    lateSource = "downtime";
    idempotencyKey = newIdempotencyKey();
  }
  function choose(key: string) {
    const next = forms.find((f) => formKey(f) === key);
    clear();
    message = null;
    if (next) {
      filled = blank(next);
      chosen = key;
    }
  }

  async function record(event: SubmitEvent) {
    event.preventDefault();
    if (!form) return;
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : undefined;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const built = buildAssessment(form, filled, lateEntry?.entry);
    if (built.problem !== undefined) {
      message = built.problem;
      return;
    }
    await busy.run(async () => {
      message = null;
      const at = visit;
      const forId = patientId;
      const r = await call(
        "POST",
        `/api/patients/${forId}/assessments`,
        built.body,
        undefined,
        { idempotencyKey },
      );
      if (at !== visit) return;
      await handle(r, (m) => (message = m), {
        ok: {
          say: TEXT.assessSaved,
          then: async () => {
            clear();
            await load();
          },
        },
      });
    });
  }

  async function mark(event: SubmitEvent, a: StoredAssessment) {
    event.preventDefault();
    if (!why.trim()) {
      message = TEXT.rfWhyNeeded;
      return;
    }
    await busy.run(async () => {
      message = null;
      const at = visit;
      const forId = patientId;
      const r = await call(
        "POST",
        `/api/patients/${forId}/assessments/${a.id}/entered-in-error`,
        { expected_version: a.version, reason: why.trim() },
      );
      if (at !== visit) return;
      const then = async () => {
        marking = null;
        why = "";
        await load();
      };
      await handle(r, (m) => (message = m), {
        ok: { say: TEXT.assessMarked, then },
        conflict: { say: TEXT.rfChanged, then },
      });
    });
  }
</script>

<!-- The form's own words are the standard it was published as, so they are shown as written and not translated. They are
     isolated inline: turning the whole line round would put a question and its answer at opposite sides of an Arabic page. -->
{#snippet answers(a: StoredAssessment)}
  <dl>
    {#each a.answers as one (one.question)}
      <dt><bdi lang="en">{one.text}</bdi></dt>
      <dd data-testid="assessment-answer">
        <bdi lang={typeof one.value === "string" ? "en" : undefined}>
          {answerWords(one)}
        </bdi>
      </dd>
    {/each}
  </dl>
{/snippet}

<section aria-labelledby="assess-h">
  <h2 id="assess-h">{TEXT.assessTitle}</h2>
  <p role="note">{TEXT.assessNote}</p>
  {#if res === null}
    <p>{TEXT.loading}</p>
  {:else if res.status === 403}
    <p>{TEXT.assessNotShown}</p>
  {:else if !res.data}
    <p>{TEXT.assessCouldNot}</p>
  {:else}
    {#if res.data.assessments.length === 0}
      <p>{TEXT.assessNone}</p>
    {:else}
      <ul>
        {#each res.data.assessments as a (a.id)}
          <li>
            {#if a.entered_in_error}
              <strong>
                {TEXT.assessMistake
                  .replace("{author}", () => a.entered_in_error?.author ?? "")
                  .replace("{when}", () =>
                    siteWhenText(
                      a.entered_in_error?.recorded_at ?? "",
                      siteZone,
                    ),
                  )}
              </strong>
              <p>{TEXT.assessMistakeWhy} {a.entered_in_error.reason}</p>
            {/if}
            <strong><bdi lang="en">{a.form.title}</bdi></strong>
            · {TEXT.assessVersion.replace("{v}", ltr(String(a.form.version)))}
            · {TEXT.assessBy
              .replace("{author}", () => a.author)
              .replace("{when}", () => siteWhenText(a.recorded_at, siteZone))}
            {#if a.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
            <WrittenUnseen of={a} />
            {#if a.late_entry}
              <p data-testid="late-entry">{lateEntryText(a.late_entry)}</p>
            {/if}
            {#if a.entered_in_error}
              <details>
                <summary>{TEXT.assessShow}</summary>
                {@render answers(a)}
              </details>
            {:else}
              {#if !a.form.approved}
                <p><strong>{TEXT.assessDraft}</strong></p>
              {:else}
                <p>
                  {TEXT.assessApproved
                    .replace("{who}", () => a.form.approved_by ?? "")
                    .replace("{when}", ltr(a.form.approved_on ?? ""))}
                </p>
              {/if}
              {#if a.form.latest_version > a.form.version}
                <p>
                  {TEXT.assessNewer.replace(
                    "{v}",
                    ltr(String(a.form.latest_version)),
                  )}
                </p>
              {/if}
              {@render answers(a)}
              {#if marking?.id === a.id && marking.version === a.version}
                <form onsubmit={(e) => mark(e, a)} novalidate>
                  <p>{TEXT.assessMarkNote}</p>
                  <label for="assess-why-{a.id}">{TEXT.rfErrorWhy}</label>
                  <input
                    id="assess-why-{a.id}"
                    bind:value={why}
                    maxlength="500"
                    autocomplete="off"
                  />
                  <button type="submit" disabled={busy.on}>
                    {TEXT.assessMark}
                  </button>
                  <button type="button" onclick={() => (marking = null)}>
                    {TEXT.rfCancel}
                  </button>
                </form>
              {:else}
                <button
                  type="button"
                  disabled={busy.on}
                  onclick={() => {
                    marking = { id: a.id, version: a.version };
                    why = "";
                    message = null;
                  }}
                >
                  {TEXT.rfError}
                </button>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if forms.length > 0}
      <h3>{TEXT.assessRecord}</h3>
      <form onsubmit={record} novalidate>
        <label for="assess-form">{TEXT.assessForm}</label>
        <select
          id="assess-form"
          value={chosen}
          onchange={(e) => choose(e.currentTarget.value)}
        >
          <option value="">{TEXT.anChoose}</option>
          {#each forms as f (formKey(f))}
            <option value={formKey(f)} lang="en">{f.title}</option>
          {/each}
        </select>
        {#if form}
          {#if !form.approved_by}
            <p><strong>{TEXT.assessDraft}</strong></p>
          {/if}
          {#each form.question as q (q.id)}
            {const at = $derived(filled[q.id])}
            {#if at}
              <fieldset>
                <legend><bdi lang="en">{q.text}</bdi></legend>
                {#each offered(q) as o (o.value)}
                  <label>
                    <input
                      type="radio"
                      name="assess-{q.id}"
                      checked={at.pick?.kind === "value" &&
                        at.pick.value === o.value}
                      onchange={() =>
                        (at.pick = { kind: "value", value: o.value })}
                    />
                    <span lang={o.ofForm ? "en" : undefined}>{o.words}</span>
                  </label>
                {/each}
                <label>
                  <input
                    type="radio"
                    name="assess-{q.id}"
                    checked={at.pick?.kind === "none"}
                    onchange={() => (at.pick = { kind: "none" })}
                  />
                  {TEXT.assessNoAnswer}
                </label>
                {#if at.pick?.kind === "none"}
                  <label for="assess-absent-{q.id}">{TEXT.assessWhyNot}</label>
                  <input
                    id="assess-absent-{q.id}"
                    bind:value={at.why}
                    maxlength="200"
                    autocomplete="off"
                  />
                {/if}
              </fieldset>
            {/if}
          {/each}
          <label>
            <input type="checkbox" bind:checked={late} />
            {TEXT.allergyLate}
          </label>
          {#if late}
            <SiteTimeInput
              id="assess-late-when"
              label={TEXT.allergyLateWhen}
              zone={entryZone}
              past
              bind:value={lateWhen}
              bind:instant={lateInstant}
            />
            <label for="assess-late-source">{TEXT.allergyLateSource}</label>
            <select id="assess-late-source" bind:value={lateSource}>
              {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
                <option value={k}>{v}</option>
              {/each}
            </select>
          {/if}
          <button type="submit" disabled={busy.on}>{TEXT.assessSave}</button>
        {/if}
      </form>
    {/if}
  {/if}
  <Said bind:message />
</section>

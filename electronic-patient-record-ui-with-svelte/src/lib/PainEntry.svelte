<script lang="ts">
  // Recording a pain score (PN-4): one choice among the numbers and the reasons for none, nothing chosen beforehand, and
  // the choice read back before it is sent (H-098). The number is the patient's own, so a patient who cannot say one is a
  // choice and not a guess (H-097).
  import { tick } from "svelte";
  import { siteWhenText } from "./access-log.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { call } from "./api.js";
  import { Busy } from "./busy.svelte.js";
  import { TEXT } from "./i18n.js";
  import { newIdempotencyKey, SentNow } from "./idempotency.js";
  import {
    followsText,
    NO_SCORE,
    PAIN_NUMERIC,
    painRecord,
    pickWords,
    SCORES,
    scoreText,
    type PainPick,
  } from "./pain.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import {
    typedInstant,
    type Reassessment,
    type StoredObservation,
  } from "./vitals.js";
  import Said from "./Said.svelte";

  let {
    patientId,
    siteZone = "UTC",
    entryZone = undefined,
    standing,
    onsaved,
  }: {
    patientId: string;
    siteZone?: string;
    /** The zone a typed time is read in; with none, "Now" has to be chosen (CQ-48). */
    entryZone?: string;
    /** The patient's readings that stand, newest first: a score may follow one of the scores among them (PN-8). */
    standing: StoredObservation[];
    onsaved: () => Promise<void>;
  } = $props();

  const busy = new Busy();
  const sentNow = new SentNow();
  let pick = $state<PainPick | null>(null);
  let when = $state("");
  let instant = $state("");
  let now = $state<boolean>(false);
  let why = $state("");
  // A score taken after an intervention (PN-8, H-100): which score was before it is asked and never guessed.
  const earlier = $derived(standing.filter((o) => o.code === PAIN_NUMERIC));
  let after = $state(false);
  let before = $state("");
  let done = $state("");
  let doneInstant = $state("");
  let message = $state<WriteMessage | null>(null);
  // What is read back: null while the form is open. `at` is null for "Now".
  let checking = $state<{
    pick: PainPick;
    at: string | null;
    follows: Reassessment | null;
  } | null>(null);
  let readBack = $state<HTMLElement>();
  let idempotencyKey = newIdempotencyKey();
  let visit = 0;

  function clear() {
    pick = null;
    when = instant = why = before = done = doneInstant = "";
    after = false;
    now = !!entryZone;
    checking = null;
    sentNow.drop("at");
    idempotencyKey = newIdempotencyKey();
  }
  // Another patient: nothing chosen for the one before may be sent for this one (H-016).
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    visit++;
    clear();
    message = null;
    return () => {
      visit++;
    };
  });

  async function check(event: SubmitEvent) {
    event.preventDefault();
    if (pick === null) {
      message = TEXT.painPick;
      return;
    }
    const at = now ? null : typedInstant(when, entryZone, instant);
    if (at && "problem" in at) {
      message = at.problem;
      return;
    }
    let follows: Reassessment | null = null;
    if (after) {
      // A score that is no longer on the list (entered in error since) is asked for again.
      if (!earlier.some((o) => o.id === before)) {
        message = TEXT.painPickBefore;
        return;
      }
      const was = typedInstant(done, entryZone, doneInstant);
      if ("problem" in was) {
        message = `${TEXT.painDone}: ${was.problem}`;
        return;
      }
      follows = { observation_id: before, intervention_at: was.at };
    }
    if (!now) sentNow.drop("at");
    message = null;
    checking = { pick, at: at?.at ?? null, follows };
    // To the words and not to the button: a second press of Enter must not send what was not read.
    await tick();
    readBack?.focus();
  }

  async function record() {
    const sent = checking;
    if (!sent) return;
    await busy.run(async () => {
      message = null;
      const at = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/observations`,
        {
          observation: painRecord(
            sent.pick,
            sent.at ?? sentNow.at("at"),
            sent.follows,
          ),
          reason: why.trim() || undefined,
        },
        undefined,
        { idempotencyKey },
      );
      if (at !== visit || forId !== patientId) return;
      sentNow.answered(res.status, res.body);
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.painSaved,
          then: async () => {
            clear();
            await onsaved();
          },
        },
      });
    });
  }
</script>

<section aria-labelledby="pain-h">
  <h2 id="pain-h">{TEXT.painTitle}</h2>
  {#if checking}
    <div
      bind:this={readBack}
      tabindex="-1"
      role="group"
      aria-labelledby="pain-c"
    >
      <p id="pain-c">
        {TEXT.painConfirm}
        <strong>{TEXT.painNumeric}: {pickWords(checking.pick)}</strong>
        · {checking.at ? siteWhenText(checking.at, siteZone) : TEXT.timeNow}
        {#if checking.follows}
          · {followsText(
            checking.follows,
            standing,
            siteZone,
            checking.at ?? undefined,
          )}
        {/if}
      </p>
    </div>
    <button type="button" disabled={busy.on} onclick={record}>
      {TEXT.painRecord}
    </button>
    <button
      type="button"
      disabled={busy.on}
      onclick={() => ((checking = null), (message = null))}
    >
      {TEXT.painChange}
    </button>
  {:else}
    <form onsubmit={check} novalidate>
      <p>{TEXT.painNote}</p>
      <fieldset>
        <legend>{TEXT.painAsk}</legend>
        {#each [...SCORES, ...NO_SCORE] as p (p)}
          <label>
            <input type="radio" name="pain" value={p} bind:group={pick} />
            {pickWords(p)}
          </label>
        {/each}
      </fieldset>
      <SiteTimeInput
        id="pain-when"
        label={TEXT.allergyLateWhen}
        zone={entryZone}
        bind:value={when}
        bind:instant
        bind:now
      />
      {#if earlier.length}
        <label>
          <input type="checkbox" bind:checked={after} />
          {TEXT.painAfter}
        </label>
        {#if after}
          <label for="pain-before">{TEXT.painBefore}</label>
          <select id="pain-before" bind:value={before} required>
            <option value=""></option>
            {#each earlier as o (o.id)}
              <option value={o.id}>{scoreText(o, siteZone)}</option>
            {/each}
          </select>
          <SiteTimeInput
            id="pain-done"
            label={TEXT.painDone}
            zone={entryZone}
            bind:value={done}
            bind:instant={doneInstant}
            past
          />
        {/if}
      {/if}
      <label for="pain-why">{TEXT.vitalWhy}</label>
      <input
        id="pain-why"
        bind:value={why}
        maxlength="500"
        autocomplete="off"
      />
      <button type="submit">{TEXT.painCheck}</button>
    </form>
  {/if}
  <Said bind:message />
</section>

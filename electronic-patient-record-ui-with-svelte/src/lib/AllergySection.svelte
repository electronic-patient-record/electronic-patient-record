<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  // The allergy list and the forms to record, end or retract one, and to state "no known
  // allergies" (RC-5, in part). Shown only to a role that may read allergies. Nothing is deleted:
  // ending an allergy or marking it entered in error is a new version, and entered in error is final.
  import { call } from "./api.js";
  import { created, handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import type {
    AllergyData,
    AllergyRecord,
    Category,
    Criticality,
    LateSource,
    StoredAllergy,
  } from "./allergies.js";
  import { lateEntryFromForm, lateEntryText } from "./allergies.js";
  import { ltr, TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import { noticeText } from "./vitals.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    data,
    onchange,
    entryZone = undefined,
  }: {
    patientId: string;
    // Null when the patient's refusal closes the list to someone who may still record.
    data: AllergyData | null;
    // Called after any change, so the page reloads the list and the banner.
    onchange: () => void | Promise<void>;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
  } = $props();

  let substance = $state("");
  let category = $state<Category | "">("");
  let criticality = $state<Criticality | "">("");
  let reaction = $state("");
  let onset = $state("");
  let why = $state("");
  // CA-9: an allergy written down after it was found (from paper after a downtime, say) says when it was found.
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  let message = $state<WriteMessage | null>(null);
  // One key per allergy; a new one after each success (OF-1).
  let idempotencyKey = newIdempotencyKey();

  const label = (a: StoredAllergy) =>
    [
      a.allergy.substance,
      a.allergy.criticality
        ? `(${TEXT.allergyCriticalities[a.allergy.criticality]})`
        : "",
    ]
      .filter(Boolean)
      .join(" ");

  async function done(res: { status: number; body: unknown }) {
    await handle(res, (m) => (message = m), {
      ok: { say: TEXT.allergySaved, then: onchange },
      conflict: { say: TEXT.allergyChanged, then: onchange },
    });
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => addNow());
  }

  async function addNow() {
    message = null;
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : null;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const allergy: AllergyRecord = {
      substance: substance.trim(),
      status: "active",
      ...(category ? { category } : {}),
      ...(criticality ? { criticality } : {}),
      ...(reaction.trim() ? { reaction: reaction.trim() } : {}),
      ...(onset.trim() ? { onset: onset.trim() } : {}),
      ...(lateEntry ? { late_entry: lateEntry.entry } : {}),
    };
    const res = await call(
      "POST",
      `/api/patients/${patientId}/allergies`,
      { allergy, reason: why.trim() || undefined },
      undefined,
      { idempotencyKey },
    );
    if (created(res.status, res.body)) {
      substance = category = criticality = reaction = onset = why = "";
      late = false;
      lateWhen = lateInstant = "";
      lateSource = "downtime";
      idempotencyKey = newIdempotencyKey();
    }
    await done(res);
  }

  async function change(
    a: StoredAllergy,
    status: "inactive" | "entered-in-error",
  ) {
    await busy.run(() => changeNow(a, status));
  }

  async function changeNow(
    a: StoredAllergy,
    status: "inactive" | "entered-in-error",
  ) {
    message = null;
    // Do not reuse the unrelated "Add allergy" `why` field on an existing allergy's status change.
    await done(
      await call("PUT", `/api/patients/${patientId}/allergies/${a.id}`, {
        allergy: { ...a.allergy, status },
        expected_version: a.version,
      }),
    );
  }

  async function statement(noneKnown: boolean) {
    await busy.run(() => statementNow(noneKnown));
  }

  async function statementNow(noneKnown: boolean) {
    message = null;
    // No reason: the "why" box belongs to the form that adds an allergy (AD-61).
    await done(
      await call("PUT", `/api/patients/${patientId}/allergy-statement`, {
        none_known: noneKnown,
        expected_version: data?.statement?.version ?? 0,
      }),
    );
  }
</script>

<section aria-labelledby="allergies-h">
  <h2 id="allergies-h">{TEXT.allergiesTitle}</h2>
  {#if !data}
    <WriteUnseen />
  {:else if data.allergies.length === 0}
    <p>{TEXT.allergyNone}</p>
  {:else}
    <ul>
      {#each data.allergies as a (a.id)}
        <li>
          <strong>{label(a)}</strong>
          · {TEXT.allergyStatusLabels[a.allergy.status]}
          {#if a.allergy.reaction}· {a.allergy.reaction}{/if}
          {#if a.allergy.onset}· {ltr(a.allergy.onset)}{/if}
          {#if a.allergy.late_entry}
            <span data-testid="late-entry">
              · {lateEntryText(a.allergy.late_entry)}
            </span>
          {/if}
          <WrittenUnseen of={a} />
          {#each data.amendment_notices?.[a.id] ?? [] as n, i (i)}
            <p role="note">{noticeText(n)}</p>
          {/each}
          {#if a.allergy.status === "active"}
            <button
              disabled={busy.on}
              type="button"
              onclick={() => void change(a, "inactive")}
            >
              {TEXT.allergyEnd}
            </button>
          {/if}
          {#if a.allergy.status !== "entered-in-error"}
            <button
              disabled={busy.on}
              type="button"
              onclick={() => void change(a, "entered-in-error")}
            >
              {TEXT.allergyMistake}
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <form onsubmit={add}>
    <label for="al-substance">{TEXT.allergySubstance}</label>
    <input
      id="al-substance"
      bind:value={substance}
      required
      maxlength="200"
      autocomplete="off"
    />
    <label for="al-category">{TEXT.allergyCategory}</label>
    <select id="al-category" bind:value={category}>
      <option value=""></option>
      {#each Object.entries(TEXT.allergyCategories) as [k, v] (k)}
        <option value={k}>{v}</option>
      {/each}
    </select>
    <label for="al-crit">{TEXT.allergyCriticality}</label>
    <select id="al-crit" bind:value={criticality}>
      <option value=""></option>
      {#each Object.entries(TEXT.allergyCriticalities) as [k, v] (k)}
        <option value={k}>{v}</option>
      {/each}
    </select>
    <label for="al-reaction">{TEXT.allergyReaction}</label>
    <input
      id="al-reaction"
      bind:value={reaction}
      maxlength="500"
      autocomplete="off"
    />
    <label for="al-onset">{TEXT.allergyOnset}</label>
    <input id="al-onset" bind:value={onset} autocomplete="off" />
    <label>
      <input type="checkbox" bind:checked={late} />
      {TEXT.allergyLate}
    </label>
    {#if late}
      <SiteTimeInput
        id="al-late-when"
        label={TEXT.allergyLateWhen}
        zone={entryZone}
        past
        bind:value={lateWhen}
        bind:instant={lateInstant}
      />
      <label for="al-late-source">{TEXT.allergyLateSource}</label>
      <select id="al-late-source" bind:value={lateSource}>
        {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
          <option value={k}>{v}</option>
        {/each}
      </select>
    {/if}
    <label for="al-why">{TEXT.allergyWhy}</label>
    <input id="al-why" bind:value={why} autocomplete="off" />
    <button disabled={busy.on} type="submit">{TEXT.allergyAdd}</button>
  </form>

  <!-- Nobody says "none known" of a list they cannot see. -->
  {#if data}
    {#if data.statement?.no_known_allergies}
      <WrittenUnseen of={data.statement} />
    {/if}
    <p>
      {#if data.statement?.no_known_allergies}
        <button
          disabled={busy.on}
          type="button"
          onclick={() => void statement(false)}
        >
          {TEXT.allergyWithdrawNone}
        </button>
      {:else}
        <button
          disabled={busy.on}
          type="button"
          onclick={() => void statement(true)}
        >
          {TEXT.allergyNoneKnown}
        </button>
      {/if}
    </p>
  {/if}
  <Said bind:message />
</section>

<script lang="ts">
  import { untrack } from "svelte";
  // What a person needs in order to use care (PA-6, H-048): record one, check it with them, end it. The
  // service decides who may and refuses what it must; this says so in words. An ended need stays in the
  // history. Who acts is the token.
  import { Busy } from "#lib/busy.svelte.js";
  import { call } from "./api.js";
  import { closedBecause, handle, type WriteMessage } from "./answers.js";
  import {
    CATALOGUE,
    CATEGORIES,
    active,
    adjustmentDetail,
    adjustmentName,
    changeBody,
    emptyAdjustment,
    recordBody,
    type AdjustmentLoad,
    type StoredAdjustment,
  } from "./adjustments.js";
  import { lateEntryText } from "./allergies.js";
  import { TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    siteZone = "UTC",
    entryZone = undefined,
    load,
    onchange,
    purpose,
    own = false,
    readOnly = false,
  }: {
    patientId: string;
    siteZone?: string;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
    // What the page's adjustment call returned; the banner reads the same answer.
    load: AdjustmentLoad | null;
    onchange: () => void | Promise<void>;
    // The purpose of use, for a page that fixes it, such as "my record".
    purpose?: string;
    // The reader is the patient, so the words are to them.
    own?: boolean;
    // The reader may look and not change (a proxy).
    readOnly?: boolean;
  } = $props();

  const rows = $derived(load?.adjustments ?? []);
  const standing = $derived(active(rows));
  const ended = $derived(rows.filter((a) => a.adjustment.status === "ended"));

  let message = $state<WriteMessage | null>(null);
  let form = $state(emptyAdjustment());
  let recording = $state(false);
  // The one change being filled in, on one adjustment (bound to id + version, AD-24).
  let open = $state<{
    id: string;
    version: number;
    action: "review" | "end";
  } | null>(null);
  let reason = $state("");
  let reviewBy = $state("");
  let visit = 0;

  // The page may hand the same patient again in a new object (a background look): only another patient counts (CQ-67).
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    visit++;
    open = null;
    reason = "";
    reviewBy = "";
    recording = false;
    form = emptyAdjustment();
    message = null;
  });

  $effect(() => {
    if (
      open &&
      !standing.some((a) => a.id === open!.id && a.version === open!.version)
    ) {
      open = null;
      reason = "";
      reviewBy = "";
      // A list that could not be read says so itself: that is not somebody else's change (RV-62).
      if (load?.status === 200)
        message = closedBecause(
          untrack(() => message),
          TEXT.rfChanged,
        );
    }
  });

  $effect(() => () => {
    visit++;
  });

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      const built = recordBody(form, entryZone);
      if (!built.ok) {
        message = built.problem;
        return;
      }
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/adjustments`,
        built.body,
        purpose,
      );
      if (atVisit !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.adjustmentSaved,
          then: async () => {
            recording = false;
            form = emptyAdjustment();
            await onchange();
          },
        },
        conflict: { say: TEXT.adjustmentConflict },
      });
    });
  }

  async function change(event: SubmitEvent, a: StoredAdjustment) {
    event.preventDefault();
    if (!open) return;
    const action = open.action;
    await busy.run(async () => {
      message = null;
      const built = changeBody(action, a.version, reviewBy, reason);
      if (!built.ok) {
        message = built.problem;
        return;
      }
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "PUT",
        `/api/patients/${forId}/adjustments/${a.id}`,
        built.body,
        purpose,
      );
      if (atVisit !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.adjustmentSaved,
          then: async () => {
            open = null;
            reason = "";
            reviewBy = "";
            await onchange();
          },
        },
        conflict: {
          say: TEXT.adjustmentConflict,
          then: async () => {
            open = null;
            await onchange();
          },
        },
      });
    });
  }

  function start(id: string, version: number, action: "review" | "end") {
    open = { id, version, action };
    reason = "";
    reviewBy = "";
    message = null;
  }
</script>

<section aria-labelledby="adjustments-h">
  <h2 id="adjustments-h">{TEXT.adjustmentTitle}</h2>
  <p>{own ? TEXT.adjustmentHelpOwn : TEXT.adjustmentHelp}</p>
  {#if load === null}
    <p>{TEXT.loading}</p>
  {:else if load.may_write && !readOnly}
    <WriteUnseen />
  {:else if load.status === 403}
    <p>{TEXT.bannerNeedsNotShown}</p>
  {:else if load.status !== 200}
    <p>{TEXT.bannerNeedsFailed}</p>
  {:else if standing.length === 0}
    <p>{TEXT.bannerNeedsNone}</p>
  {:else}
    <ul>
      {#each standing as a (a.id)}
        <li>
          <strong>{adjustmentName(a)}</strong>
          <p>{adjustmentDetail(a, siteZone)}</p>
          <WrittenUnseen of={a} />
          {#if a.adjustment.late_entry}
            <p data-testid="late-entry">
              {lateEntryText(a.adjustment.late_entry)}
            </p>
          {/if}
          <p>{TEXT.adjustmentReasonOf} {a.adjustment.reason}</p>
          {#if readOnly}
            <!-- A proxy reads; a change is the patient's or a member of staff's. -->
          {:else if open?.id === a.id && open.version === a.version}
            <form onsubmit={(e) => change(e, a)}>
              {#if open.action === "review"}
                <label for="adjustment-next-{a.id}">
                  {TEXT.adjustmentNextReview}
                </label>
                <input
                  id="adjustment-next-{a.id}"
                  type="date"
                  bind:value={reviewBy}
                />
              {/if}
              <label for="adjustment-why-{a.id}">{TEXT.adjustmentReason}</label>
              <input
                id="adjustment-why-{a.id}"
                bind:value={reason}
                autocomplete="off"
              />
              <button type="submit" disabled={busy.on}>
                {open.action === "review"
                  ? TEXT.adjustmentConfirmReview
                  : TEXT.adjustmentConfirmEnd}
              </button>
              <button type="button" onclick={() => (open = null)}>
                {TEXT.adjustmentCancel}
              </button>
            </form>
          {:else}
            <button
              type="button"
              onclick={() => start(a.id, a.version, "review")}
            >
              {TEXT.adjustmentReview}
            </button>
            <button type="button" onclick={() => start(a.id, a.version, "end")}>
              {TEXT.adjustmentEnd}
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if ended.length}
    <details>
      <summary>
        {TEXT.adjustmentEndedTitle.replace("{n}", String(ended.length))}
      </summary>
      <ul>
        {#each ended as a (a.id)}
          <li>
            <s>{adjustmentName(a)}</s>
            · {adjustmentDetail(a, siteZone)}
            · {TEXT.adjustmentReasonOf}
            {a.adjustment.reason}
          </li>
        {/each}
      </ul>
    </details>
  {/if}

  {#if (load?.status === 200 || load?.may_write) && !readOnly}
    {#if recording}
      <form onsubmit={record}>
        <label for="adjustment-code">{TEXT.adjustmentNeed}</label>
        <select id="adjustment-code" bind:value={form.code}>
          <option value=""></option>
          {#each CATEGORIES as category (category)}
            <optgroup label={TEXT.adjustmentCategories[category]}>
              {#each CATALOGUE[category] as code (code)}
                <option value={code}>{TEXT.adjustmentCodes[code]}</option>
              {/each}
            </optgroup>
          {/each}
        </select>
        <label for="adjustment-note">{TEXT.adjustmentNote}</label>
        <input
          id="adjustment-note"
          bind:value={form.note}
          maxlength="200"
          autocomplete="off"
        />
        <label for="adjustment-review">{TEXT.adjustmentReviewDate}</label>
        <input id="adjustment-review" type="date" bind:value={form.reviewBy} />
        {#if !own}
          <!-- A patient's own entry is never back-entered from staff paper. -->
          <label>
            <input type="checkbox" bind:checked={form.late} />
            {TEXT.allergyLate}
          </label>
          {#if form.late}
            <SiteTimeInput
              id="adjustment-late-when"
              label={TEXT.allergyLateWhen}
              zone={entryZone}
              past
              bind:value={form.lateWhen}
              bind:instant={form.lateInstant}
            />
            <label for="adjustment-late-source">{TEXT.allergyLateSource}</label>
            <select id="adjustment-late-source" bind:value={form.lateSource}>
              {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
                <option value={k}>{v}</option>
              {/each}
            </select>
          {/if}
        {/if}
        <label for="adjustment-reason">{TEXT.adjustmentReason}</label>
        <input
          id="adjustment-reason"
          bind:value={form.reason}
          autocomplete="off"
        />
        <button type="submit" disabled={busy.on}>
          {TEXT.adjustmentSave}
        </button>
        <button type="button" onclick={() => (recording = false)}>
          {TEXT.adjustmentCancel}
        </button>
      </form>
    {:else}
      <button type="button" onclick={() => (recording = true)}>
        {TEXT.adjustmentAdd}
      </button>
    {/if}
  {/if}
  <Said bind:message />
</section>

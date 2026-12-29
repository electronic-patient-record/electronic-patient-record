<script lang="ts">
  // Watch lists (WL-6) on a patient's page: who has this patient on their list, since when, why, and
  // until when; adding them to one's own list with a reason; ending an entry with a reason. Only the
  // owner may end an entry, which the service decides: anyone else is told so, not hidden the button.
  // A 403 or a failed load says so, never "none". Text from the record is shown as text.
  import { Busy } from "#lib/busy.svelte.js";
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { siteWhenText } from "./access-log.js";
  import {
    buildWatchEntry,
    loadWatchList,
    type WatchEntry,
    type WatchLoad,
  } from "./watch-list.js";
  import { ltr, TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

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
  let res = $state<WatchLoad | null>(null);
  let reason = $state("");
  let until = $state("");
  // Decided earlier and added now (CA-9).
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  let ending = $state<{ id: string; version: number } | null>(null);
  let endReason = $state("");
  let message = $state<WriteMessage | null>(null);

  let ticket = 0;
  let visit = 0;
  let forPatient: string | null = null;

  function clear() {
    reason = until = lateWhen = lateInstant = "";
    late = false;
    lateSource = "downtime";
    ending = null;
    endReason = "";
    message = null;
  }

  async function load() {
    const mine = ++ticket;
    const forId = patientId;
    const loaded = await loadWatchList(forId);
    if (mine === ticket && forId === patientId) {
      res = loaded;
      if (
        ending &&
        !(
          loaded.status === 200 &&
          loaded.entries?.some(
            (e) =>
              e.id === ending!.id &&
              e.version === ending!.version &&
              (e.state === "active" || e.state === "lapsed"),
          )
        )
      ) {
        ending = null;
        endReason = "";
      }
    }
  }
  $effect(() => {
    const id = patientId;
    void refresh;
    if (forPatient !== id) {
      visit++;
      forPatient = id;
      clear();
    }
    res = null;
    ending = null;
    endReason = "";
    void load();
  });
  $effect(() => () => {
    visit++;
    ticket++;
  });

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : undefined;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const built = buildWatchEntry(reason, until, lateEntry?.entry);
    if (built.problem) {
      message = TEXT.watchNeedReason;
      return;
    }
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      const r = await call(
        "POST",
        `/api/patients/${forId}/watch-list`,
        built.body,
      );
      if (atVisit !== visit) return;
      await handle(r, (m) => (message = m), {
        ok: {
          say: TEXT.watchAdded,
          then: async () => {
            reason = until = lateWhen = lateInstant = "";
            late = false;
            lateSource = "downtime";
            await load();
          },
        },
        conflict: { say: TEXT.watchAlready },
      });
    });
  }

  async function end(e: WatchEntry, event: SubmitEvent) {
    event.preventDefault();
    if (!endReason.trim()) {
      message = TEXT.watchNeedReason;
      return;
    }
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      const r = await call("PUT", `/api/patients/${forId}/watch-list/${e.id}`, {
        expected_version: e.version,
        end_reason: endReason.trim(),
      });
      if (atVisit !== visit) return;
      if (r.status === 404) {
        message = TEXT.watchNotOwner;
        return;
      }
      await handle(r, (m) => (message = m), {
        ok: {
          say: TEXT.watchEnded,
          then: async () => {
            ending = null;
            endReason = "";
            await load();
          },
        },
        conflict: {
          say: TEXT.referralChanged,
          then: async () => {
            ending = null;
            endReason = "";
            await load();
          },
        },
      });
    });
  }
</script>

<section aria-labelledby="watch-h">
  <h2 id="watch-h">{TEXT.watchTitle}</h2>
  <p role="note">{TEXT.watchNote}</p>
  {#if res === null}
    <p>{TEXT.loading}</p>
  {:else if res.may_write}
    <WriteUnseen />
  {:else if res.status === 403}
    <p>{TEXT.watchNotShown}</p>
  {:else if res.status !== 200 || !res.entries}
    <p>{TEXT.watchCouldNot}</p>
  {:else}
    {#if res.entries.length === 0}
      <p>{TEXT.watchNone}</p>
    {:else}
      <ul>
        {#each res.entries as e (e.id)}
          <li>
            <strong>{TEXT.watchStates[e.state]}</strong>
            · {TEXT.watchEntry
              .replace("{since}", siteWhenText(e.since, siteZone))
              .replace("{owner}", e.owner)}
            {#if e.until}· {TEXT.watchUntil.replace(
                "{until}",
                ltr(e.until),
              )}{/if}
            <p>{TEXT.watchReason}: {e.reason}</p>
            <WrittenUnseen of={e} />
            {#if e.late_entry}
              <p data-testid="late-entry">{lateEntryText(e.late_entry)}</p>
            {/if}
            {#if e.end_reason}
              <p>{TEXT.watchEndReason}: {e.end_reason}</p>
            {/if}
            {#if e.state === "active" || e.state === "lapsed"}
              {#if ending?.id === e.id && ending.version === e.version}
                <form onsubmit={(ev) => end(e, ev)} novalidate>
                  <label for="watch-end-{e.id}">{TEXT.watchEndLabel}</label>
                  <input
                    id="watch-end-{e.id}"
                    bind:value={endReason}
                    maxlength="500"
                    autocomplete="off"
                  />
                  <button disabled={busy.on} type="submit">
                    {TEXT.watchEndSend}
                  </button>
                </form>
              {:else}
                <button
                  type="button"
                  disabled={busy.on}
                  onclick={() => {
                    ending = { id: e.id, version: e.version };
                    endReason = "";
                    message = null;
                  }}
                >
                  {TEXT.watchEnd}
                </button>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if res && (res.status === 200 || res.may_write)}
    <form onsubmit={add} novalidate>
      <h3>{TEXT.watchAddTitle}</h3>
      <label for="watch-reason">{TEXT.watchAddReason}</label>
      <input
        id="watch-reason"
        bind:value={reason}
        maxlength="500"
        autocomplete="off"
      />
      <label for="watch-until">{TEXT.watchAddUntil}</label>
      <input id="watch-until" type="date" bind:value={until} />
      <label>
        <input type="checkbox" bind:checked={late} />
        {TEXT.allergyLate}
      </label>
      {#if late}
        <SiteTimeInput
          id="watch-late-when"
          label={TEXT.allergyLateWhen}
          zone={entryZone}
          past
          bind:value={lateWhen}
          bind:instant={lateInstant}
        />
        <label for="watch-late-source">{TEXT.allergyLateSource}</label>
        <select id="watch-late-source" bind:value={lateSource}>
          {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
            <option value={k}>{v}</option>
          {/each}
        </select>
      {/if}
      <button disabled={busy.on} type="submit">{TEXT.watchAdd}</button>
    </form>
  {/if}
  <Said bind:message />
</section>

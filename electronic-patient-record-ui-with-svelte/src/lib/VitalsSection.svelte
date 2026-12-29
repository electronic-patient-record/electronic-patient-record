<script lang="ts">
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  // The vital signs list and the form to record one (RC-6, first UI slice). Nothing here says a value
  // is normal unless the API computed it from a range the sender gave; a missing value says why; an
  // empty box is never sent as 0. Marking an entry entered in error and correcting a value are here: a correction is a new version with a required reason, and the old version is kept.
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey, SentNow } from "./idempotency.js";
  import { followsText } from "./pain.js";
  import PainEntry from "./PainEntry.svelte";
  import {
    VITALS,
    enteredInErrorRecord,
    formToRequest,
    keepInstant,
    rezoneTimeInput,
    thisMinute,
    type KeptInstant,
    loadHistory,
    type ObservationVersion,
    loadObservations,
    noticeText,
    type Notice,
    rangeText,
    trends,
    unitLabel,
    valueText,
    assessmentText,
    vitalName,
    wallTimes,
    type AbsentReason,
    type StoredObservation,
    type VitalKey,
    writtenText,
  } from "./vitals.js";
  import { siteWhenText } from "./access-log.js";
  import { TEXT } from "./i18n.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    siteZone = "UTC",
    entryZone = undefined,
    refresh = null,
  }: {
    patientId: string;
    siteZone?: string;
    /** The zone a typed time is read in; absent when none is set, and none can then be typed (CQ-48). */
    entryZone?: string;
    refresh?: unknown;
  } = $props();

  let status = $state<number | null>(null);
  let rows = $state<StoredObservation[]>([]);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);
  let notices = $state<Record<string, Notice[]>>({});
  let message = $state<WriteMessage | null>(null);

  let vital = $state<VitalKey>("heartRate");
  let value = $state("");
  let noValue = $state(false);
  let absentReason = $state<AbsentReason | "">("");
  let low = $state("");
  let high = $state("");
  let measuredAt = $state("");
  // The instant the form started from: sent back exactly unless the time is edited (AG-4, H-034).
  let kept = $state<KeptInstant | null>(null);
  let instant = $state("");
  let atNow = $state(false);
  // One new entry: sent again after its answer was lost, it is the same sending (OF-1, H-043).
  let idempotencyKey = newIdempotencyKey();
  const sentNow = new SentNow();
  // The zone the form's time is shown in. Not state: it only says what `measuredAt` was written for.
  let formZone: string | undefined;
  /**
   * With no site zone a stored entry's instant is still kept, so it can be corrected; a new entry gets none, because
   * its time could not be seen: "Now" has to be chosen (CQ-48).
   */
  function startAt(at: string, onRecord = false) {
    const from = entryZone || onRecord ? keepInstant(at, entryZone) : null;
    formZone = entryZone;
    kept = from;
    measuredAt = from?.measuredAt ?? "";
    instant = "";
    atNow = false;
  }
  // The two instants of a time the clock repeats, once the time is edited to one.
  const choices = $derived.by(() => {
    if (!entryZone || atNow || kept?.measuredAt === measuredAt) return [];
    const times = wallTimes(measuredAt, entryZone);
    return times.kind === "repeated" ? times.choices : [];
  });
  let why = $state("");

  // The entry being corrected: the form is loaded from it and submits a new version of it.
  let correcting = $state<StoredObservation | null>(null);
  // Open histories by observation id. A late answer for a closed or changed entry is dropped.
  let histories = $state<
    Record<string, { status: number | null; versions: ObservationVersion[] }>
  >({});
  async function toggleHistory(o: StoredObservation) {
    if (histories[o.id]) {
      delete histories[o.id];
      return;
    }
    histories[o.id] = { status: null, versions: [] };
    // A close and re-open creates a different pending entry, even for the same id.
    const opening = histories[o.id];
    const res = await loadHistory(patientId, o.id);
    if (histories[o.id] !== opening) return;
    histories[o.id] = { status: res.status, versions: res.versions ?? [] };
  }
  let showTrend = $state(false);
  const trendList = $derived(showTrend ? trends(rows) : []);
  let erroring = $state<string | null>(null);
  let errorWhy = $state("");

  const unit = $derived(
    unitLabel(VITALS.find((v) => v.key === vital)?.unit ?? ""),
  );
  const standing = $derived(
    rows.filter((o) => o.status !== "entered-in-error"),
  );
  const mistaken = $derived(
    rows.filter((o) => o.status === "entered-in-error"),
  );

  // A late answer for the patient the page has moved away from is dropped.
  let ticket = 0;
  async function load() {
    const mine = ++ticket;
    const forId = patientId;
    const res = await loadObservations(forId);
    if (mine !== ticket || forId !== patientId) return;
    status = res.status;
    unseen = res.may_write === true;
    rows = res.observations ?? [];
    notices = res.notices;
    // A change makes an open history stale: close it rather than show an old list.
    histories = {};
  }
  // Three things can change under the section, and each does only its own work (CQ-61, H-034).
  // A prop is read through the page's record, which a background look replaces whole: these two say "changed" only
  // when the value did, so a look that brings the same patient starts nothing again.
  const forPatient = $derived(patientId);
  const refreshed = $derived(refresh);
  // A return to the same patient starts a new visit. A pending write still belongs to the old one.
  let visit = 0;
  // Another patient: everything starts again, an open correction included.
  $effect(() => {
    void forPatient;
    untrack(() => {
      visit++;
      correcting = null;
      erroring = null;
      errorWhy = "";
      value = low = high = why = "";
      noValue = false;
      absentReason = "";
      message = null;
      idempotencyKey = newIdempotencyKey();
      sentNow.drop("at");
      startAt(thisMinute());
    });
  });
  // Another patient, or access that changed: the list is read again. The form is left as it is.
  $effect(() => {
    void forPatient;
    void refreshed;
    untrack(() => {
      status = null;
      unseen = false;
      rows = [];
      notices = {};
      histories = {};
      void load();
    });
  });
  // The site's zone changed (a background look brought another): the form keeps the moment it meant, shown on the new
  // clock. An open correction keeps its instant exactly; a typed time is never read again in the new zone.
  $effect(() => {
    const to = entryZone;
    untrack(() => {
      if (to === formZone) return;
      const moved = rezoneTimeInput(
        { value: measuredAt, instant, kept },
        formZone,
        to,
      );
      formZone = to;
      if (moved.at !== null && (to || correcting)) {
        kept = { at: moved.at, measuredAt: moved.value };
        measuredAt = moved.value;
        instant = "";
      } else if (correcting && kept) {
        // What was typed named no instant: the box is emptied and asks again; the record's own instant is still held.
        kept = keepInstant(kept.at, to);
        measuredAt = to ? "" : kept.measuredAt;
        instant = "";
      } else startAt(thisMinute());
    });
  });

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(recordNow);
  }

  async function markError(o: StoredObservation) {
    await busy.run(async () => {
      message = null;
      if (!errorWhy.trim()) {
        message = TEXT.vitalMarkErrorReasonNeeded;
        return;
      }
      const mine = visit;
      const forId = patientId;
      const res = await call(
        "PUT",
        `/api/patients/${forId}/observations/${o.id}`,
        {
          observation: enteredInErrorRecord(o),
          expected_version: o.version,
          reason: errorWhy.trim(),
        },
      );
      if (mine !== visit || forId !== patientId) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.vitalMarkedError,
          then: async () => {
            erroring = null;
            errorWhy = "";
            await load();
          },
        },
        conflict: { say: TEXT.vitalConflict },
      });
    });
  }

  function startCorrection(o: StoredObservation) {
    const v = VITALS.find((x) => x.loinc === o.code);
    if (!v) {
      message = TEXT.vitalCannotCorrect;
      return;
    }
    correcting = o;
    message = null;
    vital = v.key;
    noValue = o.value === null || o.value === undefined;
    value = noValue ? "" : String(o.value);
    // The reasons a pain score has are not among this form's, and no pain score is corrected here.
    const reason = o.absent_reason;
    absentReason =
      reason && reason in TEXT.vitalAbsent ? (reason as AbsentReason) : "";
    low = o.range?.low != null ? String(o.range.low) : "";
    high = o.range?.high != null ? String(o.range.high) : "";
    startAt(o.effective_at, true);
    why = "";
  }

  function cancelCorrection() {
    correcting = null;
    value = low = high = why = "";
    noValue = false;
    absentReason = "";
    startAt(thisMinute());
  }

  async function recordNow() {
    message = null;
    const built = formToRequest({
      vital,
      value,
      noValue,
      absentReason,
      low,
      high,
      measuredAt: entryZone ? measuredAt : "",
      siteZone: entryZone,
      kept,
      now: atNow,
      instant,
    });
    if (!built.ok) {
      message = built.problem;
      return;
    }
    // The form has no critical range; a correction keeps the one the entry has rather than erasing it.
    if (correcting?.critical) built.record.critical = correcting.critical;
    if (correcting && !why.trim()) {
      message = TEXT.vitalCorrectReasonNeeded;
      return;
    }
    const isNew = !correcting;
    if (!atNow) sentNow.drop("at");
    else if (isNew) built.record.effective_at = sentNow.at("at");
    const mine = visit;
    const forId = patientId;
    const res = correcting
      ? await call(
          "PUT",
          `/api/patients/${forId}/observations/${correcting.id}`,
          {
            observation: built.record,
            expected_version: correcting.version,
            reason: why.trim(),
          },
        )
      : await call(
          "POST",
          `/api/patients/${forId}/observations`,
          { observation: built.record, reason: why.trim() || undefined },
          undefined,
          { idempotencyKey },
        );
    // An answer about the patient the page has moved away from says nothing of this one.
    if (mine !== visit || forId !== patientId) return;
    if (isNew) sentNow.answered(res.status, res.body);
    await handle(res, (m) => (message = m), {
      ok: {
        say: correcting ? TEXT.vitalCorrected : TEXT.vitalsSaved,
        then: async () => {
          correcting = null;
          if (isNew) idempotencyKey = newIdempotencyKey();
          value = low = high = why = "";
          noValue = false;
          absentReason = "";
          startAt(thisMinute());
          await load();
        },
      },
      conflict: { say: TEXT.vitalConflict },
    });
  }
</script>

{#snippet noticeList(o: StoredObservation)}
  <WrittenUnseen of={o} />
  {#each notices[o.id] ?? [] as n, i (i)}
    <p role="note">{noticeText(n)}</p>
  {/each}
{/snippet}

{#snippet historyList(o: StoredObservation)}
  {const h = $derived(histories[o.id])}
  {#if h}
    {#if h.status === null}
      <p>{TEXT.vitalHistoryLoading}</p>
    {:else if h.status === 403}
      <p>{TEXT.vitalHistoryNotShown}</p>
    {:else if h.status !== 200}
      <p>{TEXT.vitalHistoryCouldNot}</p>
    {:else}
      <ol aria-label={TEXT.vitalHistory}>
        {#each h.versions as v (v.version)}
          <li>
            {TEXT.vitalVersion.replace("{n}", String(v.version))}
            · {valueText(v)}
            · {assessmentText(v)}
            {#if rangeText(v.range)}· {TEXT.vitalRange}
              {rangeText(v.range)}{/if}
            {#if v.status === "entered-in-error"}· {TEXT.vitalHistoryInError}{/if}
            · {TEXT.vitalMeasured.replace(
              "{when}",
              siteWhenText(v.effective_at, siteZone),
            )}
            · {writtenText(v, siteZone)}
            {#if v.reassesses}
              · {followsText(v.reassesses, rows, siteZone, v.effective_at)}
            {/if}
            · {TEXT.vitalBy} <code>{v.author}</code>
            · {TEXT.vitalHistoryReason}
            {v.reason || TEXT.vitalHistoryNoReason}
          </li>
        {/each}
      </ol>
    {/if}
  {/if}
{/snippet}

<section aria-labelledby="vitals-h">
  <h2 id="vitals-h">{TEXT.vitalsTitle}</h2>
  {#if status === null}
    <p>{TEXT.loading}</p>
  {:else if unseen}
    <WriteUnseen />
  {:else if status === 403}
    <p>{TEXT.vitalsNotShown}</p>
  {:else if status !== 200}
    <p>{TEXT.vitalsCouldNot}</p>
  {:else}
    {#if standing.length === 0}
      <p>{TEXT.vitalsNone}</p>
    {:else}
      <ul>
        {#each standing as o (o.id)}
          <li>
            <strong>{vitalName(o.code)}</strong>
            · {valueText(o)}
            · {assessmentText(o)}
            {#if rangeText(o.range)}· {TEXT.vitalRange}
              {rangeText(o.range)}{/if}
            ·
            <time datetime={o.effective_at}>
              {siteWhenText(o.effective_at, siteZone)}
            </time>
            · {writtenText(o, siteZone)}
            {#if o.reassesses}
              · {followsText(o.reassesses, rows, siteZone, o.effective_at)}
            {/if}
            · {TEXT.vitalBy} <code>{o.author}</code>
            {#if o.version > 1}· {TEXT.vitalVersion.replace(
                "{n}",
                String(o.version),
              )}{/if}
            <button
              type="button"
              aria-expanded={!!histories[o.id]}
              onclick={() => toggleHistory(o)}
            >
              {histories[o.id] ? TEXT.vitalHistoryHide : TEXT.vitalHistory}
            </button>
            {@render noticeList(o)}
            {@render historyList(o)}
            {#if !correcting}
              <button type="button" onclick={() => startCorrection(o)}>
                {TEXT.vitalCorrect}
              </button>
            {/if}
            {#if erroring === o.id}
              <label for="vs-err-{o.id}">{TEXT.vitalMarkErrorWhy}</label>
              <input
                id="vs-err-{o.id}"
                bind:value={errorWhy}
                autocomplete="off"
              />
              <button
                type="button"
                disabled={busy.on}
                onclick={() => markError(o)}
              >
                {TEXT.vitalMarkErrorConfirm}
              </button>
              <button
                type="button"
                onclick={() => ((erroring = null), (errorWhy = ""))}
              >
                {TEXT.vitalMarkErrorCancel}
              </button>
            {:else}
              <button
                type="button"
                onclick={() => ((erroring = o.id), (errorWhy = ""))}
              >
                {TEXT.vitalMarkError}
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if standing.length}
      <button
        type="button"
        aria-expanded={showTrend}
        onclick={() => (showTrend = !showTrend)}
      >
        {showTrend ? TEXT.vitalTrendHide : TEXT.vitalTrendShow}
      </button>
      {#if showTrend}
        <p>{TEXT.vitalTrendNote}</p>
        {#each trendList as t (t.code)}
          <!-- The roles are kept when the layout is not a table (XP-2, `app.css`). -->
          <!-- svelte-ignore a11y_no_redundant_roles -->
          <table class="stack" role="table">
            <caption>{t.name}</caption>
            <thead role="rowgroup">
              <tr role="row">
                <th scope="col" role="columnheader">{TEXT.vitalTrendTime}</th>
                <th scope="col" role="columnheader">
                  {TEXT.vitalTrendWritten}
                </th>
                <th scope="col" role="columnheader">{TEXT.vitalTrendValue}</th>
                <th scope="col" role="columnheader">{TEXT.vitalTrendWhere}</th>
              </tr>
            </thead>
            <tbody role="rowgroup">
              {#each t.rows as o (o.id)}
                <tr role="row">
                  <td role="cell" data-label={TEXT.vitalTrendTime}>
                    <time datetime={o.effective_at}>
                      {siteWhenText(o.effective_at, siteZone)}
                    </time>
                  </td>
                  <td role="cell" data-label={TEXT.vitalTrendWritten}>
                    {writtenText(o, siteZone)}
                  </td>
                  <td role="cell" data-label={TEXT.vitalTrendValue}>
                    {valueText(o)}
                    {#if o.reassesses}
                      · {followsText(
                        o.reassesses,
                        rows,
                        siteZone,
                        o.effective_at,
                      )}
                    {/if}
                  </td>
                  <td role="cell" data-label={TEXT.vitalTrendWhere}>
                    {assessmentText(o)}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/each}
      {/if}
    {/if}
    {#if mistaken.length}
      <details>
        <summary>
          {TEXT.vitalInError.replace("{n}", String(mistaken.length))}
        </summary>
        <ul>
          {#each mistaken as o (o.id)}
            <li>
              <s>{vitalName(o.code)} · {valueText(o)}</s>
              ·
              <time datetime={o.effective_at}>
                {siteWhenText(o.effective_at, siteZone)}
              </time>
              · {writtenText(o, siteZone)}
              <button
                type="button"
                aria-expanded={!!histories[o.id]}
                onclick={() => toggleHistory(o)}
              >
                {histories[o.id] ? TEXT.vitalHistoryHide : TEXT.vitalHistory}
              </button>
              {@render noticeList(o)}
              {@render historyList(o)}
            </li>
          {/each}
        </ul>
      </details>
    {/if}
  {/if}
  {#if status === 200 || unseen}
    <h3>
      {correcting ? TEXT.vitalCorrectTitle : TEXT.vitalsRecordTitle}
    </h3>
    {#if correcting}
      <p>
        {TEXT.vitalCorrectNote.replace("{n}", String(correcting.version))}
      </p>
    {/if}
    <form onsubmit={record}>
      <label for="vs-vital">{TEXT.vitalLabel}</label>
      <select id="vs-vital" bind:value={vital} disabled={correcting !== null}>
        {#each VITALS as v (v.key)}
          <option value={v.key}>{TEXT.vitalNames[v.key]}</option>
        {/each}
      </select>
      <label for="vs-value">{TEXT.vitalValueLabel} ({unit})</label>
      <input
        id="vs-value"
        bind:value
        inputmode="decimal"
        autocomplete="off"
        disabled={noValue}
        required={!noValue}
      />
      <label>
        <input type="checkbox" bind:checked={noValue} />
        {TEXT.vitalNoValueTick}
      </label>
      {#if noValue}
        <label for="vs-absent">{TEXT.vitalReasonLabel}</label>
        <select id="vs-absent" bind:value={absentReason} required>
          <option value=""></option>
          {#each Object.entries(TEXT.vitalAbsent) as [k, v] (k)}
            <option value={k}>{v}</option>
          {/each}
        </select>
      {/if}
      {#if entryZone}
        <label for="vs-at">
          {TEXT.vitalMeasuredAt.replace("{zone}", entryZone)}
        </label>
        <input
          id="vs-at"
          type="datetime-local"
          bind:value={measuredAt}
          disabled={atNow}
          required
        />
      {:else}
        <p id="vs-at" role="note">{TEXT.siteTimeNoZone}</p>
      {/if}
      <label>
        <input id="vs-at-now" type="checkbox" bind:checked={atNow} />
        {TEXT.timeNow}
      </label>
      {#if choices.length}
        <label for="vs-instant">{TEXT.vitalTimeWhich}</label>
        <select id="vs-instant" bind:value={instant} required>
          <option value=""></option>
          {#each choices as c (c.at)}
            <option value={c.at}>{measuredAt.slice(11)} ({c.offset})</option>
          {/each}
        </select>
      {/if}
      <label for="vs-low">{TEXT.vitalRangeLow}</label>
      <input
        id="vs-low"
        bind:value={low}
        inputmode="decimal"
        autocomplete="off"
      />
      <label for="vs-high">{TEXT.vitalRangeHigh}</label>
      <input
        id="vs-high"
        bind:value={high}
        inputmode="decimal"
        autocomplete="off"
      />
      <label for="vs-why">{TEXT.vitalWhy}</label>
      <input id="vs-why" bind:value={why} autocomplete="off" />
      <button disabled={busy.on} type="submit">
        {correcting ? TEXT.vitalCorrectSubmit : TEXT.vitalSubmit}
      </button>
      {#if correcting}
        <button type="button" onclick={cancelCorrection}>
          {TEXT.vitalMarkErrorCancel}
        </button>
      {/if}
    </form>
  {/if}
  <Said bind:message />
</section>

<!-- A section of its own: its fields have the same names as those above, and a score is not a vital sign with a unit. -->
{#if status === 200}
  <PainEntry {patientId} {siteZone} {entryZone} {standing} onsaved={load} />
{/if}

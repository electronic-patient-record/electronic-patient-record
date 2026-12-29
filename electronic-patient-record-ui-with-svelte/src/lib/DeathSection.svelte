<script lang="ts">
  // Report that a patient has died, and act on a report (BV-1, H-046). Any member of staff may report;
  // who may read the reasons and take a step is the service's to decide (OQ-BV2), so a role that may
  // not sees the report form and a sentence saying the rest is not shown. Who acts is the token.
  import { Busy } from "#lib/busy.svelte.js";
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import {
    SOURCES,
    assertionLine,
    emptyReport,
    loadAssertions,
    reportBody,
    statusText,
    stepBody,
    stepsFor,
    type Status,
    type StoredAssertion,
  } from "./death.js";
  import { TEXT } from "./i18n.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    siteZone = "UTC",
    onchange,
  }: {
    patientId: string;
    siteZone?: string;
    onchange: () => void | Promise<void>;
  } = $props();

  let status = $state<number | null>(null);
  let rows = $state<StoredAssertion[]>([]);
  let message = $state<WriteMessage | null>(null);
  let form = $state(emptyReport());
  let reporting = $state(false);
  // One report: sent again after its answer was lost, it is the same sending (OF-1, H-043).
  let idempotencyKey = newIdempotencyKey();
  // The one step being filled in, bound to one assertion and version (AD-24).
  let open = $state<{ id: string; version: number; to: Status } | null>(null);
  let reason = $state("");

  // A late answer for the patient the page has moved away from is dropped.
  let ticket = 0;
  let visit = 0;
  async function load() {
    const mine = ++ticket;
    const forId = patientId;
    const res = await loadAssertions(forId);
    if (mine !== ticket || forId !== patientId) return;
    status = res.status;
    rows = res.assertions;
    if (
      open &&
      !rows.some((a) => a.id === open?.id && a.version === open?.version)
    ) {
      open = null;
      reason = "";
    }
  }
  $effect(() => {
    void patientId;
    visit++;
    status = null;
    rows = [];
    open = null;
    reason = "";
    reporting = false;
    form = emptyReport();
    idempotencyKey = newIdempotencyKey();
    message = null;
    void load();
    return () => {
      visit++;
      ticket++;
    };
  });

  async function report(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      const built = reportBody(form);
      if (!built.ok) {
        message = built.problem;
        return;
      }
      const at = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/death/assertions`,
        built.body,
        undefined,
        { idempotencyKey },
      );
      if (at !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.deathReported,
          then: async () => {
            reporting = false;
            form = emptyReport();
            idempotencyKey = newIdempotencyKey();
            await Promise.all([load(), onchange()]);
          },
        },
        conflict: { say: TEXT.deathConflict },
      });
    });
  }

  async function step(event: SubmitEvent, a: StoredAssertion) {
    event.preventDefault();
    if (!open || open.id !== a.id || open.version !== a.version) return;
    const to = open.to;
    await busy.run(async () => {
      message = null;
      const built = stepBody(to, a.version, reason);
      if (!built.ok) {
        message = built.problem;
        return;
      }
      const at = visit;
      const forId = patientId;
      const res = await call(
        "PUT",
        `/api/patients/${forId}/death/assertions/${a.id}`,
        built.body,
      );
      if (at !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.deathDone,
          then: async () => {
            open = null;
            await Promise.all([load(), onchange()]);
          },
        },
        conflict: { say: TEXT.deathConflict },
      });
    });
  }
</script>

<section aria-labelledby="death-h">
  <h2 id="death-h">{TEXT.deathTitle}</h2>
  {#if status === null}
    <p>{TEXT.loading}</p>
  {:else if status === 403}
    <p>{TEXT.deathNotShown}</p>
  {:else if status !== 200}
    <p>{TEXT.deathCouldNot}</p>
  {:else if rows.length === 0}
    <p>{TEXT.deathNone}</p>
  {:else}
    <ul>
      {#each rows as a (a.id)}
        <li>
          <strong>{assertionLine(a, siteZone)}</strong>
          <p>{TEXT.deathReasonOf} {a.assertion.reason}</p>
          <WrittenUnseen of={a} />
          {#if open?.id === a.id && open.version === a.version}
            <form onsubmit={(e) => step(e, a)}>
              <p>
                {TEXT.deathStepTo.replace("{status}", statusText(open.to))}
              </p>
              <label for="death-r-{a.id}">{TEXT.deathReason}</label>
              <input
                id="death-r-{a.id}"
                bind:value={reason}
                autocomplete="off"
              />
              <button type="submit" disabled={busy.on}>
                {TEXT.deathConfirm}
              </button>
              <button type="button" onclick={() => (open = null)}>
                {TEXT.deathCancel}
              </button>
            </form>
          {:else}
            {#each stepsFor(a.assertion.status) as to (to)}
              <button
                type="button"
                onclick={() => {
                  open = { id: a.id, version: a.version, to };
                  reason = "";
                  message = null;
                }}
              >
                {statusText(to)}
              </button>
            {/each}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if reporting}
    <form onsubmit={report}>
      <label for="death-source">{TEXT.deathSource}</label>
      <select id="death-source" bind:value={form.source}>
        <option value=""></option>
        {#each SOURCES as s (s)}
          <option value={s}>{TEXT.deathSources[s]}</option>
        {/each}
      </select>
      <label for="death-date">{TEXT.deathDate}</label>
      <input id="death-date" bind:value={form.date} autocomplete="off" />
      <label for="death-no-date">{TEXT.deathNoDate}</label>
      <input
        id="death-no-date"
        bind:value={form.noDateReason}
        autocomplete="off"
      />
      <label for="death-reason">{TEXT.deathReason}</label>
      <input id="death-reason" bind:value={form.reason} autocomplete="off" />
      <button type="submit" disabled={busy.on}>{TEXT.deathReportSend}</button>
      <button type="button" onclick={() => (reporting = false)}>
        {TEXT.deathCancel}
      </button>
    </form>
  {:else}
    <button type="button" onclick={() => (reporting = true)}>
      {TEXT.deathReport}
    </button>
  {/if}
  <Said bind:message />
</section>

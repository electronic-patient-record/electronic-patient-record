<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "#lib/api.js";
  import { closedBecause, handle, type WriteMessage } from "#lib/answers.js";
  import {
    headline,
    OUTCOMES,
    readable,
    resolveBody,
    type Outcome,
    loadFeedRefusal,
    loadFeedRefusals,
    type Refusal,
  } from "#lib/feed-queue.js";
  import { refreshFeedCount } from "#lib/feed-count.svelte.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import {
    healthLines,
    loadFeedHealth,
    type FeedHealthAnswer,
  } from "#lib/feed-health.js";
  import { TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";
  import DataAge from "#lib/DataAge.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";

  const busy = new Busy();
  const read = new ListRead();
  let open = $state<Refusal[] | null>(null);
  let limit = $state(50);
  // The service says when the list was cut short; an older API says nothing, so a full list counts as cut.
  let more = $state(false);
  let message = $state<WriteMessage | null>(null);
  // One entry's message is shown at a time, fetched when asked for (a listing carries no text).
  let shown = $state<Refusal | null>(null);
  let siteZone = $state<string | undefined>(undefined);
  let outcome = $state<Outcome>("handled");
  let reason = $state("");
  let idempotencyKey = newIdempotencyKey();
  // The feed's health (IH-8): null until read, or when it could not be.
  let health = $state<FeedHealthAnswer | null>(null);
  let healthFailed = $state(false);
  let listTicket = 0;
  let healthTicket = 0;
  let alive = true;

  async function loadHealth() {
    const mine = ++healthTicket;
    const res = await loadFeedHealth();
    if (!alive || mine !== healthTicket) return;
    healthFailed = res.status !== 200;
    health = res.status === 200 ? res.body : null;
  }

  async function load() {
    const mine = ++listTicket;
    const res = await loadFeedRefusals();
    if (!alive || mine !== listTicket) return;
    if (read.keeps(res.status, open !== null)) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      open = null;
      shown = null;
      message = TEXT[problem];
    } else if (res.status === 200) {
      open = res.body.refusals;
      limit = res.body.limit;
      more = res.body.more ?? open.length >= limit;
      siteZone = res.body.site_time_zone ?? undefined;
      if (shown && !open.some((r) => r.id === shown?.id)) {
        shown = null;
        message = closedBecause(message, TEXT.feedAlready);
      }
      void refreshFeedCount();
    } else {
      open = null;
      shown = null;
      message = TEXT.error;
    }
  }
  const readAgain = async () => {
    await Promise.all([load(), loadHealth()]);
  };
  $effect(() => {
    void readAgain();
    return () => {
      alive = false;
      listTicket++;
      healthTicket++;
    };
  });

  async function toggle(r: Refusal) {
    await busy.run(() => toggleNow(r));
  }

  async function toggleNow(r: Refusal) {
    if (shown?.id === r.id) {
      shown = null;
      return;
    }
    const res = await loadFeedRefusal(r.id);
    if (!alive) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) message = TEXT[problem];
    else if (res.status === 200) {
      shown = res.body;
      outcome = "handled";
      reason = "";
      idempotencyKey = newIdempotencyKey();
      message = null;
    } else message = TEXT.error;
  }

  async function close(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => closeNow());
  }

  async function closeNow() {
    if (!shown) return;
    const body = resolveBody(outcome, reason);
    if (!body) {
      message = TEXT.feedReasonNeeded;
      return;
    }
    const res = await call(
      "POST",
      `/api/feed/refusals/${shown.id}/resolve`,
      body,
      undefined,
      { idempotencyKey },
    );
    if (!alive) return;
    const again = async () => {
      shown = null;
      await load();
    };
    await handle(res, (m) => (message = m), {
      ok: { say: TEXT.feedClosed, then: again },
      conflict: { say: TEXT.feedAlready, then: again },
    });
  }
</script>

<svelte:head><title>{TEXT.feedTitle}</title></svelte:head>
<h1>{TEXT.feedTitle}</h1>
<p>{TEXT.feedIntro}</p>
<section aria-labelledby="health-h">
  <h2 id="health-h">{TEXT.feedHealthTitle}</h2>
  {#if healthFailed}
    <p>{TEXT.feedHealthFailed}</p>
  {:else if health && health.feeds.length === 0}
    <p>{TEXT.feedHealthOff}</p>
  {:else if health}
    {#each health.feeds as f (f.sender)}
      <div class="feed-health" data-state={f.state} data-testid="feed-health">
        {#each healthLines(f, health.site_time_zone ?? undefined) as line, i (i)}
          {#if i === 0}<p><strong>{line}</strong></p>{:else}<p>{line}</p>{/if}
        {/each}
      </div>
    {/each}
  {/if}
</section>
<Said bind:message />
{#if read.at}
  <DataAge
    list
    lastRead={read.at}
    failed={read.failed}
    zone={siteZone}
    busy={busy.on}
    onagain={() => void busy.run(readAgain)}
  />
{/if}
{#if open !== null}
  {#if open.length === 0}
    <p>{TEXT.feedNone}</p>
  {:else}
    <p>{TEXT.feedCount.replace("{n}", String(open.length))}</p>
    {#if more}
      <p>{TEXT.feedMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each open as r (r.id)}
        <li>
          <strong>{TEXT.feedKinds[r.kind]}</strong> · {headline(r, siteZone)}
          <ul>
            {#each r.reasons as why (why)}<li>{why}</li>{/each}
          </ul>
          <button
            disabled={busy.on}
            type="button"
            onclick={() => void toggle(r)}
          >
            {shown?.id === r.id ? TEXT.feedHide : TEXT.feedShow}
          </button>
          {#if shown?.id === r.id}
            <h2 id="msg-h">{TEXT.feedMessage}</h2>
            <pre aria-labelledby="msg-h">{readable(shown.message ?? "")}</pre>
            <form onsubmit={close}>
              <label for="f-outcome">{TEXT.feedOutcome}</label>
              <select id="f-outcome" bind:value={outcome}>
                {#each OUTCOMES as o (o)}
                  <option value={o}>{TEXT.feedOutcomes[o]}</option>
                {/each}
              </select>
              <label for="f-reason">{TEXT.feedReason}</label>
              <input id="f-reason" bind:value={reason} autocomplete="off" />
              <button disabled={busy.on} type="submit">{TEXT.feedClose}</button>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

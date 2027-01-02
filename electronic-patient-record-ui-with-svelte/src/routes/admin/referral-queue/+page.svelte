<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "#lib/api.js";
  import { closedBecause, handle, type WriteMessage } from "#lib/answers.js";
  import {
    clearBody,
    HOWS,
    queueHeadline,
    type How,
    loadReferralQueue,
    loadReferralQueueEntry,
    type QueueEntry,
  } from "#lib/referral-queue.js";
  import { readable } from "#lib/feed-queue.js";
  import { refreshReferralQueueCount } from "#lib/feed-count.svelte.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import { TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";
  import DataAge from "#lib/DataAge.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";

  const busy = new Busy();
  const read = new ListRead();
  let open = $state<QueueEntry[] | null>(null);
  let limit = $state(50);
  // The service says when the list was cut short (PR-1); an older one says nothing, so a full list counts as cut.
  let more = $state(false);
  let message = $state<WriteMessage | null>(null);
  // One entry's message is shown at a time, fetched when asked for (a listing carries no text).
  let shown = $state<QueueEntry | null>(null);
  let siteZone = $state<string | undefined>(undefined);
  let how = $state<How>("dismissed");
  let referralId = $state("");
  let reason = $state("");
  let idempotencyKey = newIdempotencyKey();
  let ticket = 0;
  let alive = true;

  async function load() {
    const mine = ++ticket;
    const res = await loadReferralQueue();
    if (!alive || mine !== ticket) return;
    if (read.keeps(res.status, open !== null)) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      open = null;
      shown = null;
      message = TEXT[problem];
    } else if (res.status === 200) {
      open = res.body.entries;
      limit = res.body.limit;
      more = res.body.more ?? open.length >= limit;
      siteZone = res.body.site_time_zone ?? undefined;
      if (shown && !open.some((e) => e.id === shown?.id)) {
        shown = null;
        message = closedBecause(message, TEXT.rqAlready);
      }
      void refreshReferralQueueCount();
    } else {
      open = null;
      shown = null;
      message = TEXT.error;
    }
  }
  $effect(() => {
    void load();
    return () => {
      alive = false;
      ticket++;
    };
  });

  async function toggle(e: QueueEntry) {
    await busy.run(() => toggleNow(e));
  }

  async function toggleNow(e: QueueEntry) {
    if (shown?.id === e.id) {
      shown = null;
      return;
    }
    const res = await loadReferralQueueEntry(e.id);
    if (!alive) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) message = TEXT[problem];
    else if (res.status === 200) {
      shown = res.body;
      how = "dismissed";
      referralId = "";
      reason = "";
      idempotencyKey = newIdempotencyKey();
      message = null;
    } else message = TEXT.error;
  }

  async function clear(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => clearNow());
  }

  async function clearNow() {
    if (!shown) return;
    const body = clearBody(how, referralId, reason);
    if (!body) {
      message = TEXT.rqNeeded;
      return;
    }
    const res = await call(
      "POST",
      `/api/referral-queue/${shown.id}/clear`,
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
      ok: { say: TEXT.rqCleared, then: again },
      conflict: { say: TEXT.rqAlready, then: again },
    });
  }
</script>

<svelte:head><title>{TEXT.rqTitle}</title></svelte:head>
<h1>{TEXT.rqTitle}</h1>
<p>{TEXT.rqIntro}</p>
<Said bind:message />
{#if read.at}
  <DataAge
    list
    lastRead={read.at}
    failed={read.failed}
    zone={siteZone}
    busy={busy.on}
    onagain={() => void busy.run(load)}
  />
{/if}
{#if open !== null}
  {#if open.length === 0}
    <p>{TEXT.rqNone}</p>
  {:else}
    <p>{TEXT.rqCount.replace("{n}", String(open.length))}</p>
    {#if more}
      <p>{TEXT.rqMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each open as e (e.id)}
        <li>
          <strong>{TEXT.rqKinds[e.kind]}</strong> · {queueHeadline(e, siteZone)}
          <ul>
            {#each e.reasons as why (why)}<li>{why}</li>{/each}
          </ul>
          <button
            disabled={busy.on}
            type="button"
            onclick={() => void toggle(e)}
          >
            {shown?.id === e.id ? TEXT.rqHide : TEXT.rqShow}
          </button>
          {#if shown?.id === e.id}
            {#if shown.note}
              <section aria-labelledby="rq-note-h">
                <h2 id="rq-note-h">{TEXT.rqNote}</h2>
                <p>{shown.note}</p>
              </section>
            {/if}
            <h2 id="rq-msg-h">{TEXT.rqMessage}</h2>
            <pre aria-labelledby="rq-msg-h">{readable(
                shown.message ?? "",
              )}</pre>
            <form onsubmit={clear}>
              <label for="rq-how">{TEXT.rqHow}</label>
              <select id="rq-how" bind:value={how}>
                {#each HOWS as h (h)}
                  <option value={h}>{TEXT.rqHows[h]}</option>
                {/each}
              </select>
              {#if how === "matched"}
                <label for="rq-ref">{TEXT.rqReferralId}</label>
                <input id="rq-ref" bind:value={referralId} autocomplete="off" />
              {/if}
              <label for="rq-reason">{TEXT.rqReason}</label>
              <input id="rq-reason" bind:value={reason} autocomplete="off" />
              <button disabled={busy.on} type="submit">{TEXT.rqClear}</button>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

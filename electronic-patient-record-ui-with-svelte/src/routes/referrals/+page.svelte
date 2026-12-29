<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "#lib/api.js";
  import { handle, type WriteMessage } from "#lib/answers.js";
  import {
    acknowledgeBody,
    itemHeadline,
    untimedWarning,
    loadWorklist,
    type Untimed,
    type WorkItem,
  } from "#lib/referral-worklist.js";
  import { refreshWorklistCount } from "#lib/feed-count.svelte.js";
  import DataAge from "#lib/DataAge.svelte";
  import DrillMark from "#lib/DrillMark.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";
  import { page } from "$app/state";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import { TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const busy = new Busy();
  const read = new ListRead();
  let items = $state<WorkItem[] | null>(null);
  let limit = $state(50);
  // The service says when the list was cut short (PR-1); an older one says nothing, so a full list counts as cut.
  let more = $state(false);
  let message = $state<WriteMessage | null>(null);
  let untimed = $state<Untimed | undefined>(undefined);
  let siteZone = $state<string | undefined>(undefined);
  let ticket = 0;
  let alive = true;

  async function load() {
    const mine = ++ticket;
    const res = await loadWorklist();
    if (!alive || mine !== ticket) return;
    if (read.keeps(res.status, items !== null)) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      items = null;
      untimed = undefined;
      message = TEXT[problem];
    } else if (res.status === 200) {
      items = res.body.items;
      limit = res.body.limit;
      more = res.body.more ?? items.length >= limit;
      untimed = res.body.untimed ?? undefined;
      siteZone = res.body.site_time_zone ?? undefined;
      void refreshWorklistCount();
    } else {
      items = null;
      untimed = undefined;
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

  async function acknowledge(i: WorkItem) {
    await busy.run(async () => {
      const res = await call(
        "POST",
        `/api/referrals/${i.referral_id}/acknowledge`,
        acknowledgeBody(i),
      );
      if (!alive) return;
      await handle(res, (m) => (message = m), {
        ok: { say: TEXT.wlSeen, then: load },
        // A newer answer arrived, or it was already seen. Reload to show what is true now.
        conflict: { say: TEXT.wlChanged, then: load },
      });
    });
  }
</script>

<svelte:head><title>{TEXT.wlTitle}</title></svelte:head>
<h1>{TEXT.wlTitle}</h1>
<p>{TEXT.wlIntro}</p>
<Said bind:message />
{#if untimedWarning(untimed)}<p role="status">{untimedWarning(untimed)}</p>{/if}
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
{#if items !== null}
  {#if items.length === 0}
    <p>{TEXT.wlNone}</p>
  {:else}
    <p>{TEXT.wlCount.replace("{n}", String(items.length))}</p>
    {#if more}
      <p>{TEXT.wlMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each items as i (i.referral_id)}
        <li>
          <DrillMark drill={i.drill} />
          <strong>{itemHeadline(i, siteZone)}</strong>
          <a href={localizePath(`/patients/${i.patient_id}`, locale)}>
            {TEXT.wlOpen}
          </a>
          {#if i.why === "reply"}
            <button
              disabled={busy.on}
              type="button"
              onclick={() => void acknowledge(i)}
            >
              {TEXT.wlAcknowledge}
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

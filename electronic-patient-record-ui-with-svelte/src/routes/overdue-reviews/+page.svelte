<script lang="ts">
  import { commonProblem } from "#lib/api.js";
  import { loadOverdueReviews, type OverdueReview } from "#lib/adjustments.js";
  import { Busy } from "#lib/busy.svelte.js";
  import DataAge from "#lib/DataAge.svelte";
  import DrillMark from "#lib/DrillMark.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";
  import { page } from "$app/state";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import { ltr, TEXT } from "#lib/i18n.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const busy = new Busy();
  const read = new ListRead();
  let items = $state<OverdueReview[] | null>(null);
  let limit = $state(50);
  let more = $state(false);
  let message = $state<string | null>(null);
  let ticket = 0;
  let alive = true;

  async function load() {
    const mine = ++ticket;
    const res = await loadOverdueReviews();
    if (!alive || mine !== ticket) return;
    if (read.keeps(res.status, items !== null)) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      items = null;
      message = TEXT[problem];
    } else if (res.status === 200) {
      items = res.body.items;
      limit = res.body.limit;
      more = res.body.more;
      message = null;
    } else {
      items = null;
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
</script>

<svelte:head><title>{TEXT.orTitle}</title></svelte:head>
<h1>{TEXT.orTitle}</h1>
<p>{TEXT.orIntro}</p>
<p>{TEXT.orAccountable}</p>
{#if message}<p role="status">{message}</p>{/if}
{#if read.at}
  <DataAge
    list
    lastRead={read.at}
    failed={read.failed}
    busy={busy.on}
    onagain={() => void busy.run(load)}
  />
{/if}
{#if items !== null}
  {#if items.length === 0}
    <p>{TEXT.orNone}</p>
  {:else}
    <p>{TEXT.orCount.replace("{n}", String(items.length))}</p>
    {#if more}
      <p>{TEXT.orMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each items as i (i.adjustment_id)}
        <li>
          <DrillMark drill={i.drill} />
          <strong>{TEXT.orDue.replace("{day}", ltr(i.review_by))}</strong>
          {#if i.contact_held}<p>{TEXT.orHeld}</p>{/if}
          <a
            href={localizePath(
              `/patients/${i.patient_id}#adjustments-h`,
              locale,
            )}
          >
            {TEXT.orOpen}
          </a>
        </li>
      {/each}
    </ul>
  {/if}
{/if}

<script lang="ts">
  // Disclosures to look at again (OM-4, H-090; UNREVIEWED wording): those the patient was not told of whose day to look
  // again has come, across patients. Pointers and days only: what went, to whom and why open with the record. For the
  // clinical administrator; anyone else is told they may not, which never reads as none due.
  import { commonProblem } from "#lib/api.js";
  import { loadDueDisclosures, type DueDisclosure } from "#lib/disclosures.js";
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
  let items = $state<DueDisclosure[] | null>(null);
  let limit = $state(50);
  let more = $state(false);
  let message = $state<string | null>(null);
  let ticket = 0;
  let alive = true;

  async function load() {
    const mine = ++ticket;
    const res = await loadDueDisclosures();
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

<svelte:head><title>{TEXT.dvTitle}</title></svelte:head>
<h1>{TEXT.dvTitle}</h1>
<p>{TEXT.dvIntro}</p>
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
    <p>{TEXT.dvNone}</p>
  {:else}
    <p>{TEXT.dvCount.replace("{n}", String(items.length))}</p>
    {#if more}
      <p>{TEXT.dvMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each items as i (i.disclosure_id)}
        <li>
          <DrillMark drill={i.drill} />
          <strong>{TEXT.dvDue.replace("{day}", ltr(i.review_on))}</strong>
          · {TEXT.dcToldWords[i.told]}
          <a
            href={localizePath(
              `/patients/${i.patient_id}#disclosures-h`,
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

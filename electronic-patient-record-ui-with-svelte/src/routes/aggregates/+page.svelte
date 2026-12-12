<script lang="ts">
  // Anonymous aggregates (AR-1, H-093; UNREVIEWED wording): counts across the whole service for the
  // aggregate-reporter role. The page declares the reporting purpose itself, as "My record" declares patient access.
  // A suppressed count says so and never reads as zero. Anyone else is told they may not, which never reads as none.
  import { call, commonProblem } from "#lib/api.js";
  import { page } from "$app/state";
  import { DEFAULT_LOCALE } from "#lib/locales.js";
  import { TEXT } from "#lib/i18n.js";
  import {
    type AggregateReport,
    isKnownMeasure,
    largestHidden,
    REPORTING,
    shownCount,
  } from "#lib/aggregates.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  let report = $state<AggregateReport | null>(null);
  let message = $state<string | null>(null);

  async function load() {
    const res = await call<AggregateReport>(
      "GET",
      "/api/aggregates",
      undefined,
      REPORTING,
    );
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      report = null;
      message = TEXT[problem];
    } else if (res.status === 200 && Array.isArray(res.body?.measures)) {
      report = res.body;
      message = null;
    } else message = TEXT.error;
  }
  $effect(() => {
    void load();
  });
</script>

<svelte:head><title>{TEXT.agTitle}</title></svelte:head>
<h1>{TEXT.agTitle}</h1>
<p>{TEXT.agIntro}</p>
{#if message}<p role="status">{message}</p>{/if}
{#if report}
  <p>
    {TEXT.agRule
      .replace("{max}", String(largestHidden(report)))
      .replace("{step}", String(report.rounded_to))}
  </p>
  <table>
    <caption>{TEXT.agTitle}</caption>
    <thead>
      <tr>
        <th scope="col">{TEXT.agMeasure}</th><th scope="col">{TEXT.agCount}</th>
      </tr>
    </thead>
    <tbody>
      {#each report.measures as m (m.name)}
        {@const shown = shownCount(m, locale)}
        <tr>
          <th scope="row">
            {isKnownMeasure(m.name) ? TEXT.agMeasures[m.name] : m.name}
          </th>
          <td>{shown ?? TEXT.agSuppressed}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

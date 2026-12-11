<script lang="ts">
  // The accessibility page (NA-19): what the app offers and how to use it. Each feature is in
  // `src/lib/accessibility.ts` with the browser tests that hold it.
  import { TEXT } from "#lib/i18n.js";
  import { FEATURES } from "#lib/accessibility.js";
</script>

<svelte:head><title>{TEXT.a11y.title}</title></svelte:head>

<h1>{TEXT.a11y.title}</h1>
<p>{TEXT.a11y.intro}</p>
<p>{TEXT.a11y.scope}</p>

<dl class="features">
  {#each FEATURES as f (f.feature)}
    <dt data-testid="a11y-feature">{TEXT.a11y.features[f.feature].name}</dt>
    <dd>{TEXT.a11y.features[f.feature].how}</dd>
  {/each}
</dl>

<style>
  .features dt {
    font-weight: bold;
    margin-top: 1rem;
  }
  .features dd {
    margin-inline-start: 0;
  }
</style>

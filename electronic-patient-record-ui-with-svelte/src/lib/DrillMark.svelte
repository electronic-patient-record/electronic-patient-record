<script lang="ts">
  // On an entry of a list across patients whose patient is a drill or test record (EC-10, H-033). The list has no name
  // on it, so nothing else there says so. The words are the first sentence of the banner's. An answer without the flag
  // is an older service's: nothing is said, as on the banner.
  import { firstSentence, TEXT } from "./i18n.js";

  let { drill }: { drill?: boolean | null } = $props();
</script>

{#if drill}
  <p class="drill"><strong>{firstSentence(TEXT.bannerDrill)}</strong></p>
{/if}

<style>
  .drill {
    margin-block: 0;
    padding-inline-start: 0.5rem;
    border-inline-start: 0.375rem solid currentcolor;
  }
</style>

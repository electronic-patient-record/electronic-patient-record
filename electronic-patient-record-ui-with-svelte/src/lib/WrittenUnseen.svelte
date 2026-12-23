<script lang="ts">
  // The mark on an entry whose current version was written by somebody who could not see the record (H-108; UNREVIEWED
  // wording): the patient's refusal of disclosure closes looking and not writing. The service decides it.
  import { writtenUnseen } from "./api.js";
  import { TEXT } from "./i18n.js";

  let { of }: { of: unknown } = $props();
</script>

{#if writtenUnseen(of)}
  <p role="note" data-testid="written-unseen">
    <strong>{TEXT.writtenUnseen}</strong>
  </p>
{/if}

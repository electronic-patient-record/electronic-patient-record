<!-- Every national number a record holds, each kept on one line (CQ-75) and reading left to right (CQ-74). Nothing when there is none. -->
<script lang="ts">
  import { ltr } from "#lib/i18n.js";
  import {
    nationalNumberDisplay,
    nationalNumbers,
    type PatientRecord,
  } from "#lib/patient.js";

  let { patient }: { patient?: PatientRecord } = $props();
</script>

{#each nationalNumbers(patient) as n, i (n)}{i > 0 ? ", " : ""}<span
    class="figure"
  >
    {ltr(nationalNumberDisplay(n))}
  </span>{/each}

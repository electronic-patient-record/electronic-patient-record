<script lang="ts">
  // One list as it was stored at a past time (EH-15, H-068). The time is in its heading and every entry that has changed
  // since says so, so that no part of it, cut out or scrolled to, reads as today's. Nothing of it is printed.
  import { TEXT } from "./i18n.js";
  import { pastTitle } from "./as-at.js";
  import { listProblem } from "./problem-list.js";

  let {
    id,
    name,
    at,
    zone,
    patientId,
    status,
    lines,
    notes = [],
  }: {
    id: string;
    name: string;
    /** The time the answer says it is for, or the one asked for when there is no answer. */
    at: string;
    zone: string;
    patientId: string;
    /** What the service answered; null while it has not. */
    status: number | null;
    lines: { id: string; text: string; changed: boolean; patient: string }[];
    /** What must be said of the list as a whole, before its entries. */
    notes?: (string | null)[];
  } = $props();
</script>

<section class="past no-print" aria-labelledby={id}>
  <h2 {id}>{pastTitle(name, at, zone)}</h2>
  {#if status === null}
    <p role="status">{TEXT.loading}</p>
  {:else if status !== 200}
    <p role="alert">
      {status === 400 ? TEXT.asBadTime : listProblem(status)}
    </p>
  {:else}
    {#each notes.filter(Boolean) as note (note)}
      <p>{note}</p>
    {/each}
    {#if lines.length === 0}
      <p>{TEXT.asNone}</p>
    {:else}
      <ul>
        {#each lines as l (l.id)}
          <li>
            {l.text}
            {#if l.patient !== patientId}· {TEXT.refusalFromMerged}{/if}
            {#if l.changed}· <strong>{TEXT.asChanged}</strong>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

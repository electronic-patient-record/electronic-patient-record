<script lang="ts">
  // A typed date and time, read in the site's zone, which the label names (XP-18, H-087). A time the clock repeats
  // asks which of the two. "Now" can always be
  // chosen; with no site zone set it is the only choice, as there is nothing to type into (CQ-48).
  import { untrack } from "svelte";
  import { ltr, TEXT } from "./i18n.js";
  import { rezoneTimeInput, wallTimes } from "./vitals.js";

  let {
    id,
    label,
    zone,
    kept = null,
    value = $bindable(),
    instant = $bindable(),
    now = $bindable(),
    past = false,
  }: {
    id: string;
    label: string;
    zone: string | undefined;
    /** The wall time the form started from: while it is unchanged nothing is asked. */
    kept?: string | null;
    value: string;
    instant: string | undefined;
    now?: boolean | undefined;
    /** What happened before it was written (CA-9): "now" is not offered, so with no site zone no time can be given. */
    past?: boolean;
  } = $props();

  // The zone the typed time was written for. When the site's zone changes under an open form (a background look
  // brought another), the moment that was meant is kept and shown on the new clock; what named no single moment is
  // emptied, so it is asked for again under the new zone's name. It is never read again in the new zone (CQ-61, H-087).
  // svelte-ignore state_referenced_locally
  let writtenFor = zone;
  $effect(() => {
    const to = zone;
    untrack(() => {
      if (!to || to === writtenFor) return;
      const from = writtenFor;
      writtenFor = to;
      if (!from || !value) return;
      const moved = rezoneTimeInput(
        { value, instant, keptWall: kept },
        from,
        to,
      );
      value = moved.value;
      instant = moved.instant;
    });
  });

  const choices = $derived.by(() => {
    if (!zone || now || value === kept) return [];
    const times = wallTimes(value, zone);
    return times.kind === "repeated" ? times.choices : [];
  });
</script>

{#if zone}
  <label for={id}>
    {TEXT.siteTimeLabel.replace("{label}", label).replace("{zone}", zone)}
  </label>
  <input {id} type="datetime-local" bind:value disabled={now} />
{:else}
  <p {id} role="note">
    {label}: {past ? TEXT.siteTimeNoZonePast : TEXT.siteTimeNoZone}
  </p>
{/if}
{#if !past}
  <label>
    <input id={`${id}-now`} type="checkbox" bind:checked={now} />
    {TEXT.timeNow}
  </label>
{/if}
{#if choices.length}
  <label for={`${id}-which`}>{TEXT.vitalTimeWhich}</label>
  <select id={`${id}-which`} bind:value={instant}>
    <option value=""></option>
    {#each choices as c (c.at)}
      <option value={c.at}>{ltr(`${value.slice(11)} (${c.offset})`)}</option>
    {/each}
  </select>
{/if}

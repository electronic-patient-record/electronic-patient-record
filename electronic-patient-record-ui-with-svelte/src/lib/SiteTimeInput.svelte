<script lang="ts">
  // A typed date and time, read in the site's zone, which the label names (XP-18, H-087). A time the clock repeats
  // asks which of the two.
  import { TEXT } from "./i18n.js";
  import { wallTimes } from "./vitals.js";

  let {
    id,
    label,
    zone,
    kept = null,
    value = $bindable(),
    instant = $bindable(),
  }: {
    id: string;
    label: string;
    zone: string;
    /** The wall time the form started from: while it is unchanged nothing is asked. */
    kept?: string | null;
    value: string;
    instant: string | undefined;
  } = $props();

  const choices = $derived.by(() => {
    if (value === kept) return [];
    const times = wallTimes(value, zone);
    return times.kind === "repeated" ? times.choices : [];
  });
</script>

<label for={id}>
  {TEXT.siteTimeLabel.replace("{label}", label).replace("{zone}", zone)}
</label>
<input {id} type="datetime-local" bind:value />
{#if choices.length}
  <label for={`${id}-which`}>{TEXT.vitalTimeWhich}</label>
  <select id={`${id}-which`} bind:value={instant}>
    <option value=""></option>
    {#each choices as c (c.at)}
      <option value={c.at}>{value.slice(11)} ({c.offset})</option>
    {/each}
  </select>
{/if}

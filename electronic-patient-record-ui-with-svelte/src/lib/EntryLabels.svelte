<script lang="ts">
  // Who may see one entry (EH-8, EH-15, H-072, H-073; UNREVIEWED wording): the labels it carries, what was done to them, and
  // the forms to add one and to lift one. Read only when opened. A label can hide the entry from the person who adds it,
  // and they cannot lift it, so that is said before it is saved.
  import { onDestroy } from "svelte";
  import { handle, type WriteMessage } from "./answers.js";
  import { call } from "./api.js";
  import { Busy } from "./busy.svelte.js";
  import type { EntryKind } from "./entry-history.js";
  import {
    actText,
    BASES,
    buildLabelChange,
    CHOICES,
    labelledText,
    labelName,
    loadLabels,
    type LabelAct,
    type LabelForm,
  } from "./entry-labels.js";
  import { TEXT } from "./i18n.js";
  import { listProblem } from "./problem-list.js";

  let {
    patientId,
    kind,
    id,
    labels,
    say,
    onchange,
    siteZone = "UTC",
  }: {
    patientId: string;
    kind: EntryKind;
    id: string;
    /** The codes the list gave for this entry. */
    labels: readonly string[];
    /** Said by the section: after a change this entry may be gone from the list. */
    say: (message: WriteMessage | null) => void;
    /** Read the list again. */
    onchange: () => Promise<void>;
    siteZone?: string;
  } = $props();

  const blank = (): LabelForm => ({ label: "", basis: "", reason: "" });
  const busy = new Busy();
  let open = $state(false);
  let status = $state<number | null>(null);
  let acts = $state.raw<LabelAct[]>([]);
  let adding = $state(blank());
  let lifting = $state(blank());
  let ticket = 0;
  // Gone from the page (another patient, or no longer on the list): an answer that comes later says nothing there.
  let gone = false;
  onDestroy(() => (gone = true));

  const on = $derived(labelledText(labels));
  const choices = $derived(CHOICES.filter((c) => !labels.includes(c)));

  async function load() {
    const mine = ++ticket;
    status = null;
    acts = [];
    const res = await loadLabels(patientId, kind, id);
    if (mine !== ticket) return;
    status = res.status;
    if (res.status === 200) acts = res.body.acts;
  }

  function toggle() {
    ticket++;
    open = !open;
    adding = blank();
    lifting = blank();
    acts = [];
    if (open) void load();
  }

  async function change(act: "add" | "lift") {
    say(null);
    const built = buildLabelChange(act, act === "add" ? adding : lifting);
    if ("problem" in built) {
      say(built.problem);
      return;
    }
    const res = await call(
      "POST",
      `/api/patients/${patientId}/${kind}/${id}/labels`,
      built.change,
    );
    if (gone) return;
    const then = async () => {
      adding = blank();
      lifting = blank();
      await onchange();
      if (!gone && open) await load();
    };
    await handle(res, say, {
      ok: { say: TEXT.elSaved, then },
      conflict: { say: TEXT.rfChanged, then },
    });
  }
</script>

{#snippet bases(name: string, form: LabelForm)}
  <label for="{name}-basis-{id}">{TEXT.elBasis}</label>
  <select id="{name}-basis-{id}" bind:value={form.basis}>
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each BASES as b (b)}
      <option value={b}>{TEXT.elBasisWords[b]}</option>
    {/each}
  </select>
{/snippet}

{#if on}<p><strong>{on}</strong></p>{/if}
<button type="button" aria-expanded={open} onclick={toggle}>
  {TEXT.elOpen}
</button>
{#if open}
  <p role="note">{TEXT.elNote}</p>
  {#if status === null}
    <p role="status">{TEXT.loading}</p>
  {:else if status !== 200}
    <p role="status">{listProblem(status)}</p>
  {:else}
    {#if acts.length === 0}
      <p>{TEXT.elNone}</p>
    {:else}
      <ol aria-label={TEXT.elOpen}>
        {#each acts as a (a.seq)}<li>{actText(a, siteZone)}</li>{/each}
      </ol>
    {/if}
    {#if choices.length > 0}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void busy.run(() => change("add"));
        }}
      >
        <label for="el-add-{id}">{TEXT.elLabel}</label>
        <select id="el-add-{id}" bind:value={adding.label}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each choices as c (c)}
            <option value={c}>{labelName(c)}</option>
          {/each}
        </select>
        {@render bases("el-add", adding)}
        <p id="el-lose-{id}"><strong>{TEXT.elMayLose}</strong></p>
        <button
          type="submit"
          disabled={busy.on}
          aria-describedby="el-lose-{id}"
        >
          {TEXT.elAdd}
        </button>
      </form>
    {/if}
    {#if labels.length > 0}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void busy.run(() => change("lift"));
        }}
      >
        <label for="el-lift-{id}">{TEXT.elLabel}</label>
        <select id="el-lift-{id}" bind:value={lifting.label}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each labels as c (c)}
            <option value={c}>{labelName(c)}</option>
          {/each}
        </select>
        {@render bases("el-lift", lifting)}
        <label for="el-why-{id}">{TEXT.elLiftWhy}</label>
        <input
          id="el-why-{id}"
          maxlength="500"
          autocomplete="off"
          bind:value={lifting.reason}
        />
        <button type="submit" disabled={busy.on}>{TEXT.elLift}</button>
      </form>
    {/if}
  {/if}
{/if}

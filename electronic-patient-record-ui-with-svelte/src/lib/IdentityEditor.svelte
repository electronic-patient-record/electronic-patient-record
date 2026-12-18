<script lang="ts">
  // The identity form on a patient's record (CQ-70): Lily's record editor over a draft the page makes. In the page, not
  // a dialog, so the patient banner stays in view (H-016). It writes nothing: the page saves what changed.
  import { RecordEditor } from "@lilydesignsystem/svelte-record-editor";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { TICKED, type IdentityDraft } from "#lib/identity-draft.js";
  import { nationalNumberDisplay } from "#lib/patient.js";

  let {
    draft,
    reason = $bindable(),
    numbers,
    saving,
    onsave,
  }: {
    draft: IdentityDraft;
    reason: string;
    /** The record's different national numbers: with more than one, the person says which to correct. */
    numbers: string[];
    saving: boolean;
    onsave: () => void;
  } = $props();

  function choose(event: Event & { currentTarget: HTMLSelectElement }) {
    const number = event.currentTarget.value;
    draft.change("correcting", number);
    draft.change("nationalNumber", number);
  }
</script>

<RecordEditor
  {draft}
  label={TEXT.identityEdit}
  busy={saving}
  onconfirm={() => onsave()}
>
  {#snippet custom(f)}
    {#if f.field.key === "correcting"}
      <select id={f.id} value={f.value || numbers[0]} onchange={choose}>
        {#each numbers as n (n)}
          <option value={n}>{ltr(nationalNumberDisplay(n))}</option>
        {/each}
      </select>
    {:else if f.field.key === "temporaryIdentity"}
      <label for={f.id}>
        <input
          id={f.id}
          type="checkbox"
          checked={f.value === TICKED}
          onchange={(e) => f.change(e.currentTarget.checked ? TICKED : "")}
          aria-describedby={f.hintId}
        />
        {f.label}
      </label>
      <small id={f.hintId}>{f.hint}</small>
    {/if}
  {/snippet}
  <label for="identity-reason">{TEXT.reason}</label>
  <input id="identity-reason" bind:value={reason} autocomplete="off" />
  {#snippet actions()}
    <button type="submit" disabled={saving}>{TEXT.save}</button>
  {/snippet}
</RecordEditor>

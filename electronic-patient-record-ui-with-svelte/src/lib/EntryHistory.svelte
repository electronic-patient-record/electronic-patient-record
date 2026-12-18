<script lang="ts" generics="R">
  // The versions of one entry (EH-15), read only when asked for. `line` says a version in the words the list uses, so that
  // an old version starts with how sure its author was, or with the relative, as the list does (H-066, H-067). Put it in a
  // `{#key}` on the entry's version: a change closes it rather than leave an old history open.
  import { siteWhenText } from "./access-log.js";
  import {
    loadEntryVersions,
    type EntryKind,
    type EntryVersion,
  } from "./entry-history.js";
  import { TEXT } from "./i18n.js";
  import type { Shape } from "./shape.js";

  let {
    patientId,
    kind,
    id,
    shape,
    line,
    siteZone = "UTC",
  }: {
    patientId: string;
    kind: EntryKind;
    id: string;
    shape: Shape<R>;
    line: (record: R) => string;
    siteZone?: string;
  } = $props();

  let open = $state(false);
  let status = $state<number | null>(null);
  let versions = $state.raw<EntryVersion<R>[]>([]);
  let ticket = 0;

  async function toggle() {
    const mine = ++ticket;
    open = !open;
    status = null;
    versions = [];
    if (!open) return;
    const res = await loadEntryVersions(patientId, kind, id, shape);
    if (mine !== ticket) return;
    status = res.status;
    if (res.status === 200) versions = res.body.versions;
  }
</script>

<button type="button" aria-expanded={open} onclick={() => void toggle()}>
  {open ? TEXT.vitalHistoryHide : TEXT.vitalHistory}
</button>
{#if open}
  {#if status === null}
    <p role="status">{TEXT.vitalHistoryLoading}</p>
  {:else if status === 403}
    <p role="status">{TEXT.vitalHistoryNotShown}</p>
  {:else if status !== 200}
    <p role="status">{TEXT.vitalHistoryCouldNot}</p>
  {:else}
    <ol aria-label={TEXT.vitalHistory}>
      {#each versions as v (v.version)}
        <li>
          {TEXT.vitalVersion.replace("{n}", String(v.version))} · {line(
            v.record,
          )}
          · {TEXT.vitalVersionWritten.replace("{when}", () =>
            siteWhenText(v.recorded_at, siteZone),
          )}
          · {TEXT.vitalBy} <code>{v.author}</code>
          · {TEXT.vitalHistoryReason}
          {v.reason || TEXT.vitalHistoryNoReason}
        </li>
      {/each}
    </ol>
  {/if}
{/if}

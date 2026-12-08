<script lang="ts">
  // OM-5: a line that only shows on paper, saying when the page was printed and whether the print is
  // in the record's access log. The browser's own print (a menu or a key) is caught by `beforeprint`;
  // the page's Print button calls `print()`, which records first so the paper can say it was.
  import { siteWhenText } from "#lib/access-log.js";
  import { TEXT } from "#lib/i18n.js";
  import { recordPrint, type PrintPage, type PrintState } from "#lib/print.js";
  import { tick } from "svelte";

  let {
    patientId,
    page,
    zone = "UTC",
  }: { patientId: string; page: PrintPage; zone?: string } = $props();

  let state = $state<PrintState>({ kind: "none" });
  // Set while the Print button records, so `beforeprint` does not record the same print twice.
  let fromButton = false;

  /** Record, then print: the paper says whether the record was made. */
  export async function print(): Promise<void> {
    fromButton = true;
    state = await recordPrint(patientId, page);
    await tick();
    window.print();
    fromButton = false;
  }

  function onbeforeprint(): void {
    if (fromButton) return;
    state = { kind: "unknown", at: new Date().toISOString() };
    void recordPrint(patientId, page).then((s) => (state = s));
  }

  const line = $derived.by(() => {
    if (state.kind === "none") return "";
    const when = siteWhenText(state.at, zone);
    const words =
      state.kind === "recorded"
        ? TEXT.printRecorded
        : state.kind === "not-recorded"
          ? TEXT.printNotRecorded
          : TEXT.printUnknown;
    return words.replace("{when}", when);
  });
</script>

<svelte:window {onbeforeprint} />

{#if line}
  <p class="print-only" role="note">{line}</p>
{/if}

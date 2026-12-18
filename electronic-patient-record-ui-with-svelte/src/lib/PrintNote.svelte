<script lang="ts">
  // OM-5: a line that only shows on paper, saying when the page was printed, by whom when someone is
  // signed in, and whether the print is in the record's access log. The browser's own print (a menu or
  // a key) is caught by `beforeprint`; the page's Print button calls `print()`, which records first so
  // the paper can say it was.
  import { siteWhenText } from "#lib/access-log.js";
  import { TEXT } from "#lib/i18n.js";
  import {
    printLine,
    recordPrint,
    type PrintPage,
    type PrintState,
  } from "#lib/print.js";
  import { page as appPage } from "$app/state";
  import { tick } from "svelte";

  let {
    patientId,
    page,
    version,
    zone = "UTC",
  }: {
    patientId: string;
    page: PrintPage;
    // The version of the identity record the page shows; null when it could not be read.
    version: number | null;
    zone?: string;
  } = $props();

  let state = $state<PrintState>({ kind: "none" });
  // Set while the Print button records, so `beforeprint` does not record the same print twice.
  let fromButton = false;

  /** Record, then print: the paper says whether the record was made. */
  export async function print(): Promise<void> {
    fromButton = true;
    state = await recordPrint(patientId, page, version);
    await tick();
    window.print();
    fromButton = false;
  }

  function onbeforeprint(): void {
    if (fromButton) return;
    state = { kind: "unknown", at: new Date().toISOString() };
    void recordPrint(patientId, page, version).then((s) => (state = s));
  }

  // Who printed: the signed-in name, or nobody when sign-in is off.
  const who = $derived<string | null>(
    (appPage.data as { signIn?: { name?: string | null } }).signIn?.name ??
      null,
  );
  const line = $derived(
    state.kind === "none"
      ? ""
      : printLine(state, siteWhenText(state.at, zone), who, TEXT),
  );
</script>

<svelte:window {onbeforeprint} />

{#if line}
  <p class="print-only" role="note">{line}</p>
{/if}

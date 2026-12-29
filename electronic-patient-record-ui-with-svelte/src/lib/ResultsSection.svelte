<script lang="ts">
  // Results and their sign-off on the record (OR-4, H-050; UNREVIEWED wording). What waits for a signature comes first,
  // critical before abnormal. A result changed since it was signed shows what was signed beside what it says now. A
  // signature cannot be taken back, so it takes a second press, and it names the version that was read. Shown only when
  // the API lets the reader list them.
  import { Busy } from "#lib/busy.svelte.js";
  import { siteWhenText } from "./access-log.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { call } from "./api.js";
  import { ltr, TEXT } from "./i18n.js";
  import {
    flagText,
    inOrder,
    loadResults,
    statusText,
    toSign,
    valueText,
    withdrawn,
    type ResultView,
  } from "./results.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";

  let {
    patientId,
    siteZone,
    refresh = null,
  }: {
    patientId: string;
    siteZone?: string;
    refresh?: string | null;
  } = $props();
  const busy = new Busy();
  let ticket = 0;
  let loaded = $state<ResultView[] | null>(null);
  let failed = $state(false);
  let message = $state<WriteMessage | null>(null);
  let signing = $state<string | null>(null);

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadResults(forId);
    if (forId !== patientId || mine !== ticket) return;
    loaded = res.data;
    failed = !res.data && res.status !== 403;
  }
  $effect(() => {
    void patientId;
    void refresh;
    loaded = null;
    failed = false;
    // A refresh can return a different version under the same result id.
    signing = null;
    void load();
  });

  const groups = $derived(inOrder(loaded ?? []));

  async function sign(r: ResultView) {
    await busy.run(async () => {
      message = null;
      const again = async () => {
        signing = null;
        await load();
      };
      const res = await call(
        "POST",
        `/api/patients/${patientId}/results/${r.current.id}/sign-off`,
        { version: r.current.version },
      );
      await handle(res, (m) => (message = m), {
        ok: { say: TEXT.resSaved, then: again },
        conflict: { say: TEXT.rfChanged, then: again },
      });
    });
  }
</script>

{#snippet one(r: ResultView)}
  {const now = $derived(r.current.result)}
  <li>
    <WrittenUnseen of={r} />
    {#if r.sign_off === "changed-since-sign-off"}
      <strong>{TEXT.resChanged}</strong><br />
    {/if}
    {#if withdrawn(r)}
      <strong>{TEXT.resWithdrawn}</strong><br />
    {/if}
    {#if r.sign_off === "not-applicable"}
      <strong>{statusText(now)}</strong> · <bdi>{now.test}</bdi>:
      {valueText(now)}
    {:else}
      <strong><bdi>{now.test}</bdi>: {valueText(now)}</strong>
    {/if}
    ·
    {#if r.sign_off !== "not-applicable" && (now.interpretation === "critical" || now.interpretation === "abnormal")}
      <strong>{flagText(now)}</strong>
    {:else}
      {flagText(now)}
    {/if}
    {#if now.reference_range}
      · {TEXT.resRange.replace("{range}", ltr(now.reference_range))}
    {/if}
    {#if r.sign_off !== "not-applicable"}· {statusText(now)}{/if}
    · {TEXT.resIssued.replace("{when}", siteWhenText(now.issued, siteZone))}
    {#if now.performer}· <bdi>{now.performer}</bdi>{/if}
    {#if r.current.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
    {#if r.signed_version}
      <p>
        {TEXT.resWas}: {valueText(r.signed_version.result)} · {flagText(
          r.signed_version.result,
        )}
      </p>
    {/if}
    {#if r.current.reason}
      <p>{TEXT.resWhy}: <bdi>{r.current.reason}</bdi></p>
    {/if}
    {#if r.last_sign_off}
      <p>
        {TEXT.resSignedBy}
        <code>{r.last_sign_off.signed_by}</code> · {siteWhenText(
          r.last_sign_off.signed_at,
          siteZone,
        )}
      </p>
    {/if}
    {#if toSign(r)}
      <p>
        <button
          type="button"
          onclick={() => {
            signing = r.current.id;
            message = null;
          }}
        >
          {TEXT.resSign}
        </button>
        {#if signing === r.current.id}
          <button type="button" disabled={busy.on} onclick={() => sign(r)}>
            {TEXT.resConfirm}
          </button>
          <button type="button" onclick={() => (signing = null)}>
            {TEXT.rfCancel}
          </button>
        {/if}
      </p>
    {/if}
  </li>
{/snippet}

{#if loaded || failed}
  <section aria-labelledby="results-h">
    <h2 id="results-h">{TEXT.resTitle}</h2>
    <p role="note">{TEXT.resIntro}</p>
    {#if failed}
      <p><strong>{TEXT.resLoadFailed}</strong></p>
    {:else if loaded?.length === 0}
      <p>{TEXT.resNone}</p>
    {:else}
      {#if groups.waiting.length > 0}
        <h3>{TEXT.resToSign}</h3>
        <ul>
          {#each groups.waiting as r (r.current.id)}{@render one(r)}{/each}
        </ul>
      {/if}
      {#if groups.rest.length > 0}
        <h3>{TEXT.resRest}</h3>
        <ul>
          {#each groups.rest as r (r.current.id)}{@render one(r)}{/each}
        </ul>
      {/if}
    {/if}
    <Said bind:message />
  </section>
{/if}

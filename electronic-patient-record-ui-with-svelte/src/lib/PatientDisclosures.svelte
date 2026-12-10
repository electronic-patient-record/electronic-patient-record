<script lang="ts">
  import { untrack } from "svelte";
  // The patient's own list of disclosures outside (OM-4, H-090; UNREVIEWED wording): where their information went, to
  // whom, why and on what basis, and when they were told. The API lists only those they were told about and none entered
  // in error, and says nothing of the rest; this page filters again, and its words say nothing of the rest either. A
  // proxy whose terms list the access log reads the same list (decided 2026-12-09), worded about the person, not "you";
  // a reader the API refuses sees no section.
  import { siteWhenText } from "./access-log.js";
  import { call } from "./api.js";
  import { TEXT } from "./i18n.js";

  interface Disclosure {
    what: string;
    to: string;
    why: string;
    basis: string;
    compelled: boolean;
    decided_by: string;
    disclosed_at: string;
    told: string;
    told_at?: string | null;
  }
  interface Listed {
    id: string;
    state: string;
    disclosure: Disclosure;
  }

  let {
    patientId,
    siteZone,
    proxy = false,
  }: { patientId: string; siteZone: string; proxy?: boolean } = $props();
  let ticket = 0;
  let shown = $state<Listed[] | null>(null);
  let problem = $state(false);

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await call<{ disclosures: Listed[] }>(
      "GET",
      `/api/patients/${forId}/disclosures`,
    );
    if (forId !== patientId || mine !== ticket) return;
    problem = res.status !== 200 && res.status !== 403;
    shown =
      res.status === 200 && res.body
        ? res.body.disclosures.filter(
            (d) => d.state === "recorded" && d.disclosure.told === "yes",
          )
        : null;
  }

  // The page may hand the same patient again in a new object (a background look): only another patient counts (CQ-67).
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    untrack(() => void load());
  });

  const when = (t: string) => siteWhenText(t, siteZone);
</script>

{#if shown || problem}
  <section aria-labelledby="pd-{patientId}">
    <h3 id="pd-{patientId}">{TEXT.pdTitle}</h3>
    <p>{proxy ? TEXT.pdIntroProxy : TEXT.pdIntro}</p>
    {#if problem}
      <p><strong>{TEXT.pdLoadFailed}</strong></p>
    {:else if shown && shown.length === 0}
      <p>{TEXT.pdNone}</p>
    {:else if shown}
      {#each shown as d (d.id)}
        {@const x = d.disclosure}
        <dl>
          <dt>{TEXT.dcTo}</dt>
          <dd>{x.to}</dd>
          <dt>{TEXT.dcWhat}</dt>
          <dd>{x.what}</dd>
          <dt>{TEXT.dcWhy}</dt>
          <dd>{x.why}</dd>
          <dt>{TEXT.dcBasis}</dt>
          <dd>
            {(TEXT.dcBasisWords as Record<string, string>)[x.basis] ?? x.basis}
            {#if x.compelled}· {TEXT.dcCompelledShort}{/if}
          </dd>
          <dt>{TEXT.dcDecidedBy}</dt>
          <dd>{x.decided_by}</dd>
          <dt>{TEXT.dcDisclosedAt}</dt>
          <dd>{when(x.disclosed_at)}</dd>
          {#if x.told_at}
            <dt>{proxy ? TEXT.pdToldAtProxy : TEXT.pdToldAt}</dt>
            <dd>{when(x.told_at)}</dd>
          {/if}
        </dl>
      {/each}
    {/if}
  </section>
{/if}

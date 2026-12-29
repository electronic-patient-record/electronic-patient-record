<script lang="ts">
  import { untrack } from "svelte";
  // The patient's own refusals of disclosure (DR-13, OQ-DR14; UNREVIEWED wording): what they stop, and that staff who
  // treat the patient can still write. A reader the API refuses, such as a proxy, sees no section.
  import {
    describeConsent,
    loadConsents,
    refusesDisclosure,
    type StoredConsent,
  } from "./access.js";
  import { TEXT } from "./i18n.js";

  let { patientId }: { patientId: string } = $props();
  let ticket = 0;
  let refusals = $state<StoredConsent[]>([]);
  let problem = $state(false);

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadConsents(forId);
    if (forId !== patientId || mine !== ticket) return;
    problem = res.status !== 200 && res.status !== 403;
    refusals =
      res.status === 200 && res.body
        ? res.body.consents.filter((c) => refusesDisclosure(c.consent))
        : [];
  }

  // Only another patient counts, not the same one handed again in a new object (CQ-67).
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    refusals = [];
    problem = false;
    untrack(() => void load());
    return () => {
      ticket++;
    };
  });
</script>

{#if refusals.length > 0 || problem}
  <section aria-labelledby="own-refusal-{patientId}">
    <h3 id="own-refusal-{patientId}">
      {problem ? TEXT.consentTitle : TEXT.ownRefusalTitle}
    </h3>
    {#if problem}
      <p><strong>{TEXT.error}</strong></p>
    {:else}
      <p>{TEXT.ownRefusal}</p>
      <ul>
        {#each refusals as c (c.id)}
          <li>{describeConsent(c.consent)}</li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

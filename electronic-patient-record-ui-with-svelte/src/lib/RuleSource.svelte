<script lang="ts">
  // Where a task's rule or a suspicion's pathway comes from (OM-1, H-053, H-059): closed until asked for, so that the list stays short. Each
  // attribute is shown, and one nobody can give says "Not known", never a blank. Null means the service does not run that
  // version now, and says so. An answer without the field is an older service's: nothing is shown.
  import { ltr, TEXT } from "./i18n.js";
  import type { RuleSource } from "./rule-source.js";

  let {
    rule,
    version,
    source,
  }: { rule: string; version: number; source?: RuleSource | null } = $props();

  const said = (v: string) =>
    v.trim() === "not-known" ? TEXT.anKnown["not-known"] : v;
  const rows = $derived(
    source
      ? [
          [TEXT.tkAuthor, said(source.author)],
          [TEXT.tkEvidence, said(source.evidence)],
          [TEXT.tkEvidenceOn, said(source.evidence_on)],
          [TEXT.tkPopulation, said(source.population)],
          [TEXT.tkLimits, said(source.limits)],
          [TEXT.tkPredictive, TEXT.anKnown[source.predictive]],
          [
            TEXT.tkApproved,
            source.approved_by
              ? [source.approved_by, source.approved_on]
                  .filter(Boolean)
                  .join(", ")
              : TEXT.tkDraft,
          ],
        ]
      : [],
  );
</script>

{#if source !== undefined}
  <details>
    <summary>{TEXT.tkWhy}</summary>
    <p>{TEXT.tkRule}: {ltr(`${rule}@${version}`)}</p>
    {#if source === null}
      <p>{TEXT.tkNoSource}</p>
    {:else}
      <dl>
        {#each rows as [name, value] (name)}
          <dt>{name}</dt>
          <dd><bdi>{value}</bdi></dd>
        {/each}
      </dl>
    {/if}
  </details>
{/if}

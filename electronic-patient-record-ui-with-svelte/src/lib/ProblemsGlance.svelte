<script lang="ts">
  // The problem list on the patient summary (EH-15, H-066; UNREVIEWED wording and rules). Current problems are shown, with
  // those that nobody confirmed apart. The rest is counted, so that a short list never looks like the whole one, and an
  // empty, refused or failed answer never reads as none.
  import { TEXT } from "./i18n.js";
  import {
    detailText,
    groupName,
    groupOf,
    listProblem,
    problemText,
    type Group,
    type ProblemLoad,
  } from "./problem-list.js";
  import { withheldText } from "./relative-history.js";

  let {
    problems,
    patientId,
    headingId,
  }: {
    problems: ProblemLoad | null;
    patientId: string;
    headingId: string;
  } = $props();

  const list = $derived(problems?.status === 200 ? problems.body : null);
  const inGroup = (g: Group) =>
    (list?.entries ?? []).filter((e) => groupOf(e.record) === g);
  // Entered in error never happened: it is on the patient's page, and neither shown nor counted here.
  const standing = $derived(
    (list?.entries ?? []).filter((e) => groupOf(e.record) !== "error"),
  );
</script>

<section aria-labelledby={headingId}>
  <h2 id={headingId}>{TEXT.summaryElsewhereItems.problems}</h2>
  {#if problems === null}
    <p role="status">{TEXT.loading}</p>
  {:else if !list}
    <p role="alert">{listProblem(problems.status)}</p>
  {:else}
    {const hidden = $derived(withheldText(list))}
    <p role="note">{TEXT.plIntro}</p>
    {#if hidden}<p><strong>{hidden}</strong></p>{/if}
    {#if standing.length === 0}<p>{TEXT.anNone}</p>{/if}
    {#each ["current", "unsure"] as const as g (g)}
      {const entries = $derived(inGroup(g))}
      {#if entries.length > 0}
        <h3 id="{headingId}-{g}">{groupName(g)}</h3>
        <ul aria-labelledby="{headingId}-{g}">
          {#each entries as s (s.id)}
            <li>
              <strong>{problemText(s.record)}</strong> · {detailText(
                s.record,
                list,
              )}
              {#if s.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/each}
    {#each ["past", "refuted"] as const as g (g)}
      {const n = $derived(inGroup(g).length)}
      {#if n > 0}<p>{groupName(g)}: {n}</p>{/if}
    {/each}
  {/if}
</section>

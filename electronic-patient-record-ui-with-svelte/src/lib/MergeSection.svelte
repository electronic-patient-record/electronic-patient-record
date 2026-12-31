<script lang="ts">
  // Merge another record into this one, and undo a merge (ID-5). A merge is a link: nothing is
  // deleted or moved, so undoing it restores both records exactly. The server decides everything
  // (who may, whether they look like the same person); this page shows its reasons.
  import { page } from "$app/state";
  import { onDestroy } from "svelte";
  import { type WriteMessage, writeFailed, writeProblem } from "./answers.js";
  import { call, errorsIn, part, readable } from "./api.js";
  import {
    CONFLICT_CODES,
    notSamePersonText,
    refusalText,
    reviewedMergeReasons,
  } from "./conflicts.js";
  import { anything, list, text } from "./shape.js";
  import { DEFAULT_LOCALE } from "./locales.js";
  import { TEXT } from "./i18n.js";
  import Said from "./Said.svelte";

  let {
    patientId,
    replaces,
    merges = undefined,
    onchange,
  }: {
    patientId: string;
    replaces: string[];
    /** Each link that exists (CQ-51); absent from an older API, which knows only what is merged in, however deep. */
    merges?: { source: string; target: string }[];
    onchange: () => void | Promise<void>;
  } = $props();

  const links = $derived(
    merges ?? replaces.map((r) => ({ source: r, target: patientId })),
  );

  let source = $state("");
  let why = $state("");
  // A merge or an unmerge the API stopped for refusals of treatment not yet looked at (RF-5): their ids, never their
  // words (an administrator may not read them), and the request to send again once a person has looked at each.
  let unseen = $state<{
    path: "merge" | "unmerge";
    sourceId: string;
    targetId: string;
    done: string;
    ids: string[];
  } | null>(null);
  let looked = $state(false);
  let message = $state<WriteMessage | null>(null);
  let busy = $state(false);
  // A late reply must not reload a different chart or one that access checks closed.
  let gone = false;
  let visit = 0;
  let forPatient: string | null = null;
  onDestroy(() => {
    gone = true;
    visit++;
  });

  function clearReview() {
    unseen = null;
    looked = false;
  }

  $effect(() => {
    const id = patientId;
    if (forPatient !== id) {
      visit++;
      forPatient = id;
      source = "";
      why = "";
      clearReview();
      message = null;
    }
  });

  // Another reader may have undone this particular link while the chart was open.
  $effect(() => {
    const pending = unseen;
    if (
      pending?.path === "unmerge" &&
      !links.some(
        (link) =>
          link.source === pending.sourceId && link.target === pending.targetId,
      )
    )
      clearReview();
  });

  async function send(
    path: "merge" | "unmerge",
    sourceId: string,
    done: string,
    refusalsSeen: string[] = [],
    targetId: string = patientId,
  ) {
    if (busy) return;
    clearReview();
    message = null;
    if (!why.trim()) {
      message = TEXT.mergeWhy;
      return;
    }
    busy = true;
    const atVisit = visit;
    let res;
    try {
      res = await call("POST", `/api/patients/${targetId}/${path}`, {
        source: sourceId.trim(),
        reason: why.trim(),
        ...(refusalsSeen.length > 0 ? { refusals_seen: refusalsSeen } : {}),
      });
    } finally {
      busy = false;
    }
    if (gone || atVisit !== visit) return;
    const common = writeProblem(res.status, res.body);
    const reasons = errorsIn(res.body);
    const refusal = part(res.body, "refusal", text);
    // Refusals of treatment that the answer does not name are never shown as none to look at (CQ-32).
    const ids = part(res.body, "refusals_unseen", list(text));
    if (common) message = common;
    else if ((res.status === 200 || res.status === 201) && readable(res.body)) {
      // A shared number may score 1.0 even when the years of birth disagree.
      const reviewed =
        path === "merge" && part(res.body, "match_decision", text) === "review";
      const explanation = reviewed
        ? reviewedMergeReasons(
            part(res.body, "conflict_codes", list(anything)),
            page.data.locale ?? DEFAULT_LOCALE,
            TEXT.notAvailable,
          )
        : null;
      message = {
        kind: "saved",
        text: explanation ? `${done} ${TEXT.conflicts} — ${explanation}` : done,
      };
      source = why = "";
      await onchange();
    } else if (res.status === 404) message = TEXT.notFound;
    else if (
      res.status === 422 &&
      refusal === "refusals_not_seen" &&
      ids?.length &&
      ids.every((id) => id.trim())
    ) {
      // The API names only the outstanding refusals. A later one must not
      // displace those already checked for this same request.
      unseen = {
        path,
        sourceId,
        targetId,
        done,
        ids: [...new Set([...refusalsSeen, ...ids])],
      };
    } else if (res.status === 422 && reasons) {
      const locale = page.data.locale ?? DEFAULT_LOCALE;
      message =
        notSamePersonText(
          part(res.body, "conflict_codes", CONFLICT_CODES) ?? undefined,
          locale,
        ) ??
        refusalText(refusal, part(res.body, "refusal_into", text), locale) ??
        reasons;
    } else message = writeFailed(res.status);
  }
</script>

<section aria-labelledby="merge-h">
  <h2 id="merge-h">{TEXT.mergeTitle}</h2>
  <p>{TEXT.mergeIntro}</p>
  {#if links.length > 0}
    <h3>{TEXT.mergedIn}</h3>
    <ul>
      {#each links as l, i (l.source)}
        <li>
          <span id="m-link-{i}">
            {TEXT.mergeLink
              .replace("{source}", l.source)
              .replace("{target}", l.target)}
          </span>
          <button
            type="button"
            disabled={busy}
            aria-describedby="m-link-{i}"
            onclick={() =>
              void send("unmerge", l.source, TEXT.mergeUndone, [], l.target)}
          >
            {TEXT.mergeUndo}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <label for="m-source">{TEXT.mergeSource}</label>
  <input
    id="m-source"
    bind:value={source}
    oninput={clearReview}
    disabled={busy}
    autocomplete="off"
  />
  <label for="m-why">{TEXT.mergeWhy}</label>
  <input
    id="m-why"
    bind:value={why}
    oninput={clearReview}
    disabled={busy}
    autocomplete="off"
  />
  <button
    type="button"
    disabled={busy || !source.trim()}
    onclick={() => void send("merge", source, TEXT.mergeDone)}
  >
    {TEXT.mergeDo}
  </button>
  {#if unseen}
    <div role="alert">
      {#if unseen.path === "unmerge"}
        <p>
          {TEXT.mergeLink
            .replace("{source}", unseen.sourceId)
            .replace("{target}", unseen.targetId)}
        </p>
      {/if}
      <p>
        {(unseen.path === "merge"
          ? TEXT.mergeRefusals
          : TEXT.unmergeRefusals
        ).replace("{n}", String(unseen.ids.length))}
      </p>
      <label>
        <input type="checkbox" bind:checked={looked} />
        {TEXT.mergeRefusalsLooked}
      </label>
      <button
        type="button"
        disabled={busy || !looked}
        onclick={() =>
          unseen &&
          void send(
            unseen.path,
            unseen.sourceId,
            unseen.done,
            unseen.ids,
            unseen.targetId,
          )}
      >
        {unseen.path === "merge" ? TEXT.mergeDo : TEXT.mergeUndo}
      </button>
    </div>
  {/if}
  <Said bind:message />
</section>

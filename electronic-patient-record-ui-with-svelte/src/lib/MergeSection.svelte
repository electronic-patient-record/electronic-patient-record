<script lang="ts">
  // Merge another record into this one, and undo a merge (ID-5). A merge is a link: nothing is
  // deleted or moved, so undoing it restores both records exactly. The server decides everything
  // (who may, whether they look like the same person); this page shows its reasons.
  import { page } from "$app/state";
  import { call, commonProblem } from "./api.js";
  import {
    notSamePersonText,
    refusalText,
    type ConflictCode,
  } from "./conflicts.js";
  import { DEFAULT_LOCALE } from "./locales.js";
  import { TEXT } from "./i18n.js";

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
  let message = $state<string | null>(null);
  let busy = $state(false);

  async function send(
    path: "merge" | "unmerge",
    sourceId: string,
    done: string,
    refusalsSeen: string[] = [],
    targetId: string = patientId,
  ) {
    if (busy) return;
    message = null;
    if (!why.trim()) {
      message = TEXT.mergeWhy;
      return;
    }
    busy = true;
    let res;
    try {
      res = await call<{
        errors?: string[];
        conflict_codes?: ConflictCode[];
        refusal?: string;
        refusal_into?: string;
        refusals_unseen?: string[];
      }>("POST", `/api/patients/${targetId}/${path}`, {
        source: sourceId.trim(),
        reason: why.trim(),
        ...(refusalsSeen.length > 0 ? { refusals_seen: refusalsSeen } : {}),
      });
    } finally {
      busy = false;
    }
    const common = commonProblem(res.status, res.body);
    if (common) message = TEXT[common];
    else if (res.status === 200 || res.status === 201) {
      message = done;
      source = why = "";
      unseen = null;
      looked = false;
      await onchange();
    } else if (res.status === 404) message = TEXT.notFound;
    else if (res.status === 422 && res.body?.refusal === "refusals_not_seen") {
      unseen = {
        path,
        sourceId,
        targetId,
        done,
        ids: res.body.refusals_unseen ?? [],
      };
      looked = false;
      message = null;
    } else if (res.status === 422 && res.body?.errors) {
      const locale = page.data.locale ?? DEFAULT_LOCALE;
      message =
        notSamePersonText(res.body.conflict_codes, locale) ??
        refusalText(res.body.refusal, res.body.refusal_into, locale) ??
        res.body.errors.join(" ");
    } else message = TEXT.error;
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
  <input id="m-source" bind:value={source} autocomplete="off" />
  <label for="m-why">{TEXT.mergeWhy}</label>
  <input id="m-why" bind:value={why} autocomplete="off" />
  <button
    type="button"
    disabled={busy || !source.trim()}
    onclick={() => void send("merge", source, TEXT.mergeDone)}
  >
    {TEXT.mergeDo}
  </button>
  {#if unseen}
    <div role="alert">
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
  {#if message}<p role="status">{message}</p>{/if}
</section>

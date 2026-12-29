<script lang="ts">
  // Disclosures outside (OM-4, DR-9; UNREVIEWED wording): what went to a body outside the organisation, to whom, why, on
  // what basis, whether the law compelled it, who decided and when; and whether the patient was told, or why not and the
  // day to look at that again. A disclosure is never changed: telling later and entered in error are steps, each the
  // API's to allow. The patient's own list, which the API filters, holds only what they were told. Shown only when the
  // API lets the reader list them.
  import { Busy } from "#lib/busy.svelte.js";
  import { siteWhenText } from "./access-log.js";
  import { alreadyWritten, call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey, SentNow } from "./idempotency.js";
  import { ltr, TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import { typedInstant } from "./vitals.js";
  import {
    loadDisclosures,
    type Basis,
    type Disclosure,
    type Listed,
    type Told,
  } from "./disclosures.js";
  import Said from "./Said.svelte";

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
    siteZone = undefined,
    entryZone = undefined,
  }: {
    patientId: string;
    refresh?: string | null;
    siteZone?: string;
    entryZone?: string;
  } = $props();
  let ticket = 0;
  let visit = 0;
  let forPatient: string | null = null;

  const BASES: Basis[] = [
    "consent",
    "law",
    "court-order",
    "vital-interests",
    "public-interest",
  ];
  const TOLD: Told[] = ["yes", "no", "not-yet"];

  let loaded = $state<Listed[] | null>(null);
  let loadProblem = $state<string | null>(null);
  let message = $state<WriteMessage | null>(null);

  let what = $state("");
  let to = $state("");
  let why = $state("");
  let basis = $state<Basis | "">("");
  let compelled = $state(false);
  let decidedBy = $state("");
  let at = $state("");
  let atInstant = $state<string | undefined>();
  let atNow = $state(false);
  let told = $state<Told | "">("");
  let toldAt = $state("");
  let toldInstant = $state<string | undefined>();
  let toldNow = $state(false);
  let notToldBecause = $state("");
  let reviewOn = $state("");
  let idempotencyKey = newIdempotencyKey();
  // "Now" as first sent under this key, kept while the answer is not known (HO-6).
  const sentNow = new SentNow();

  let acting = $state<{
    id: string;
    version: number;
    kind: "told" | "error";
  } | null>(null);
  let laterAt = $state("");
  let laterInstant = $state<string | undefined>();
  let laterNow = $state(false);
  let reason = $state("");

  function clearActing() {
    acting = null;
    laterAt = "";
    laterInstant = undefined;
    laterNow = false;
    reason = "";
  }

  function clear() {
    what = to = why = decidedBy = at = toldAt = "";
    atInstant = toldInstant = undefined;
    notToldBecause = reviewOn = "";
    basis = told = "";
    compelled = atNow = toldNow = false;
    idempotencyKey = newIdempotencyKey();
    sentNow.drop("disclosed");
    sentNow.drop("told");
    clearActing();
    message = null;
  }

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadDisclosures(forId);
    if (forId !== patientId || mine !== ticket) return;
    if (res.status === 200 && res.body) {
      loaded = res.body.disclosures;
      loadProblem = null;
      if (
        acting &&
        !res.body.disclosures.some(
          (d) =>
            d.id === acting!.id &&
            d.version === acting!.version &&
            d.state !== "entered-in-error" &&
            (acting!.kind !== "told" || d.disclosure.told !== "yes"),
        )
      ) {
        clearActing();
      }
    } else if (res.status === 403) {
      loaded = null;
      loadProblem = null;
      clearActing();
    } else {
      loaded = null;
      loadProblem = TEXT.dcLoadFailed;
      clearActing();
    }
  }

  $effect(() => {
    const id = patientId;
    void refresh;
    if (forPatient !== id) {
      visit++;
      forPatient = id;
      clear();
    }
    clearActing();
    loaded = null;
    loadProblem = null;
    void load();
  });

  $effect(() => () => {
    visit++;
    ticket++;
  });

  const when = (t: string) => siteWhenText(t, siteZone ?? "UTC");

  /** Whether the patient was told, in words. */
  function toldText(d: Disclosure): string {
    if (d.told === "yes")
      return TEXT.dcToldLine.replace(
        "{when}",
        d.told_at ? when(d.told_at) : "",
      );
    return TEXT.dcNotToldLine
      .replace("{state}", TEXT.dcToldWords[d.told])
      .replace("{why}", d.not_told_because ?? "")
      .replace("{day}", ltr(d.review_on ?? ""));
  }

  async function answered(res: {
    status: number;
    body: unknown;
  }): Promise<boolean> {
    return handle(res, (m) => (message = m), {
      ok: { say: TEXT.rfSaved, then: load },
      conflict: {
        say: TEXT.rfChanged,
        then: async () => {
          acting = null;
          await load();
        },
      },
    });
  }

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      const unanswered = [
        [what.trim(), TEXT.dcWhat],
        [to.trim(), TEXT.dcTo],
        [why.trim(), TEXT.dcWhy],
        [basis, TEXT.dcBasis],
        [decidedBy.trim(), TEXT.dcDecidedBy],
        [atNow ? "now" : at, TEXT.dcDisclosedAt],
        [told, TEXT.dcTold],
        [told !== "yes" || toldNow ? "set" : toldAt, TEXT.dcToldAt],
        [told === "yes" ? "set" : notToldBecause.trim(), TEXT.dcNotToldBecause],
        [told === "yes" ? "set" : reviewOn, TEXT.dcReviewOn],
      ]
        .filter(([v]) => v === "")
        .map(([, label]) => label);
      if (unanswered.length > 0) {
        message = TEXT.rfUnanswered.replace("{fields}", unanswered.join(", "));
        return;
      }
      const disclosedAt = typedInstant(at, entryZone, atInstant, atNow);
      if (!atNow) sentNow.drop("disclosed");
      if (!toldNow || told !== "yes") sentNow.drop("told");
      if ("problem" in disclosedAt) {
        message = disclosedAt.problem;
        return;
      }
      const toldWhen =
        told === "yes"
          ? typedInstant(toldAt, entryZone, toldInstant, toldNow)
          : null;
      if (toldWhen && "problem" in toldWhen) {
        message = toldWhen.problem;
        return;
      }
      const disclosure = {
        what: what.trim(),
        to: to.trim(),
        why: why.trim(),
        basis,
        compelled,
        decided_by: decidedBy.trim(),
        disclosed_at: atNow ? sentNow.at("disclosed") : disclosedAt.at,
        told,
        ...(toldWhen
          ? { told_at: toldNow ? sentNow.at("told") : toldWhen.at }
          : { not_told_because: notToldBecause.trim(), review_on: reviewOn }),
      };
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/disclosures`,
        { disclosure },
        undefined,
        { idempotencyKey },
      );
      if (atVisit !== visit) return;
      sentNow.answered(res.status, res.body);
      // Only the treating team decides not to tell (decided 2026-12-09): the service refuses anyone else, and the
      // form says why rather than a bare "not allowed". What was typed stays, so it can be recorded as told instead.
      if (
        res.status === 403 &&
        !alreadyWritten(res.status, res.body) &&
        told !== "yes"
      ) {
        message = TEXT.dcTreatingTeamOnly;
        return;
      }
      if (await answered(res)) {
        what = to = why = decidedBy = at = toldAt = "";
        atInstant = toldInstant = undefined;
        notToldBecause = reviewOn = "";
        basis = told = "";
        compelled = atNow = toldNow = false;
        idempotencyKey = newIdempotencyKey();
      }
    });
  }

  async function step(event: SubmitEvent, d: Listed) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      if (acting?.kind === "error") {
        if (!reason.trim()) {
          message = TEXT.rfWhyNeeded;
          return;
        }
        const res = await call(
          "POST",
          `/api/patients/${forId}/disclosures/${d.id}/entered-in-error`,
          { expected_version: d.version, reason: reason.trim() },
        );
        if (atVisit !== visit) return;
        if (await answered(res)) clearActing();
        return;
      }
      if (!laterNow && !laterAt) {
        message = TEXT.rfUnanswered.replace("{fields}", TEXT.dcToldAt);
        return;
      }
      const t = typedInstant(laterAt, entryZone, laterInstant, laterNow);
      if ("problem" in t) {
        message = t.problem;
        return;
      }
      const res = await call(
        "POST",
        `/api/patients/${forId}/disclosures/${d.id}/told`,
        { expected_version: d.version, told_at: t.at },
      );
      if (atVisit !== visit) return;
      if (await answered(res)) clearActing();
    });
  }
</script>

{#if loaded || loadProblem}
  <section aria-labelledby="disclosures-h">
    <h2 id="disclosures-h">{TEXT.dcTitle}</h2>
    <p role="note">{TEXT.dcIntro}</p>
    {#if loadProblem}
      <p><strong>{loadProblem}</strong></p>
    {:else if loaded}
      {#if loaded.length === 0}
        <p>{TEXT.dcNone}</p>
      {:else}
        <ul>
          {#each loaded as d (d.id)}
            {const x = $derived(d.disclosure)}
            <li>
              <strong>{x.to}</strong> · {x.what} · {(
                TEXT.dcBasisWords as Record<string, string>
              )[x.basis] ?? x.basis}
              {#if x.compelled}· {TEXT.dcCompelledShort}{/if}
              · {when(x.disclosed_at)} · {x.decided_by} · {x.why}
              <br />{toldText(x)}
              {#if d.from_merged_record}· {TEXT.refusalFromMerged}{/if}
              {#if d.state === "entered-in-error"}
                · {TEXT.anEnteredInError}
              {:else}
                {#if x.told !== "yes"}
                  <button
                    type="button"
                    onclick={() => {
                      acting = { id: d.id, version: d.version, kind: "told" };
                      laterAt = "";
                      laterInstant = undefined;
                      laterNow = false;
                      message = null;
                    }}
                  >
                    {TEXT.dcTell}
                  </button>
                {/if}
                <button
                  type="button"
                  onclick={() => {
                    acting = { id: d.id, version: d.version, kind: "error" };
                    reason = "";
                    message = null;
                  }}
                >
                  {TEXT.rfError}
                </button>
                {#if acting?.id === d.id && acting.version === d.version}
                  <form onsubmit={(e) => step(e, d)}>
                    {#if acting.kind === "told"}
                      <SiteTimeInput
                        id="dc-later"
                        label={TEXT.dcToldAt}
                        zone={entryZone}
                        bind:value={laterAt}
                        bind:instant={laterInstant}
                        bind:now={laterNow}
                      />
                    {:else}
                      <label for="dc-reason">{TEXT.rfErrorWhy}</label>
                      <input
                        id="dc-reason"
                        bind:value={reason}
                        autocomplete="off"
                      />
                    {/if}
                    <button type="submit" disabled={busy.on}>
                      {TEXT.rfSaveChange}
                    </button>
                    <button type="button" onclick={() => (acting = null)}>
                      {TEXT.rfCancel}
                    </button>
                  </form>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
      <h3>{TEXT.dcRecord}</h3>
      <form onsubmit={record}>
        <label for="dc-what">{TEXT.dcWhat}</label>
        <input id="dc-what" bind:value={what} autocomplete="off" />
        <label for="dc-to">{TEXT.dcTo}</label>
        <input id="dc-to" bind:value={to} autocomplete="off" />
        <label for="dc-why">{TEXT.dcWhy}</label>
        <input id="dc-why" bind:value={why} autocomplete="off" />
        <label for="dc-basis">{TEXT.dcBasis}</label>
        <select id="dc-basis" bind:value={basis}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each BASES as b (b)}
            <option value={b}>{TEXT.dcBasisWords[b]}</option>
          {/each}
        </select>
        <label>
          <input type="checkbox" bind:checked={compelled} />
          {TEXT.dcCompelled}
        </label>
        <label for="dc-decided">{TEXT.dcDecidedBy}</label>
        <input id="dc-decided" bind:value={decidedBy} autocomplete="off" />
        <SiteTimeInput
          id="dc-at"
          label={TEXT.dcDisclosedAt}
          zone={entryZone}
          bind:value={at}
          bind:instant={atInstant}
          bind:now={atNow}
        />
        <label for="dc-told">{TEXT.dcTold}</label>
        <select id="dc-told" bind:value={told}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each TOLD as t (t)}
            <option value={t}>{TEXT.dcToldWords[t]}</option>
          {/each}
        </select>
        {#if told === "yes"}
          <SiteTimeInput
            id="dc-told-at"
            label={TEXT.dcToldAt}
            zone={entryZone}
            bind:value={toldAt}
            bind:instant={toldInstant}
            bind:now={toldNow}
          />
        {:else if told !== ""}
          <label for="dc-not-told">{TEXT.dcNotToldBecause}</label>
          <input
            id="dc-not-told"
            bind:value={notToldBecause}
            autocomplete="off"
          />
          <label for="dc-review">{TEXT.dcReviewOn}</label>
          <input id="dc-review" type="date" bind:value={reviewOn} />
        {/if}
        <button type="submit" disabled={busy.on}>{TEXT.dcSave}</button>
      </form>
    {/if}
    <Said bind:message />
  </section>
{/if}

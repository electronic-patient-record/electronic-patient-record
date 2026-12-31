<script lang="ts">
  import {
    allAnswered,
    loadUnreviewed,
    REVIEW_QUESTIONS,
    type Grant,
    type ReviewAnswers,
  } from "#lib/break-glass.js";
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "#lib/api.js";
  import {
    closedBecause,
    handle,
    written,
    type WriteMessage,
  } from "#lib/answers.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import { siteWhenText } from "#lib/access-log.js";
  import { TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";
  import DataAge from "#lib/DataAge.svelte";
  import DrillMark from "#lib/DrillMark.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";

  const busy = new Busy();
  const read = new ListRead();
  let grants = $state<Grant[] | null>(null);
  let limit = $state(50);
  // The service says when the list was cut short; an older API says nothing, so a full list counts as cut.
  let more = $state(false);
  let siteZone = $state<string | undefined>(undefined);
  let message = $state<WriteMessage | null>(null);
  // What the open form says, beside its button: the list can be long, and the top of the page out of sight.
  let formMessage = $state<WriteMessage | null>(null);
  let open = $state<string | null>(null);
  // Nothing is chosen for the reviewer: a verdict or an answer nobody gave must not be sent.
  let outcome = $state<"" | "appropriate" | "inappropriate">("");
  let answers = $state<Partial<ReviewAnswers>>({});
  let note = $state("");
  let idempotencyKey = newIdempotencyKey();
  let ticket = 0;
  let alive = true;

  async function load() {
    const mine = ++ticket;
    const res = await loadUnreviewed();
    if (!alive || mine !== ticket) return;
    if (read.keeps(res.status, grants !== null)) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      grants = null;
      start(null);
      message = TEXT[problem];
    } else if (res.status === 200) {
      grants = res.body.grants;
      limit = res.body.limit ?? 50;
      more = res.body.more ?? grants.length >= limit;
      siteZone = res.body.site_time_zone ?? undefined;
      if (open && !grants.some((g) => g.id === open)) {
        start(null);
        message = closedBecause(message, TEXT.glassAlready);
      }
    } else {
      grants = null;
      start(null);
      message = TEXT.error;
    }
  }
  $effect(() => {
    void load();
    return () => {
      alive = false;
      ticket++;
    };
  });

  /** Open the form on one grant, or close it: what was entered for another is never left in it. */
  function start(id: string | null) {
    open = id;
    formMessage = null;
    outcome = "";
    answers = {};
    note = "";
    idempotencyKey = newIdempotencyKey();
  }
  const questions = $derived({
    necessary: TEXT.glassNecessary,
    minimum_data: TEXT.glassMinimum,
    patient_told: TEXT.glassTold,
  });

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => recordNow());
  }

  async function recordNow() {
    if (!open) return;
    const said = allAnswered(answers);
    if (!outcome || !said) {
      formMessage = TEXT.glassReviewNeeded;
      return;
    }
    if (!note.trim()) {
      formMessage = TEXT.glassNoteNeeded;
      return;
    }
    const target = open;
    const res = await call(
      "POST",
      `/api/break-glass/reviews/${target}`,
      {
        outcome,
        note: note.trim(),
        answers: said,
      },
      undefined,
      { idempotencyKey },
    );
    if (!alive) return;
    const again = async () => {
      start(null);
      await load();
    };
    // Recorded, or by someone else: the form closes, so the page says it. Anything else leaves the form open.
    const closes = written(res.status, res.body) || res.status === 409;
    const say = (m: WriteMessage) => {
      if (closes) message = m;
      else formMessage = m;
    };
    await handle(res, say, {
      ok: { say: TEXT.glassReviewed, then: again },
      conflict: { say: TEXT.glassAlready, then: again },
      invalid: { say: TEXT.glassOwn },
    });
  }
</script>

<svelte:head><title>{TEXT.glassReviewTitle}</title></svelte:head>
<h1>{TEXT.glassReviewTitle}</h1>
<p>{TEXT.glassReviewIntro}</p>
<Said bind:message />
{#if read.at}
  <DataAge
    list
    lastRead={read.at}
    failed={read.failed}
    zone={siteZone}
    busy={busy.on}
    onagain={() => void busy.run(load)}
  />
{/if}
{#if grants !== null}
  {#if grants.length === 0}
    <p>{TEXT.glassReviewNone}</p>
  {:else}
    {#if more}<p role="status">
        {TEXT.glassReviewMore.replace("{n}", String(limit))}
      </p>{/if}
    <ul>
      {#each grants as g (g.id)}
        <li>
          <DrillMark drill={g.drill} />
          {#if g.overdue}<strong class="overdue">{TEXT.glassOverdue}</strong> ·{/if}
          {siteWhenText(g.granted_at, siteZone)} · {TEXT.glassBy}
          <code>{g.subject}</code>
          · {TEXT.glassFor} <code>{g.patient_id}</code>
          · {TEXT.glassUntil}
          {siteWhenText(g.expires_at, siteZone)}
          <p>{TEXT.glassWhy}: {g.reason}</p>
          {#if g.emergency}
            <dl aria-label={TEXT.glassAnswers}>
              <dt>{TEXT.glassThreat}</dt>
              <dd>{TEXT.glassThreats[g.emergency.threat]}</dd>
              <dt>{TEXT.glassTime}</dt>
              <dd>{TEXT.glassTimes[g.emergency.time_to_harm]}</dd>
              <dt>{TEXT.glassAsk}</dt>
              <dd>{TEXT.glassAsks[g.emergency.can_be_asked]}</dd>
              {#if g.emergency.asked_and_said}
                <dt>{TEXT.glassPatientSaid}</dt>
                <dd>{g.emergency.asked_and_said}</dd>
              {/if}
            </dl>
          {:else}
            <p>{TEXT.glassNotAsked}</p>
          {/if}
          <button disabled={busy.on} type="button" onclick={() => start(g.id)}>
            {TEXT.glassReview}
          </button>
          {#if open === g.id}
            <form onsubmit={record}>
              <label for="g-outcome">{TEXT.glassOutcome}</label>
              <select
                id="g-outcome"
                aria-describedby="g-outcome-hint"
                bind:value={outcome}
              >
                <option value="">{TEXT.raiseChoose}</option>
                <option value="appropriate">
                  {TEXT.glassOutcomes.appropriate}
                </option>
                <option value="inappropriate">
                  {TEXT.glassOutcomes.inappropriate}
                </option>
              </select>
              <p id="g-outcome-hint">{TEXT.glassOutcomeHint}</p>
              {#each REVIEW_QUESTIONS as q (q)}
                <fieldset>
                  <legend>{questions[q]}</legend>
                  {#each ["yes", "no", "not-known"] as const as a (a)}
                    <label>
                      <input
                        type="radio"
                        name="g-{q}"
                        value={a}
                        bind:group={answers[q]}
                      />
                      {TEXT.anKnown[a]}
                    </label>
                  {/each}
                </fieldset>
              {/each}
              <label for="g-note">{TEXT.glassNote}</label>
              <input id="g-note" bind:value={note} autocomplete="off" />
              <button disabled={busy.on} type="submit">
                {TEXT.glassRecord}
              </button>
              <Said bind:message={formMessage} />
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

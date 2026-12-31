<script lang="ts">
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "#lib/api.js";
  import { closedBecause, handle, type WriteMessage } from "#lib/answers.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import {
    overdue,
    reasonProblem,
    siteToday,
    sourceAnchor,
    TEAMS,
    loadTasks,
    type TaskItem,
  } from "#lib/tasks.js";
  import DataAge from "#lib/DataAge.svelte";
  import DrillMark from "#lib/DrillMark.svelte";
  import RuleSource from "#lib/RuleSource.svelte";
  import { ListRead } from "#lib/list-read.svelte.js";
  import { page } from "$app/state";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import Said from "#lib/Said.svelte";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const busy = new Busy();
  let team = $state<string>("clinician");
  const read = new ListRead();
  let items = $state<TaskItem[] | null>(null);
  let limit = $state(200);
  let more = $state(false);
  let zone = $state("UTC");
  let message = $state<WriteMessage | null>(null);
  // The task whose close form is open, bound to its version and key (AD-24, RV-17).
  let closing = $state<{ id: string; version: number; key: string } | null>(
    null,
  );
  let outcome = $state<"done" | "cancelled">("done");
  let reason = $state("");
  let reasonError = $state<string | null>(null);
  const today = $derived(siteToday(new Date(), zone));
  let ticket = 0;
  let visit = 0;

  async function load(keepMessage = false) {
    const forTeam = team;
    const mine = ++ticket;
    if (!keepMessage) message = null;
    const res = await loadTasks(forTeam);
    if (forTeam !== team || mine !== ticket) return;
    if (read.keeps(res.status, items !== null)) return;
    if (res.status === 403) {
      // The list is only for those who hold the team's role: never read as "no tasks".
      items = null;
      closing = null;
      message = TEXT.tkNotYours.replace(
        "{team}",
        TEXT.roleNames[forTeam as keyof typeof TEXT.roleNames] ?? forTeam,
      );
      return;
    }
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      items = null;
      closing = null;
      message = TEXT[problem];
    } else if (res.status === 200) {
      items = res.body.items;
      limit = res.body.limit;
      more = res.body.more;
      zone = res.body.site_time_zone;
      if (
        closing &&
        !items.some(
          (i) => i.id === closing?.id && i.version === closing?.version,
        )
      ) {
        closing = null;
        reason = "";
        reasonError = null;
        message = closedBecause(message, TEXT.tkChanged);
      }
    } else {
      items = null;
      closing = null;
      message = TEXT.error;
    }
  }
  $effect(() => {
    void team;
    untrack(() => {
      // Another team's tasks are never shown, or kept, under this one's name.
      visit++;
      items = null;
      closing = null;
      reason = "";
      reasonError = null;
      void load();
    });
    return () => {
      visit++;
      ticket++;
    };
  });

  function open(t: TaskItem) {
    closing =
      closing?.id === t.id && closing.version === t.version
        ? null
        : { id: t.id, version: t.version, key: newIdempotencyKey() };
    outcome = "done";
    reason = "";
    reasonError = null;
  }

  async function close(e: SubmitEvent, t: TaskItem) {
    e.preventDefault();
    const target = closing;
    if (!target || target.id !== t.id || target.version !== t.version) return;
    const why = reasonProblem(reason);
    if (why) {
      reasonError =
        why === "required" ? TEXT.tkReasonRequired : TEXT.tkReasonTooLong;
      return;
    }
    reasonError = null;
    await busy.run(async () => {
      const at = visit;
      const res = await call(
        "POST",
        `/api/tasks/${t.id}/close`,
        {
          expected_version: t.version,
          status: outcome,
          reason: reason.trim(),
        },
        undefined,
        { idempotencyKey: target.key },
      );
      if (at !== visit) return;
      const again = async () => {
        closing = null;
        await load(true);
      };
      // 409, or 422 for one closed meanwhile: someone else changed it. Read the list again to show what is true now.
      const changed = { say: TEXT.tkChanged, then: again };
      await handle(res, (m) => (message = m), {
        ok: { say: TEXT.tkClosed, then: again },
        conflict: changed,
        invalid: changed,
      });
    });
  }
</script>

<svelte:head><title>{TEXT.tkTitle}</title></svelte:head>
<h1>{TEXT.tkTitle}</h1>
<p>{TEXT.tkIntro}</p>
<form
  onsubmit={(e) => {
    e.preventDefault();
    void load();
  }}
>
  <label for="t-team">{TEXT.tkTeam}</label>
  <select id="t-team" bind:value={team}>
    {#each TEAMS as t (t)}
      <option value={t}>{TEXT.roleNames[t]}</option>
    {/each}
  </select>
  <button type="submit" disabled={busy.on}>{TEXT.tkShow}</button>
</form>
<Said bind:message />
{#if read.at}
  <DataAge
    list
    lastRead={read.at}
    failed={read.failed}
    {zone}
    busy={busy.on}
    onagain={() => void busy.run(() => load())}
  />
{/if}
{#if items !== null}
  {#if items.length === 0}
    <p>{TEXT.tkNone}</p>
  {:else}
    <p>{TEXT.tkCount.replace("{n}", String(items.length))}</p>
    {#if more}
      <p>{TEXT.tkMore.replace("{n}", String(limit))}</p>
    {/if}
    <ul>
      {#each items as t (t.id)}
        <li>
          <DrillMark drill={t.drill} />
          <strong>{t.title}</strong>
          <p>
            {overdue(t.due_on, today)
              ? TEXT.tkOverdue.replace("{day}", ltr(t.due_on))
              : TEXT.tkDue.replace("{day}", ltr(t.due_on))}
            · {TEXT.tkFrom[t.source.kind]}
            {#if t.reminded_on}
              · {TEXT.tkReminded.replace("{day}", ltr(t.reminded_on))}{/if}
          </p>
          <RuleSource
            rule={t.rule}
            version={t.rule_version}
            source={t.rule_source}
          />
          <a
            href={localizePath(
              `/patients/${t.patient_id}${sourceAnchor(t.source.kind)}`,
              locale,
            )}
          >
            {TEXT.tkOpen}
          </a>
          <button
            type="button"
            disabled={busy.on}
            aria-expanded={closing?.id === t.id &&
              closing.version === t.version}
            onclick={() => open(t)}
          >
            {TEXT.tkCloseLegend}
          </button>
          {#if closing?.id === t.id && closing.version === t.version}
            <form onsubmit={(e) => void close(e, t)}>
              <fieldset>
                <legend>{TEXT.tkCloseLegend}</legend>
                <label>
                  <input
                    type="radio"
                    name="t-outcome-{t.id}"
                    value="done"
                    bind:group={outcome}
                  />
                  {TEXT.tkDone}
                </label>
                <label>
                  <input
                    type="radio"
                    name="t-outcome-{t.id}"
                    value="cancelled"
                    bind:group={outcome}
                  />
                  {TEXT.tkCancel}
                </label>
              </fieldset>
              <label for="t-reason-{t.id}">{TEXT.tkReason}</label>
              <textarea
                id="t-reason-{t.id}"
                rows="2"
                bind:value={reason}
                aria-invalid={reasonError !== null}
                aria-describedby={reasonError
                  ? `t-reason-error-${t.id}`
                  : undefined}></textarea>
              {#if reasonError}<p id="t-reason-error-{t.id}">
                  {reasonError}
                </p>{/if}
              <button type="submit" disabled={busy.on}>{TEXT.tkSave}</button>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

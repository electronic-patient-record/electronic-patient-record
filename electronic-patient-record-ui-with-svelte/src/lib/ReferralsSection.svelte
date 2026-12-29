<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  // Referrals (CA-3): the list, the form to send one, and the steps the service says may follow. The
  // service decides who may take a step (the sender of a referral is the referrer, anyone else with
  // access the recipient), so a button for the other party's step is answered with a refusal, not hidden.
  // A cancellation is a request until the recipient confirms it. Text from the referral is shown as text.
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { call } from "./api.js";
  import { created, handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import { siteWhenText } from "./access-log.js";
  import {
    PRIORITIES,
    PROVISIONAL,
    loadReferrals,
    missedText,
    type NextEvent,
    type Priority,
    type StoredReferral,
  } from "./referrals.js";
  import { TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import SuspicionView from "./SuspicionView.svelte";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    siteZone = "UTC",
    entryZone = undefined,
    refresh = null,
  }: {
    patientId: string;
    siteZone?: string;
    entryZone?: string;
    refresh?: unknown;
  } = $props();

  let status = $state<number | null>(null);
  let rows = $state<StoredReferral[]>([]);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);
  let message = $state<WriteMessage | null>(null);
  let recipient = $state("");
  let reason = $state("");
  let question = $state("");
  let priority = $state<Priority>("routine");
  // Made earlier and typed now (CA-9): the wait for an answer counts from when it was made.
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  // One key per referral form; a new one after each success (OF-1).
  let idempotencyKey = newIdempotencyKey();
  // The one step being filled in, on one referral (bound to id + version, AD-24).
  let open = $state<{ id: string; version: number; next: NextEvent } | null>(
    null,
  );
  let note = $state("");
  // Why an appointment was missed: nothing is chosen for the person who records it.
  let why = $state("");

  // A late answer for the patient the page has moved away from is dropped.
  let ticket = 0;
  let visit = 0;
  let forPatient: string | null = null;

  function clear() {
    recipient = reason = question = lateWhen = lateInstant = "";
    priority = "routine";
    late = false;
    lateSource = "downtime";
    idempotencyKey = newIdempotencyKey();
    open = null;
    note = "";
    why = "";
    message = null;
  }

  async function load() {
    const mine = ++ticket;
    const forId = patientId;
    const res = await loadReferrals(forId);
    if (mine !== ticket || forId !== patientId) return;
    status = res.status;
    unseen = res.may_write === true;
    rows = res.referrals ?? [];
    if (
      open &&
      !rows.some(
        (r) =>
          r.id === open!.id &&
          r.version === open!.version &&
          r.next.some((n) => n.event === open!.next.event),
      )
    ) {
      open = null;
      note = "";
      why = "";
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
    status = null;
    unseen = false;
    rows = [];
    open = null;
    note = "";
    why = "";
    void load();
  });
  $effect(() => () => {
    visit++;
    ticket++;
  });

  async function settle(res: { status: number; body: unknown }, ok: string) {
    await handle(res, (m) => (message = m), {
      ok: {
        say: ok,
        then: async () => {
          open = null;
          note = "";
          await load();
        },
      },
      conflict: {
        say: TEXT.referralChanged,
        then: async () => {
          open = null;
          await load();
        },
      },
    });
  }

  async function send(event: SubmitEvent) {
    event.preventDefault();
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : null;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/referrals`,
        {
          referral: {
            recipient: recipient.trim(),
            reason: reason.trim(),
            question: question.trim(),
            priority,
            ...(lateEntry ? { late_entry: lateEntry.entry } : {}),
          },
        },
        undefined,
        { idempotencyKey },
      );
      if (atVisit !== visit) return;
      if (created(res.status, res.body)) {
        recipient = reason = question = lateWhen = lateInstant = "";
        priority = "routine";
        late = false;
        lateSource = "downtime";
        idempotencyKey = newIdempotencyKey();
      }
      await settle(res, TEXT.referralSent);
    });
  }

  function start(r: StoredReferral, next: NextEvent) {
    message = null;
    note = "";
    why = "";
    // A step with no note and no reason is sent at once; one that needs either opens its field first.
    if (next.needs_note || next.reasons?.length)
      open = { id: r.id, version: r.version, next };
    else void step(r, next);
  }

  async function step(r: StoredReferral, next: NextEvent) {
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/referrals/${r.id}/events`,
        {
          event: next.event,
          expected_version: r.version,
          note: next.needs_note ? note.trim() : undefined,
          reason: next.reasons?.length ? why : undefined,
        },
      );
      if (atVisit !== visit) return;
      await settle(res, TEXT.referralStepDone);
    });
  }
</script>

<section aria-labelledby="referrals-h">
  <h2 id="referrals-h">{TEXT.referralsTitle}</h2>
  {#if status === null}
    <p>{TEXT.loading}</p>
  {:else if unseen}
    <WriteUnseen />
  {:else if status === 403}
    <p>{TEXT.referralsNotShown}</p>
  {:else if status !== 200}
    <p>{TEXT.referralsCouldNot}</p>
  {:else}
    {#if rows.length === 0}
      <p>{TEXT.referralsNone}</p>
    {:else}
      <ul>
        {#each rows as r (r.id)}
          <li>
            <strong>
              {TEXT.referralTo.replace("{recipient}", r.referral.recipient)}
            </strong>
            · {TEXT.referralPriorities[r.referral.priority]}
            · {TEXT.referralStates[r.state]}
            · {siteWhenText(r.recorded_at, siteZone)}
            {#if r.patient_id !== patientId}· {TEXT.refusalFromMerged}{/if}
            {#if PROVISIONAL.includes(r.state)}
              <p role="note">{TEXT.referralProvisional}</p>
            {/if}
            {#if r.state === "no-show"}
              <p>{missedText(r)}</p>
            {/if}
            {#if r.referral.late_entry}
              <p data-testid="late-entry">
                {lateEntryText(r.referral.late_entry)}
              </p>
            {/if}
            <p>{TEXT.referralReason}: {r.referral.reason}</p>
            <p>{TEXT.referralQuestion}: {r.referral.question}</p>
            <SuspicionView
              {patientId}
              referralId={r.id}
              {siteZone}
              {entryZone}
            />
            <WrittenUnseen of={r} />
            {#each r.next as n (n.event)}
              <button
                disabled={busy.on}
                type="button"
                onclick={() => start(r, n)}
              >
                {TEXT.referralEvents[
                  n.event as keyof typeof TEXT.referralEvents
                ] ?? n.event}
                ({TEXT.referralBy.replace("{by}", TEXT.referralRoles[n.by])})
              </button>
            {/each}
            {#if open && open.id === r.id && open.version === r.version}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  if (open) void step(r, open.next);
                }}
              >
                {#if open.next.reasons?.length}
                  <label for="ref-why-{r.id}">{TEXT.referralMissedWhy}</label>
                  <select id="ref-why-{r.id}" bind:value={why} required>
                    <option value="">{TEXT.referralMissedChoose}</option>
                    {#each open.next.reasons as given (given.code)}
                      <option value={given.code}>{given.words}</option>
                    {/each}
                  </select>
                {/if}
                {#if open.next.needs_note}
                  <label for="ref-note-{r.id}">{TEXT.referralNote}</label>
                  <input
                    id="ref-note-{r.id}"
                    bind:value={note}
                    required
                    maxlength="2000"
                    autocomplete="off"
                  />
                {/if}
                <button disabled={busy.on} type="submit">
                  {TEXT.referralEvents[
                    open.next.event as keyof typeof TEXT.referralEvents
                  ] ?? open.next.event}
                </button>
              </form>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if status === 200 || unseen}
    <form onsubmit={send}>
      <label for="ref-recipient">{TEXT.referralRecipient}</label>
      <input
        id="ref-recipient"
        bind:value={recipient}
        required
        maxlength="200"
        autocomplete="off"
      />
      <label for="ref-reason">{TEXT.referralReason}</label>
      <input
        id="ref-reason"
        bind:value={reason}
        required
        maxlength="2000"
        autocomplete="off"
      />
      <label for="ref-question">{TEXT.referralQuestion}</label>
      <input
        id="ref-question"
        bind:value={question}
        required
        maxlength="2000"
        autocomplete="off"
      />
      <label for="ref-priority">{TEXT.referralPriority}</label>
      <select id="ref-priority" bind:value={priority}>
        {#each PRIORITIES as p (p)}
          <option value={p}>{TEXT.referralPriorities[p]}</option>
        {/each}
      </select>
      <label>
        <input type="checkbox" bind:checked={late} />
        {TEXT.allergyLate}
      </label>
      {#if late}
        <SiteTimeInput
          id="ref-late-when"
          label={TEXT.allergyLateWhen}
          zone={entryZone}
          past
          bind:value={lateWhen}
          bind:instant={lateInstant}
        />
        <label for="ref-late-source">{TEXT.allergyLateSource}</label>
        <select id="ref-late-source" bind:value={lateSource}>
          {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
            <option value={k}>{v}</option>
          {/each}
        </select>
      {/if}
      <button disabled={busy.on} type="submit">{TEXT.referralSend}</button>
    </form>
  {/if}
  <Said bind:message />
</section>

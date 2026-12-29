<script lang="ts">
  import { untrack } from "svelte";
  import { Busy } from "#lib/busy.svelte.js";
  // A patient asks for a vital sign in their own record to be corrected, sees the state of each
  // request, withdraws one before it is decided, and states that they disagree with a refusal (RC-4,
  // H-035). The purpose is `patient-access`. Who is asking is the token. A statement is kept as
  // written and shown as text.
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { siteWhenText } from "./access-log.js";
  import {
    aboutText,
    askBody,
    disagreeBody,
    dueText,
    loadAmendments,
    ownStepsFor,
    stateText,
    targetLines,
    type AmendmentView,
    type TargetKind,
  } from "./amendments.js";
  import {
    allergyLine,
    loadAllergies,
    type StoredAllergy,
  } from "./allergies.js";
  import { TEXT } from "./i18n.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import {
    loadObservations,
    vitalLine,
    type StoredObservation,
  } from "./vitals.js";
  import Said from "./Said.svelte";

  const PURPOSE = "patient-access";
  const busy = new Busy();
  // A proxy may not ask for a correction (the API answers 403): its words speak of the person, not "your record".
  let {
    patientId,
    siteZone = "UTC",
    proxy = false,
  }: { patientId: string; siteZone?: string; proxy?: boolean } = $props();

  let status = $state<number | null>(null);
  let rows = $state<AmendmentView[]>([]);
  let readings = $state<StoredObservation[] | null>(null);
  let allergies = $state<StoredAllergy[] | null>(null);
  let message = $state<WriteMessage | null>(null);

  let reading = $state("");
  let text = $state("");
  // One request: sent again after its answer was lost, it is the same sending (OF-1, H-043).
  let idempotencyKey = newIdempotencyKey();
  let stating = $state<{ id: string; version: number } | null>(null);
  let statement = $state("");
  let ticket = 0;
  let visit = 0;

  const standing = $derived(
    (readings ?? []).filter((o) => o.status !== "entered-in-error"),
  );
  const standingAllergies = $derived(
    (allergies ?? []).filter((a) => a.allergy.status !== "entered-in-error"),
  );
  const lines = $derived(
    targetLines(readings ?? [], allergies ?? [], siteZone),
  );

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const [a, o, g] = await Promise.all([
      loadAmendments(forId, { purpose: PURPOSE }),
      loadObservations(forId, { purpose: PURPOSE }),
      loadAllergies(forId, PURPOSE),
    ]);
    if (forId !== patientId || mine !== ticket) return;
    status = a.status;
    rows = a.amendments ?? [];
    readings = o.observations;
    allergies = g.data?.allergies ?? null;
    if (
      stating &&
      !rows.some((r) => r.id === stating?.id && r.version === stating?.version)
    ) {
      stating = null;
      statement = "";
    }
  }
  // The page may hand the same patient again in a new object (a background look): only another patient counts (CQ-67).
  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    visit++;
    status = null;
    rows = [];
    readings = null;
    allergies = null;
    reading = "";
    text = "";
    stating = null;
    statement = "";
    message = null;
    idempotencyKey = newIdempotencyKey();
    untrack(() => void load());
    return () => {
      visit++;
      ticket++;
    };
  });

  async function ask(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      // The choice is `kind:id`.
      const [kind, id] = reading.split(":") as [TargetKind, string];
      const found =
        kind === "Observation"
          ? standing.find((x) => x.id === id)
          : standingAllergies.find((x) => x.id === id);
      const built = askBody(
        found ? { kind, id: found.id, version: found.version } : null,
        text,
      );
      if (!built.ok) {
        message = built.problem;
        return;
      }
      const at = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/amendments`,
        built.body,
        PURPOSE,
        { idempotencyKey },
      );
      if (at !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.askSent,
          then: async () => {
            reading = text = "";
            idempotencyKey = newIdempotencyKey();
            await load();
          },
        },
        conflict: { say: TEXT.amendConflict },
      });
    });
  }

  async function step(
    a: AmendmentView,
    body: Record<string, unknown>,
    done: string,
  ) {
    await busy.run(async () => {
      message = null;
      const at = visit;
      const forId = patientId;
      const res = await call(
        "PUT",
        `/api/patients/${forId}/amendments/${a.id}`,
        body,
        PURPOSE,
      );
      if (at !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: done,
          then: async () => {
            stating = null;
            statement = "";
            await load();
          },
        },
        conflict: { say: TEXT.amendConflict },
      });
    });
  }

  async function disagree(event: SubmitEvent, a: AmendmentView) {
    event.preventDefault();
    const built = disagreeBody(a.version, statement);
    if (!built.ok) {
      message = built.problem;
      return;
    }
    await step(a, built.body, TEXT.amendDone);
  }
</script>

<h3 id="ask-h-{patientId}">{TEXT.askTitle}</h3>
{#if status === null}
  <p>{TEXT.loading}</p>
{:else if status === 403}
  <p>{proxy ? TEXT.askNotAvailableProxy : TEXT.askNotAvailable}</p>
{:else if status !== 200}
  <p>{TEXT.askCouldNot}</p>
{:else}
  <p>{TEXT.askIntro}</p>
  {#if standing.length + standingAllergies.length === 0}
    <p>{TEXT.askNoReadings}</p>
  {:else}
    <form onsubmit={ask}>
      <label for="ask-r-{patientId}">{TEXT.askReading}</label>
      <select id="ask-r-{patientId}" bind:value={reading}>
        <option value=""></option>
        {#if standing.length}
          <optgroup label={TEXT.askReadingGroup}>
            {#each standing as o (o.id)}
              <option value={`Observation:${o.id}`}>
                {vitalLine(o, siteZone)}
              </option>
            {/each}
          </optgroup>
        {/if}
        {#if standingAllergies.length}
          <optgroup label={TEXT.askAllergyGroup}>
            {#each standingAllergies as g (g.id)}
              <option value={`AllergyIntolerance:${g.id}`}>
                {allergyLine(g)}
              </option>
            {/each}
          </optgroup>
        {/if}
      </select>
      <label for="ask-t-{patientId}">{TEXT.askText}</label>
      <textarea id="ask-t-{patientId}" bind:value={text}></textarea>
      <button type="submit" disabled={busy.on}>{TEXT.askSubmit}</button>
    </form>
  {/if}
  <h4>{TEXT.askYours}</h4>
  {#if rows.length === 0}
    <p>{TEXT.askNone}</p>
  {:else}
    <ul>
      {#each rows as a (a.id)}
        {const s = $derived(a.request.state)}
        <li>
          <strong>
            {TEXT.askAboutReading.replace("{reading}", aboutText(a, lines))}
          </strong>
          · {siteWhenText(a.request.received_at, siteZone)}
          <p>{a.request.text}</p>
          <p>{stateText(s)} {dueText(a, siteZone)}</p>
          {#if s.state === "denied"}
            <p>{TEXT.askReasonGiven} {s.reason}</p>
            {#if s.disagreement}<p>
                {TEXT.askYourStatement}
                {s.disagreement}
              </p>{/if}
          {/if}
          {#each ownStepsFor(a) as st (st)}
            {#if st === "withdraw"}
              <button
                type="button"
                disabled={busy.on}
                onclick={() =>
                  step(
                    a,
                    { expected_version: a.version, step: "withdraw" },
                    TEXT.askWithdrawn,
                  )}
              >
                {TEXT.askWithdraw}
              </button>
            {:else if stating?.id === a.id && stating.version === a.version}
              <form onsubmit={(e) => disagree(e, a)}>
                <label for="ask-s-{a.id}">{TEXT.askDisagreeLabel}</label>
                <textarea id="ask-s-{a.id}" bind:value={statement}></textarea>
                <button type="submit" disabled={busy.on}>
                  {TEXT.askDisagreeSend}
                </button>
                <button type="button" onclick={() => (stating = null)}>
                  {TEXT.amendCancel}
                </button>
              </form>
            {:else}
              <button
                type="button"
                onclick={() => (
                  (stating = { id: a.id, version: a.version }),
                  (statement = ""),
                  (message = null)
                )}
              >
                {TEXT.askDisagree}
              </button>
            {/if}
          {/each}
        </li>
      {/each}
    </ul>
  {/if}
{/if}
<Said bind:message />

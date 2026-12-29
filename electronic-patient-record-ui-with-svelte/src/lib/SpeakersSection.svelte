<script lang="ts">
  // Who speaks for a person who cannot, for a decision (RF-9; UNREVIEWED wording): an attorney, a guardian or deputy, a
  // court, each parent apart, a relative with no power, or nobody. Nothing here decides who wins. A power is shown as one
  // only when someone saw its paper; one only said to exist is shown as claimed and not a power. A relative's word is a
  // source. Two people who disagree are two entries, and where powers that were seen disagree the page says so. A change
  // is a new version; one entered in error stays and counts for nothing (a clinician's act: the API refuses anyone else).
  // Shown only when the API lets the reader list them.
  import { Busy } from "#lib/busy.svelte.js";
  import {
    lateEntryFromForm,
    lateEntryText,
    type LateSource,
  } from "./allergies.js";
  import { call, mayWrite } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import { TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import {
    loadSpeakers,
    type Listed,
    type Paper,
    type Role,
    type Says,
    type Speaker,
    type Summary,
  } from "./speakers.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
    entryZone = undefined,
  }: {
    patientId: string;
    refresh?: string | null;
    // The zone a typed time is read in; none when the operator set none (CQ-48).
    entryZone?: string;
  } = $props();
  let ticket = 0;

  const ROLES: Role[] = [
    "attorney",
    "guardian",
    "court",
    "parent",
    "relative",
    "nobody",
  ];
  const PAPERS: Paper[] = ["original", "copy", "register", "not-seen"];
  const SAYS: Says[] = ["agrees", "refuses", "undecided"];
  const canHoldPower = (r: Role | "") =>
    r === "attorney" || r === "guardian" || r === "court" || r === "parent";

  let loaded = $state<{ speakers: Listed[]; summary: Summary } | null>(null);
  let loadProblem = $state<string | null>(null);
  let message = $state<WriteMessage | null>(null);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);

  let role = $state<Role | "">("");
  let name = $state("");
  let paper = $state<Paper | "">("");
  let seenBy = $state("");
  let covers = $state("");
  let views = $state<{ about: string; says: Says | "" }[]>([]);
  // Written down after it was said or seen (CA-9).
  let late = $state(false);
  let lateWhen = $state("");
  let lateInstant = $state("");
  let lateSource = $state<LateSource>("downtime");
  let idempotencyKey = newIdempotencyKey();
  const seen = $derived(
    paper === "original" || paper === "copy" || paper === "register",
  );

  let marking = $state<{ id: string; version: number } | null>(null);
  let why = $state("");
  let visit = 0;

  function clear() {
    role = paper = "";
    name = seenBy = covers = "";
    views = [];
    late = false;
    lateWhen = lateInstant = "";
    lateSource = "downtime";
    idempotencyKey = newIdempotencyKey();
  }

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadSpeakers(forId);
    if (forId !== patientId || mine !== ticket) return;
    unseen = mayWrite(res.status, res.body);
    if (res.status === 200 && res.body) {
      loaded = res.body;
      loadProblem = null;
      if (
        marking &&
        !res.body.speakers.some(
          (s) =>
            s.state !== "entered-in-error" &&
            s.id === marking?.id &&
            s.version === marking?.version,
        )
      ) {
        marking = null;
        why = "";
      }
    } else if (res.status === 403) {
      loaded = null;
      loadProblem = null;
      marking = null;
      why = "";
    } else {
      loaded = null;
      loadProblem = TEXT.wsUnreadable;
      marking = null;
      why = "";
    }
  }

  const forPatient = $derived(patientId);
  $effect(() => {
    void forPatient;
    visit++;
    clear();
    marking = null;
    why = "";
    message = null;
    return () => {
      visit++;
      ticket++;
    };
  });

  $effect(() => {
    void patientId;
    void refresh;
    loaded = null;
    loadProblem = null;
    unseen = false;
    marking = null;
    why = "";
    void load();
  });

  /** What an entry's power is, in words: seen, claimed and not a power, or none. */
  function powerText(s: Speaker): string {
    if (s.role === "relative") return TEXT.wsNoPower;
    if (s.role === "nobody") return "";
    if (s.paper === "not-seen" || !s.paper) return TEXT.wsClaimed;
    return TEXT.wsSeen
      .replace(
        "{paper}",
        (TEXT.wsPaperWords as Record<string, string>)[s.paper] ?? s.paper,
      )
      .replace("{by}", s.seen_by ?? "");
  }

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => recordNow());
  }

  async function recordNow() {
    message = null;
    const power = canHoldPower(role);
    const unanswered = [
      [role, TEXT.wsRole],
      [role === "nobody" ? "set" : name.trim(), TEXT.wsName],
      [power ? paper : "set", TEXT.wsPaper],
      [power && seen ? seenBy.trim() : "set", TEXT.wsSeenBy],
      ...(role === "nobody"
        ? []
        : views.flatMap((v) => [
            [v.about.trim(), TEXT.wsAbout],
            [v.says, TEXT.wsSays],
          ])),
    ]
      .filter(([v]) => v === "")
      .map(([, label]) => label);
    if (unanswered.length > 0) {
      message = TEXT.rfUnanswered.replace(
        "{fields}",
        [...new Set(unanswered)].join(", "),
      );
      return;
    }
    const lateEntry = late
      ? lateEntryFromForm(lateWhen, entryZone, lateInstant, lateSource)
      : null;
    if (lateEntry && "problem" in lateEntry) {
      message = lateEntry.problem;
      return;
    }
    const speaker = {
      role,
      ...(role !== "nobody" ? { name: name.trim() } : {}),
      ...(power ? { paper } : {}),
      ...(power && seen ? { seen_by: seenBy.trim() } : {}),
      ...(power && seen && covers.trim() ? { covers: covers.trim() } : {}),
      views:
        role === "nobody"
          ? []
          : views.map((v) => ({ about: v.about.trim(), says: v.says })),
      ...(lateEntry ? { late_entry: lateEntry.entry } : {}),
    };
    const at = visit;
    const forId = patientId;
    const res = await call(
      "POST",
      `/api/patients/${forId}/speakers`,
      { speaker },
      undefined,
      { idempotencyKey },
    );
    if (at !== visit) return;
    await handle(res, (m) => (message = m), {
      ok: {
        say: TEXT.rfSaved,
        then: async () => {
          clear();
          await load();
        },
      },
    });
  }

  async function markError(event: SubmitEvent, r: Listed) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      if (!why.trim()) {
        message = TEXT.rfWhyNeeded;
        return;
      }
      const at = visit;
      const forId = patientId;
      const res = await call("PUT", `/api/patients/${forId}/speakers/${r.id}`, {
        speaker: r.speaker,
        expected_version: r.version,
        state: "entered-in-error",
        reason: why.trim(),
      });
      if (at !== visit) return;
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.rfSaved,
          then: async () => {
            marking = null;
            why = "";
            await load();
          },
        },
        conflict: {
          say: TEXT.rfChanged,
          then: async () => {
            marking = null;
            await load();
          },
        },
      });
    });
  }
</script>

{#if loaded || loadProblem || unseen}
  <section aria-labelledby="speakers-h">
    <h2 id="speakers-h">{TEXT.wsTitle}</h2>
    <p role="note">{TEXT.wsIntro}</p>
    {#if loadProblem}
      <!-- Louder than "none recorded", but not an alert: the page keeps those for what the reader just did. -->
      <p><strong>{loadProblem}</strong></p>
    {:else if loaded}
      {#if loaded.summary.contradicts}
        <p><strong>{TEXT.wsContradicts}</strong></p>
      {/if}
      {#each loaded.summary.powers_disagree as d (d)}
        <p><strong>{TEXT.wsDisagree.replace("{about}", d)}</strong></p>
      {/each}
      {#if loaded.speakers.length === 0}
        <p>{TEXT.anNone}</p>
      {:else}
        <ul>
          {#each loaded.speakers as r (r.id)}
            <li>
              <strong>
                {(TEXT.wsRoleWords as Record<string, string>)[r.speaker.role]}
              </strong>
              {#if r.speaker.name}· {r.speaker.name}{/if}
              {#if powerText(r.speaker)}· {powerText(r.speaker)}{/if}
              {#if r.speaker.covers}· {TEXT.wsCovers}: {r.speaker.covers}{/if}
              {#if r.from_merged_record}· {TEXT.refusalFromMerged}{/if}
              <WrittenUnseen of={r} />
              {#if r.speaker.late_entry}
                <p data-testid="late-entry">
                  {lateEntryText(r.speaker.late_entry)}
                </p>
              {/if}
              {#if r.speaker.views.length > 0}
                <ul>
                  {#each r.speaker.views as v (v.about)}
                    <li>
                      {v.about}: {(TEXT.wsSaysWords as Record<string, string>)[
                        v.says
                      ]}
                    </li>
                  {/each}
                </ul>
              {/if}
              {#if r.state === "entered-in-error"}
                · {TEXT.anEnteredInError}
              {:else}
                <button
                  type="button"
                  onclick={() => {
                    marking = { id: r.id, version: r.version };
                    why = "";
                    message = null;
                  }}
                >
                  {TEXT.rfError}
                </button>
                {#if marking?.id === r.id && marking.version === r.version}
                  <form onsubmit={(e) => markError(e, r)}>
                    <label for="ws-why">{TEXT.rfErrorWhy}</label>
                    <input id="ws-why" bind:value={why} autocomplete="off" />
                    <button type="submit" disabled={busy.on}>
                      {TEXT.rfSaveChange}
                    </button>
                    <button type="button" onclick={() => (marking = null)}>
                      {TEXT.rfCancel}
                    </button>
                  </form>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {:else if unseen}
      <WriteUnseen />
    {/if}
    {#if loaded || unseen}
      <h3>{TEXT.wsRecord}</h3>
      <form onsubmit={record}>
        <label for="ws-role">{TEXT.wsRole}</label>
        <select id="ws-role" bind:value={role}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each ROLES as r (r)}
            <option value={r}>
              {(TEXT.wsRoleWords as Record<string, string>)[r]}
            </option>
          {/each}
        </select>
        {#if role !== "nobody"}
          <label for="ws-name">{TEXT.wsName}</label>
          <input id="ws-name" bind:value={name} autocomplete="off" />
        {/if}
        {#if canHoldPower(role)}
          <label for="ws-paper">{TEXT.wsPaper}</label>
          <select id="ws-paper" bind:value={paper}>
            <option value="" disabled>{TEXT.anChoose}</option>
            {#each PAPERS as p (p)}
              <option value={p}>
                {(TEXT.wsPaperWords as Record<string, string>)[p]}
              </option>
            {/each}
          </select>
          {#if seen}
            <label for="ws-seen-by">{TEXT.wsSeenBy}</label>
            <input id="ws-seen-by" bind:value={seenBy} autocomplete="off" />
            <label for="ws-covers">{TEXT.wsCoversLabel}</label>
            <input id="ws-covers" bind:value={covers} autocomplete="off" />
          {/if}
        {/if}
        {#if role !== "nobody" && role !== ""}
          {#each views as v, i (i)}
            <fieldset>
              <legend>{TEXT.wsView.replace("{n}", String(i + 1))}</legend>
              <label for={`ws-about-${i}`}>{TEXT.wsAbout}</label>
              <input
                id={`ws-about-${i}`}
                bind:value={v.about}
                autocomplete="off"
              />
              <label for={`ws-says-${i}`}>{TEXT.wsSays}</label>
              <select id={`ws-says-${i}`} bind:value={v.says}>
                <option value="" disabled>{TEXT.anChoose}</option>
                {#each SAYS as s (s)}
                  <option value={s}>
                    {(TEXT.wsSaysWords as Record<string, string>)[s]}
                  </option>
                {/each}
              </select>
              <button
                type="button"
                onclick={() => (views = views.filter((_, idx) => idx !== i))}
              >
                {TEXT.rfCancel}
              </button>
            </fieldset>
          {/each}
          <button
            type="button"
            onclick={() => (views = [...views, { about: "", says: "" }])}
          >
            {TEXT.wsAddView}
          </button>
        {/if}
        <label>
          <input type="checkbox" bind:checked={late} />
          {TEXT.allergyLate}
        </label>
        {#if late}
          <SiteTimeInput
            id="ws-late-when"
            label={TEXT.allergyLateWhen}
            zone={entryZone}
            past
            bind:value={lateWhen}
            bind:instant={lateInstant}
          />
          <label for="ws-late-source">{TEXT.allergyLateSource}</label>
          <select id="ws-late-source" bind:value={lateSource}>
            {#each Object.entries(TEXT.lateSources) as [k, v] (k)}
              <option value={k}>{v}</option>
            {/each}
          </select>
        {/if}
        <button type="submit" disabled={busy.on}>{TEXT.wsSave}</button>
      </form>
    {/if}
    <Said bind:message />
  </section>
{/if}

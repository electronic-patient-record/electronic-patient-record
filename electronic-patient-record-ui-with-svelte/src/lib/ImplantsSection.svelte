<script lang="ts">
  // Implants (OM-8; UNREVIEWED wording): record a device as found, list every one (removed and entered in error too),
  // record a removal, and mark one entered in error (a clinician's act: the API refuses anyone else). The MRI status is
  // asked for as recorded on the card, by the maker or by a radiology check; "not known" is an answer, and nothing here
  // infers one. Shown only when the API lets the reader list them.
  import { Busy } from "#lib/busy.svelte.js";
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey } from "./idempotency.js";
  import { ltr, TEXT } from "./i18n.js";
  import {
    implantLine,
    loadImplants,
    type ImplantList,
    type MriSafety,
    type StoredImplant,
  } from "./implants.js";
  import Said from "./Said.svelte";
  import WrittenUnseen from "./WrittenUnseen.svelte";
  import WriteUnseen from "./WriteUnseen.svelte";

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
  }: { patientId: string; refresh?: string | null } = $props();
  let ticket = 0;
  let visit = 0;
  let forPatient: string | null = null;

  const MRI: MriSafety[] = ["safe", "conditional", "unsafe", "not-known"];

  let loaded = $state<ImplantList | null>(null);
  let loadProblem = $state<string | null>(null);
  let message = $state<WriteMessage | null>(null);
  // The patient's refusal closes the list, and this reader may still record (OQ-DR14).
  let unseen = $state(false);

  let device = $state("");
  let udi = $state("");
  let site = $state("");
  let dayKnown = $state(true);
  let implantedOn = $state("");
  let notKnownBecause = $state("");
  let mri = $state<MriSafety | "">("");
  let conditions = $state("");
  let source = $state("");
  let idempotencyKey = newIdempotencyKey();

  let acting = $state<{
    id: string;
    version: number;
    kind: "remove" | "error";
  } | null>(null);
  let removedOn = $state("");
  let why = $state("");

  function clearActing() {
    acting = null;
    removedOn = "";
    why = "";
  }

  function clear() {
    device = udi = site = implantedOn = notKnownBecause = "";
    conditions = source = "";
    mri = "";
    dayKnown = true;
    idempotencyKey = newIdempotencyKey();
    clearActing();
    message = null;
  }

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await loadImplants(forId);
    if (forId !== patientId || mine !== ticket) return;
    unseen = res.may_write === true;
    if (res.data) {
      loaded = res.data;
      loadProblem = null;
      if (
        acting &&
        !res.data.implants.some(
          (s) =>
            s.id === acting!.id &&
            s.version === acting!.version &&
            s.state !== "entered-in-error" &&
            (acting!.kind !== "remove" || !s.implant.removed_on),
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
      loadProblem = TEXT.implantsLoadFailed;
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
    unseen = false;
    void load();
  });

  $effect(() => () => {
    visit++;
    ticket++;
  });

  /** The service's answer to a write, as the message to show; true when it was saved. */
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
        [device.trim(), TEXT.implantDevice],
        [site.trim(), TEXT.implantSite],
        [
          dayKnown ? implantedOn : notKnownBecause.trim(),
          dayKnown ? TEXT.implantOn : TEXT.implantOnNotKnown,
        ],
        [mri, TEXT.implantMriLabel],
        [
          mri === "conditional" ? conditions.trim() : "set",
          TEXT.implantConditions,
        ],
        [source.trim(), TEXT.implantSource],
      ]
        .filter(([v]) => v === "")
        .map(([, label]) => label);
      if (unanswered.length > 0) {
        message = TEXT.rfUnanswered.replace("{fields}", unanswered.join(", "));
        return;
      }
      const implant = {
        device: device.trim(),
        ...(udi.trim() ? { udi: udi.trim() } : {}),
        site: site.trim(),
        ...(dayKnown
          ? { implanted_on: implantedOn }
          : { implanted_on_not_known_because: notKnownBecause.trim() }),
        mri,
        ...(mri === "conditional" ? { mri_conditions: conditions.trim() } : {}),
        source: source.trim(),
      };
      const atVisit = visit;
      const forId = patientId;
      const res = await call(
        "POST",
        `/api/patients/${forId}/implants`,
        { implant },
        undefined,
        { idempotencyKey },
      );
      if (atVisit !== visit) return;
      if (await answered(res)) {
        device = udi = site = implantedOn = notKnownBecause = "";
        conditions = source = "";
        mri = "";
        dayKnown = true;
        idempotencyKey = newIdempotencyKey();
      }
    });
  }

  async function change(event: SubmitEvent, s: StoredImplant) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      const atVisit = visit;
      const forId = patientId;
      const error = acting?.kind === "error";
      if (error && !why.trim()) {
        message = TEXT.rfWhyNeeded;
        return;
      }
      if (!error && !removedOn) {
        message = TEXT.rfUnanswered.replace("{fields}", TEXT.implantRemovedOn);
        return;
      }
      const res = await call(
        "PUT",
        `/api/patients/${forId}/implants/${s.id}`,
        error
          ? {
              implant: s.implant,
              expected_version: s.version,
              state: "entered-in-error",
              reason: why.trim(),
            }
          : {
              implant: { ...s.implant, removed_on: removedOn },
              expected_version: s.version,
            },
      );
      if (atVisit !== visit) return;
      if (await answered(res)) {
        clearActing();
      }
    });
  }
</script>

{#if loaded || loadProblem || unseen}
  <section aria-labelledby="implants-h">
    <h2 id="implants-h">{TEXT.summaryImplants}</h2>
    <p role="note">{TEXT.implantsIntro}</p>
    {#if loadProblem}
      <p><strong>{loadProblem}</strong></p>
    {:else if loaded}
      {#if loaded.summary.mri_unsafe_in_place.length + loaded.summary.mri_not_known_in_place.length > 0}
        <p><strong>{TEXT.implantsMriCheck}</strong></p>
      {/if}
      {#if loaded.implants.length === 0}
        <p>{TEXT.implantsNoneRecorded}</p>
      {:else}
        <ul>
          {#each loaded.implants as s (s.id)}
            <li>
              {implantLine(s)}
              {#if s.implant.removed_on}· {TEXT.implantRemoved.replace(
                  "{day}",
                  ltr(s.implant.removed_on),
                )}{/if}
              {#if s.from_merged_record}· {TEXT.refusalFromMerged}{/if}
              <WrittenUnseen of={s} />
              {#if s.state === "entered-in-error"}
                · {TEXT.anEnteredInError}
              {:else}
                {#if !s.implant.removed_on}
                  <button
                    type="button"
                    onclick={() => {
                      acting = { id: s.id, version: s.version, kind: "remove" };
                      removedOn = "";
                      message = null;
                    }}
                  >
                    {TEXT.implantRemove}
                  </button>
                {/if}
                <button
                  type="button"
                  onclick={() => {
                    acting = { id: s.id, version: s.version, kind: "error" };
                    why = "";
                    message = null;
                  }}
                >
                  {TEXT.rfError}
                </button>
                {#if acting?.id === s.id && acting.version === s.version}
                  <form onsubmit={(e) => change(e, s)}>
                    {#if acting.kind === "remove"}
                      <label for="im-removed">{TEXT.implantRemovedOn}</label>
                      <input
                        id="im-removed"
                        type="date"
                        bind:value={removedOn}
                      />
                    {:else}
                      <label for="im-why">{TEXT.rfErrorWhy}</label>
                      <input id="im-why" bind:value={why} autocomplete="off" />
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
    {:else if unseen}
      <WriteUnseen />
    {/if}
    {#if loaded || unseen}
      <h3>{TEXT.implantRecord}</h3>
      <form onsubmit={record}>
        <label for="im-device">{TEXT.implantDevice}</label>
        <input id="im-device" bind:value={device} autocomplete="off" />
        <label for="im-udi">{TEXT.implantUdi}</label>
        <input id="im-udi" bind:value={udi} autocomplete="off" />
        <label for="im-site">{TEXT.implantSite}</label>
        <input id="im-site" bind:value={site} autocomplete="off" />
        <label>
          <input type="checkbox" bind:checked={dayKnown} />
          {TEXT.implantDayKnown}
        </label>
        {#if dayKnown}
          <label for="im-on">{TEXT.implantOn}</label>
          <input id="im-on" type="date" bind:value={implantedOn} />
        {:else}
          <label for="im-not-known">{TEXT.implantOnNotKnown}</label>
          <input
            id="im-not-known"
            bind:value={notKnownBecause}
            autocomplete="off"
          />
        {/if}
        <label for="im-mri">{TEXT.implantMriLabel}</label>
        <select id="im-mri" bind:value={mri}>
          <option value="" disabled>{TEXT.anChoose}</option>
          {#each MRI as m (m)}
            <option value={m}>{TEXT.implantMri[m]}</option>
          {/each}
        </select>
        {#if mri === "conditional"}
          <label for="im-conditions">{TEXT.implantConditions}</label>
          <input
            id="im-conditions"
            bind:value={conditions}
            autocomplete="off"
          />
        {/if}
        <label for="im-source">{TEXT.implantSource}</label>
        <input id="im-source" bind:value={source} autocomplete="off" />
        <button type="submit" disabled={busy.on}>{TEXT.implantSave}</button>
      </form>
    {/if}
    <Said bind:message />
  </section>
{/if}

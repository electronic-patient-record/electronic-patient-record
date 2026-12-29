<script lang="ts">
  import NationalNumbers from "#lib/NationalNumbers.svelte";
  import { commonProblem, fetchBlob } from "#lib/api.js";
  import { loadAllergies, type AllergyLoad } from "#lib/allergies.js";
  import { loadAdjustments, type AdjustmentLoad } from "#lib/adjustments.js";
  import AdjustmentsSection from "#lib/AdjustmentsSection.svelte";
  import PatientAmendments from "#lib/PatientAmendments.svelte";
  import PatientDisclosures from "#lib/PatientDisclosures.svelte";
  import PatientRefusals from "#lib/PatientRefusals.svelte";
  import PatientBanner from "#lib/PatientBanner.svelte";
  import {
    describe,
    LOG_PURPOSES,
    logCsvQuery,
    logQuery,
    readerZone,
    NO_FILTER,
    whenText,
    type LogFilter,
    loadLogPage,
    type LogPage,
  } from "#lib/access-log.js";
  import { Busy } from "#lib/busy.svelte.js";
  import { logFormStrings } from "#lib/translations.js";
  import {
    loadOwnRecords,
    nationalNumbersText,
    patientToForm,
    type OwnRecord,
    type Stored,
  } from "#lib/patient.js";
  import { drillTitle } from "#lib/drill.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { page } from "$app/state";
  import { DEFAULT_LOCALE } from "#lib/locales.js";
  import { dataAge, wouldLose } from "#lib/data-age.js";

  let records = $state<OwnRecord[] | null>(null);
  let message = $state<string | null>(null);
  let loading = $state(true);
  let allergyById = $state<Record<string, AllergyLoad>>({});
  let needsById = $state<Record<string, AdjustmentLoad>>({});

  // CQ-54: which read is the newest one that has decided what is on screen, and how often access has ended.
  // An answer to an earlier read is dropped: it must not put a record back after it was taken away.
  let sent = 0;
  let decided = 0;
  let cleared = 0;
  const allergyTicket: Record<string, number> = {};
  const needsTicket: Record<string, number> = {};
  const logTicket: Record<string, number> = {};
  const linkEpoch: Record<string, number> = {};
  const hasRecord = (id: string) =>
    records?.some((r) => r.patient.id === id) ?? false;

  /**
   * Whether a look's answer about one part is left out, because there is none and an earlier one is on screen (AD-1).
   * The page then says that it may not be current, as old as the look before.
   */
  function keeps(
    shown: { status: number } | undefined,
    res: { status: number },
    before: Date | null | undefined,
  ): boolean {
    if (before === undefined || !wouldLose([shown ?? null], [res]))
      return false;
    lookFailed = true;
    lastRead = before;
    return true;
  }

  /** `before`: when the page was last read, for a background look; left out for a read that somebody asked for. */
  async function loadNeeds(id: string, before?: Date | null) {
    const epoch = cleared;
    const link = linkEpoch[id] ?? 0;
    const mine = (needsTicket[id] = (needsTicket[id] ?? 0) + 1);
    const needs = await loadAdjustments(id, {
      purpose: "patient-access",
      background: before !== undefined,
    });
    if (
      epoch !== cleared ||
      link !== (linkEpoch[id] ?? 0) ||
      mine !== needsTicket[id] ||
      !hasRecord(id)
    )
      return;
    if (!keeps(needsById[id], needs, before)) needsById[id] = needs;
  }

  async function loadAllergiesFor(
    id: string,
    refresh: boolean,
    before?: Date | null,
  ) {
    const epoch = cleared;
    const link = linkEpoch[id] ?? 0;
    const mine = (allergyTicket[id] = (allergyTicket[id] ?? 0) + 1);
    const l = await loadAllergies(id, "patient-access", {
      background: refresh,
    });
    if (
      epoch !== cleared ||
      link !== (linkEpoch[id] ?? 0) ||
      mine !== allergyTicket[id] ||
      !hasRecord(id)
    )
      return;
    if (!keeps(allergyById[id], l, before)) allergyById[id] = l;
  }

  // EC-12: the page shows when the record was last read and says so when a later look failed. It
  // looks again once a minute while open, and keeps the records on screen if that fails.
  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  let lastRead = $state<Date | null>(null);
  let lookFailed = $state(false);
  let now = $state(new Date());
  const age = $derived(dataAge(lastRead, now, lookFailed, locale));

  // This page is for the signed-in patient or proxy, so it always says so: the purpose of use is
  // `patient-access`, and the API fixes it for this endpoint too.
  async function load(refresh = false) {
    const ticket = ++sent;
    const res = await loadOwnRecords(refresh);
    loading = false;
    if (ticket < decided) return;
    // Only an answer that says what may be shown decides: a failed look leaves an earlier read to arrive.
    if (res.status === 200 || res.status === 401 || res.status === 403)
      decided = ticket;
    if (res.status === 401 || res.status === 403) {
      // `null`, not an empty list: access ending is not "no record is linked".
      cleared++;
      records = null;
      lastRead = null;
      allergyById = {};
      needsById = {};
      logs = {};
      applied = {};
      editing = {};
      logBusies = {};
      lookFailed = false;
      const problem = commonProblem(res.status, res.body);
      message = problem ? TEXT[problem] : TEXT.error;
      return;
    }
    if (refresh && res.status !== 200) {
      lookFailed = true;
      return;
    }
    const problem = commonProblem(res.status, res.body);
    if (problem) message = TEXT[problem];
    else if (res.status === 200) {
      message = null;
      const before = refresh ? lastRead : undefined;
      lastRead = now = new Date();
      lookFailed = false;
      const active = new Set(res.body.records.map((r) => r.patient.id));
      for (const id of new Set([
        ...Object.keys(allergyById),
        ...Object.keys(needsById),
        ...Object.keys(logs),
        ...Object.keys(applied),
        ...Object.keys(editing),
        ...Object.keys(logBusies),
      ])) {
        if (active.has(id)) continue;
        delete allergyById[id];
        delete needsById[id];
        delete logs[id];
        delete applied[id];
        delete editing[id];
        delete logBusies[id];
        allergyTicket[id] = (allergyTicket[id] ?? 0) + 1;
        needsTicket[id] = (needsTicket[id] ?? 0) + 1;
        logTicket[id] = (logTicket[id] ?? 0) + 1;
        linkEpoch[id] = (linkEpoch[id] ?? 0) + 1;
      }
      records = res.body.records;
      for (const e of res.body.records) {
        void loadNeeds(e.patient.id, before);
        void loadAllergiesFor(e.patient.id, refresh, before);
      }
    } else message = TEXT.error;
  }

  $effect(() => {
    void load();
    const onVisible = () => {
      if (!document.hidden) void load(true);
    };
    document.addEventListener("visibilitychange", onVisible);
    const timer = setInterval(() => void load(true), 60_000);
    const tick = setInterval(() => (now = new Date()), 15_000);
    return () => {
      cleared++;
      decided = ++sent;
      document.removeEventListener("visibilitychange", onVisible);
      clearInterval(timer);
      clearInterval(tick);
    };
  });

  // The access log is read on request, not on load: reading it is itself recorded.
  type Log = {
    entries: LogPage["entries"];
    next: number | null;
    message: string | null;
  };
  let logs = $state<Record<string, Log>>({});
  // The filter the shown entries were read under, and the one being edited.
  let applied = $state<Record<string, LogFilter>>({});
  let editing = $state<Record<string, LogFilter>>({});
  let logBusies = $state<Record<string, Busy>>({});
  const busyFor = (id: string) => (logBusies[id] ??= new Busy());
  // The filter form's words, in the reader's locale (machine-written; English where missing).
  const F = $derived(logFormStrings(locale));
  // The patient's own days: the zone of the browser they are reading in.
  const zone = readerZone();

  async function loadLog(
    id: string,
    before?: number,
    filter: LogFilter = applied[id] ?? NO_FILTER,
  ) {
    await busyFor(id).run(() => loadLogNow(id, before, filter));
  }

  async function loadLogNow(
    id: string,
    before: number | undefined,
    filter: LogFilter,
  ) {
    editing[id] ??= { ...NO_FILTER };
    const q = logQuery(filter, before, zone);
    if (q === null) {
      logs[id] = {
        entries: logs[id]?.entries ?? [],
        next: logs[id]?.next ?? null,
        message: F.badDay,
      };
      return;
    }
    const epoch = cleared;
    const link = linkEpoch[id] ?? 0;
    const mine = (logTicket[id] = (logTicket[id] ?? 0) + 1);
    const res = await loadLogPage(id, q);
    if (
      epoch !== cleared ||
      link !== (linkEpoch[id] ?? 0) ||
      mine !== logTicket[id] ||
      !hasRecord(id)
    )
      return;
    if (res.status === 200) applied[id] = { ...filter };
    const problem = commonProblem(res.status, res.body);
    const prior = before === undefined ? [] : (logs[id]?.entries ?? []);
    if (problem)
      logs[id] = { entries: prior, next: null, message: TEXT[problem] };
    else if (res.status === 200)
      logs[id] = {
        entries: [...prior, ...res.body.entries],
        next: res.body.next ?? null,
        message: null,
      };
    else logs[id] = { entries: prior, next: null, message: TEXT.error };
  }

  // The log as a file, under the filter that is showing (not one still being edited).
  async function downloadLog(id: string) {
    await busyFor(id).run(async () => {
      const epoch = cleared;
      const link = linkEpoch[id] ?? 0;
      const q = logCsvQuery(applied[id] ?? NO_FILTER, zone);
      const res =
        q === null
          ? null
          : await fetchBlob(
              `/api/me/patients/${id}/access-log${q}`,
              "patient-access",
            );
      if (epoch !== cleared || link !== (linkEpoch[id] ?? 0) || !hasRecord(id))
        return;
      if (!res || !res.body) {
        const problem = res ? commonProblem(res.status, res.body) : null;
        logs[id] = {
          entries: logs[id]?.entries ?? [],
          next: logs[id]?.next ?? null,
          message: problem ? TEXT[problem] : TEXT.accessLogDownloadFailed,
        };
        return;
      }
      const url = URL.createObjectURL(res.body);
      const a = document.createElement("a");
      a.href = url;
      a.download = "access-log.csv";
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 60_000);
      // The file was cut at the most recent entries: say so, with the entries already shown kept.
      if (res.next)
        logs[id] = {
          entries: logs[id]?.entries ?? [],
          next: logs[id]?.next ?? null,
          message: F.downloadCut,
        };
    });
  }

  const shown = (v: string) => v || TEXT.notAvailable;
  const fields = (s: Stored) => {
    const f = patientToForm(s.patient);
    return [
      [TEXT.family, f.family],
      [TEXT.given, f.given],
      [TEXT.birthDate, ltr(f.birthDate)],
      [TEXT.sex, f.sex ? TEXT.sexes[f.sex] : ""],
      [TEXT.nationalNumber, nationalNumbersText(s.patient)],
      [TEXT.postalCode, f.postalCode],
    ] as const;
  };
</script>

<svelte:head>
  <title
    >{drillTitle(
      TEXT.myRecordTitle,
      records?.some((r) => r.patient.drill),
    )}</title
  >
</svelte:head>

<h1>{TEXT.myRecordTitle}</h1>
<p>
  {records?.some((e) => e.relationship === "proxy")
    ? records.some((e) => e.relationship === "self")
      ? TEXT.myRecordIntroBoth
      : TEXT.myRecordIntroProxy
    : TEXT.myRecordIntro}
</p>

{#if loading}
  <p role="status" aria-busy="true">{TEXT.loading}</p>
{/if}

{#if message}
  <p role="alert">{message}</p>
{/if}

{#if age}
  {#if age.stale}
    <p role="alert">{TEXT.dataMayBeOld.replace("{time}", age.readAt)}</p>
  {:else}
    <p class="read-at">{TEXT.dataReadAt.replace("{time}", age.readAt)}</p>
  {/if}
{/if}

{#if records && records.length === 0}
  <p role="status">{TEXT.myRecordNone}</p>
{/if}

{#if records}
  {#each records as entry (entry.patient.id)}
    {const log = $derived(logs[entry.patient.id])}
    {const logBusy = $derived(logBusies[entry.patient.id]?.on ?? false)}
    <section aria-labelledby="rec-{entry.patient.id}">
      <h2 id="rec-{entry.patient.id}">
        {[
          entry.patient.patient.names[0]?.family,
          entry.patient.patient.names[0]?.given.join(" "),
        ]
          .filter(Boolean)
          .join(", ")}
      </h2>
      <PatientBanner
        stored={{ ...entry.patient, photo_version: entry.photo_version }}
        purpose="patient-access"
        today={now}
        allergies={allergyById[entry.patient.id] ?? null}
      />
      {#if entry.relationship === "proxy"}<p>{TEXT.myRecordProxy}</p>{/if}
      <AdjustmentsSection
        patientId={entry.patient.id}
        siteZone={entry.patient.site_time_zone ?? undefined}
        load={needsById[entry.patient.id] ?? null}
        purpose="patient-access"
        own={entry.relationship === "self"}
        readOnly={entry.relationship === "proxy"}
        onchange={() => loadNeeds(entry.patient.id)}
      />
      <dl>
        {#each fields(entry.patient) as [label, value] (label)}
          <dt>{label}</dt>
          <dd>
            {#if value && label === TEXT.nationalNumber}<NationalNumbers
                patient={entry.patient.patient}
              />{:else}{shown(value)}{/if}
          </dd>
        {/each}
      </dl>
      <p>{TEXT.version}: {entry.patient.version}</p>
      <PatientAmendments
        patientId={entry.patient.id}
        proxy={entry.relationship === "proxy"}
        siteZone={entry.patient.site_time_zone ?? "UTC"}
      />
      <PatientRefusals patientId={entry.patient.id} />
      <PatientDisclosures
        patientId={entry.patient.id}
        proxy={entry.relationship === "proxy"}
        siteZone={entry.patient.site_time_zone ?? "UTC"}
      />
      <h3 id="log-{entry.patient.id}">{TEXT.accessLogTitle}</h3>
      {#if !log}
        <button
          type="button"
          disabled={logBusy}
          onclick={() => loadLog(entry.patient.id)}
        >
          {TEXT.accessLogShow}
        </button>
      {:else}
        {const f = $derived(editing[entry.patient.id] ?? { ...NO_FILTER })}
        <form
          onsubmit={(e) => {
            e.preventDefault();
            void loadLog(
              entry.patient.id,
              undefined,
              editing[entry.patient.id] ?? NO_FILTER,
            );
          }}
        >
          <fieldset>
            <legend>{F.filterTitle}</legend>
            <p>{F.zone.replace("{zone}", zone)}</p>
            <label for="lf-from-{entry.patient.id}">{F.from}</label>
            <input
              id="lf-from-{entry.patient.id}"
              type="date"
              bind:value={f.from}
            />
            <label for="lf-to-{entry.patient.id}">{F.to}</label>
            <input
              id="lf-to-{entry.patient.id}"
              type="date"
              bind:value={f.to}
            />
            <label for="lf-by-{entry.patient.id}">{F.by}</label>
            <select id="lf-by-{entry.patient.id}" bind:value={f.by}>
              <option value="">{F.byAny}</option>
              <option value="you">{F.byYou}</option>
              <option value="staff">{F.byStaff}</option>
            </select>
            <label for="lf-out-{entry.patient.id}">{F.outcome}</label>
            <select id="lf-out-{entry.patient.id}" bind:value={f.refused}>
              <option value="">{F.outcomeAny}</option>
              <option value="true">{F.refusedOnly}</option>
              <option value="false">{F.okOnly}</option>
            </select>
            <label for="lf-purpose-{entry.patient.id}">{F.purposeFilter}</label>
            <select id="lf-purpose-{entry.patient.id}" bind:value={f.purpose}>
              <option value="">{F.purposeAny}</option>
              {#each LOG_PURPOSES as code (code)}
                <option value={code}>{F.purposes[code]}</option>
              {/each}
            </select>
            <button type="submit" disabled={logBusy}>{F.apply}</button>
            <button
              type="button"
              disabled={logBusy}
              onclick={() => {
                editing[entry.patient.id] = { ...NO_FILTER };
                void loadLog(entry.patient.id, undefined, NO_FILTER);
              }}
            >
              {F.clear}
            </button>
            <button
              type="button"
              disabled={logBusy}
              onclick={() => void downloadLog(entry.patient.id)}
            >
              {F.download}
            </button>
          </fieldset>
        </form>
        <div aria-live="polite">
          {#if log.message}<p role="alert">{log.message}</p>{/if}
          {#if log.entries.length === 0 && !log.message}
            <p>{TEXT.accessLogNone}</p>
          {:else if log.entries.length > 0}
            <p>{TEXT.accessLogNote}</p>
            <ul aria-labelledby="log-{entry.patient.id}">
              {#each log.entries as item (item.id)}
                <li>
                  <time datetime={item.at}>{whenText(item.at, zone)}</time>: {describe(
                    item,
                  )}
                </li>
              {/each}
            </ul>
          {/if}
          {#if log.next !== null}
            <button
              type="button"
              disabled={logBusy}
              onclick={() => loadLog(entry.patient.id, log.next ?? undefined)}
            >
              {TEXT.accessLogMore}
            </button>
          {/if}
        </div>
      {/if}
    </section>
  {/each}
{/if}

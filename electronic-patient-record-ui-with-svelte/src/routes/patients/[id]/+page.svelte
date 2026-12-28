<script lang="ts">
  import PrintNote from "#lib/PrintNote.svelte";
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { commonProblem, mayWrite, part, reasonsIn } from "#lib/api.js";
  import { writeFailed, writeProblem } from "#lib/answers.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import AllergySection from "#lib/AllergySection.svelte";
  import ReferralsSection from "#lib/ReferralsSection.svelte";
  import WatchListSection from "#lib/WatchListSection.svelte";
  import RefusalSection from "#lib/RefusalSection.svelte";
  import AskingNowSection from "#lib/AskingNowSection.svelte";
  import DecisionAbilitySection from "#lib/DecisionAbilitySection.svelte";
  import SpeakersSection from "#lib/SpeakersSection.svelte";
  import ImplantsSection from "#lib/ImplantsSection.svelte";
  import ResultsSection from "#lib/ResultsSection.svelte";
  import RelativeHistorySection from "#lib/RelativeHistorySection.svelte";
  import DisclosuresSection from "#lib/DisclosuresSection.svelte";
  import BreakGlassSection from "#lib/BreakGlassSection.svelte";
  import { siteWhenText } from "#lib/access-log.js";
  import { loadAllergies, type AllergyLoad } from "#lib/allergies.js";
  import { loadRefusals, type RefusalLoad } from "#lib/treatment-refusals.js";
  import { loadDeath, type DeathLoad } from "#lib/death.js";
  import DeathSection from "#lib/DeathSection.svelte";
  import { loadAdjustments, type AdjustmentLoad } from "#lib/adjustments.js";
  import AdjustmentsSection from "#lib/AdjustmentsSection.svelte";
  import AssessmentsSection from "#lib/AssessmentsSection.svelte";
  import { patientProblemList } from "#lib/conflicts.js";
  import PhotoSection from "#lib/PhotoSection.svelte";
  import ProblemListSection from "#lib/ProblemListSection.svelte";
  import MergeSection from "#lib/MergeSection.svelte";
  import AmendmentsSection from "#lib/AmendmentsSection.svelte";
  import VitalsSection from "#lib/VitalsSection.svelte";
  import PatientBanner from "#lib/PatientBanner.svelte";
  import IdentityEditor from "#lib/IdentityEditor.svelte";
  import {
    identityDraft,
    identityPatch,
    type IdentityDraft,
  } from "#lib/identity-draft.js";
  import {
    nationalNumbers,
    patchToPatient,
    readPatient,
    savePatient,
    type Stored,
  } from "#lib/patient.js";
  import { dataAge, noAnswer, wouldLose } from "#lib/data-age.js";
  import { anything } from "#lib/shape.js";
  import { drillTitle } from "#lib/drill.js";
  import { TEXT } from "#lib/i18n.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const id = $derived(page.params.id ?? "");

  let stored = $state<Stored | null>(null);
  // The zone a typed time is read in: only one the operator set. An API that does not say is treated as none (CQ-48).
  const entryZone = $derived(
    stored?.site_time_zone_set
      ? (stored.site_time_zone ?? undefined)
      : undefined,
  );
  // The patient the sections are for. A background look replaces `stored` whole; read through this, a section is
  // told of a change only when the patient changes, so the same patient starts no form and no list again (CQ-67).
  const storedId = $derived(stored?.id ?? "");
  // What is being typed into the identity form, over the version it was opened on (CQ-70). Replaced whole, never by a
  // background look while something is typed.
  let draft = $state.raw<IdentityDraft | null>(null);
  let reason = $state("");
  let loading = $state(true);
  let message = $state<string | null>(null);
  let problems = $state<string[]>([]);
  let conflict = $state(false);
  let saved = $state<string | null>(null);

  // One allergy call per look, shared by the banner and the allergy section: each is an audited
  // read, and two views of the same answer must not disagree.
  let allergies = $state<AllergyLoad | null>(null);
  // What the banner says about a death, read for the patient on screen.
  let death = $state<DeathLoad | null>(null);
  let deathTicket = 0;
  // What this person needs, read once for the banner and the section.
  let adjustments = $state<AdjustmentLoad | null>(null);
  let adjustmentsTicket = 0;
  // The refusals of treatment the banner names (RF-7), read once for the patient on screen.
  let refusals = $state<RefusalLoad | null>(null);
  let refusalsTicket = 0;
  // When emergency access opened on this page ends, kept after the form has gone.
  let glassUntil = $state<string | null>(null);
  // How often a look was refused what an earlier one was given. Emergency access opened before this page was loaded, or in
  // another tab, ends without `glassUntil` (RV-3).
  let closings = $state(0);
  // The sections read again when this changes.
  const refresh = $derived(
    closings ? `${glassUntil ?? ""}#${closings}` : glassUntil,
  );
  const closes = (
    shown: { data: unknown } | null,
    res: { status: number },
  ): boolean => !!shown?.data && res.status === 403;

  // Wrong-patient guard (CQ-6, hazard H-016): the page is reused when the address moves to another
  // patient, so every answer is checked against the patient now on screen before it is used, and the
  // previous patient's state is cleared at once rather than left showing until the next answer.
  let loadTicket = 0;
  let lookTicket = 0;
  let allergyTicket = 0;
  const current = (forId: string | undefined) => forId === id;

  // When each part of the banner was last read, and whether a look since then got no answer for it (AD-1).
  type Part = "allergies" | "refusals" | "death" | "adjustments";
  let parts = $state<Partial<Record<Part, { at: Date; missed: boolean }>>>({});

  /**
   * Whether to keep what is on screen in place of this answer: a background look that got none says nothing about the
   * record. Taking it would remove a known allergy from the banner, and close a form that is being typed into.
   */
  function keeps(
    part: Part,
    shown: { status: number } | null,
    res: { status: number },
    background: boolean,
  ): boolean {
    const was = parts[part];
    if (background && was && wouldLose([shown], [res])) {
      was.missed = true;
      return true;
    }
    if (noAnswer(res.status)) delete parts[part];
    else parts[part] = { at: new Date(), missed: false };
    return false;
  }

  async function reloadAllergies(background = false) {
    const forId = id;
    const ticket = ++allergyTicket;
    const res = await loadAllergies(forId ?? "", undefined, { background });
    if (!current(forId) || ticket !== allergyTicket) return;
    if (closes(allergies, res)) closings++;
    if (!keeps("allergies", allergies, res, background)) allergies = res;
  }

  async function reloadDeath(background = false) {
    const forId = id;
    const ticket = ++deathTicket;
    const res = await loadDeath(forId ?? "", { background });
    if (!current(forId) || ticket !== deathTicket) return;
    if (!keeps("death", death, res, background)) death = res;
  }

  async function reloadAdjustments(background = false) {
    const forId = id;
    const ticket = ++adjustmentsTicket;
    const res = await loadAdjustments(forId ?? "", { background });
    if (!current(forId) || ticket !== adjustmentsTicket) return;
    if (!keeps("adjustments", adjustments, res, background)) adjustments = res;
  }

  async function reloadRefusals(background = false) {
    const forId = id;
    const ticket = ++refusalsTicket;
    const res = await loadRefusals(forId ?? "", undefined, { background });
    if (!current(forId) || ticket !== refusalsTicket) return;
    if (closes(refusals, res)) closings++;
    if (!keeps("refusals", refusals, res, background)) refusals = res;
  }

  async function load(cause: "reload" | "links" = "reload") {
    const forId = id;
    const ticket = ++loadTicket;
    // A read started before this reload may still describe the previous links.
    lookTicket++;
    void reloadDeath();
    void reloadAdjustments();
    void reloadRefusals();
    if (stored?.id !== forId) {
      stored = null;
      allergies = null;
      death = null;
      adjustments = null;
      refusals = null;
      parts = {};
      draft = null;
      reason = "";
      glassUntil = null;
      saved = null;
      problems = [];
    }
    loading = true;
    if (cause === "reload") {
      message = null;
      conflict = false;
      latest = null;
    }
    lastRead = null;
    lookFailed = false;
    const res = await readPatient(forId);
    if (!current(forId) || ticket !== loadTicket) return;
    loading = false;
    const common = commonProblem(res.status, res.body);
    unseen = mayWrite(res.status, res.body);
    if (common) {
      stored = null;
      message = TEXT[common];
    } else if (res.status === 404) {
      stored = null;
      message = TEXT.notFound;
    } else if (res.status === 200) {
      lastRead = now = new Date();
      if (cause === "links" && stored) {
        // Merging records does not discard an edit in the separate identity form.
        updateIdentity(res.body);
      } else {
        stored = res.body;
        draft = identityDraft(res.body.patient);
        reason = "";
      }
      allergies = null;
      void reloadAllergies();
    } else {
      stored = null;
      message = TEXT.error;
    }
  }

  // Load when, and only when, the patient changes: `load` reads page state, which must not become
  // a dependency of this effect (each answer would start another load).
  $effect(() => {
    void id;
    untrack(() => void load());
  });

  // Someone else may edit while this page is open. The page looks again when the tab comes back
  // into view and once a minute while it is in view (each look is an audited read, so not more
  // often). Unsaved typing is never overwritten: if the form is dirty, the banner shows the newer
  // record and the page says so, and saving the old version would be refused anyway.
  let latest = $state<Stored | null>(null);
  // The patient refuses that they are shown, and this reader may still record (DR-20): not here, where nobody has
  // checked whose record it is.
  let unseen = $state(false);
  // When the record on screen was last read, and whether the latest background look failed (EC-12).
  let lastRead = $state<Date | null>(null);
  let lookFailed = $state(false);
  let now = $state(new Date());
  // A part that was kept is older than the rest: the age is the oldest's.
  const missed = $derived(
    Object.values(parts).flatMap((p) => (p.missed ? [p.at] : [])),
  );
  const oldest = $derived(
    lastRead && missed.reduce((a, b) => (b < a ? b : a), lastRead),
  );
  const age = $derived(
    dataAge(oldest, now, lookFailed || missed.length > 0, locale),
  );
  // Asked when a look answers, not derived: the draft tells its editor of each change, not the page.
  const dirty = () =>
    stored !== null && (!!draft?.changed.length || reason.trim() !== "");

  async function look() {
    if (!stored || document.hidden || loading) return;
    const forId = stored.id;
    const mine = ++lookTicket;
    // Banner clinical fields can change without the identity record changing, so they are all
    // refreshed as background looks: nobody asked for them, so they do not keep the session alive (CQ-8).
    void reloadAllergies(true);
    void reloadRefusals(true);
    void reloadDeath(true);
    void reloadAdjustments(true);
    const res = await readPatient(forId, { background: true });
    if (
      !stored ||
      stored.id !== forId ||
      !current(forId) ||
      mine !== lookTicket
    )
      return;
    if (res.status === 401 || res.status === 403) {
      // Confirmed loss of access: clear the chart immediately and invalidate late responses.
      loadTicket++;
      allergyTicket++;
      refusalsTicket++;
      deathTicket++;
      adjustmentsTicket++;
      stored = null;
      latest = null;
      allergies = null;
      refusals = null;
      death = null;
      adjustments = null;
      parts = {};
      glassUntil = null;
      lookFailed = false;
      // What was typed, and every notice about it, goes too: some offer an action on the record (CQ-54).
      draft = null;
      reason = "";
      saved = null;
      conflict = false;
      problems = [];
      const common = commonProblem(res.status, res.body);
      message = common ? TEXT[common] : TEXT.error;
      unseen = mayWrite(res.status, res.body);
      return;
    }
    if (res.status !== 200) {
      lookFailed = true;
      return;
    }
    lastRead = now = new Date();
    lookFailed = false;
    updateIdentity(res.body);
  }

  /** Accept fresh banner and link fields while keeping any draft on its original version. */
  function updateIdentity(fresh: Stored) {
    if (!stored || fresh.version < (latest ?? stored).version) return;
    // What a read adds to the identity: the photo, the merges, the site's zone. Assigned only when it
    // differs, so nothing re-fetches for nothing.
    const view = {
      photo_version: fresh.photo_version,
      photo_record_version: fresh.photo_record_version,
      replaced_by: fresh.replaced_by,
      replaces: fresh.replaces,
      merges: fresh.merges,
      site_time_zone: fresh.site_time_zone,
      site_time_zone_set: fresh.site_time_zone_set,
    };
    const viewChanged = (Object.keys(view) as (keyof typeof view)[]).some(
      (k) => JSON.stringify(view[k]) !== JSON.stringify(stored![k]),
    );
    if (fresh.version === stored.version) {
      if (viewChanged) {
        stored = { ...stored, ...view };
        if (latest) latest = { ...latest, ...view };
      }
      return;
    }
    if (dirty()) {
      // The typing is kept, and so is the version it was typed against. What the read adds is taken
      // now: a record merged away must say so and stop taking writes, typed into or not (CQ-62).
      latest = fresh;
      if (viewChanged) stored = { ...stored, ...view };
    } else {
      stored = fresh;
      draft = identityDraft(fresh.patient);
      latest = null;
    }
  }

  $effect(() => {
    const onVisible = () => {
      if (document.hidden) return;
      now = new Date();
      void look();
    };
    document.addEventListener("visibilitychange", onVisible);
    const timer = setInterval(() => void look(), 60_000);
    const tick = setInterval(() => (now = new Date()), 15_000);
    return () => {
      document.removeEventListener("visibilitychange", onVisible);
      clearInterval(timer);
      clearInterval(tick);
    };
  });

  // Emergency access ends at a time, whatever the looks say (AD-21): `now` moves every 15 s and when the tab comes back.
  // The sections read again as `glassUntil` goes, and each shows what the service now allows.
  $effect(() => {
    if (!glassUntil || now.getTime() < Date.parse(glassUntil)) return;
    untrack(() => {
      glassUntil = null;
      // Read under access that has ended, so not kept if the next read gets no answer.
      allergies = null;
      refusals = null;
      void reloadAllergies(true);
      void reloadRefusals(true);
    });
  });

  // One write at a time: a second click while the first is in flight is ignored, not sent.
  let saving = $state(false);

  /** The photo was changed here: read its version again, and keep what is being typed. */
  async function reloadPhoto() {
    const forId = stored?.id;
    if (!forId) return;
    // A look still in flight may answer with the photo as it was before: drop it (CQ-59).
    lookTicket++;
    const fresh = await readPatient(forId);
    if (fresh.status !== 200 || stored?.id !== forId) return;
    const photo = {
      photo_version: fresh.body.photo_version,
      photo_record_version: fresh.body.photo_record_version,
    };
    stored = { ...stored, ...photo };
    if (latest) latest = { ...latest, ...photo };
  }

  async function save() {
    if (!stored || !draft || saving) return;
    saving = true;
    try {
      await saveNow(
        stored.id,
        stored.version,
        patchToPatient(identityPatch(draft), stored.patient),
      );
    } finally {
      saving = false;
    }
  }

  async function saveNow(
    forId: string,
    version: number,
    patient: Stored["patient"],
  ) {
    message = null;
    problems = [];
    saved = null;
    conflict = false;
    const res = await savePatient(forId, {
      patient,
      expected_version: version,
      reason: reason.trim() || undefined,
    });
    if (stored?.id !== forId) return;
    const common = writeProblem(res.status, res.body);
    const reasons = reasonsIn(res.body);
    if (common) {
      message = common;
    } else if (res.status === 200 && res.body) {
      // CQ-48: the answer is the stored version only. What a read adds (the photo, merged records, the
      // site's time zone) stays on screen, and is then read again.
      stored = { ...stored, ...res.body };
      latest = null;
      draft = identityDraft(res.body.patient);
      reason = "";
      saved = TEXT.saved.replace("{v}", String(res.body.version));
      void look();
    } else if (res.status === 409) {
      conflict = true;
    } else if (res.status === 422 && reasons) {
      problems = patientProblemList(
        reasons,
        part(res.body, "error_codes", anything),
        locale,
      );
    } else {
      message = writeFailed(res.status);
    }
  }
</script>

<svelte:head>
  <title>{drillTitle(TEXT.patientTitle, stored?.drill)}</title>
</svelte:head>

{#if id}
  <PrintNote
    patientId={id}
    page="record"
    version={stored?.version ?? null}
    zone={stored?.site_time_zone ?? "UTC"}
  />
{/if}

<h1>{TEXT.patientTitle}</h1>
<p><a href={localizePath("/patients", locale)}>{TEXT.backToSearch}</a></p>
<p>
  <a href={localizePath(`/patients/${id}/summary`, locale)}>
    {TEXT.summaryOpen}
  </a>
</p>
<p>
  <a href={localizePath(`/patients/${id}/emergency`, locale)}>
    {TEXT.emOpen}
  </a>
</p>
<p>
  <a href={localizePath(`/patients/${id}/access`, locale)}>
    {TEXT.accessManage}
  </a>
</p>
<p>
  <a href={localizePath(`/patients/${id}/as-at`, locale)}>
    {TEXT.asTitle}
  </a>
</p>

{#if loading}
  <p role="status" aria-busy="true">{TEXT.loading}</p>
{/if}

{#if message}
  <p role="alert">{message}</p>
{/if}
{#if unseen}
  <p><a href={localizePath("/patients/add", locale)}>{TEXT.auTitle}</a></p>
{/if}

{#if stored}
  <PatientBanner
    stored={latest ?? stored}
    today={now}
    {allergies}
    {death}
    {adjustments}
    {refusals}
  />
  {#if age}
    {#if age.stale}
      <p role="alert">{TEXT.dataMayBeOld.replace("{time}", age.readAt)}</p>
    {:else}
      <p class="read-at">{TEXT.dataReadAt.replace("{time}", age.readAt)}</p>
    {/if}
  {/if}
  {#if stored.replaced_by}
    <div role="alert">
      <p>{TEXT.mergedNotice}</p>
      <p>
        <a href={localizePath(`/patients/${stored.replaced_by}`, locale)}>
          {TEXT.mergedOpen}
        </a>
      </p>
    </div>
  {/if}
  {#if latest}
    <div role="alert">
      <p>{TEXT.changedElsewhere.replace("{v}", String(latest.version))}</p>
      <button type="button" onclick={() => void load()}>
        {TEXT.reloadDiscard}
      </button>
    </div>
  {/if}
  <p>
    {TEXT.version}: {stored.version} · {TEXT.recordedBy}: {stored.author}
  </p>
  <!-- A record merged into another is read-only: its changes go to the surviving record. -->
  {#if !stored.replaced_by}
    <AdjustmentsSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? undefined}
      load={adjustments}
      onchange={reloadAdjustments}
    />
    <DeathSection
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      onchange={reloadDeath}
    />
    {#if (allergies?.status === 403 && allergies.offer) || (refusals?.status === 403 && refusals.offer)}
      <BreakGlassSection
        patientId={storedId}
        onopened={async (until) => {
          glassUntil = until;
          await Promise.all([reloadAllergies(), reloadRefusals()]);
        }}
      />
    {/if}
    {#if glassUntil}
      <p role="status">
        {TEXT.glassOpened.replace(
          "{until}",
          siteWhenText(glassUntil, stored.site_time_zone ?? undefined),
        )}
      </p>
    {/if}
    {#if refusals && (refusals.data || refusals.may_write)}
      <RefusalSection
        {entryZone}
        patientId={storedId}
        data={refusals.data}
        onchange={reloadRefusals}
      />
    {/if}
    <AskingNowSection
      {entryZone}
      patientId={storedId}
      {refresh}
      siteZone={stored.site_time_zone ?? undefined}
    />
    <DecisionAbilitySection {entryZone} patientId={storedId} {refresh} />
    <SpeakersSection {entryZone} patientId={storedId} {refresh} />
    {#if allergies && (allergies.data || allergies.may_write)}
      <AllergySection
        {entryZone}
        patientId={storedId}
        data={allergies.data}
        onchange={() => reloadAllergies()}
      />
    {/if}
    <!-- Reloads when emergency access is opened: a refusal under no care relationship may lift. -->
    <VitalsSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      {refresh}
    />
    <ReferralsSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      {refresh}
    />
    <WatchListSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      {refresh}
    />
    <AmendmentsSection
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      {refresh}
    />
    {#if !stored.replaced_by}
      <MergeSection
        patientId={storedId}
        replaces={stored.replaces ?? []}
        merges={stored.merges ?? undefined}
        onchange={() => load("links")}
      />
    {/if}
    {#key storedId}
      <PhotoSection
        patientId={storedId}
        shown={!!stored.photo_version}
        version={stored.photo_record_version ?? stored.photo_version ?? 0}
        onchange={reloadPhoto}
        onconflict={() => (conflict = true)}
      />
    {/key}
    {#if draft}
      <IdentityEditor
        {draft}
        bind:reason
        numbers={nationalNumbers(stored.patient)}
        {saving}
        onsave={() => void save()}
      />
    {/if}
    <!-- Last on the page: each loads on its own, and a late one pushes nothing below it. -->
    <ProblemListSection
      patientId={storedId}
      {refresh}
      siteZone={stored.site_time_zone ?? "UTC"}
    />
    <ResultsSection
      patientId={storedId}
      {refresh}
      siteZone={stored.site_time_zone ?? "UTC"}
    />
    <ImplantsSection patientId={storedId} {refresh} />
    <AssessmentsSection
      {entryZone}
      siteZone={stored.site_time_zone ?? "UTC"}
      patientId={storedId}
      {refresh}
    />
    <RelativeHistorySection
      {entryZone}
      siteZone={stored.site_time_zone ?? "UTC"}
      patientId={storedId}
      {refresh}
    />
    <DisclosuresSection
      {entryZone}
      patientId={storedId}
      {refresh}
      siteZone={stored.site_time_zone ?? undefined}
    />
  {/if}
{/if}

{#if saved}
  <p role="status">{saved}</p>
{/if}

{#if conflict}
  <div role="alert">
    <p>{TEXT.conflictChanged}</p>
    <button type="button" onclick={() => void load()}>{TEXT.reload}</button>
  </div>
{/if}

{#if problems.length}
  <div role="alert">
    <h2>{TEXT.problems}</h2>
    <ul>
      {#each problems as p (p)}<li>{p}</li>{/each}
    </ul>
  </div>
{/if}

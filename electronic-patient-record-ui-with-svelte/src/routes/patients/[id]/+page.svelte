<script lang="ts">
  import PrintNote from "#lib/PrintNote.svelte";
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { call, commonProblem, sendBytes } from "#lib/api.js";
  import { cleanPhoto } from "#lib/photo-metadata.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import AllergySection from "#lib/AllergySection.svelte";
  import ReferralsSection from "#lib/ReferralsSection.svelte";
  import WatchListSection from "#lib/WatchListSection.svelte";
  import RefusalSection from "#lib/RefusalSection.svelte";
  import AskingNowSection from "#lib/AskingNowSection.svelte";
  import DecisionAbilitySection from "#lib/DecisionAbilitySection.svelte";
  import SpeakersSection from "#lib/SpeakersSection.svelte";
  import ImplantsSection from "#lib/ImplantsSection.svelte";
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
  import { patientProblemList } from "#lib/conflicts.js";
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
    type Saved,
    type Stored,
  } from "#lib/patient.js";
  import { dataAge } from "#lib/data-age.js";
  import { TEXT } from "#lib/i18n.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  const id = $derived(page.params.id);

  let stored = $state<Stored | null>(null);
  // The zone a typed time is read in: only one the operator set. An API that does not say is treated as none (CQ-48).
  const entryZone = $derived(
    stored?.site_time_zone_set ? stored.site_time_zone : undefined,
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

  // Wrong-patient guard (CQ-6, hazard H-016): the page is reused when the address moves to another
  // patient, so every answer is checked against the patient now on screen before it is used, and the
  // previous patient's state is cleared at once rather than left showing until the next answer.
  let loadTicket = 0;
  let lookTicket = 0;
  let allergyTicket = 0;
  const current = (forId: string | undefined) => forId === id;

  async function reloadAllergies(background = false) {
    const forId = id;
    const ticket = ++allergyTicket;
    const res = await loadAllergies(forId ?? "", undefined, { background });
    if (current(forId) && ticket === allergyTicket) allergies = res;
  }

  async function reloadDeath(background = false) {
    const forId = id;
    const ticket = ++deathTicket;
    const res = await loadDeath(forId ?? "", { background });
    if (current(forId) && ticket === deathTicket) death = res;
  }

  async function reloadAdjustments(background = false) {
    const forId = id;
    const ticket = ++adjustmentsTicket;
    const res = await loadAdjustments(forId ?? "", { background });
    if (current(forId) && ticket === adjustmentsTicket) adjustments = res;
  }

  async function reloadRefusals(background = false) {
    const forId = id;
    const ticket = ++refusalsTicket;
    const res = await loadRefusals(forId ?? "", undefined, { background });
    if (current(forId) && ticket === refusalsTicket) refusals = res;
  }

  async function load() {
    const forId = id;
    const ticket = ++loadTicket;
    void reloadDeath();
    void reloadAdjustments();
    void reloadRefusals();
    if (stored?.id !== forId) {
      stored = null;
      allergies = null;
      death = null;
      adjustments = null;
      refusals = null;
      draft = null;
      reason = "";
      glassUntil = null;
      saved = null;
      problems = [];
      photoFile = null;
      photoReason = "";
      photoMessage = null;
    }
    loading = true;
    message = null;
    conflict = false;
    latest = null;
    lastRead = null;
    lookFailed = false;
    const res = await call<Stored>("GET", `/api/patients/${forId}`);
    if (!current(forId) || ticket !== loadTicket) return;
    loading = false;
    const common = commonProblem(res.status, res.body);
    if (common) {
      stored = null;
      message = TEXT[common];
    } else if (res.status === 404) {
      stored = null;
      message = TEXT.notFound;
    } else if (res.status === 200) {
      stored = res.body;
      lastRead = now = new Date();
      draft = identityDraft(res.body.patient);
      reason = "";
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
  // When the record on screen was last read, and whether the latest background look failed (EC-12).
  let lastRead = $state<Date | null>(null);
  let lookFailed = $state(false);
  let now = $state(new Date());
  const age = $derived(dataAge(lastRead, now, lookFailed, locale));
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
    const res = await call<Stored>(
      "GET",
      `/api/patients/${forId}`,
      undefined,
      undefined,
      {
        background: true,
      },
    );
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
      glassUntil = null;
      lookFailed = false;
      // What was typed, and every notice about it, goes too: some offer an action on the record (CQ-54).
      draft = null;
      reason = "";
      saved = null;
      conflict = false;
      problems = [];
      photoFile = null;
      photoReason = "";
      photoMessage = null;
      const common = commonProblem(res.status, res.body);
      message = common ? TEXT[common] : TEXT.error;
      return;
    }
    if (res.status !== 200) {
      lookFailed = true;
      return;
    }
    lastRead = now = new Date();
    lookFailed = false;
    if (res.body.version < stored.version) return;
    // What a read adds to the identity: the photo, the merges, the site's zone. Assigned only when it
    // differs, so nothing re-fetches for nothing.
    const view = {
      photo_version: res.body.photo_version,
      photo_record_version: res.body.photo_record_version,
      replaced_by: res.body.replaced_by,
      replaces: res.body.replaces,
      merges: res.body.merges,
      site_time_zone: res.body.site_time_zone,
      site_time_zone_set: res.body.site_time_zone_set,
    };
    const viewChanged = (Object.keys(view) as (keyof typeof view)[]).some(
      (k) => JSON.stringify(view[k]) !== JSON.stringify(stored![k]),
    );
    if (res.body.version === stored.version) {
      if (viewChanged) {
        stored = { ...stored, ...view };
        if (latest) latest = { ...latest, ...view };
      }
      return;
    }
    if (dirty()) {
      // The typing is kept, and so is the version it was typed against. What the read adds is taken
      // now: a record merged away must say so and stop taking writes, typed into or not (CQ-62).
      latest = res.body;
      if (viewChanged) stored = { ...stored, ...view };
    } else {
      stored = res.body;
      draft = identityDraft(res.body.patient);
      latest = null;
    }
  }

  $effect(() => {
    const onVisible = () => {
      if (!document.hidden) void look();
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

  // The photo is its own record with its own version: uploading or removing it never touches the
  // identity fields being edited in the form.
  let photoFile = $state<File | null>(null);
  let photoReason = $state("");
  let photoMessage = $state<string | null>(null);
  const MAX_PHOTO = 512 * 1024;
  // One write at a time: a second click while the first is in flight is ignored, not sent.
  let saving = $state(false);
  let photoBusy = $state(false);

  async function sendPhoto(withdraw: boolean) {
    if (!stored || photoBusy) return;
    photoBusy = true;
    try {
      await sendPhotoNow(withdraw);
    } finally {
      photoBusy = false;
    }
  }

  async function sendPhotoNow(withdraw: boolean) {
    if (!stored) return;
    photoMessage = null;
    // Taken before anything is awaited: the page may move to another patient while the file is read (H-016, H-017).
    const forId = stored.id;
    let body: Blob | null = null;
    if (!withdraw) {
      if (!photoFile) {
        photoMessage = TEXT.photoPick;
        return;
      }
      if (photoFile.size > MAX_PHOTO) {
        photoMessage = TEXT.photoTooBig;
        return;
      }
      if (!["image/png", "image/jpeg"].includes(photoFile.type)) {
        photoMessage = TEXT.photoWrongType;
        return;
      }
      // The place it was taken, the camera and the rest go before it leaves the browser; the picture is unchanged.
      const type = photoFile.type;
      const cleaned = cleanPhoto(
        new Uint8Array(await photoFile.arrayBuffer()),
        type,
      );
      if (stored?.id !== forId) return;
      if (!cleaned) {
        photoMessage = TEXT.photoWrongType;
        return;
      }
      if (cleaned.length > MAX_PHOTO) {
        photoMessage = TEXT.photoTooBig;
        return;
      }
      body = new Blob([cleaned], { type });
    }
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a query string built once, not state
    const q = new URLSearchParams({
      // Not the version of the photo shown: after a withdrawal there is none, and numbering goes on.
      expected_version: String(
        stored.photo_record_version ?? stored.photo_version ?? 0,
      ),
    });
    if (photoReason.trim()) q.set("reason", photoReason.trim());
    const res = await sendBytes<{ errors?: string[] }>(
      withdraw ? "POST" : "PUT",
      `/api/patients/${forId}/photo${withdraw ? "/withdraw" : ""}?${q}`,
      body,
    );
    if (stored?.id !== forId) return;
    const common = commonProblem(res.status, res.body);
    if (common) photoMessage = TEXT[common];
    else if (res.status === 200) {
      photoMessage = withdraw ? TEXT.photoRemoved : TEXT.photoSaved;
      photoFile = null;
      photoReason = "";
      // A look still in flight may answer with the photo as it was before: drop it (CQ-59).
      lookTicket++;
      // The photo version moved; read the record again, but keep what is being typed.
      const fresh = await call<Stored>("GET", `/api/patients/${forId}`);
      if (fresh.status === 200 && stored?.id === forId) {
        const photo = {
          photo_version: fresh.body.photo_version,
          photo_record_version: fresh.body.photo_record_version,
        };
        stored = { ...stored, ...photo };
        if (latest) latest = { ...latest, ...photo };
      }
    } else if (res.status === 409) conflict = true;
    else if (res.status === 422 && res.body?.errors)
      photoMessage = res.body.errors.join(" ");
    else photoMessage = TEXT.error;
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
    const res = await call<
      Saved & { errors?: string[]; error_codes?: unknown }
    >("PUT", `/api/patients/${forId}`, {
      patient,
      expected_version: version,
      reason: reason.trim() || undefined,
    });
    if (stored?.id !== forId) return;
    const common = commonProblem(res.status, res.body);
    if (common) {
      message = TEXT[common];
    } else if (res.status === 200) {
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
    } else if (res.status === 422 && res.body?.errors) {
      problems = patientProblemList(
        res.body.errors,
        res.body.error_codes,
        locale,
      );
    } else {
      message = TEXT.error;
    }
  }
</script>

<svelte:head><title>{TEXT.patientTitle}</title></svelte:head>

{#if id}
  <PrintNote
    patientId={id}
    page="record"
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

{#if loading}
  <p role="status" aria-busy="true">{TEXT.loading}</p>
{/if}

{#if message}
  <p role="alert">{message}</p>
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
      siteZone={stored.site_time_zone}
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
          siteWhenText(glassUntil, stored.site_time_zone),
        )}
      </p>
    {/if}
    {#if refusals?.status === 200 && refusals.data}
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
      refresh={glassUntil}
      siteZone={stored.site_time_zone}
    />
    <DecisionAbilitySection
      {entryZone}
      patientId={storedId}
      refresh={glassUntil}
    />
    <SpeakersSection {entryZone} patientId={storedId} refresh={glassUntil} />
    {#if allergies?.status === 200 && allergies.data}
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
      refresh={glassUntil}
    />
    <ReferralsSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      refresh={glassUntil}
    />
    <WatchListSection
      {entryZone}
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      refresh={glassUntil}
    />
    <AmendmentsSection
      patientId={storedId}
      siteZone={stored.site_time_zone ?? "UTC"}
      refresh={glassUntil}
    />
    {#if !stored.replaced_by}
      <MergeSection
        patientId={storedId}
        replaces={stored.replaces ?? []}
        merges={stored.merges}
        onchange={load}
      />
    {/if}
    <section aria-labelledby="photo-h">
      <h2 id="photo-h">{TEXT.photoTitle}</h2>
      <label for="photo-file">{TEXT.photoFile}</label>
      <input
        id="photo-file"
        type="file"
        accept="image/png,image/jpeg"
        onchange={(e) => (photoFile = e.currentTarget.files?.[0] ?? null)}
      />
      <label for="photo-why">{TEXT.photoWhy}</label>
      <input id="photo-why" bind:value={photoReason} autocomplete="off" />
      <button
        type="button"
        disabled={photoBusy}
        onclick={() => void sendPhoto(false)}
      >
        {TEXT.photoUpload}
      </button>
      {#if stored.photo_version}
        <button
          type="button"
          disabled={photoBusy}
          onclick={() => void sendPhoto(true)}
        >
          {TEXT.photoWithdraw}
        </button>
      {/if}
      {#if photoMessage}<p role="status">{photoMessage}</p>{/if}
    </section>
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
    <ImplantsSection patientId={storedId} refresh={glassUntil} />
    <RelativeHistorySection
      {entryZone}
      patientId={storedId}
      refresh={glassUntil}
    />
    <DisclosuresSection
      {entryZone}
      patientId={storedId}
      refresh={glassUntil}
      siteZone={stored.site_time_zone}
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

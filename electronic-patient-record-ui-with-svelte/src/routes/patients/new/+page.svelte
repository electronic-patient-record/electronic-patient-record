<script lang="ts">
  import { Busy } from "#lib/busy.svelte.js";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { writeFailed, writeProblem } from "#lib/answers.js";
  import { alreadyWritten, part, reasonsIn } from "#lib/api.js";
  import { newIdempotencyKey } from "#lib/idempotency.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import PatientFields from "#lib/PatientFields.svelte";
  import {
    comparisonRows,
    emptyForm,
    formToPatient,
    isRestricted,
    CANDIDATES,
    registerPatient,
    type Candidate,
    type PatientForm,
  } from "#lib/patient.js";
  import { conflictList, patientProblemList } from "#lib/conflicts.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { anything, flag } from "#lib/shape.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  let form = $state(emptyForm());
  let reason = $state("");
  let overrideReason = $state("");
  let problems = $state<string[]>([]);
  let message = $state<string | null>(null);
  // One key for this registration: a double click or a retry stores one patient (OF-1).
  let idempotencyKey = newIdempotencyKey();
  let alive = true;
  $effect(() => () => {
    alive = false;
  });
  let candidates = $state<Candidate[]>([]);
  // More records matched than the server compares; only the closest were (CQ-36).
  let candidatesCut = $state(false);
  // What was submitted, so the side-by-side view does not change while the form is edited.
  let submitted = $state<PatientForm>(emptyForm());
  const busy = new Busy();

  async function register(override: boolean) {
    await busy.run(() => registerNow(override));
  }

  async function registerNow(anyway: boolean) {
    message = null;
    problems = [];
    // "Register anyway" answers the list that was shown, for the details it was shown for. If they have been changed
    // since, what is on the screen is checked first, and that check has its own list (RV-40).
    const override =
      anyway &&
      JSON.stringify(formToPatient(form)) ===
        JSON.stringify(formToPatient(submitted));
    if (override && !overrideReason.trim()) {
      message = TEXT.overrideNeeded;
      return;
    }
    if (!override) {
      candidates = [];
      candidatesCut = false;
      submitted = { ...form };
    }
    const res = await registerPatient(
      {
        patient: formToPatient(form),
        reason: reason.trim() || undefined,
        override_reason: override ? overrideReason.trim() : undefined,
      },
      idempotencyKey,
    );
    if (!alive) return;
    if (res.status === 201 && res.body) {
      await goto(localizePath(`/patients/${res.body.id}`, locale));
      return;
    }
    // Only the service's own word that it was written counts here. A 201 that cannot be read gives no record to show,
    // so it is "not known" below, and the form and its key stay (CQ-44, RV-39).
    if (alreadyWritten(res.status, res.body)) {
      form = emptyForm();
      submitted = emptyForm();
      reason = overrideReason = "";
      candidates = [];
      candidatesCut = false;
      idempotencyKey = newIdempotencyKey();
      message = TEXT.registered.replace("{v}", ltr("1"));
      return;
    }
    const common = writeProblem(res.status, res.body);
    const reasons = reasonsIn(res.body);
    const alike = part(res.body, "candidates", CANDIDATES);
    if (common) {
      message = common;
    } else if (res.status === 409 && alike) {
      candidates = alike;
      candidatesCut = part(res.body, "candidates_cut", flag) === true;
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

  const fieldName = (f: string) =>
    ({
      family: TEXT.family,
      given: TEXT.given,
      birthDate: TEXT.birthDate,
      sex: TEXT.sex,
      nationalNumber: TEXT.nationalNumber,
      postalCode: TEXT.postalCode,
    })[f] ?? f;
  const shown = (v: string) => v || TEXT.notAvailable;
</script>

<svelte:head><title>{TEXT.registerTitle}</title></svelte:head>

<h1>{TEXT.registerTitle}</h1>

<form
  onsubmit={(e) => {
    e.preventDefault();
    void register(false);
  }}
>
  <PatientFields bind:form prefix="n" />
  <label for="n-reason">{TEXT.reason}</label>
  <input id="n-reason" bind:value={reason} autocomplete="off" />
  <button type="submit" disabled={busy.on}>{TEXT.register}</button>
</form>

{#if message}
  <p role="alert">{message}</p>
{/if}

{#if problems.length}
  <div role="alert">
    <h2>{TEXT.problems}</h2>
    <ul>
      {#each problems as p (p)}<li>{p}</li>{/each}
    </ul>
  </div>
{/if}

{#if candidates.length}
  <section aria-labelledby="dup-title" aria-live="polite">
    <h2 id="dup-title">{TEXT.duplicateTitle}</h2>
    <p>{TEXT.duplicateIntro}</p>
    {#if candidatesCut}<p>{TEXT.candidatesCut}</p>{/if}
    {#each candidates as c, i (isRestricted(c) ? `restricted-${i}` : c.existing.id)}
      {#if isRestricted(c)}
        <article class="candidate">
          <p>{TEXT.restrictedCandidate}</p>
        </article>
      {:else}
        <article class="candidate">
          <h3>
            {TEXT.decision}: {TEXT.decisions[c.decision]} ({TEXT.score}:
            {c.score.toFixed(2)})
          </h3>
          {#if c.deterministic}<p>{c.deterministic}</p>{/if}
          {#if c.conflicts.length}
            <p>{TEXT.conflicts}</p>
            <ul>
              {#each conflictList(c.conflicts, c.conflict_codes, locale) as why, i (i)}<li>
                  {why}
                </li>{/each}
            </ul>
          {/if}
          <!-- The roles are kept when the layout is not a table (XP-2, `app.css`). -->
          <!-- svelte-ignore a11y_no_redundant_roles -->
          <table class="stack" role="table">
            <thead role="rowgroup">
              <tr role="row">
                <th scope="col" role="columnheader">{TEXT.field}</th>
                <th scope="col" role="columnheader">{TEXT.entered}</th>
                <th scope="col" role="columnheader">{TEXT.existing}</th>
              </tr>
            </thead>
            <tbody role="rowgroup">
              {#each comparisonRows(submitted, c.existing.patient) as row (row.field)}
                <tr role="row">
                  <th scope="row" role="rowheader">{fieldName(row.field)}</th>
                  <td role="cell" data-label={TEXT.entered}>
                    {shown(row.entered)}
                  </td>
                  <td role="cell" data-label={TEXT.existing}>
                    {shown(row.existing)}
                    {#if row.same}<span class="same">
                        ({TEXT.sameValue})
                      </span>{/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p>
            <a href={localizePath(`/patients/${c.existing.id}`, locale)}>
              {TEXT.openExisting}
            </a>
          </p>
        </article>
      {/if}
    {/each}

    <form
      onsubmit={(e) => {
        e.preventDefault();
        void register(true);
      }}
    >
      <label for="n-override">{TEXT.overrideReason}</label>
      <textarea id="n-override" rows="3" bind:value={overrideReason}></textarea>
      <button type="submit" disabled={busy.on}>{TEXT.registerAnyway}</button>
    </form>
  </section>
{/if}

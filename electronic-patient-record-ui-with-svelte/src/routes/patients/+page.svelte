<script lang="ts">
  import NationalNumbers from "#lib/NationalNumbers.svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import { page } from "$app/state";
  import { commonProblem, part, reasonsIn } from "#lib/api.js";
  import { patientProblemList } from "#lib/conflicts.js";
  import { DEFAULT_LOCALE, localizePath } from "#lib/locales.js";
  import PatientFields from "#lib/PatientFields.svelte";
  import {
    emptyForm,
    nationalNumbers,
    patientToForm,
    searchPatients,
    searchQuery,
    type Stored,
  } from "#lib/patient.js";
  import { ltr, TEXT } from "#lib/i18n.js";
  import { anything } from "#lib/shape.js";

  const locale = $derived(page.data.locale ?? DEFAULT_LOCALE);
  let form = $state(emptyForm());
  let found = $state<Stored[] | null>(null);
  // The next page, when the API says more may follow (`Link: rel="next"`). The API fills each page past patients whose
  // refusal of disclosure hides them, so a short page says nothing about who is hidden.
  let next = $state<string | null>(null);
  let message = $state<string | null>(null);

  const busy = new Busy();
  let ticket = 0;
  let alive = true;
  $effect(() => () => {
    alive = false;
    ticket++;
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(searchNow);
  }

  async function searchNow() {
    message = null;
    next = null;
    const query = searchQuery(form);
    if (!query) {
      found = null;
      message = TEXT.searchNothing;
      return;
    }
    const mine = ++ticket;
    const res = await searchPatients(`/api/patients?${query}`);
    if (!alive || mine !== ticket) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) {
      found = null;
      // "Nobody found" and "could not look" lead to different acts: the second must not end in a new record (H-002).
      message = problem === "error" ? TEXT.searchFailed : TEXT[problem];
    } else if (res.status === 200) {
      found = res.body.results;
      next = res.next ?? null;
    } else {
      found = null;
      // A birth date that cannot be read is refused (RV-20): say why, beside that it does not mean nobody.
      const reasons = patientProblemList(
        reasonsIn(res.body) ?? [],
        part(res.body, "error_codes", anything),
        locale,
      );
      message = [TEXT.searchFailed, ...reasons].join(" ");
    }
  }

  async function more() {
    await busy.run(moreNow);
  }

  // The next page is added below the ones shown. A failure leaves them, and says so.
  async function moreNow() {
    if (!next || !found) return;
    const mine = ++ticket;
    const res = await searchPatients(next);
    if (!alive || mine !== ticket || !found) return;
    const problem = commonProblem(res.status, res.body);
    if (problem) message = TEXT[problem];
    else if (res.status === 200) {
      const shown = new Set(found.map((s) => s.id));
      found = [...found, ...res.body.results.filter((s) => !shown.has(s.id))];
      next = res.next ?? null;
    } else message = TEXT.error;
  }

  const label = (s: Stored) => {
    const f = patientToForm(s.patient);
    return [f.family, f.given].filter(Boolean).join(", ") || TEXT.notAvailable;
  };
</script>

<svelte:head><title>{TEXT.searchTitle}</title></svelte:head>

<h1>{TEXT.searchTitle}</h1>
<p>{TEXT.searchHint}</p>

<form onsubmit={submit}>
  <PatientFields
    bind:form
    prefix="s"
    only={["family", "birthDate", "nationalNumber"]}
  />
  <button type="submit" disabled={busy.on}>{TEXT.search}</button>
</form>
<p>
  <a href={localizePath("/patients/new", locale)}>{TEXT.registerLink}</a> ·
  <a href={localizePath("/patients/compare", locale)}>{TEXT.compareTitle}</a>
</p>
<p><a href={localizePath("/patients/add", locale)}>{TEXT.auLink}</a></p>

{#if message}
  <p role="alert">{message}</p>
{/if}

{#if found}
  <section aria-live="polite">
    <h2>{TEXT.results}</h2>
    <!-- A page can be empty with more to follow, so nothing is said to be absent while there is a next page (CQ-49). -->
    {#if found.length === 0 && !next}
      <p>{TEXT.noResults}</p>
    {:else if found.length > 0}
      <!-- The roles are kept when the layout is not a table (XP-2, `app.css`). -->
      <!-- svelte-ignore a11y_no_redundant_roles -->
      <table class="stack" role="table">
        <thead role="rowgroup">
          <tr role="row">
            <th scope="col" role="columnheader">
              {TEXT.family} / {TEXT.given}
            </th>
            <th scope="col" role="columnheader">{TEXT.birthDate}</th>
            <th scope="col" role="columnheader">{TEXT.nationalNumber}</th>
            <th scope="col" role="columnheader"></th>
          </tr>
        </thead>
        <tbody role="rowgroup">
          {#each found as s (s.id)}
            {const f = $derived(patientToForm(s.patient))}
            <tr role="row">
              <td role="cell" data-label={`${TEXT.family} / ${TEXT.given}`}>
                {label(s)}
                {#if f.temporaryIdentity}
                  <strong>({TEXT.temporaryIdentity})</strong>
                {/if}
              </td>
              <td role="cell" data-label={TEXT.birthDate}>
                {ltr(f.birthDate) || TEXT.notAvailable}
              </td>
              <td role="cell" data-label={TEXT.nationalNumber}>
                {#if nationalNumbers(s.patient).length > 0}<NationalNumbers
                    patient={s.patient}
                  />{:else}{TEXT.notAvailable}{/if}
              </td>
              <td role="cell">
                <a href={localizePath(`/patients/${s.id}`, locale)}>
                  {TEXT.open}<span class="sr-only"> {label(s)}</span>
                </a>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#if next}
      <p>{TEXT.resultsCapped}</p>
      <button type="button" onclick={more} disabled={busy.on}>
        {TEXT.searchMore}
      </button>
    {/if}
  </section>
{/if}

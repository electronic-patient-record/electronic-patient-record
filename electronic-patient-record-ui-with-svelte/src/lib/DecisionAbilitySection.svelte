<script lang="ts">
  // Whether a person can make one decision, now, as one person judged it (RF-8; UNREVIEWED wording). There is no score
  // and no verdict: each judgement is about one decision at one time, by someone named, with their reasons, and is shown
  // with its age because it goes out of date. A judgement is never copied forward or changed; a new view is a new
  // judgement, and one made by mistake is marked entered in error, with why (a clinician's act: the API refuses anyone
  // else). What a judgement does not record is shown beside it, and is not a verdict either. Where the latest views of two
  // people differ about one decision, the page says so and takes no side. Shown only when the API lets the reader list them.
  import { Busy } from "#lib/busy.svelte.js";
  import { call, commonProblem } from "./api.js";
  import { newIdempotencyKey, SentNow } from "./idempotency.js";
  import { TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import { typedInstant } from "./vitals.js";
  import { gapText } from "./decision-ability.js";

  type Known = "yes" | "no" | "not-known";
  type Communicates = "speaks" | "other-means" | "no" | "not-known";
  type Decides = "can" | "cannot" | "not-known";
  type Help =
    | "interpreter"
    | "communication-aid"
    | "time"
    | "place"
    | "supporter"
    | "information"
    | "other";
  interface Judgement {
    about: string;
    at: string;
    conscious: Known;
    communicates: Communicates;
    decides: Decides;
    help_given: Help[];
    help_words?: string;
    because: string;
    by: string;
  }
  interface Listed {
    id: string;
    version: number;
    state: "recorded" | "entered-in-error";
    judgement: Judgement;
    age_minutes: number | null;
    gaps: string[];
    from_merged_record: boolean;
  }

  const busy = new Busy();
  let {
    patientId,
    refresh = null,
    entryZone = undefined,
  }: {
    patientId: string;
    refresh?: string | null;
    entryZone?: string;
  } = $props();
  let ticket = 0;

  const KNOWN: Known[] = ["yes", "no", "not-known"];
  const COMMUNICATES: Communicates[] = [
    "speaks",
    "other-means",
    "no",
    "not-known",
  ];
  const DECIDES: Decides[] = ["can", "cannot", "not-known"];
  const HELP: Help[] = [
    "interpreter",
    "communication-aid",
    "time",
    "place",
    "supporter",
    "information",
    "other",
  ];

  let loaded = $state<{ judgements: Listed[]; disputed: string[] } | null>(
    null,
  );
  let loadedAt = $state<number>(Date.now());
  let elapsedMinutes = $state<number>(0);
  let loadProblem = $state<string | null>(null);
  let message = $state<string | null>(null);

  let about = $state("");
  let at = $state("");
  let atInstant = $state("");
  let atNow = $state(false);
  let conscious = $state<Known | "">("");
  let communicates = $state<Communicates | "">("");
  let decides = $state<Decides | "">("");
  let help = $state<Help[]>([]);
  let helpWords = $state("");
  let because = $state("");
  let by = $state("");
  let idempotencyKey = newIdempotencyKey();
  // "Now" as first sent under this key, kept while the answer is not known (HO-6).
  const sentNow = new SentNow();

  let marking = $state<string | null>(null);
  let why = $state("");

  async function load() {
    const forId = patientId;
    const mine = ++ticket;
    const res = await call<{ judgements: Listed[]; disputed: string[] }>(
      "GET",
      `/api/patients/${forId}/decision-ability`,
    );
    if (forId !== patientId || mine !== ticket) return;
    if (res.status === 200 && res.body) {
      loaded = res.body;
      loadedAt = Date.now();
      elapsedMinutes = 0;
      loadProblem = null;
    } else if (res.status === 403) {
      loaded = null;
      loadProblem = null;
    } else {
      loaded = null;
      loadProblem = TEXT.daUnreadable;
    }
  }

  $effect(() => {
    void patientId;
    void refresh;
    void load();
  });

  $effect(() => {
    const timer = setInterval(() => {
      elapsedMinutes = Math.max(
        0,
        Math.floor((Date.now() - loadedAt) / 60_000),
      );
    }, 60_000);
    return () => clearInterval(timer);
  });

  /** How old a judgement is, in words; it goes out of date by its age. */
  function ageText(minutes: number | null): string {
    if (minutes === null) return TEXT.daAgeUnknown;
    const total = minutes + elapsedMinutes;
    if (total < 60) return TEXT.daAgeMinutes.replace("{n}", String(total));
    if (total < 48 * 60)
      return TEXT.daAgeHours.replace("{n}", String(Math.floor(total / 60)));
    return TEXT.daAgeDays.replace("{n}", String(Math.floor(total / (24 * 60))));
  }

  function toggle(h: Help, on: boolean) {
    help = on
      ? [...help.filter((x) => x !== h), h]
      : help.filter((x) => x !== h);
  }

  async function record(event: SubmitEvent) {
    event.preventDefault();
    await busy.run(() => recordNow());
  }

  async function recordNow() {
    message = null;
    const when = typedInstant(at, entryZone, atInstant, atNow);
    if (!atNow) sentNow.drop("at");
    const unanswered = [
      [about.trim(), TEXT.daAbout],
      [atNow ? "now" : at, TEXT.daAt],
      [conscious, TEXT.daConscious],
      [communicates, TEXT.daCommunicates],
      [decides, TEXT.daDecides],
      [help.includes("other") ? helpWords.trim() : "set", TEXT.daHelpWords],
      [because.trim(), TEXT.daBecause],
      [by.trim(), TEXT.daBy],
    ]
      .filter(([v]) => v === "")
      .map(([, label]) => label);
    if (unanswered.length > 0) {
      message = TEXT.rfUnanswered.replace("{fields}", unanswered.join(", "));
      return;
    }
    if ("problem" in when) {
      message = when.problem;
      return;
    }
    const judgement = {
      about: about.trim(),
      at: atNow ? sentNow.at("at") : when.at,
      conscious,
      communicates,
      decides,
      help_given: HELP.filter((h) => help.includes(h)),
      ...(helpWords.trim() ? { help_words: helpWords.trim() } : {}),
      because: because.trim(),
      by: by.trim(),
    };
    const res = await call(
      "POST",
      `/api/patients/${patientId}/decision-ability`,
      { judgement },
      undefined,
      { idempotencyKey },
    );
    sentNow.answered(res.status);
    const common = commonProblem(res.status, res.body);
    const body = res.body as { errors?: string[] } | null;
    if (common) message = TEXT[common];
    else if (res.status === 201) {
      about = at = helpWords = because = by = "";
      atNow = false;
      conscious = communicates = decides = "";
      help = [];
      idempotencyKey = newIdempotencyKey();
      message = TEXT.rfSaved;
      await load();
    } else if (res.status === 422 && body?.errors)
      message = body.errors.join(" ");
    else message = TEXT.error;
  }

  async function markError(event: SubmitEvent, r: Listed) {
    event.preventDefault();
    await busy.run(async () => {
      message = null;
      if (!why.trim()) {
        message = TEXT.rfWhyNeeded;
        return;
      }
      const res = await call(
        "POST",
        `/api/patients/${patientId}/decision-ability/${r.id}/entered-in-error`,
        { expected_version: r.version, reason: why.trim() },
      );
      const common = commonProblem(res.status, res.body);
      const body = res.body as { errors?: string[] } | null;
      if (common) message = TEXT[common];
      else if (res.status === 200) {
        marking = null;
        why = "";
        message = TEXT.rfSaved;
        await load();
      } else if (res.status === 409) {
        marking = null;
        message = TEXT.rfChanged;
        await load();
      } else if (res.status === 422 && body?.errors)
        message = body.errors.join(" ");
      else message = TEXT.error;
    });
  }
</script>

{#snippet choose<T extends string>(
  id: string,
  label: string,
  value: T | "",
  options: T[],
  words: Record<string, string>,
  set: (v: T) => void,
)}
  <label for={id}>{label}</label>
  <select
    {id}
    {value}
    onchange={(e) => set((e.currentTarget as HTMLSelectElement).value as T)}
  >
    <option value="" disabled>{TEXT.anChoose}</option>
    {#each options as o (o)}
      <option value={o}>{words[o]}</option>
    {/each}
  </select>
{/snippet}

{#if loaded || loadProblem}
  <section aria-labelledby="decision-ability-h">
    <h2 id="decision-ability-h">{TEXT.daTitle}</h2>
    <p role="note">{TEXT.daIntro}</p>
    {#if loadProblem}
      <!-- Louder than "none recorded", but not an alert: the page keeps those for what the reader just did. -->
      <p><strong>{loadProblem}</strong></p>
    {:else if loaded}
      {#each loaded.disputed as d (d)}
        <p class="disputed">
          <strong>{TEXT.daDisputed.replace("{about}", d)}</strong>
        </p>
      {/each}
      {#if loaded.judgements.length === 0}
        <p>{TEXT.anNone}</p>
      {:else}
        <ul>
          {#each loaded.judgements as r (r.id)}
            <li>
              <strong>{r.judgement.about}</strong>
              · {(TEXT.daDecidesWords as Record<string, string>)[
                r.judgement.decides
              ]}
              · {ageText(r.age_minutes)} · {r.judgement.by}
              · {TEXT.daBecause}: {r.judgement.because}
              {#if r.from_merged_record}· {TEXT.refusalFromMerged}{/if}
              {#if r.state === "entered-in-error"}
                · {TEXT.anEnteredInError}
              {:else}
                {#if r.gaps.length > 0}
                  <ul>
                    {#each r.gaps as g (g)}<li>{gapText(g, TEXT)}</li>{/each}
                  </ul>
                {/if}
                <button
                  type="button"
                  onclick={() => {
                    marking = r.id;
                    why = "";
                    message = null;
                  }}
                >
                  {TEXT.rfError}
                </button>
                {#if marking === r.id}
                  <form onsubmit={(e) => markError(e, r)}>
                    <label for="da-why">{TEXT.rfErrorWhy}</label>
                    <input id="da-why" bind:value={why} autocomplete="off" />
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
      <h3>{TEXT.daRecord}</h3>
      <form onsubmit={record}>
        <label for="da-about">{TEXT.daAbout}</label>
        <input id="da-about" bind:value={about} autocomplete="off" />
        <SiteTimeInput
          id="da-at"
          label={TEXT.daAt}
          zone={entryZone}
          bind:value={at}
          bind:instant={atInstant}
          bind:now={atNow}
        />
        {@render choose(
          "da-conscious",
          TEXT.daConscious,
          conscious,
          KNOWN,
          TEXT.anKnown,
          (v) => (conscious = v),
        )}
        {@render choose(
          "da-communicates",
          TEXT.daCommunicates,
          communicates,
          COMMUNICATES,
          TEXT.daCommunicatesWords,
          (v) => (communicates = v),
        )}
        <fieldset>
          <legend>{TEXT.daHelp}</legend>
          {#each HELP as h (h)}
            <label>
              <input
                type="checkbox"
                checked={help.includes(h)}
                onchange={(e) =>
                  toggle(h, (e.currentTarget as HTMLInputElement).checked)}
              />
              {(TEXT.daHelpWordsOf as Record<string, string>)[h]}
            </label>
          {/each}
        </fieldset>
        <label for="da-help-words">{TEXT.daHelpWords}</label>
        <input id="da-help-words" bind:value={helpWords} autocomplete="off" />
        {@render choose(
          "da-decides",
          TEXT.daDecides,
          decides,
          DECIDES,
          TEXT.daDecidesWords,
          (v) => (decides = v),
        )}
        <label for="da-because">{TEXT.daBecause}</label>
        <input id="da-because" bind:value={because} autocomplete="off" />
        <label for="da-by">{TEXT.daBy}</label>
        <input id="da-by" bind:value={by} autocomplete="off" />
        <button type="submit" disabled={busy.on}>{TEXT.daSave}</button>
      </form>
    {/if}
    {#if message}<p role="status">{message}</p>{/if}
  </section>
{/if}

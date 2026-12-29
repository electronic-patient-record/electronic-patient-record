<script lang="ts">
  // Record a suspicion on a referral (RS-1, RS-8). The pathways are the service's newest versions; the
  // form offers only what the chosen pathway asks for (a band, its factors, its subtype list, the
  // person's agreement) and defaults nothing a clinician must decide: whether the patient was told has
  // no preselected answer. The service checks every rule again and its refusal is shown as it gives it.
  import RuleSource from "./RuleSource.svelte";
  import { Busy } from "#lib/busy.svelte.js";
  import { call } from "./api.js";
  import { handle, type WriteMessage } from "./answers.js";
  import { newIdempotencyKey, SentNow } from "./idempotency.js";
  import {
    EMPTY_FORM,
    buildSuspicion,
    pathwaySource,
    type Pathway,
    type RaiseForm,
  } from "./suspicions.js";
  import { TEXT } from "./i18n.js";
  import SiteTimeInput from "./SiteTimeInput.svelte";
  import Said from "./Said.svelte";

  let {
    patientId,
    referralId,
    pathways,
    entryZone,
    done,
  }: {
    patientId: string;
    referralId: string;
    pathways: Pathway[];
    entryZone: string | undefined;
    done: () => void;
  } = $props();

  const busy = new Busy();
  const sentNow = new SentNow();
  let f = $state<RaiseForm>({ ...EMPTY_FORM, factors: [] });
  let message = $state<WriteMessage | null>(null);
  let idempotencyKey = newIdempotencyKey();
  let visit = 0;
  const chosen = $derived(pathways.find((p) => p.id === f.pathway));
  const id = (name: string) => `raise-${name}-${referralId}`;

  function clear() {
    f = { ...EMPTY_FORM, factors: [] };
    sentNow.drop("point");
    idempotencyKey = newIdempotencyKey();
  }

  const targetKey = $derived(`${patientId}:${referralId}`);
  $effect(() => {
    void targetKey;
    visit++;
    clear();
    message = null;
    return () => {
      visit++;
    };
  });

  async function send(event: SubmitEvent) {
    event.preventDefault();
    if (!f.pointNow) sentNow.drop("point");
    const built = buildSuspicion(f, pathways, entryZone);
    if (built.problems.length > 0) {
      message = TEXT.raiseMissing.replace(
        "{fields}",
        built.problems.map((p) => TEXT.raiseProblems[p]).join(", "),
      );
      if (built.time) message += ` ${built.time}`;
      return;
    }
    const body =
      f.pointNow && built.body
        ? { ...built.body, point_of_suspicion: sentNow.at("point") }
        : built.body;
    await busy.run(async () => {
      message = null;
      const at = visit;
      const forPatient = patientId;
      const forReferral = referralId;
      const res = await call(
        "POST",
        `/api/patients/${forPatient}/referrals/${forReferral}/suspicion`,
        body,
        undefined,
        { idempotencyKey },
      );
      if (at !== visit) return;
      sentNow.answered(res.status, res.body);
      await handle(res, (m) => (message = m), {
        ok: {
          say: TEXT.raiseDone,
          then: () => {
            clear();
            done();
          },
        },
        conflict: { say: TEXT.referralChanged, then: done },
      });
    });
  }
</script>

<details>
  <summary>{TEXT.raiseTitle}</summary>
  <form onsubmit={send} novalidate>
    <label for={id("pathway")}>{TEXT.raisePathway}</label>
    <select id={id("pathway")} bind:value={f.pathway}>
      <option value="">{TEXT.raiseChoose}</option>
      {#each pathways as p (p.id)}
        <option value={p.id}>
          {p.title}{p.approved_by.trim() ? "" : ` ${TEXT.raiseDraft}`}
        </option>
      {/each}
    </select>
    {#if chosen}
      <RuleSource
        rule={chosen.id}
        version={chosen.version}
        source={pathwaySource(chosen)}
      />
    {/if}
    <label for={id("condition")}>{TEXT.raiseCondition}</label>
    <input
      id={id("condition")}
      bind:value={f.condition}
      maxlength="200"
      autocomplete="off"
    />
    <SiteTimeInput
      id={id("point")}
      label={TEXT.raisePoint}
      zone={entryZone}
      bind:value={f.point}
      bind:instant={f.pointInstant}
      bind:now={f.pointNow}
    />
    <label for={id("source")}>{TEXT.raiseSource}</label>
    <select id={id("source")} bind:value={f.source}>
      <option value="">{TEXT.raiseChoose}</option>
      {#each Object.entries(TEXT.raiseSources) as [v, words] (v)}
        <option value={v}>{words}</option>
      {/each}
    </select>
    <label for={id("by")}>{TEXT.raiseBy}</label>
    <input id={id("by")} bind:value={f.by} maxlength="200" autocomplete="off" />
    <label for={id("grounds")}>{TEXT.raiseGroundsKind}</label>
    <select id={id("grounds")} bind:value={f.groundsKind}>
      <option value="">{TEXT.raiseChoose}</option>
      {#each Object.entries(TEXT.raiseGroundsKinds) as [v, words] (v)}
        <option value={v}>{words}</option>
      {/each}
    </select>
    <label for={id("detail")}>{TEXT.raiseGroundsDetail}</label>
    <input
      id={id("detail")}
      bind:value={f.groundsDetail}
      maxlength="500"
      autocomplete="off"
    />
    {#if f.groundsKind === "result"}
      <label for={id("result")}>{TEXT.raiseResultId}</label>
      <input id={id("result")} bind:value={f.resultId} autocomplete="off" />
    {/if}
    <fieldset>
      <legend>{TEXT.raiseTold}</legend>
      <label>
        <input type="radio" value="told" bind:group={f.told} />
        {TEXT.raiseToldYes}
      </label>
      <label>
        <input type="radio" value="not-told" bind:group={f.told} />
        {TEXT.raiseToldNo}
      </label>
    </fieldset>
    {#if chosen && chosen.band.length > 0}
      <label for={id("band")}>{TEXT.raiseBand}</label>
      <select id={id("band")} bind:value={f.band}>
        <option value="">{TEXT.raiseChoose}</option>
        {#each chosen.band as b (b.id)}
          <option value={b.id}>{b.text}</option>
        {/each}
      </select>
    {/if}
    {#if chosen && chosen.factor.length > 0}
      <fieldset>
        <legend>{TEXT.raiseFactors}</legend>
        {#each chosen.factor as x (x.id)}
          <label>
            <input type="checkbox" value={x.id} bind:group={f.factors} />
            {x.text}
          </label>
        {/each}
      </fieldset>
    {/if}
    {#if chosen?.subtypes}
      <label for={id("subtype")}>{chosen.subtypes.title}</label>
      <select id={id("subtype")} bind:value={f.subtype}>
        <option value="">
          {chosen.subtypes.required ? TEXT.raiseChoose : TEXT.raiseSubtypeNone}
        </option>
        {#each chosen.subtypes.code as c (c.code)}
          <option value={c.code}>{c.name}</option>
        {/each}
      </select>
    {/if}
    {#if chosen?.needs_agreement}
      <fieldset>
        <legend>{TEXT.raiseAgreed}</legend>
        <label>
          <input type="radio" value="yes" bind:group={f.agreed} />
          {TEXT.raiseAgreedYes}
        </label>
        <label>
          <input type="radio" value="no" bind:group={f.agreed} />
          {TEXT.raiseAgreedNo}
        </label>
      </fieldset>
    {/if}
    <label for={id("instruction")}>{TEXT.raiseInstruction}</label>
    <input
      id={id("instruction")}
      bind:value={f.instruction}
      maxlength="500"
      autocomplete="off"
    />
    <button disabled={busy.on} type="submit">{TEXT.raiseSend}</button>
  </form>
  <Said bind:message />
</details>

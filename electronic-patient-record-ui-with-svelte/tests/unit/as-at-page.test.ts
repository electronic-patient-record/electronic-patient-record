import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AsAtPage from "../../src/routes/patients/[id]/as-at/+page.svelte";
import { leftOutText, pastTitle } from "../../src/lib/as-at";
import { STRINGS } from "../../src/lib/strings";

// EH-2, EH-15, H-068. The whole page, with only the network and the address replaced.
vi.mock("$app/state", () => ({
  page: {
    params: { id: "p1" },
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/p1/as-at"),
  },
}));

const PATIENT = {
  id: "p1",
  version: 4,
  author: "dr-a",
  site_time_zone: "UTC",
  site_time_zone_set: true,
  photo_version: null,
  photo_record_version: 2,
  replaces: [],
  merges: [],
  patient: {
    names: [{ family: "Rivers", given: ["Morgan"] }],
    birth_date: "1980-02-14",
    identifiers: [],
    addresses: [],
    telecom: [],
  },
};
const AT = "2026-12-01T10:00:00.000000Z";
const facts = {
  basis: "reconstruction-of-stored-versions",
  left_out: ["amendment-notices", "what-a-screen-showed"],
  as_at: AT,
  read_at: "2026-12-18T10:00:00.000000Z",
};
const entry = (id: string, record: unknown, changed_since: boolean) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "dr",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  record,
  changed_since,
});
const asthma = { title: "asthma", certainty: "confirmed", status: "active" };
const problems = (entries: unknown[], over = {}) => ({
  ...facts,
  entries,
  completeness: "whole",
  summary: { state: "active" },
  ...over,
});
const allergies = (over = {}) => ({
  ...facts,
  allergies: [],
  statement: null,
  summary: { state: "not-recorded" },
  ...over,
});

const refused = (id: string, refusal: object, over = {}) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "dr",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  from_merged_record: false,
  changed_since: false,
  refusal: {
    treatment: "blood products",
    state: "stands",
    identity: "certain",
    ...refusal,
  },
  ...over,
});
const refusals = (list: unknown[]) => ({
  ...facts,
  refusals: list,
  summary: { state: list.length ? "recorded" : "none-recorded" },
});

const implanted = (id: string, implant: object, over = {}) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "dr",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  state: "stands",
  reason: null,
  from_merged_record: false,
  changed_since: false,
  implant: {
    device: "nerve stimulator",
    site: "lower back",
    implanted_on: "2010-01-01",
    mri: "unsafe",
    source: "operation note",
    ...implant,
  },
  ...over,
});
const implants = (list: unknown[]) => ({
  ...facts,
  implants: list,
  summary: {
    state: list.length ? "recorded" : "none-recorded",
    in_place: [],
    mri_unsafe_in_place: [],
    mri_not_known_in_place: [],
  },
});

const need = (id: string, adjustment: object, over = {}) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "reception",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  adjustment: {
    code: "interpreter-spoken",
    note: "Polish",
    status: "active",
    review_by: null,
    reason: "their daughter said",
    ...adjustment,
  },
  category: "interpreting",
  display: "Spoken language interpreter",
  overdue: false,
  from_merged_record: false,
  changed_since: false,
  ...over,
});
const needs = (list: unknown[]) => ({ ...facts, adjustments: list });

const reading = (id: string, over = {}) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "nurse",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  site_zone: "UTC",
  code: "8867-4",
  value: 71,
  unit: "/min",
  range: { low: 60, high: 100 },
  effective_at: "2026-11-01T09:50:00Z",
  status: "final",
  flag: "normal",
  from_merged_record: false,
  changed_since: false,
  ...over,
});
const readings = (list: unknown[]) => ({ ...facts, observations: list });

const sent = (id: string, over = {}, referral = {}) => ({
  id,
  patient_id: "p1",
  version: 1,
  author: "dr",
  recorded_at: "2026-11-01T10:00:00.000000Z",
  state: "requested",
  referral: {
    recipient: "Cardiology",
    reason: "Chest pain",
    question: "Please assess",
    priority: "urgent",
    ...referral,
  },
  last_event: { event: "request" },
  from_merged_record: false,
  changed_since: false,
  ...over,
});
const referrals = (list: unknown[]) => ({ ...facts, referrals: list });

type Answer = { status: number; body: unknown };
let answers: Record<string, Answer>;
let asked: string[];
beforeEach(() => {
  asked = [];
  answers = {
    "/api/proxy/api/patients/p1": { status: 200, body: PATIENT },
    allergies: { status: 200, body: allergies() },
    problems: {
      status: 200,
      body: problems([
        entry("a", asthma, true),
        entry("b", { ...asthma, title: "gout" }, false),
      ]),
    },
    "relative-history": { status: 200, body: problems([]) },
    "treatment-refusals": { status: 200, body: refusals([]) },
    implants: { status: 200, body: implants([]) },
    adjustments: { status: 200, body: needs([]) },
    observations: { status: 200, body: readings([]) },
    referrals: { status: 200, body: referrals([]) },
  };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      const kind = /([a-z-]+)\/as-at\?/.exec(url)?.[1];
      if (kind) asked.push(url);
      const { status, body } = answers[kind ?? url] ?? {
        status: 404,
        body: {},
      };
      return new Response(JSON.stringify(body), { status });
    }),
  );
});
afterEach(() => vi.unstubAllGlobals());

const ask = async (wall = "2026-12-01T10:00") => {
  await fireEvent.input(await screen.findByLabelText(/^The past time/), {
    target: { value: wall },
  });
  await fireEvent.click(screen.getByRole("button", { name: STRINGS.asShow }));
};
const list = (name: string) =>
  screen.findByRole("region", {
    name: pastTitle(name, AT, "UTC"),
  });
const words = (e: Element) => e.textContent!.replace(/\s+/g, " ").trim();

describe("the record at a past time (EH-15, H-068)", () => {
  it("asks for nothing until a time is given, and always says that it is not the record as it is now", async () => {
    render(AsAtPage);
    expect(screen.getByText(STRINGS.asWarning)).toBeTruthy();
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.asShow }),
    );
    expect(screen.getByRole("status").textContent).toBe(
      STRINGS.vitalTimeInvalid,
    );
    expect(asked).toEqual([]);
    expect(screen.getByText(STRINGS.asWarning)).toBeTruthy();
  });

  it("drops the past and today's banner on a denied record even when a list fails", async () => {
    render(AsAtPage);
    await ask();
    await screen.findByText(/asthma/);
    const patient = "/api/proxy/api/patients/p1";
    answers[patient] = { status: 403, body: {} };
    answers.implants = { status: 503, body: {} };
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    await screen.findByText(STRINGS.forbidden);
    expect(document.body.textContent).not.toMatch(/asthma|RIVERS/);
    expect(
      vi.mocked(fetch).mock.calls.filter(([url]) => url === patient),
    ).toHaveLength(2);
  });

  it("removes a denied historical list while keeping a failed list at its previous time", async () => {
    answers.implants!.body = implants([implanted("test", {})]);
    render(AsAtPage);
    await ask();
    await screen.findByText(/asthma/);
    await screen.findByText(/nerve stimulator/);
    answers.problems = { status: 403, body: {} };
    answers.implants = { status: 503, body: {} };
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    await screen.findByText(/the latest check failed/);
    expect(document.body.textContent).not.toContain("asthma");
    expect(document.body.textContent).toContain("nerve stimulator");
    expect(asked).toHaveLength(14);
  });

  it("clears a denied open relative history on an incomplete refresh", async () => {
    answers["relative-history"]!.body = problems([
      entry(
        "r",
        {
          genetic: "full-sibling",
          member: 1,
          environment: "childhood",
          condition: "example family condition",
          presence: "present",
          source: "patient",
          status: "recorded",
        },
        false,
      ),
    ]);
    render(AsAtPage);
    await ask();
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rhOpen }),
    );
    await screen.findByText(/example family condition/);
    answers["relative-history"] = { status: 403, body: {} };
    answers.problems = { status: 503, body: {} };
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    await screen.findByText(/the latest check failed/);
    expect(document.body.textContent).not.toContain("example family condition");
    expect(document.body.textContent).toContain("asthma");
    expect(
      asked.filter((url) => url.includes("relative-history")),
    ).toHaveLength(2);
  });

  it("heads every list with its time, says what has changed since, and what it leaves out", async () => {
    render(AsAtPage);
    await ask();
    const s = await list(STRINGS.summaryElsewhereItems.problems);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(2));
    const [first, second] = [...s.querySelectorAll("li")].map(words);
    expect(first).toBe(`Confirmed: asthma · active · ${STRINGS.asChanged}`);
    expect(second).toBe("Confirmed: gout · active");
    expect(asked).toHaveLength(7);
    for (const url of asked)
      expect(decodeURIComponent(url)).toMatch(/as-at\?time=2026-12-01T10:00/);
    const left = screen.getByRole("region", { name: STRINGS.asLeftOut });
    expect([...left.querySelectorAll("li")].map(words)).toEqual([
      STRINGS.asLeftOutWords["amendment-notices"],
      STRINGS.asLeftOutWords["what-a-screen-showed"],
    ]);
    // Nothing of the past is printed.
    for (const heading of screen.getAllByText(/as stored at/))
      expect(heading.closest(".no-print")).not.toBeNull();
  });

  it("an empty list is not 'none', and a statement of no known allergies is said with its own time", async () => {
    render(AsAtPage);
    await ask();
    const s = await list(STRINGS.allergiesTitle);
    await waitFor(() => expect(words(s)).toContain(STRINGS.asNone));
    expect(words(s)).toContain(STRINGS.bannerAllergiesUnknown);

    answers.allergies!.body = allergies({
      summary: {
        state: "no-known",
        asserted_at: "2026-11-02T08:00:00.000000Z",
        asserted_by: "dr",
      },
    });
    await ask();
    await waitFor(async () =>
      expect(words(await list(STRINGS.allergiesTitle))).toContain(
        "2026-11-02 08:00 UTC",
      ),
    );
  });

  it("does not show an answer that does not say its time or whether an entry has changed since", async () => {
    const silent = { ...entry("a", asthma, true), changed_since: undefined };
    const undated = problems([entry("a", asthma, true)], { as_at: undefined });
    for (const body of [problems([silent]), undated]) {
      answers.problems = { status: 200, body };
      const { unmount } = render(AsAtPage);
      await ask();
      expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe(
        "alert",
      );
      expect(document.body.textContent).not.toContain("asthma");
      unmount();
    }
  });

  it("says why a list is not shown: the time, the reader, or a failure", async () => {
    for (const [status, text] of [
      [400, STRINGS.asBadTime],
      [403, STRINGS.notShownToYou],
      [500, STRINGS.wsUnreadable],
    ] as const) {
      answers.problems = { status, body: {} };
      const { unmount } = render(AsAtPage);
      await ask();
      expect((await screen.findByText(text)).role).toBe("alert");
      unmount();
    }
  });

  it("says what was refused then in the record's words, whatever its state, and what has changed since", async () => {
    answers["treatment-refusals"]!.body = refusals([
      refused("a", { if_life_at_risk: "yes" }, { changed_since: true }),
      refused("b", {
        state: "doubted",
        doubt: "said in pain",
        circumstances: "at any time",
        identity: "uncertain",
      }),
      refused("c", { state: "withdrawn", treatment: "dialysis" }),
      refused(
        "d",
        { state: "entered-in-error", treatment: "surgery" },
        { patient_id: "p2", from_merged_record: true },
      ),
    ]);
    render(AsAtPage);
    await ask();
    const s = await list(STRINGS.emRefusals);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(4));
    expect([...s.querySelectorAll("li")].map(words)).toEqual([
      `Stands: blood products · ${STRINGS.emLifeAtRisk}: ${STRINGS.emLifeWords.yes} · ${STRINGS.asChanged}`,
      `${STRINGS.emStates.doubted}: blood products · ${STRINGS.emCircumstances}: at any time · ${STRINGS.emDoubt}: said in pain · ${STRINGS.refusalIdentityUncertain}`,
      `${STRINGS.emStates.withdrawn}: dialysis`,
      `${STRINGS.emStates["entered-in-error"]}: surgery · ${STRINGS.refusalFromMerged}`,
    ]);
  });

  it("says what was implanted then, its MRI status as recorded, and what was taken out or a mistake", async () => {
    answers.implants!.body = implants([
      implanted("a", {}, { changed_since: true }),
      implanted("b", { mri: "not-known", removed_on: "2026-11-01" }),
      implanted("c", { device: "clip" }, { state: "entered-in-error" }),
    ]);
    const { unmount } = render(AsAtPage);
    await ask();
    const s = await list(STRINGS.summaryImplants);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(3));
    const lines = [...s.querySelectorAll("li")].map(words);
    expect(lines[0]).toMatch(/^nerve stimulator · lower back · /);
    expect(lines[0]).toContain(STRINGS.implantMri.unsafe);
    expect(lines[0]).toContain(STRINGS.asChanged);
    expect(lines[0]).not.toContain(STRINGS.anEnteredInError);
    expect(lines[1]).toContain(STRINGS.implantMri["not-known"]);
    expect(lines[1]).toContain(
      STRINGS.implantRemoved.replace("{day}", "2026-11-01"),
    );
    expect(lines[2]).toContain(`clip`);
    expect(lines[2]).toContain(STRINGS.anEnteredInError);
    unmount();

    // One that does not say whether it has changed since is not shown, and is not "none".
    answers.implants!.body = implants([
      implanted("a", {}, { changed_since: undefined }),
    ]);
    render(AsAtPage);
    await ask();
    expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe("alert");
    expect(words(await list(STRINGS.summaryImplants))).not.toContain(
      STRINGS.asNone,
    );
  });

  it("says what the person needed then, whether its check was overdue then, and what had ended", async () => {
    answers.adjustments!.body = needs([
      need("a", {}, { changed_since: true }),
      need(
        "b",
        { code: "braille", note: null, review_by: "2026-10-01" },
        { overdue: true },
      ),
      need("c", { code: "hoist", note: null, status: "ended" }),
    ]);
    const { unmount } = render(AsAtPage);
    await ask();
    const s = await list(STRINGS.adjustmentTitle);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(3));
    const lines = [...s.querySelectorAll("li")].map(words);
    expect(lines[0]).toContain(
      `${STRINGS.adjustmentCodes["interpreter-spoken"]} (Polish)`,
    );
    expect(lines[0]).toContain(STRINGS.asChanged);
    expect(lines[0]).toContain(STRINGS.adjustmentNoReview);
    expect(lines[1]).toContain(
      STRINGS.adjustmentReviewOverdue.replace("{date}", "2026-10-01"),
    );
    expect(lines[1]).not.toContain(STRINGS.asChanged);
    expect(lines[2]).toContain(
      STRINGS.adjustmentEndedOn.split("{when}")[0]!.trim(),
    );
    // Why it was recorded is in its history, not here.
    expect(words(s)).not.toContain("daughter");
    unmount();

    // One that does not say whether it has changed since is not shown, and is not "none".
    answers.adjustments!.body = needs([
      need("a", {}, { changed_since: undefined }),
    ]);
    render(AsAtPage);
    await ask();
    expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe("alert");
    expect(words(await list(STRINGS.adjustmentTitle))).not.toContain(
      STRINGS.asNone,
    );
  });

  it("says which readings were written down by then, when each was taken and written, and which was a mistake", async () => {
    answers.observations!.body = readings([
      reading("a", { changed_since: true }),
      reading("b", {
        value: 117,
        flag: "high",
        effective_at: "2026-11-01T04:00:00Z",
      }),
      reading("c", { status: "entered-in-error" }),
      reading("d", { value: null, absent_reason: "declined", flag: null }),
    ]);
    const { unmount } = render(AsAtPage);
    await ask();
    const s = await list(STRINGS.vitalsTitle);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(4));
    const lines = [...s.querySelectorAll("li")].map(words);
    expect(lines[0]).toContain("71");
    expect(lines[0]).toContain("09:50");
    expect(lines[0]).toContain("10:00");
    expect(lines[0]).toContain(STRINGS.asChanged);
    expect(lines[0]).not.toContain(STRINGS.anEnteredInError);
    expect(lines[1]).toContain(STRINGS.vitalFlags.high);
    // Written down six hours after it was taken: said, as on the record page.
    expect(lines[1]).toContain(STRINGS.vitalWrittenLate.split(":")[0]);
    expect(lines[1]).not.toContain(STRINGS.asChanged);
    expect(lines[2]).toContain(STRINGS.anEnteredInError);
    expect(lines[3]).toContain(STRINGS.vitalAbsent.declined);
    unmount();

    // One that does not say whether it has changed since is not shown, and is not "none".
    answers.observations!.body = readings([
      reading("a", { changed_since: undefined }),
    ]);
    render(AsAtPage);
    await ask();
    expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe("alert");
    expect(words(await list(STRINGS.vitalsTitle))).not.toContain(
      STRINGS.asNone,
    );
  });

  it("says where each referral was then, offers no step, and says that a suspicion is not here", async () => {
    answers.referrals!.body = referrals([
      sent("a", { changed_since: true }),
      sent(
        "b",
        {
          state: "no-show",
          last_event: { missed: { code: "unknown", words: "Not told" } },
          patient_id: "p2",
        },
        {
          late_entry: {
            occurred_at: "2026-10-30T09:15:00.000000Z",
            source: "downtime",
          },
        },
      ),
      sent("c", { state: "no-show" }),
    ]);
    const { unmount } = render(AsAtPage);
    await ask();
    const s = await list(STRINGS.referralsTitle);
    await waitFor(() => expect(s.querySelectorAll("li")).toHaveLength(3));
    const lines = [...s.querySelectorAll("li")].map(words);
    for (const word of [
      "Cardiology",
      STRINGS.referralPriorities.urgent,
      STRINGS.referralStates.requested,
      "Chest pain",
      "Please assess",
      STRINGS.asChanged,
    ])
      expect(lines[0]).toContain(word);
    expect(lines[1]).toContain(STRINGS.referralStates["no-show"]);
    expect(lines[1]).toContain("Not told");
    expect(lines[1]).toContain("2026-10-30 09:15");
    expect(lines[1]).not.toContain(STRINGS.asChanged);
    expect(lines[2]).toContain(STRINGS.referralMissedNotRecorded);
    expect(words(s)).toContain(STRINGS.asReferralNote);
    expect(s.querySelectorAll("button")).toHaveLength(0);
    unmount();

    // One that does not say whether it has changed since is not shown, and is not "none".
    answers.referrals!.body = referrals([
      sent("a", { changed_since: undefined }),
    ]);
    render(AsAtPage);
    await ask();
    expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe("alert");
    expect(words(await list(STRINGS.referralsTitle))).not.toContain(
      STRINGS.asNone,
    );
  });

  it("an answer about refusals that cannot be read is not shown as none", async () => {
    for (const body of [
      refusals([refused("a", { state: "lapsed" })]),
      refusals([refused("a", {}, { changed_since: undefined })]),
      refusals([refused("a", {}, { patient_id: undefined })]),
    ]) {
      answers["treatment-refusals"] = { status: 200, body };
      const { unmount } = render(AsAtPage);
      await ask();
      expect((await screen.findByText(STRINGS.wsUnreadable)).role).toBe(
        "alert",
      );
      expect(words(await list(STRINGS.emRefusals))).not.toContain(
        STRINGS.asNone,
      );
      unmount();
    }
  });

  it("says when entries are withheld", async () => {
    answers.problems!.body = problems([], {
      completeness: "partial",
      withheld: 2,
    });
    render(AsAtPage);
    await ask();
    expect(await screen.findByText(/2 more withheld/)).toBeTruthy();
  });

  it("reads conditions in relatives only when asked for, and forgets them when another time is asked", async () => {
    answers["relative-history"]!.body = problems([
      entry(
        "r",
        {
          genetic: "full-sibling",
          member: 1,
          environment: "childhood",
          condition: "Huntington disease",
          presence: "present",
          source: "patient",
          status: "recorded",
        },
        false,
      ),
    ]);
    render(AsAtPage);
    await ask();
    const open = await screen.findByRole("button", { name: STRINGS.rhOpen });
    expect(asked.some((u) => u.includes("relative-history"))).toBe(false);
    await fireEvent.click(open);
    const s = await list(STRINGS.summaryElsewhereItems.relatives);
    await waitFor(() =>
      expect(words(s.querySelector("li")!)).toMatch(
        /^Full sibling 1 · Huntington disease/,
      ),
    );
    await ask("2026-11-20T10:00");
    expect(document.body.textContent).not.toContain("Huntington");
  });
});

it("has words for everything the service says a past answer leaves out", () => {
  const schemas = (
    JSON.parse(
      readFileSync(
        "../electronic-patient-record-service-with-rust/openapi.json",
        "utf8",
      ),
    ) as {
      components: {
        schemas: Record<
          string,
          { properties: { left_out: { items: { enum: string[] } } } }
        >;
      };
    }
  ).components.schemas;
  const named = schemas.AllergiesAsAt!.properties.left_out.items.enum;
  expect(Object.keys(STRINGS.asLeftOutWords).sort()).toEqual([...named].sort());
  expect(leftOutText("a new one")).toBe("a new one");
});

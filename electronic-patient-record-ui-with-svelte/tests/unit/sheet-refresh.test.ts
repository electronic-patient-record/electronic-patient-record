import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Emergency from "../../src/routes/patients/[id]/emergency/+page.svelte";
import Summary from "../../src/routes/patients/[id]/summary/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

vi.mock("$app/state", () => ({
  page: {
    params: { id: "p1" },
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/p1"),
  },
}));

const patient = {
  id: "p1",
  version: 1,
  author: "dr",
  site_time_zone: "UTC",
  patient: {
    names: [{ family: "Rivers", given: ["Morgan"] }],
    birth_date: "1980-02-14",
    identifiers: [],
    addresses: [],
    telecom: [],
  },
};
const refusals = (treatment: string) => ({
  summary: { state: "recorded" },
  refusals: [
    {
      id: "test",
      from_merged_record: false,
      refusal: {
        kind: "advance",
        treatment,
        state: "stands",
        identity: "certain",
      },
    },
  ],
});
const implants = {
  implants: [],
  summary: {
    state: "none-recorded",
    in_place: [],
    mri_unsafe_in_place: [],
    mri_not_known_in_place: [],
  },
};
const answer = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });
let record: number, refusal: number, implant: number, reads: number;
let treatment: string;
let pending: Promise<Response> | undefined;
beforeEach(() => {
  reads = 0;
  record = refusal = implant = 200;
  treatment = "Synthetic treatment";
  pending = undefined;
  vi.stubGlobal("fetch", async (url: string) => {
    if (url.endsWith("/patients/p1")) {
      reads++;
      return answer(record, record === 200 ? patient : {});
    }
    if (url.endsWith("/implants"))
      return pending ?? answer(implant, implant === 200 ? implants : {});
    if (url.endsWith("/treatment-refusals"))
      return answer(refusal, refusal === 200 ? refusals(treatment) : {});
    return answer(404);
  });
});
afterEach(() => vi.unstubAllGlobals());
const again = () => screen.getByRole("button", { name: STRINGS.dataReadAgain });
const stale = /the latest check failed/;
const visible = () => document.body.textContent;
const first = async () => {
  await waitFor(() => expect(visible()).toContain("Synthetic treatment"));
  expect(visible()).toContain("RIVERS");
  expect(visible()).toContain(STRINGS.implantsNoneRecorded);
};

describe.each([
  ["emergency", Emergency],
  ["summary", Summary],
] as const)("%s sheet refresh (EC-12)", (_, Sheet) => {
  it.each([
    [401, STRINGS.signInRequired],
    [403, STRINGS.forbidden],
    [404, STRINGS.notFound],
  ] as const)(
    "clears a %i record before a delayed list returns, without another patient read",
    async (status, words) => {
      render(Sheet);
      await first();
      let release!: (res: Response) => void;
      pending = new Promise<Response>((done) => (release = done));
      record = status;
      await fireEvent.click(again());
      try {
        await waitFor(() => expect(visible()).toContain(words));
        expect(visible()).not.toContain("RIVERS");
        expect(visible()).not.toContain("Synthetic treatment");
      } finally {
        release(answer(503));
        await new Promise((done) => setTimeout(done, 0));
      }
      expect(reads).toBe(2);
      expect(
        screen.queryByRole("button", { name: STRINGS.dataReadAgain }),
      ).toBeNull();
      expect(visible()).not.toContain("Synthetic treatment");
    },
  );
  it("honours a denial with no second patient read even when every list responds", async () => {
    render(Sheet);
    await first();
    record = 403;
    await fireEvent.click(again());
    await screen.findByText(STRINGS.forbidden);
    expect(reads).toBe(2);
    expect(visible()).not.toContain("Synthetic treatment");
  });
  it("removes a denied list despite an unavailable sibling, then accepts a fresh sheet", async () => {
    render(Sheet);
    await first();
    refusal = 403;
    implant = 503;
    await fireEvent.click(again());
    await screen.findByText(stale);
    expect(visible()).not.toContain("Synthetic treatment");
    expect(visible()).toContain(STRINGS.implantsNoneRecorded);
    expect(visible()).toContain("RIVERS");
    refusal = implant = 200;
    treatment = "Second treatment";
    await fireEvent.click(again());
    await waitFor(() => expect(visible()).toContain("Second treatment"));
    expect(screen.queryByText(stale)).toBeNull();
  });
  it("keeps an unavailable refusal list but removes a newly forbidden implant list", async () => {
    render(Sheet);
    await first();
    record = 503;
    refusal = 429;
    implant = 403;
    await fireEvent.click(again());
    await screen.findByText(stale);
    expect(visible()).toContain("Synthetic treatment");
    expect(visible()).toContain(STRINGS.implantsNotShown);
    expect(visible()).not.toContain(STRINGS.implantsNoneRecorded);
  });
  it("does not mix a newer treatment into an incomplete snapshot", async () => {
    render(Sheet);
    await first();
    treatment = "Second treatment";
    implant = 500;
    await fireEvent.click(again());
    await screen.findByText(stale);
    expect(visible()).toContain("Synthetic treatment");
    expect(visible()).not.toContain("Second treatment");
  });
});

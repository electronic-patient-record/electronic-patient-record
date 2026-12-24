import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import DeathSection from "../../src/lib/DeathSection.svelte";
import PatientAmendments from "../../src/lib/PatientAmendments.svelte";
import VitalsSection from "../../src/lib/VitalsSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// OF-1, H-043: a new entry sent again after its answer was lost is the same request under the same key, so the service
// stores it once. Only the network is replaced.
let sent: { path: string; key: string | undefined; body: string }[];
let status: number;
const reading = {
  id: "0c4f1e2a-0000-4000-8000-000000000001",
  patient_id: "p1",
  version: 1,
  author: "a",
  recorded_at: "2026-12-24T09:00:00Z",
  code: "8867-4",
  value: 72,
  unit: "/min",
  effective_at: "2026-12-24T09:00:00Z",
  status: "final",
  site_zone: "Pacific/Auckland",
  flag: null,
};
beforeEach(() => {
  vi.useFakeTimers({
    now: new Date("2026-12-24T10:00:20Z"),
    toFake: ["Date"],
  });
  sent = [];
  status = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      if ((init.method ?? "GET") === "GET")
        return new Response(
          JSON.stringify({
            observations: [reading],
            amendment_notices: {},
            amendments: [],
            allergies: [],
            summary: { state: "not-recorded" },
            assertions: [],
          }),
          { status: 200 },
        );
      sent.push({
        path: url,
        key: (init.headers as Record<string, string>)["idempotency-key"],
        body: String(init.body),
      });
      if (status === 0) throw new TypeError("network");
      return new Response("{}", { status });
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const button = (name: string) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;
const type = (label: string | RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const choose = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

/** Press, and wait for the answer to be dealt with. */
async function send(name: string) {
  const before = sent.length;
  await fireEvent.click(button(name));
  await waitFor(() => expect(sent).toHaveLength(before + 1));
  await waitFor(() =>
    expect(
      (screen.queryByRole("button", { name }) as HTMLButtonElement | null)
        ?.disabled ?? false,
    ).toBe(false),
  );
}

/** Lost, then sent again, then a new one: the first two are one request and the third is not. */
async function twiceThenNew(name: string, fill: () => Promise<void>) {
  await fill();
  await send(name);
  await screen.findByText(STRINGS.saveUnknown);
  vi.setSystemTime(new Date("2026-12-24T10:05:00Z"));
  status = 201;
  await send(name);
  expect(sent[0]!.key).toBeTruthy();
  expect(sent[1]).toEqual(sent[0]);
  await fill();
  await send(name);
  expect(sent[2]!.key).toBeTruthy();
  expect(sent[2]!.key).not.toBe(sent[0]!.key);
}

describe("a new entry sent again after its answer was lost", () => {
  it("a vital sign, with the moment that Now first meant", async () => {
    render(VitalsSection, { patientId: "p1", entryZone: "Pacific/Auckland" });
    await screen.findByText(STRINGS.vitalsRecordTitle);
    await twiceThenNew(STRINGS.vitalSubmit, async () => {
      await type(/^Value/, "95");
      const now = document.querySelector<HTMLInputElement>("#vs-at-now")!;
      if (!now.checked) await fireEvent.click(now);
    });
    const at = (i: number) =>
      (JSON.parse(sent[i]!.body) as { observation: { effective_at: string } })
        .observation.effective_at;
    expect(at(1)).toBe("2026-12-24T10:00:00Z");
    expect(at(2)).toBe("2026-12-24T10:05:00Z");
  });

  it("a report of a death", async () => {
    render(DeathSection, { patientId: "p1", onchange: () => {} });
    await screen.findByText(STRINGS.deathNone);
    await twiceThenNew(STRINGS.deathReportSend, async () => {
      if (!screen.queryByLabelText(STRINGS.deathSource))
        await fireEvent.click(
          await screen.findByRole("button", { name: STRINGS.deathReport }),
        );
      await choose(STRINGS.deathSource, "hospital");
      await type(STRINGS.deathDate, "2026-12-23");
      await type(STRINGS.deathReason, "the ward telephoned");
    });
  });

  it("a patient's request for a correction", async () => {
    render(PatientAmendments, { patientId: "p1" });
    await screen.findByLabelText(STRINGS.askReading);
    await twiceThenNew(STRINGS.askSubmit, async () => {
      await choose(STRINGS.askReading, `Observation:${reading.id}`);
      await type(STRINGS.askText, "it was 62");
    });
  });
});

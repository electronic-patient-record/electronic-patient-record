import { render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SummaryPage from "../../src/routes/patients/[id]/summary/+page.svelte";
import { STRINGS } from "../../src/lib/strings";
import type { SummaryLayout } from "../../src/lib/summary";

// EH-15, H-066, H-088. The whole summary page, with only the network, the address and the layout replaced.
vi.mock("$app/state", () => ({
  page: {
    params: { id: "p1" },
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/p1/summary"),
  },
}));
const layout = vi.hoisted(() => ({ now: null as SummaryLayout | null }));
vi.mock("../../src/lib/summary", async (original) => {
  const real = await original<typeof import("../../src/lib/summary")>();
  return { ...real, sectionsFor: () => real.sectionsFor(layout.now) };
});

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
const entry = (
  id: string,
  title: string,
  certainty: string,
  status: string,
  over: Record<string, unknown> = {},
) => ({
  id,
  patient_id: "p1",
  version: 1,
  record: { title, certainty, status },
  ...over,
});
const listOf = (...entries: unknown[]) => ({
  entries,
  completeness: "whole",
  summary: { state: "active" },
});

let problems: { status: number; body: unknown };
beforeEach(() => {
  layout.now = null;
  problems = { status: 200, body: listOf() };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      const reply = (status: number, body: unknown) =>
        new Response(JSON.stringify(body), { status });
      if (url === "/api/proxy/api/patients/p1") return reply(200, PATIENT);
      if (url === "/api/proxy/api/patients/p1/problems")
        return reply(problems.status, problems.body);
      return reply(404, {});
    }),
  );
});
afterEach(() => vi.unstubAllGlobals());

const name = STRINGS.summaryElsewhereItems.problems;
const section = async () => {
  const found = await screen.findByRole("region", { name });
  await waitFor(() => expect(found.textContent).not.toContain(STRINGS.loading));
  return found;
};
const link = () => screen.queryByRole("link", { name });

describe("the problem list on the summary (EH-15, H-066)", () => {
  it("shows the current problems, those not confirmed apart, and counts the others", async () => {
    problems.body = listOf(
      entry("a", "asthma", "confirmed", "active"),
      entry("b", "lung cancer", "differential", "active"),
      entry("c", "eczema", "confirmed", "remission", { patient_id: "p0" }),
      entry("d", "measles", "confirmed", "resolved"),
      entry("e", "angina", "refuted", "inactive"),
      entry("f", "gout", "confirmed", "entered-in-error"),
    );
    render(SummaryPage);
    const s = await section();
    const lines = (group: string) =>
      within(within(s).getByRole("list", { name: group }))
        .getAllByRole("listitem")
        .map((li) => li.textContent.replace(/\s+/g, " ").trim());
    expect(lines(STRINGS.plCurrent)).toEqual([
      "Confirmed: asthma · active",
      "Confirmed: eczema · in remission · on a merged record",
    ]);
    expect(lines(STRINGS.plUnsure)).toEqual([
      "Differential (one of several possible): lung cancer · active",
    ]);
    expect(s.textContent).toContain("No longer current: 1");
    expect(s.textContent).toContain("Ruled out: 1");
    for (const other of ["measles", "angina", "gout", STRINGS.anNone])
      expect(s.textContent).not.toContain(other);
  });

  it("says that none is recorded only when none is, and never that there is none", async () => {
    for (const [body, none] of [
      [listOf(), true],
      [listOf(entry("f", "gout", "confirmed", "entered-in-error")), true],
      [listOf(entry("d", "measles", "confirmed", "resolved")), false],
    ] as const) {
      problems.body = body;
      const { unmount } = render(SummaryPage);
      const s = await section();
      expect(s.textContent.includes(STRINGS.anNone)).toBe(none);
      expect(s.textContent).toContain(STRINGS.plIntro);
      unmount();
    }
  });

  it("says when entries are withheld, and when the list may not or could not be read", async () => {
    problems.body = { ...listOf(), completeness: "partial", withheld: 2 };
    const first = render(SummaryPage);
    expect((await section()).textContent).toContain("2 more withheld");
    first.unmount();
    for (const [status, body, words] of [
      [403, {}, STRINGS.notShownToYou],
      [500, {}, STRINGS.wsUnreadable],
      [200, { entries: "x" }, STRINGS.wsUnreadable],
    ] as const) {
      problems = { status, body };
      const { unmount } = render(SummaryPage);
      const s = await section();
      expect(within(s).getByRole("alert").textContent).toBe(words);
      expect(s.textContent).not.toContain(STRINGS.anNone);
      unmount();
    }
  });

  it("names the list among what is not shown when a layout hides it, and only then", async () => {
    const shown = render(SummaryPage);
    await section();
    expect(link()).toBeNull();
    shown.unmount();
    layout.now = { show: ["vitals"] };
    render(SummaryPage);
    await waitFor(() => expect(link()).not.toBeNull());
    expect(link()!.getAttribute("href")).toBe("/en-001/patients/p1");
    expect(screen.queryByRole("region", { name })).toBeNull();
  });
});

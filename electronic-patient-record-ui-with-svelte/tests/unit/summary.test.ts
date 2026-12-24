// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { STRINGS } from "../../src/lib/strings";
import {
  applyLayout,
  DEFAULT_SECTIONS,
  latestReadings,
  PINNED_FIRST,
  PINNED_LAST,
  sectionsFor,
} from "../../src/lib/summary";
import type { StoredObservation } from "../../src/lib/vitals";

const o = (over: Partial<StoredObservation>): StoredObservation => ({
  id: "o1",
  patient_id: "p1",
  version: 1,
  author: "n",
  recorded_at: "2026-10-26T14:00:00Z",
  site_zone: "UTC",
  code: "8867-4",
  value: 72,
  unit: "/min",
  effective_at: "2026-10-26T13:00:00Z",
  status: "final",
  flag: null,
  ...over,
});

describe("latestReadings", () => {
  it("takes the newest standing reading of each vital", () => {
    const got = latestReadings([
      o({ id: "a", effective_at: "2026-10-25T13:00:00Z" }),
      o({ id: "b", effective_at: "2026-10-26T13:00:00Z" }),
      o({ id: "c", code: "8310-5", unit: "Cel", value: 36 }),
    ]);
    expect(got.map((r) => r.id).sort()).toEqual(["b", "c"]);
  });

  it("never offers an entry in error, even if it is the newest", () => {
    const got = latestReadings([
      o({ id: "a", effective_at: "2026-10-25T13:00:00Z" }),
      o({
        id: "x",
        status: "entered-in-error",
        effective_at: "2026-10-27T13:00:00Z",
      }),
    ]);
    expect(got.map((r) => r.id)).toEqual(["a"]);
  });

  it("keeps a newest reading with no value rather than showing an older value as current", () => {
    const got = latestReadings([
      o({ id: "a", effective_at: "2026-10-25T13:00:00Z" }),
      o({
        id: "n",
        value: null,
        unit: null,
        absent_reason: "failed",
        effective_at: "2026-10-26T13:00:00Z",
      }),
    ]);
    expect(got.map((r) => r.id)).toEqual(["n"]);
  });

  it("gives every reading taken at the newest time, in the order of the list, and none older", () => {
    const got = latestReadings([
      o({ id: "a", value: 72, effective_at: "2026-10-26T13:00:00Z" }),
      o({ id: "b", value: 140, effective_at: "2026-10-26T15:00:00+02:00" }),
      o({ id: "c", value: 60, effective_at: "2026-10-26T12:59:00Z" }),
    ]);
    expect(got.map((r) => r.id)).toEqual(["a", "b"]);
  });

  it("is empty with no readings", () => {
    expect(latestReadings([])).toEqual([]);
  });
});

// AG-5: the summary said results and problems were "not built" and that "nothing is held for these", when the service
// stored both. The two lists are held to the service's own route table, so that a section cannot go stale in silence.
describe("what the summary says it does not show (AG-5)", () => {
  const routes = readFileSync(
    "../electronic-patient-record-service-with-rust/src/routes.rs",
    "utf8",
  );
  const route = (name: string) => `"/api/patients/{id}/${name}"`;
  const HELD = {
    problems: "problems",
    results: "results",
    relatives: "relative-history",
    typing: "compatibility-typing",
  } as const;
  const NOT_KEPT = {
    medications: ["medications", "prescriptions", "medication-requests"],
    immunisations: ["immunisations", "immunizations", "vaccinations"],
    appointments: ["appointments"],
  } as const;
  it("names as held only what a route of the service holds, and all it lists", () => {
    expect(Object.keys(STRINGS.summaryElsewhereItems).sort()).toEqual(
      Object.keys(HELD).sort(),
    );
    for (const path of Object.values(HELD)) {
      expect(routes, path).toContain(route(path));
    }
  });
  it("names as not kept only what no route of the service holds", () => {
    expect(Object.keys(STRINGS.summaryNotKeptItems).sort()).toEqual(
      Object.keys(NOT_KEPT).sort(),
    );
    for (const path of Object.values(NOT_KEPT).flat()) {
      expect(routes, path).not.toContain(route(path));
    }
  });
  it("never says that nothing is held", () => {
    for (const words of [
      STRINGS.summaryElsewhereNote,
      STRINGS.summaryNotKeptNote,
    ]) {
      expect(words.toLowerCase()).not.toContain("nothing is held");
    }
    expect(STRINGS.summaryElsewhereNote).toContain("can hold");
  });
});

describe("summary layout (OM-2)", () => {
  const page = readFileSync(
    "src/routes/patients/[id]/summary/+page.svelte",
    "utf8",
  );

  it("knows every section the page renders, and the page renders every section it knows", () => {
    const rendered = [...page.matchAll(/section === "([a-z-]+)"/g)].map(
      (m) => m[1],
    );
    expect(rendered.sort()).toEqual([...DEFAULT_SECTIONS].sort());
    // Every <section> on the page sits inside the layout loop's branches: none is outside it.
    const loop = page.slice(page.indexOf("{#each sections as section"));
    expect(page.split("<section").length).toBe(loop.split("<section").length);
    expect(page).toContain("<PatientBanner");
    expect(loop).toContain("<PatientBanner");
  });

  it("shows every section, in the default order, with no layout", () => {
    expect(sectionsFor(null)).toEqual([
      "banner",
      "allergies",
      "implants",
      "problems",
      "vitals",
      "elsewhere",
      "not-kept",
    ]);
  });

  it("lets a layout hide or reorder a movable section only", () => {
    expect(sectionsFor({ show: [] })).toEqual([
      "banner",
      "allergies",
      "implants",
      "elsewhere",
      "not-kept",
    ]);
  });

  it("refuses a layout that names a pinned section, even to keep it, and shows the default", () => {
    for (const pinned of [...PINNED_FIRST, ...PINNED_LAST]) {
      const r = applyLayout({ show: [pinned] });
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.problems[0]).toContain("pinned");
      expect(sectionsFor({ show: [pinned] })).toEqual(DEFAULT_SECTIONS);
    }
  });

  it("puts the problem list after what must be known first, and lets a layout move it", () => {
    expect(sectionsFor({ show: ["vitals", "problems"] }).slice(3, 5)).toEqual([
      "vitals",
      "problems",
    ]);
  });

  it("refuses an unknown or repeated section", () => {
    expect(applyLayout({ show: ["trends"] })).toEqual({
      ok: false,
      problems: ["trends is not a summary section"],
    });
    expect(applyLayout({ show: ["vitals", "vitals"] }).ok).toBe(false);
  });

  it("never lets a layout leave out the banner, allergies or the lists of what is not shown", () => {
    for (const show of [
      [],
      ["vitals"],
      ["allergies"],
      ["banner", "vitals"],
      ["x"],
    ]) {
      const got = sectionsFor({ show });
      for (const pinned of [...PINNED_FIRST, ...PINNED_LAST])
        expect(got).toContain(pinned);
    }
  });
});

// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import { STRINGS } from "../../src/lib/strings";
import { latestReadings } from "../../src/lib/summary";
import {
  assessmentText,
  loadObservations,
  trends,
  valueText,
  vitalLine,
  vitalName,
  VITALS,
  type StoredObservation,
} from "../../src/lib/vitals";

const pain: StoredObservation = {
  id: "o1",
  patient_id: "p1",
  version: 1,
  author: "nurse-1",
  recorded_at: "2026-12-18T10:00:00.000000Z",
  site_zone: "Europe/London",
  code: "72514-3",
  value: 6,
  unit: "{score}",
  effective_at: "2026-12-18T10:00:00.000000Z",
  status: "final",
  flag: null,
};
const heart = { ...pain, id: "o2", code: "8867-4", value: 72, unit: "/min" };
const none = (absent_reason: StoredObservation["absent_reason"]) => ({
  ...pain,
  value: null,
  unit: null,
  absent_reason,
});

describe("a pain score as it is read (PN-3, H-095, H-096)", () => {
  afterEach(() => void vi.unstubAllGlobals());

  it("names its scale and is out of ten, and zero is a score", () => {
    expect(vitalName(pain.code)).toBe("Pain, 0 to 10, as the patient said");
    expect(valueText(pain)).toContain("6/10");
    expect(valueText({ ...pain, value: 0 })).toContain("0/10");
  });

  it("is never called not assessed when there is one, and is never called normal", () => {
    for (const value of [0, 6, 10]) {
      expect(assessmentText({ ...pain, value })).toBe(STRINGS.painNoRange);
      expect(vitalLine({ ...pain, value }).toLowerCase()).not.toContain(
        "not assessed",
      );
    }
    expect(assessmentText(heart)).toBe(STRINGS.vitalNotAssessedNoRange);
  });

  it("says why there is none, with no number", () => {
    for (const [why, words] of [
      ["not-asked", "not asked"],
      ["unable-to-self-report", "the patient was unable to say"],
      ["asleep", "the patient was asleep"],
      ["declined", "declined"],
    ] as const) {
      expect(valueText(none(why))).toBe(`No value: ${words}`);
      expect(valueText(none(why))).not.toMatch(/\d/);
      expect(assessmentText(none(why))).toBe(STRINGS.vitalNotAssessedNoValue);
    }
  });

  it("is a list of its own, after the vital signs, and the latest is on the summary", () => {
    const asleep = {
      ...none("asleep"),
      id: "o3",
      effective_at: "2026-12-18T12:00:00.000000Z",
    };
    const other = { ...pain, id: "o4", code: "38221-8" };
    expect(
      trends([other, pain, asleep, heart]).map((t) => [
        t.code,
        t.rows.map((r) => r.id),
      ]),
    ).toEqual([
      ["8867-4", ["o2"]],
      ["72514-3", ["o3", "o1"]],
      ["38221-8", ["o4"]],
    ]);
    // The newest has no score: the older one is not shown in its place.
    expect(latestReadings([pain, asleep]).map((o) => o.id)).toEqual(["o3"]);
  });

  it("does not stop the list from loading, and cannot be recorded here yet", async () => {
    // Every reason: one the page did not know would take the whole list with it.
    const observations = [
      heart,
      pain,
      ...(
        ["not-asked", "unable-to-self-report", "asleep", "declined"] as const
      ).map(none),
    ];
    vi.stubGlobal(
      "fetch",
      vi.fn(() =>
        Promise.resolve(
          new Response(JSON.stringify({ observations, amendment_notices: {} })),
        ),
      ),
    );
    expect((await loadObservations("p1")).observations).toEqual(observations);
    expect(VITALS.some((v) => (v.loinc as string) === pain.code)).toBe(false);
  });
});

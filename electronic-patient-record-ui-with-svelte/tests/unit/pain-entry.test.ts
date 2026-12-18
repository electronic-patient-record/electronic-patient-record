// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  followsText,
  NO_SCORE,
  painRecord,
  pickWords,
  SCORES,
} from "../../src/lib/pain";
import {
  enteredInErrorRecord,
  loadObservations,
  valueText,
  type StoredObservation,
} from "../../src/lib/vitals";

const at = "2026-12-18T10:00:00Z";

describe("a pain score as it is entered (PN-4, H-096, H-097)", () => {
  it("offers every whole number from 0 to 10, the two ends in words", () => {
    expect(SCORES.map(pickWords)).toEqual([
      "0: no pain",
      ..."123456789",
      "10: the worst pain imaginable",
    ]);
  });

  it("sends 0 as a score, with its unit and scale", () => {
    expect(painRecord(0, at)).toEqual({
      code: "72514-3",
      value: 0,
      unit: "{score}",
      effective_at: at,
      status: "final",
    });
  });

  it("sends no score as its reason, with no value or unit", () => {
    expect([...NO_SCORE].sort()).toEqual(
      ["asleep", "declined", "not-asked", "unable-to-self-report"].sort(),
    );
    for (const why of NO_SCORE)
      expect(painRecord(why, at)).toEqual({
        code: "72514-3",
        absent_reason: why,
        effective_at: at,
        status: "final",
      });
  });

  it("says each reason in the words it is read back in once it is stored", () => {
    for (const why of NO_SCORE) {
      const words = pickWords(why).replace("No score: ", "");
      const stored = {
        ...painRecord(why, at),
        flag: null,
      } as unknown as StoredObservation;
      expect(words).not.toBe("undefined");
      expect(valueText(stored)).toBe(`No value: ${words}`);
    }
  });
});

describe("a score taken after an intervention (PN-8, H-100)", () => {
  afterEach(() => vi.unstubAllGlobals());
  const link = {
    observation_id: "o1",
    intervention_at: "2026-12-18T10:30:00.000000Z",
  };
  const before = {
    ...painRecord(6, "2026-12-18T10:00:00.000000Z"),
    id: "o1",
    patient_id: "p1",
    version: 1,
    author: "nurse-1",
    recorded_at: "2026-12-18T10:00:00.000000Z",
    site_zone: "Europe/London",
    flag: null,
  } as StoredObservation;
  const taken = "2026-12-18T11:15:00.000000Z";

  it("sends the score before it and the time of the intervention, and nothing when there was none", () => {
    expect(painRecord(3, at, link)).toMatchObject({
      value: 3,
      reassesses: link,
    });
    expect(painRecord("asleep", at, link)).toMatchObject({
      absent_reason: "asleep",
      reassesses: link,
    });
    expect(painRecord(3, at)).not.toHaveProperty("reassesses");
  });

  it("says when the intervention was, how long ago, and the score before it with its time", () => {
    const text = followsText(link, [before], "Europe/London", taken);
    expect(text).toContain("Time of the intervention: 2026-12-18 10:30");
    expect(text).toContain(
      "Time from the intervention to this score: 45 minutes",
    );
    expect(text).toMatch(
      /Score before the intervention: .*6\/10.*, 2026-12-18 10:00/,
    );
    // Not sent yet, at "Now": no time between is made up.
    expect(followsText(link, [before], "Europe/London")).not.toContain(
      "Time from",
    );
  });

  it("gives no number for a score before it that was entered in error, or is not there", () => {
    const mistaken = followsText(
      link,
      [{ ...before, status: "entered-in-error" }],
      "Europe/London",
      taken,
    );
    expect(mistaken).toContain(
      "Score before the intervention: entered in error",
    );
    expect(mistaken).not.toContain("6/10");
    expect(followsText(link, [], "Europe/London", taken)).toContain(
      "Score before the intervention: not in this list",
    );
  });

  it("is kept when the score is marked entered in error, and when the list is read", async () => {
    const after = {
      ...before,
      id: "o2",
      effective_at: taken,
      reassesses: link,
    };
    expect(enteredInErrorRecord(after)).toMatchObject({ reassesses: link });
    const list = (reassesses: unknown) => {
      vi.stubGlobal(
        "fetch",
        vi.fn(() =>
          Promise.resolve(
            new Response(
              JSON.stringify({
                observations: [before, { ...after, reassesses }],
                amendment_notices: {},
              }),
            ),
          ),
        ),
      );
      return loadObservations("p1");
    };
    expect((await list(link)).observations?.[1]?.reassesses).toEqual(link);
    // A link that cannot be read is not a score with none.
    expect((await list({ observation_id: "o1" })).observations).toBeNull();
  });
});

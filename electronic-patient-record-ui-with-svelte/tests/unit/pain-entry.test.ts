// @vitest-environment node
import { describe, expect, it } from "vitest";
import { NO_SCORE, painRecord, pickWords, SCORES } from "../../src/lib/pain";
import { valueText, type StoredObservation } from "../../src/lib/vitals";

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

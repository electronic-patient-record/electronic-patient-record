// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  isKnownMeasure,
  largestHidden,
  MEASURES,
  REPORTING,
  shownCount,
} from "../../src/lib/aggregates";
import { STRINGS } from "../../src/lib/strings";

describe("anonymous aggregates (AR-1)", () => {
  it("declares the reporting purpose", () => {
    expect(REPORTING).toBe("reporting");
  });
  it("shows a suppressed count as nothing, never as zero", () => {
    expect(
      shownCount(
        { name: "patients-on-record", value: null, reason: "x" },
        "en-GB",
      ),
    ).toBeNull();
    expect(shownCount({ name: "patients-on-record", value: 0 }, "en-GB")).toBe(
      "0",
    );
    expect(
      shownCount({ name: "patients-on-record", value: 12345 }, "en-GB"),
    ).toBe("12,345");
  });
  it("knows the API's measures and has words for each", () => {
    for (const m of MEASURES) {
      expect(isKnownMeasure(m)).toBe(true);
      expect(STRINGS.agMeasures[m]).toBeTruthy();
    }
    expect(isKnownMeasure("something-new")).toBe(false);
  });
  it("says the largest count hidden", () => {
    expect(largestHidden({ suppressed_below: 11 })).toBe(10);
    expect(largestHidden({ suppressed_below: 0 })).toBe(0);
  });
});

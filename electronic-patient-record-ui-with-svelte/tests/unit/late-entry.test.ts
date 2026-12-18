// @vitest-environment node
import { describe, expect, it } from "vitest";
import { lateEntryFromForm, lateEntryText } from "../../src/lib/allergies";
import { STRINGS } from "../../src/lib/strings";

// CA-9: an allergy entered after a downtime says when it was found, beside when it was typed.
describe("late entry", () => {
  const LONDON = "Europe/London";
  const read = (
    wall: string,
    instant?: string,
    zone: string | undefined = LONDON,
  ) => lateEntryFromForm(wall, zone, instant, "downtime");

  it("reads the typed time in the site's zone, whatever this device's is, and sends it as UTC", () => {
    expect(read("2026-12-13T22:15")).toEqual({
      entry: { occurred_at: "2026-12-13T22:15:00Z", source: "downtime" },
    });
    expect(read("2026-07-13T22:15")).toEqual({
      entry: { occurred_at: "2026-07-13T21:15:00Z", source: "downtime" },
    });
    expect(read("2026-07-13T22:15", undefined, "Pacific/Auckland")).toEqual({
      entry: { occurred_at: "2026-07-13T10:15:00Z", source: "downtime" },
    });
  });

  it("refuses a time the clocks skipped and never moves it (AC-7, H-103)", () => {
    expect(read("2026-03-29T01:30")).toEqual({
      problem: STRINGS.vitalTimeSkipped,
    });
    expect(read("2026-03-29T00:59")).toHaveProperty(
      "entry.occurred_at",
      "2026-03-29T00:59:00Z",
    );
    expect(read("2026-03-29T02:00")).toHaveProperty(
      "entry.occurred_at",
      "2026-03-29T01:00:00Z",
    );
  });

  it("asks which of a time the clocks repeated, and never picks one (AC-7, H-103)", () => {
    expect(read("2026-10-25T01:30")).toEqual({
      problem: STRINGS.vitalTimeRepeated,
    });
    // One chosen for another time is not an answer for this one.
    expect(read("2026-10-25T01:30", "2026-10-25T00:45:00Z")).toEqual({
      problem: STRINGS.vitalTimeRepeated,
    });
    for (const at of ["2026-10-25T00:30:00Z", "2026-10-25T01:30:00Z"])
      expect(read("2026-10-25T01:30", at)).toHaveProperty(
        "entry.occurred_at",
        at,
      );
  });

  it("refuses a value that is not a date and time, rather than sending nothing", () => {
    expect(read("")).toEqual({ problem: STRINGS.allergyLateWhen });
    for (const bad of ["2026-12-13", "13/12/2026 22:15", "soon"])
      expect(read(bad)).toEqual({ problem: STRINGS.vitalTimeInvalid });
  });

  it("reads nothing when the site has no zone set: neither UTC nor the device's is assumed", () => {
    expect(
      lateEntryFromForm("2026-12-13T22:15", undefined, "", "downtime"),
    ).toEqual({
      problem: STRINGS.siteTimeNoZonePast,
    });
  });

  it("says when it happened and why it was entered later", () => {
    const text = lateEntryText(
      { occurred_at: "2026-12-13T21:15:00.000000Z", source: "downtime" },
      "UTC",
    );
    expect(text).toContain("2026-12-13 21:15");
    expect(text).toContain("Written on paper during a downtime");
    expect(text).toContain("entered later");
  });
});

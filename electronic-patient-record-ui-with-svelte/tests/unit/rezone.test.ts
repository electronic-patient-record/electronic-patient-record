// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  formToRequest,
  keepInstant,
  rezoneTimeInput,
  siteInput,
} from "../../src/lib/vitals";

const NY = "America/New_York";

describe("a form's time when the site's zone changes under it (CQ-61)", () => {
  it("keeps an unedited instant exactly, seconds included, and shows it in the new zone", () => {
    const kept = keepInstant("2026-12-05T10:07:42Z", "UTC");
    const r = rezoneTimeInput({ value: kept.measuredAt, kept }, "UTC", NY);
    expect(r).toEqual({
      value: "2026-12-05T05:07",
      instant: "",
      at: "2026-12-05T10:07:42Z",
    });
    // And the request then sends that instant, not the old wall time read in New York.
    const built = formToRequest({
      vital: "heartRate",
      value: "72",
      noValue: false,
      absentReason: "",
      low: "",
      high: "",
      measuredAt: r.value,
      siteZone: NY,
      kept: { at: r.at as string, measuredAt: r.value },
    });
    expect(built.ok && built.record.effective_at).toBe("2026-12-05T10:07:42Z");
  });

  it("keeps the instant a typed time meant in the old zone", () => {
    const r = rezoneTimeInput({ value: "2026-12-05T09:30" }, "UTC", NY);
    expect(r).toEqual({
      value: "2026-12-05T04:30",
      instant: "",
      at: "2026-12-05T09:30:00Z",
    });
  });

  it("chooses the instant when the new wall time is one the clock repeats", () => {
    // 05:30 UTC on 1 November 2026 is the first 01:30 in New York.
    const r = rezoneTimeInput({ value: "2026-11-01T05:30" }, "UTC", NY);
    expect(r).toEqual({
      value: "2026-11-01T01:30",
      instant: "2026-11-01T05:30:00Z",
      at: "2026-11-01T05:30:00Z",
    });
    const later = rezoneTimeInput({ value: "2026-11-01T06:30" }, "UTC", NY);
    expect(later.value).toBe("2026-11-01T01:30");
    expect(later.instant).toBe("2026-11-01T06:30:00Z");
  });

  it("keeps the one chosen of a repeated time, and clears one never chosen", () => {
    const chosen = rezoneTimeInput(
      { value: "2026-11-01T01:30", instant: "2026-11-01T06:30:00Z" },
      NY,
      "UTC",
    );
    expect(chosen.value).toBe("2026-11-01T06:30");
    expect(rezoneTimeInput({ value: "2026-11-01T01:30" }, NY, "UTC")).toEqual({
      value: "",
      instant: "",
      at: null,
    });
  });

  it("settles an unedited repeated time from the wall time the form started at", () => {
    const at = "2026-11-01T06:30:00Z";
    const r = rezoneTimeInput(
      { value: siteInput(at, NY), keptWall: siteInput(at, "UTC") },
      NY,
      "UTC",
    );
    expect(r.at).toBe(at);
    expect(r.value).toBe("2026-11-01T06:30");
  });

  it("clears what named no instant, and never reads the old wall time in the new zone", () => {
    for (const value of ["", "not a time", "2026-03-08T02:30"]) {
      expect(rezoneTimeInput({ value }, NY, "UTC")).toEqual({
        value: "",
        instant: "",
        at: null,
      });
    }
    // No zone before: there was nothing to read the typed time in.
    expect(
      rezoneTimeInput({ value: "2026-12-05T09:30" }, undefined, NY).at,
    ).toBeNull();
  });

  it("shows nothing when the zone is taken away, and still holds the instant", () => {
    const kept = keepInstant("2026-12-05T10:07:42Z", "UTC");
    expect(
      rezoneTimeInput({ value: kept.measuredAt, kept }, "UTC", undefined),
    ).toEqual({ value: "", instant: "", at: "2026-12-05T10:07:42Z" });
  });
});

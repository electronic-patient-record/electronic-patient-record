// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  describeConsent,
  describeProvision,
  describeProxy,
  emptyConsentForm,
  formToConsent,
  proxyTerms,
  relationshipRecord,
  timeZones,
  zoneMissing,
} from "../../src/lib/access";

describe("access and consent requests", () => {
  it("builds a relationship record with optional dates", () => {
    expect(relationshipRecord(" sub-1 ", "care-team", "", "", "")).toEqual({
      subject: "sub-1",
      kind: "care-team",
      status: "active",
      period: null,
    });
    const zone = "Pacific/Auckland";
    expect(
      relationshipRecord("s", "care-team", " 2026-01-01", "", zone).period,
    ).toEqual({ start: "2026-01-01", time_zone: zone });
    expect(
      relationshipRecord("s", "care-team", "", "2026-12-31", zone).period,
    ).toEqual({ end: "2026-12-31", time_zone: zone });
    // A zone with no day says nothing, unless a proxy's last day was given in it.
    expect(
      relationshipRecord("s", "care-team", "", "", zone).period,
    ).toBeNull();
  });

  it("never fills in the zone, and says when it is missing (AD-9)", () => {
    expect(emptyConsentForm().zone).toBe("");
    const f = { ...emptyConsentForm(), start: "2026-12-23" };
    expect(formToConsent(f).provisions[0]!.period).toEqual({
      start: "2026-12-23",
    });
    f.zone = "Pacific/Auckland";
    expect(formToConsent(f).provisions[0]!.period).toEqual({
      start: "2026-12-23",
      time_zone: "Pacific/Auckland",
    });
    expect(zoneMissing("", "", "2026-12-23")).toBe(true);
    expect(zoneMissing("", "", "  ")).toBe(false);
    expect(zoneMissing("UTC", "2026-12-23")).toBe(false);
  });

  it("lists every zone once, the site's first", () => {
    const zones = timeZones("Pacific/Auckland");
    expect(zones[0]).toBe("Pacific/Auckland");
    expect(zones).toContain("UTC");
    expect(zones).toContain("Europe/London");
    expect(new Set(zones).size).toBe(zones.length);
    expect(timeZones()).toHaveLength(zones.length);
    expect(timeZones("Mars/Olympus")).not.toContain("Mars/Olympus");
  });

  it("builds a deny with the chosen roles and nothing else restricted", () => {
    const f = emptyConsentForm();
    f.actors = ["receptionist"];
    const c = formToConsent(f);
    expect(c.kind).toBe("general");
    expect(c.status).toBe("active");
    expect(c.provisions).toEqual([
      {
        effect: "deny",
        actors: ["receptionist"],
        purposes: [],
        resources: [],
        labels: [],
        period: null,
      },
    ]);
  });

  it("builds the opt-out with no provisions of its own, whatever else is ticked", () => {
    const f = emptyConsentForm();
    f.nationalOptOut = true;
    f.actors = ["clinician"];
    expect(formToConsent(f)).toEqual({
      kind: "national-data-opt-out",
      status: "active",
      provisions: [],
    });
  });

  it("describes a provision in words, with 'any' where nothing is chosen", () => {
    expect(
      describeProvision({
        effect: "deny",
        actors: [],
        purposes: [],
        resources: [],
        labels: [],
      }),
    ).toBe("Deny: any role · for any purpose · any record · any label");
    expect(
      describeProvision({
        effect: "permit",
        actors: ["clinician", "nurse"],
        purposes: ["treatment"],
        resources: ["AllergyIntolerance"],
        labels: ["SUD"],
        period: { start: "2026-01-01", time_zone: "Pacific/Auckland" },
      }),
    ).toBe(
      "Permit: clinician, nurse · for treatment · AllergyIntolerance · SUD · 2026-01-01 to … (Pacific/Auckland)",
    );
    expect(
      describeProvision({
        effect: "deny",
        actors: [],
        purposes: [],
        resources: [],
        labels: [],
        period: { end: "2026-12-31" },
      }),
      // Recorded before the zone was asked: UTC, and it says so.
    ).toContain("… to 2026-12-31 (UTC)");
    expect(
      describeConsent({
        kind: "national-data-opt-out",
        status: "active",
        provisions: [],
      }),
    ).toContain("National data opt-out");
    expect(
      describeConsent({ kind: "general", status: "active", provisions: [] }),
    ).toBe("No provisions");
  });

  it("builds proxy terms that end at the start of the day after the last day", () => {
    const ends = (day: string, zone: string) => {
      const t = proxyTerms("deputyship", ["identity"], day, zone);
      return t && new Date(t.expires_at * 1000).toISOString();
    };
    expect(proxyTerms("deputyship", ["identity"], "2026-12-31", "UTC")).toEqual(
      {
        basis: "deputyship",
        scopes: ["identity"],
        expires_at: Date.UTC(2027, 0, 1) / 1000,
      },
    );
    expect(ends("2026-12-31", "Pacific/Auckland")).toBe(
      "2026-12-31T11:00:00.000Z",
    );
    expect(ends("2026-12-31", "Pacific/Kiritimati")).toBe(
      "2026-12-31T10:00:00.000Z",
    );
    expect(ends("2026-12-31", "Etc/GMT+12")).toBe("2027-01-01T12:00:00.000Z");
    // The clocks in Cairo skip midnight on 24 April 2026: that day starts at 01:00.
    expect(ends("2026-04-23", "Africa/Cairo")).toBe("2026-04-23T22:00:00.000Z");
    for (const bad of ["", "tomorrow", "2026-02-30", "2026-13-01", "26-01-01"])
      expect(ends(bad, "UTC"), bad).toBeNull();
    expect(ends("2026-12-31", ""), "no zone chosen").toBeNull();
  });

  it("sends terms for a proxy only, and never invents them", () => {
    const zone = "Pacific/Auckland";
    const t = proxyTerms("patient-request", ["photo"], "2026-12-31", zone);
    const proxy = relationshipRecord("s", "proxy", "", "", zone, t);
    expect(proxy.proxy).toEqual(t);
    expect(proxy.period).toEqual({ time_zone: zone });
    const team = relationshipRecord("s", "care-team", "", "", zone, t);
    expect(team).not.toHaveProperty("proxy");
    expect(team.period).toBeNull();
    expect(
      relationshipRecord("s", "proxy", "", "", "", null),
    ).not.toHaveProperty("proxy");
  });

  it("describes a proxy by its scopes and last day, and says plainly when it has no terms", () => {
    const t = proxyTerms(
      "patient-request",
      ["identity", "photo"],
      "2026-12-31",
      "Pacific/Auckland",
    );
    expect(describeProxy(t, { time_zone: "Pacific/Auckland" })).toBe(
      "Name, birth date and identifiers, Photo · until the end of 2026-12-31 (Pacific/Auckland)",
    );
    // Recorded before the zone was kept, or in one this browser does not know: read in UTC, and it says so.
    const old = proxyTerms("patient-request", ["photo"], "2026-12-31", "UTC");
    for (const p of [undefined, null, { time_zone: "Mars/Olympus" }])
      expect(describeProxy(old, p)).toBe(
        "Photo · until the end of 2026-12-31 (UTC)",
      );
    expect(describeProxy(null)).toContain("sees nothing");
  });
});

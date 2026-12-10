import { render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import PatientBanner from "../../src/lib/PatientBanner.svelte";
import type { DeathLoad } from "../../src/lib/death";
import type { Stored } from "../../src/lib/patient";
import { STRINGS } from "../../src/lib/strings";

vi.mock("../../src/lib/api.js", async (real) => ({
  ...(await real<typeof import("../../src/lib/api")>()),
  fetchBlob: vi.fn(async () => ({ status: 500, body: null })),
}));

const stored = (over: Partial<Stored> = {}): Stored =>
  ({
    id: "p1",
    version: 1,
    author: "a",
    site_time_zone: "UTC",
    patient: {
      names: [{ family: "Rivers", given: ["Morgan"] }],
      birth_date: "1980-02-14",
      identifiers: [],
    },
    ...over,
  }) as unknown as Stored;

const today = new Date("2026-11-05T12:00:00Z");
const show = (props: Record<string, unknown> = {}) =>
  render(PatientBanner, { stored: stored(), today, ...props });

const asserted = (confirmed: boolean): DeathLoad => ({
  status: 200,
  answer: {
    answer: "asserted",
    status: confirmed ? "verified" : "reported",
    confirmed,
    occurred: "2026-10-12",
    dates_differ: false,
    holds_contact: true,
  },
});

describe("PatientBanner (CQ-35, ID-7)", () => {
  it("says who this is: family name in capitals, given name", () => {
    show();
    // The banner, and not the strip of a small screen, which a screen reader is not given (XP-3).
    const name = screen.getByRole("heading", { name: /RIVERS/ });
    expect(name.textContent).toMatch(/Morgan/);
  });

  it("never reads as no allergies while they are unknown", () => {
    const { container } = show({ allergies: null });
    expect(container.textContent).not.toMatch(/no known allerg/i);
  });

  it("shows a report of death as an alert, before it is confirmed", () => {
    show({ death: asserted(false) });
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain(STRINGS.bannerDeathReported);
  });

  it("says when a look for a death failed, rather than saying nothing", () => {
    show({ death: { status: 500, answer: null } });
    expect(screen.getByRole("status").textContent).toBe(
      STRINGS.bannerDeathUnknown,
    );
  });

  it("says nothing about a death when none is reported, and never says alive", () => {
    const { container } = show({
      death: {
        status: 200,
        answer: { answer: "not-known-to-have-died", holds_contact: false },
      },
    });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(container.textContent).not.toMatch(/alive|living/i);
  });

  it("shows what a person needs, and that a review is overdue (H-048)", () => {
    const { container } = show({
      adjustments: {
        status: 200,
        adjustments: [
          {
            id: "a1",
            patient_id: "p1",
            version: 1,
            author: "n",
            recorded_at: "2026-11-05T10:00:00Z",
            adjustment: {
              code: "interpreter-spoken",
              note: "Polish",
              status: "active",
              review_by: "2020-01-01",
              reason: "r",
            },
            category: "interpreting",
            display: "Spoken language interpreter",
            overdue: true,
          },
        ],
      },
    });
    expect(container.textContent).toContain(
      "Spoken language interpreter (Polish)",
    );
    expect(container.textContent).toContain(
      STRINGS.bannerNeedsOverdue.replace("{n}", "1"),
    );
  });

  it("does not read a failed look for needs as none", () => {
    const { container } = show({
      adjustments: { status: 500, adjustments: null },
    });
    expect(container.textContent).toContain(STRINGS.bannerNeedsFailed);
  });

  it("marks a drill record and a merged record", () => {
    render(PatientBanner, {
      stored: stored({ drill: true, replaced_by: "p2" } as Partial<Stored>),
      today,
    });
    const alerts = screen.getAllByRole("alert").map((a) => a.textContent);
    expect(alerts).toContain(STRINGS.bannerDrill);
    expect(alerts.join()).toContain(STRINGS.bannerMerged.slice(0, 12));
  });
});

describe("the banner's own clock (CQ-63)", () => {
  it("moves the age on at the site's midnight when no date is handed to it", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    try {
      // Born 1980-02-14: the birthday starts ten seconds from now, by the site's (UTC) calendar.
      vi.setSystemTime(new Date("2026-02-13T23:59:50Z"));
      render(PatientBanner, { stored: stored() });
      expect(screen.getByText(/45 years/)).toBeTruthy();
      await vi.advanceTimersByTimeAsync(30_000);
      expect(screen.getByText(/46 years/)).toBeTruthy();
      expect(screen.queryByText(/45 years/)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps to the date it is handed", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    try {
      vi.setSystemTime(new Date("2026-02-13T23:59:50Z"));
      render(PatientBanner, {
        stored: stored(),
        today: new Date("2026-02-13T23:59:50Z"),
      });
      await vi.advanceTimersByTimeAsync(30_000);
      expect(screen.getByText(/45 years/)).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });
});

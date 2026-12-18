// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  deathReportsCount,
  feedCount,
  isDeathReportsPage,
  isWorklistPage,
  referralQueueCount,
  refreshDeathReportsCount,
  refreshFeedCount,
  refreshReferralQueueCount,
  refreshWorklistCount,
  worklistCount,
} from "../../src/lib/feed-count.svelte";

afterEach(() => vi.unstubAllGlobals());

function answer(status: number, body: unknown): void {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(body), { status })),
  );
}

const counters = [
  ["feed", feedCount, refreshFeedCount, "/api/feed/refusals/count"],
  [
    "referral queue",
    referralQueueCount,
    refreshReferralQueueCount,
    "/api/referral-queue/count",
  ],
  [
    "death reports",
    deathReportsCount,
    refreshDeathReportsCount,
    "/api/death-reports/count",
  ],
  [
    "worklist",
    worklistCount,
    refreshWorklistCount,
    "/api/referrals/worklist/count",
  ],
] as const;

describe.each(counters)("the %s count", (_name, state, refresh, path) => {
  it("shows the number on 200 and from the right endpoint", async () => {
    answer(200, { open: 3 });
    await refresh();
    expect(state.open).toBe(3);
    expect((vi.mocked(fetch).mock.calls[0] as unknown as [string])[0]).toBe(
      `/api/proxy${path}`,
    );
  });

  it("shows nothing for a refusal, and nothing for a non-integer", async () => {
    answer(403, { open: 3 });
    await refresh();
    expect(state.open).toBeNull();
    answer(200, { open: "3" });
    await refresh();
    expect(state.open).toBeNull();
    answer(200, null);
    await refresh();
    expect(state.open).toBeNull();
  });
});

describe("page path predicates", () => {
  it("matches only pages that show worklist and death-report counts", () => {
    expect(isWorklistPage("/en-001/referrals")).toBe(true);
    expect(isWorklistPage("/en-001/patients/abc")).toBe(true);
    expect(isWorklistPage("/en-001/patients/new")).toBe(false);
    expect(isWorklistPage("/en-001/tasks")).toBe(false);

    expect(isDeathReportsPage("/en-001/death-reports")).toBe(true);
    expect(isDeathReportsPage("/en-001/patients")).toBe(true);
    expect(isDeathReportsPage("/en-001/")).toBe(true);
    expect(isDeathReportsPage("/en-001/patients/abc")).toBe(true);
    expect(isDeathReportsPage("/en-001/patients/compare")).toBe(false);
    expect(isDeathReportsPage("/en-001/tasks")).toBe(false);
  });
});

// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadAmendments } from "../../src/lib/amendments";
import { loadSuspicion } from "../../src/lib/suspicions";
import { loadAllergies } from "../../src/lib/allergies";
import { loadAssertions, loadDeath } from "../../src/lib/death";
import { lastActivityAt, noteActivity } from "../../src/lib/idle";
import { loadWatchList } from "../../src/lib/watch-list";

afterEach(() => vi.unstubAllGlobals());

function answer(status: number, body: unknown): void {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(body), { status })),
  );
}

describe("loaders keep a failed look apart from nothing found", () => {
  it("the watch list is null unless the answer is 200", async () => {
    const entry = {
      id: "w1",
      version: 1,
      owner: "dr",
      patient_id: "p1",
      since: "2026-12-18",
      recorded_at: "2026-12-18T09:00:00Z",
      state: "active",
      reason: "results due",
      until: null,
      end_reason: null,
    };
    answer(200, { entries: [entry] });
    expect(await loadWatchList("p1")).toEqual({
      status: 200,
      entries: [entry],
    });
    answer(500, {});
    expect(await loadWatchList("p1")).toEqual({ status: 500, entries: null });
  });

  it("the death answer is null unless the answer is 200", async () => {
    const none = { answer: "not-known-to-have-died", holds_contact: false };
    answer(200, none);
    expect((await loadDeath("p1")).answer).toEqual(none);
    answer(403, {});
    expect(await loadDeath("p1", { background: true })).toEqual({
      status: 403,
      answer: null,
    });
  });

  it("assertions are an empty list unless the answer is 200", async () => {
    const one = {
      id: "a1",
      patient_id: "p1",
      version: 1,
      author: "dr",
      recorded_at: "2026-12-18T09:00:00Z",
      assertion: {
        source: "hospital",
        reported_by: { kind: "person", id: "dr" },
        occurred: { kind: "known", at: "2026-12-17" },
        status: "verified",
        reason: "seen",
      },
    };
    answer(200, { assertions: [one] });
    expect((await loadAssertions("p1")).assertions).toEqual([one]);
    answer(404, {});
    expect(await loadAssertions("p1")).toEqual({ status: 404, assertions: [] });
  });

  it("allergies carry data on 200 and offer break-glass only on a 403 that says so", async () => {
    const none = {
      allergies: [],
      statement: null,
      summary: { state: "not-recorded" },
    };
    answer(200, none);
    expect((await loadAllergies("p1")).data).toEqual(none);
    answer(403, { break_glass_offer: true });
    expect(await loadAllergies("p1")).toEqual({
      status: 403,
      data: null,
      offer: true,
    });
    answer(403, {});
    expect(await loadAllergies("p1", "treatment")).toEqual({
      status: 403,
      data: null,
    });
  });
});

describe("amendments and suspicions", () => {
  it("amendments are null unless the answer is 200", async () => {
    const one = {
      id: "a1",
      patient_id: "p1",
      version: 1,
      request: {
        target: { kind: "Observation", id: "o1", version: 1 },
        requester: "p1",
        text: "wrong arm",
        received_at: "2026-12-18",
        extension: null,
        state: { state: "requested" },
      },
      notice: { notice: "pending" },
      due: "2027-02-16",
      overdue: false,
    };
    answer(200, { amendments: [one] });
    expect(
      (await loadAmendments("p1", { purpose: "treatment" })).amendments,
    ).toEqual([one]);
    answer(500, {});
    expect(await loadAmendments("p1")).toEqual({
      status: 500,
      amendments: null,
    });
  });

  it("a suspicion history is null unless the answer is 200", async () => {
    const none = {
      current: null,
      open: false,
      outcome: null,
      outcomes_in_error: [],
    };
    answer(200, { ...none, pathways: [] });
    expect((await loadSuspicion("p1", "r1")).history).toEqual({
      ...none,
      pathways: [],
    });
    answer(200, none);
    expect((await loadSuspicion("p1", "r1")).pathways).toEqual([]);
    answer(404, {});
    const missing = await loadSuspicion("p1", "r1");
    expect(missing.status).toBe(404);
    expect(missing.history).toBeNull();
    expect(missing.pathways).toEqual([]);
  });
});

describe("activity", () => {
  it("remembers the time of the last activity", () => {
    noteActivity(12345);
    expect(lastActivityAt()).toBe(12345);
  });
});

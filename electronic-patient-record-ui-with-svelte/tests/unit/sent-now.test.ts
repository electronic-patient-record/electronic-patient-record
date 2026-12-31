// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import { SentNow } from "../../src/lib/idempotency";

afterEach(() => vi.useRealTimers());

describe('"Now" for a keyed create (HO-6)', () => {
  it("keeps the first minute while the outcome is not known, and lets it go on a success or a refusal", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-05T10:00:20Z"));
    const now = new SentNow();
    expect(now.at("at")).toBe("2026-12-05T10:00:00Z");
    for (const lost of [0, 500, 502, 503, 504]) {
      now.answered(lost, undefined);
      vi.setSystemTime(Date.now() + 120_000);
      expect(now.at("at")).toBe("2026-12-05T10:00:00Z");
    }
    for (const said of [200, 201]) {
      now.answered(said, null);
      vi.setSystemTime(Date.now() + 120_000);
      expect(now.at("at"), `unreadable ${said}`).toBe("2026-12-05T10:00:00Z");
    }
    for (const said of [201, 400, 403, 409, 422]) {
      now.answered(said, {});
      const minute = new Date(Math.floor(Date.now() / 60_000) * 60_000)
        .toISOString()
        .replace(".000Z", "Z");
      expect(now.at("at")).toBe(minute);
      vi.setSystemTime(Date.now() + 60_000);
    }
  });

  it("keeps both disclosure times through a lost answer and an in-progress retry", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-25T10:00:20Z"));
    const now = new SentNow();
    const disclosed = now.at("disclosed");
    vi.advanceTimersByTime(60_000);
    const body = () => ({
      disclosed: now.at("disclosed"),
      told: now.at("told"),
    });
    const first = body();
    expect(first.disclosed).toBe(disclosed);
    expect(first.told).not.toBe(disclosed);
    now.answered(0, undefined);
    vi.advanceTimersByTime(60_000);
    expect(body()).toEqual(first);
    now.answered(409, { code: "idempotency_in_progress" });
    vi.advanceTimersByTime(60_000);
    expect(body()).toEqual(first);
    now.answered(201, {});
    expect(body().told).not.toBe(first.told);
  });

  it("lets a minute whose outcome is unknown go only on an answer that settles the key (AD-60)", () => {
    vi.useFakeTimers();
    const sentAt = "2026-12-31T10:00:00Z";
    // Answered before the service looks at the key (or after it, saying that the key holds another request): none says
    // whether the first sending was stored.
    for (const [status, body] of [
      [401, {}],
      [403, {}],
      [404, {}],
      [429, {}],
      [422, { code: "idempotency_key_reused" }],
    ] as const) {
      vi.setSystemTime(new Date("2026-12-31T10:00:20Z"));
      const now = new SentNow();
      now.at("at");
      now.answered(0, undefined);
      vi.advanceTimersByTime(60_000);
      now.answered(status, body);
      expect(now.at("at"), `lost, then ${status}`).toBe(sentAt);
    }
    // These come from behind the key: it was answered for, or nothing is stored under it.
    for (const [status, body] of [
      [201, {}],
      [400, {}],
      [403, { already_written: true }],
      [409, {}],
      [422, {}],
    ] as const) {
      vi.setSystemTime(new Date("2026-12-31T10:00:20Z"));
      const now = new SentNow();
      now.at("at");
      now.answered(0, undefined);
      vi.advanceTimersByTime(60_000);
      now.answered(status, body);
      expect(now.at("at"), `lost, then ${status}`).toBe("2026-12-31T10:01:00Z");
    }
  });

  it("lets the minute go on a refusal when no answer was ever lost, and a new form starts clean (AD-60)", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-31T10:00:20Z"));
    const now = new SentNow();
    now.at("at");
    now.answered(429, {});
    vi.advanceTimersByTime(60_000);
    expect(now.at("at")).toBe("2026-12-31T10:01:00Z");
    // The form is left, its instants dropped and its key replaced: what was not known went with them.
    now.answered(0, undefined);
    now.drop("at");
    now.at("at");
    now.answered(401, {});
    vi.advanceTimersByTime(60_000);
    expect(now.at("at")).toBe("2026-12-31T10:02:00Z");
  });

  it("keeps each field's own minute, and a field unticked starts again", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-05T10:00:00Z"));
    const now = new SentNow();
    expect(now.at("disclosed")).toBe("2026-12-05T10:00:00Z");
    vi.setSystemTime(new Date("2026-12-05T10:05:00Z"));
    expect(now.at("told")).toBe("2026-12-05T10:05:00Z");
    expect(now.at("disclosed")).toBe("2026-12-05T10:00:00Z");
    now.drop("disclosed");
    expect(now.at("disclosed")).toBe("2026-12-05T10:05:00Z");
    expect(now.at("told")).toBe("2026-12-05T10:05:00Z");
  });
});

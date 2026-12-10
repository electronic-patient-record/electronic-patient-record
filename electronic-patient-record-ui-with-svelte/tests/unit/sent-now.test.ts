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
      now.answered(lost);
      vi.setSystemTime(Date.now() + 120_000);
      expect(now.at("at")).toBe("2026-12-05T10:00:00Z");
    }
    for (const said of [201, 400, 403, 409, 422]) {
      now.answered(said);
      const minute = new Date(Math.floor(Date.now() / 60_000) * 60_000)
        .toISOString()
        .replace(".000Z", "Z");
      expect(now.at("at")).toBe(minute);
      vi.setSystemTime(Date.now() + 60_000);
    }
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

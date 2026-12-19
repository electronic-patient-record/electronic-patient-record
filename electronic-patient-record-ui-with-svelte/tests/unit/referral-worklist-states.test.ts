import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { itemHeadline, loadWorklist } from "../../src/lib/referral-worklist";

const item = {
  referral_id: "r1",
  patient_id: "p1",
  version: 2,
  why: "no-response",
  recorded_at: "2026-10-21T09:00:12.000000Z",
};

const states = (
  JSON.parse(
    readFileSync(
      "../electronic-patient-record-service-with-rust/openapi.json",
      "utf8",
    ),
  ) as {
    components: {
      schemas: Record<string, { properties: { state: { enum: string[] } } }>;
    };
  }
).components.schemas.ReferralWorklistItem!.properties.state.enum;

afterEach(() => vi.unstubAllGlobals());

describe("the states of the referral reply list", () => {
  it("reads every state the service may list: one it does not know would fail the whole list", async () => {
    expect(states).toContain("cancel-requested");
    for (const state of states) {
      vi.stubGlobal("fetch", () =>
        Promise.resolve(
          Response.json({ items: [{ ...item, state }], limit: 50 }),
        ),
      );
      const res = await loadWorklist();
      expect(res.status, state).toBe(200);
    }
  });
  it("says that a cancellation is not confirmed, and not only that there is no answer (PC-4)", () => {
    expect(
      itemHeadline({
        ...item,
        state: "cancel-requested",
        why: "no-response",
      }),
    ).toBe("Cancellation requested, not yet confirmed · 2026-10-21 09:00 UTC");
  });
});

// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import { recordPrint } from "../../src/lib/print";

const at = () => new Date("2026-12-08T10:00:00Z");

afterEach(() => vi.unstubAllGlobals());

function answer(status: number, body: unknown) {
  const fetch = vi.fn(
    async () => new Response(JSON.stringify(body), { status }),
  );
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

describe("recordPrint (OM-5)", () => {
  it("is recorded with the service's time when the service answers 201", async () => {
    const fetch = answer(201, {
      page: "emergency",
      printed_at: "2026-12-08T10:00:01Z",
    });
    expect(await recordPrint("p 1", "emergency", at)).toEqual({
      kind: "recorded",
      at: "2026-12-08T10:00:01Z",
    });
    const [url, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toContain("/api/patients/p%201/printed");
    expect(JSON.parse(String(init.body))).toEqual({ page: "emergency" });
  });

  it("is not recorded, with the browser's time, on any other answer", async () => {
    answer(500, { code: "audit" });
    expect(await recordPrint("p", "summary", at)).toEqual({
      kind: "not-recorded",
      at: "2026-12-08T10:00:00.000Z",
    });
  });

  it("is not recorded, and never throws, when the request fails", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Promise.reject(new Error("offline"))),
    );
    expect((await recordPrint("p", "record", at)).kind).toBe("not-recorded");
  });
});

// @vitest-environment node
import { afterEach, describe, expect, it, vi } from "vitest";
import { printLine, recordPrint } from "../../src/lib/print";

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
    expect(await recordPrint("p 1", "emergency", 3, at)).toEqual({
      kind: "recorded",
      at: "2026-12-08T10:00:01Z",
    });
    const [url, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toContain("/api/patients/p%201/printed");
    expect(JSON.parse(String(init.body))).toEqual({
      page: "emergency",
      version: 3,
    });
  });

  it("says no version when the page could not read one, rather than a guess", async () => {
    const fetch = answer(201, { page: "record", printed_at: "x" });
    await recordPrint("p", "record", null, at);
    const [, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
    expect(JSON.parse(String(init.body))).toEqual({ page: "record" });
  });

  it("is not recorded, with the browser's time, on any other answer", async () => {
    answer(500, { code: "audit" });
    expect(await recordPrint("p", "summary", 1, at)).toEqual({
      kind: "not-recorded",
      at: "2026-12-08T10:00:00.000Z",
    });
  });

  it("is not recorded, and never throws, when the request fails", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Promise.reject(new Error("offline"))),
    );
    expect((await recordPrint("p", "record", 1, at)).kind).toBe("not-recorded");
  });
});

describe("printLine (OM-5)", () => {
  const words = {
    printRecorded: "Printed {when}. Recorded.",
    printNotRecorded: "Printed {when}. Not recorded.",
    printUnknown: "Printed {when}. Not known.",
    printBy: "Printed by {who}.",
  };
  const at = "2026-12-08T10:00:00Z";

  it("says nothing before a print", () => {
    expect(printLine({ kind: "none" }, "now", "Dr A", words)).toBe("");
  });

  it("names who printed when someone is signed in", () => {
    expect(printLine({ kind: "recorded", at }, "10:00", "Dr A", words)).toBe(
      "Printed 10:00. Recorded. Printed by Dr A.",
    );
    expect(
      printLine({ kind: "not-recorded", at }, "10:00", "Dr A", words),
    ).toBe("Printed 10:00. Not recorded. Printed by Dr A.");
    expect(printLine({ kind: "unknown", at }, "10:00", "Dr A", words)).toBe(
      "Printed 10:00. Not known. Printed by Dr A.",
    );
  });

  it("names nobody when sign-in is off or the name is blank", () => {
    for (const who of [null, "", "  "]) {
      expect(printLine({ kind: "recorded", at }, "10:00", who, words)).toBe(
        "Printed 10:00. Recorded.",
      );
    }
  });
});

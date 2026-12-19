// @vitest-environment node
import { describe, expect, it } from "vitest";
import { environmentNotice } from "../../src/lib/environment";

// H-101: a test or training system is never taken for the live one, and one that does not say never passes for it.
describe("environmentNotice", () => {
  it("shows nothing only for production", () => {
    expect(environmentNotice("production")).toEqual({ kind: "live" });
    expect(environmentNotice(" production ")).toEqual({ kind: "live" });
  });

  it("names any other deployment as not the live system", () => {
    for (const name of ["local", "test", "training", "staging-2"]) {
      expect(environmentNotice(name)).toEqual({ kind: "not-live", name });
    }
  });

  it("says it does not know when the setting is missing or malformed, never guessing live", () => {
    for (const raw of [
      undefined,
      "",
      "Production",
      "prod",
      "<b>live</b>",
      "a".repeat(33),
    ]) {
      const notice = environmentNotice(raw);
      expect(notice.kind === "live").toBe(false);
      if (raw !== "prod") expect(notice).toEqual({ kind: "unknown" });
    }
    // A near-miss is still a name, so it shows as not live: the warning stays on.
    expect(environmentNotice("prod")).toEqual({
      kind: "not-live",
      name: "prod",
    });
  });
});

// @vitest-environment node
import { describe, expect, it } from "vitest";
import { commonProblem, KEY_REUSED } from "../../src/lib/api";

describe("commonProblem", () => {
  it("names a key sent again with a different form, and only that 422 (HO-6)", () => {
    expect(commonProblem(422, { code: KEY_REUSED })).toBe("keyReused");
    expect(commonProblem(422, { errors: ["offered is required"] })).toBeNull();
    expect(commonProblem(422, { code: "unprocessable_entity" })).toBeNull();
    expect(commonProblem(422, null)).toBeNull();
    expect(commonProblem(422)).toBeNull();
    expect(commonProblem(409, { code: KEY_REUSED })).toBeNull();
  });

  it("keeps the statuses every page treats alike", () => {
    expect(commonProblem(401)).toBe("signInRequired");
    expect(commonProblem(403)).toBe("forbidden");
    expect(commonProblem(429)).toBe("rateLimited");
    expect(commonProblem(0)).toBe("error");
    expect(commonProblem(503)).toBe("error");
    expect(commonProblem(200)).toBeNull();
  });
});

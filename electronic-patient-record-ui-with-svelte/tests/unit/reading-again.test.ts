// @vitest-environment node
import { describe, expect, it } from "vitest";
import { noAnswer, wouldLose } from "../../src/lib/data-age";

const s = (status: number) => ({ status });

describe("reading a page again (EC-12, H-016)", () => {
  it("takes no answer, a failure and a busy service as saying nothing about the record", () => {
    expect([0, 429, 500, 503].every(noAnswer)).toBe(true);
    expect([200, 401, 403, 404].some(noAnswer)).toBe(false);
  });

  it("would lose a list that was answered before and is not now", () => {
    expect(wouldLose([s(200), s(200)], [s(200), s(0)])).toBe(true);
    expect(wouldLose([s(403)], [s(503)])).toBe(true);
  });

  it("loses nothing when all is answered, also when the answer is that it may not be shown", () => {
    expect(wouldLose([s(200), s(200)], [s(200), s(403)])).toBe(false);
  });

  it("is not held back by a list that had no answer before either", () => {
    expect(wouldLose([s(500), null, s(200)], [s(500), s(0), s(200)])).toBe(
      false,
    );
  });
});

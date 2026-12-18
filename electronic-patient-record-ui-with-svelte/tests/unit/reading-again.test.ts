// @vitest-environment node
import { describe, expect, it } from "vitest";
import { noAnswer, wouldLose } from "../../src/lib/data-age";
import { ListRead } from "../../src/lib/list-read.svelte";

const s = (status: number) => ({ status });

describe("reading a list again (EC-12, H-016)", () => {
  it("keeps the list that is shown when there is no answer, with the time it was read", () => {
    const read = new ListRead();
    expect(read.keeps(200, false)).toBe(false);
    const at = read.at;
    expect(at).toBeInstanceOf(Date);
    for (const status of [0, 429, 500]) {
      expect(read.keeps(status, true)).toBe(true);
      expect([read.at, read.failed]).toEqual([at, true]);
    }
    expect(read.keeps(200, true)).toBe(false);
    expect(read.failed).toBe(false);
  });

  it("does not keep a list that may not be shown, nor one that is not there", () => {
    const read = new ListRead();
    read.keeps(200, false);
    expect(read.keeps(403, true)).toBe(false);
    expect(read.at).toBeNull();
    read.keeps(200, false);
    // Another team was chosen: nothing is shown, so there is nothing to keep.
    expect(read.keeps(0, false)).toBe(false);
    expect([read.at, read.failed]).toEqual([null, false]);
  });
});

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

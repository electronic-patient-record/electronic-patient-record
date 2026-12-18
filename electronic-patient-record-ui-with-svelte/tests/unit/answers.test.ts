// @vitest-environment node
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { handle, writeFailed, writeProblem } from "../../src/lib/answers";
import { KEY_REUSED } from "../../src/lib/api";
import { TEXT } from "../../src/lib/i18n";

/** What was said and run, in order, and whether the write counts as done. */
async function came(
  status: number,
  body: unknown,
  own: { conflict?: boolean; invalid?: boolean } = {},
) {
  const log: string[] = [];
  const outcome = (name: string) => ({
    say: name,
    then: async () => {
      // A turn of the timer, not a microtask: one that is not waited for has not run when `handle` ends.
      await new Promise((resolve) => setTimeout(resolve));
      log.push(`after ${name}`);
    },
  });
  const done = await handle({ status, body }, (m) => log.push(m), {
    ok: outcome("saved"),
    ...(own.conflict ? { conflict: outcome("changed") } : {}),
    ...(own.invalid ? { invalid: outcome("own words") } : {}),
  });
  return { done, log };
}

const REFUSED = { errors: ["One.", "Two."] };

describe("what a page does with the answer to a write (CQ-32)", () => {
  it("says it was done, then runs what follows, and waits for it", async () => {
    for (const status of [200, 201])
      expect(await came(status, {})).toEqual({
        done: true,
        log: ["saved", "after saved"],
      });
  });

  it("says who changed it first when the page has words for that, and a failed request when not", async () => {
    expect(await came(409, {}, { conflict: true })).toEqual({
      done: false,
      log: ["changed", "after changed"],
    });
    expect(await came(409, REFUSED)).toEqual({
      done: false,
      log: [TEXT.error],
    });
  });

  it("shows the service's reasons for a 422, or the page's own words", async () => {
    expect((await came(422, REFUSED)).log).toEqual(["One. Two."]);
    expect((await came(422, {})).log).toEqual([TEXT.error]);
    expect((await came(422, REFUSED, { invalid: true })).log).toEqual([
      "own words",
      "after own words",
    ]);
  });

  it("never shows reasons for anything but a 422, and never calls it done", async () => {
    const all = { conflict: true, invalid: true };
    for (const [status, words] of [
      [0, TEXT.saveUnknown],
      [400, TEXT.error],
      [401, TEXT.signInRequired],
      [403, TEXT.forbidden],
      [404, TEXT.error],
      [429, TEXT.rateLimited],
      [500, TEXT.saveUnknown],
      [503, TEXT.saveUnknown],
    ] as const)
      expect(await came(status, REFUSED, all), String(status)).toEqual({
        done: false,
        log: [words],
      });
  });

  it("does not say that a write failed when nobody knows whether it was done (CQ-44)", () => {
    // 200 and 201 come here only from a page that could not read the answer.
    for (const status of [0, 200, 201, 500, 502, 504])
      expect(writeFailed(status), String(status)).toBe(TEXT.saveUnknown);
    for (const status of [400, 404, 409, 422])
      expect(writeFailed(status), String(status)).toBe(TEXT.error);
    expect(writeProblem(503)).toBe(TEXT.saveUnknown);
    expect(writeProblem(403)).toBe(TEXT.forbidden);
    expect(writeProblem(409)).toBeNull();
  });

  it("says that a key was used before, whatever words the page has for a 422", async () => {
    expect(
      (await came(422, { ...REFUSED, code: KEY_REUSED }, { invalid: true }))
        .log,
    ).toEqual([TEXT.keyReused]);
  });

  it("is the only chain of statuses, but for the writes that use the answer itself", () => {
    const found: string[] = [];
    const walk = (dir: string): void => {
      for (const name of readdirSync(dir)) {
        const path = join(dir, name);
        if (statSync(path).isDirectory()) walk(path);
        else if (
          /\.(svelte|ts)$/.test(name) &&
          /status === 422/.test(readFileSync(path, "utf8"))
        )
          found.push(path);
      }
    };
    walk("src");
    expect(found.sort()).toEqual([
      "src/lib/BreakGlassSection.svelte", // when the opening ends
      "src/lib/MergeSection.svelte", // the refusals of treatment to look at
      "src/lib/answers.ts",
      "src/lib/api.ts", // a key used before
      "src/routes/patients/[id]/+page.svelte", // a save and a photo
      "src/routes/patients/new/+page.svelte", // the possible duplicates
    ]);
  });
});

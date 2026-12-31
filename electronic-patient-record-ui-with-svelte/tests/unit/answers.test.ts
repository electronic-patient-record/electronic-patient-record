// @vitest-environment node
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  closedBecause,
  created,
  handle,
  type WriteMessage,
  writeFailed,
  writeProblem,
} from "../../src/lib/answers";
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
  const done = await handle(
    { status, body },
    (m) => log.push(typeof m === "string" ? m : m.text),
    {
      ok: outcome("saved"),
      ...(own.conflict ? { conflict: outcome("changed") } : {}),
      ...(own.invalid ? { invalid: outcome("own words") } : {}),
    },
  );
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

  it("does not call a 200 or 201 done when no answer can be read in it (RV-72)", async () => {
    // Empty, HTML and cut off all reach a page as a body of null; a bare value is no answer either.
    for (const status of [200, 201])
      for (const body of [null, undefined, "", "<html>", 0, true])
        expect(
          await came(status, body, { conflict: true, invalid: true }),
          `${status} ${JSON.stringify(body)}`,
        ).toEqual({ done: false, log: [TEXT.saveUnknown] });
    expect(created(201, null)).toBe(false);
    expect(created(201, {})).toBe(true);
    expect(created(403, { already_written: true })).toBe(true);
  });

  it("adds why a form closed to the word that a write was done, or may have been (RV-62)", () => {
    expect(closedBecause(null, "Changed.")).toBe("Changed.");
    expect(closedBecause("Say why.", "Changed.")).toBe("Changed.");
    expect(closedBecause({ kind: "saved", text: "Saved." }, "Changed.")).toBe(
      "Saved. Changed.",
    );
    expect(closedBecause(TEXT.saveUnknown, "Changed.")).toBe(
      `${TEXT.saveUnknown} Changed.`,
    );
    expect(closedBecause("Changed.", "Changed.")).toBe("Changed.");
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

  it("does not blame anybody else when the first sending still runs (RV-6)", async () => {
    expect(
      await came(409, { code: "idempotency_in_progress" }, { conflict: true }),
    ).toEqual({ done: false, log: [TEXT.saveUnknown] });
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
      "src/routes/patients/[id]/+page.svelte", // a save
      "src/routes/patients/new/+page.svelte", // the possible duplicates
    ]);
  });
});

describe("words that end when the next write is being filled in (CQ-78)", () => {
  it("are those of a write that was done, and never a refusal, a conflict or a doubt", async () => {
    const said = async (status: number, body: unknown, words: string) => {
      let last: WriteMessage = "";
      const outcome = (name: string) => ({ say: `${words} ${name}` });
      await handle({ status, body }, (m) => (last = m), {
        ok: outcome("saved"),
        conflict: outcome("changed"),
        invalid: outcome("refused"),
      });
      return last;
    };
    expect(await said(201, {}, "a")).toEqual({
      kind: "saved",
      text: "a saved",
    });
    expect(await said(200, {}, "b")).toEqual({
      kind: "saved",
      text: "b saved",
    });
    expect(await said(409, {}, "c")).toEqual("c changed");
    expect(await said(422, {}, "d")).toEqual("d refused");
    for (const status of [0, 403, 500])
      expect(typeof (await said(status, {}, "e"))).toBe("string");
  });

  it("are shown through one component by every page that handles a write", () => {
    const files: string[] = [];
    const walk = (dir: string) => {
      for (const name of readdirSync(dir)) {
        const path = join(dir, name);
        if (statSync(path).isDirectory()) walk(path);
        else if (path.endsWith(".svelte")) files.push(path);
      }
    };
    walk(join(import.meta.dirname, "../../src"));
    const writes = files.filter((f) =>
      /\bhandle\(/.test(readFileSync(f, "utf8")),
    );
    expect(writes.length).toBeGreaterThan(25);
    const without = writes.filter(
      (f) =>
        !readFileSync(f, "utf8").includes("<Said ") &&
        // It has no message of its own: it gives the words to the section it is in.
        !f.endsWith("EntryLabels.svelte"),
    );
    expect(without).toEqual([]);
  });
});

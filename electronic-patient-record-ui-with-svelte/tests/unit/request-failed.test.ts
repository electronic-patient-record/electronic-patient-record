// @vitest-environment node
import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync } from "node:fs";
import { STRINGS } from "#lib/strings.js";

// `error` is shown by every page for a request that failed, loads and saves alike; only the compare page has its own words.
const source = (path: string) => readFileSync(path, "utf8");

describe("the words for a request that failed", () => {
  it("do not name the comparison, and say that nothing may be assumed", () => {
    expect(STRINGS.error).toBe(
      "The request failed. Do not assume that it was done, or that there is nothing to show.",
    );
    expect(STRINGS.compareFailed).toBe("The comparison failed.");
  });

  it("are not the comparison words in any table", () => {
    const tables = readdirSync("src/lib").filter((f) =>
      /^strings(\.\w+)?\.ts$/.test(f),
    );
    expect(tables.length).toBe(22);
    for (const file of tables) {
      const text = source(`src/lib/${file}`);
      const value = (key: string) =>
        new RegExp(`^  ${key}:\\s*("(?:[^"\\\\]|\\\\.)*")`, "m").exec(
          text,
        )?.[1];
      expect(value("error"), file).toBeDefined();
      expect(value("compareFailed"), file).toBeDefined();
      expect(value("searchFailed"), file).toBeDefined();
      expect(value("saveUnknown"), file).toBeDefined();
      const words = ["error", "compareFailed", "searchFailed", "saveUnknown"];
      expect(new Set(words.map(value)).size, file).toBe(words.length);
    }
  });

  it("say what a failed search and an unanswered write leave open (CQ-44)", () => {
    expect(STRINGS.searchFailed).toBe(
      "The search did not work. This does not mean that the person has no record here. Search again before you register anyone.",
    );
    expect(STRINGS.saveUnknown).toBe(
      "It is not known whether this was saved. Look at what is recorded before you send it again.",
    );
  });

  it("only the compare page uses the comparison words", () => {
    const users = (readdirSync("src/routes", { recursive: true }) as string[])
      .filter((f) => f.endsWith(".svelte"))
      .filter((f) => source(`src/routes/${f}`).includes("TEXT.compareFailed"));
    expect(users.map((f) => f.replace(/^.*patients\//, "patients/"))).toEqual([
      "patients/compare/+page.svelte",
    ]);
  });
});

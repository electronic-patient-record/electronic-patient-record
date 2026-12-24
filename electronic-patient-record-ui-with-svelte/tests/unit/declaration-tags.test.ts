import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// A value worked out in the markup follows the record only when it is derived: `{const x = $derived(y)}`. A plain
// `{const x = y}` keeps the first value on the screen when the record changes, and nothing else says so.
const frozen = (source: string): string[] =>
  [...source.matchAll(/\{const\s[^=]*=(?!\s*\$derived\b)[^\n]*/g)].map((m) =>
    m[0].trim(),
  );

describe("a value worked out in the markup", () => {
  it("is derived, so that the screen follows the record", () => {
    const files = readdirSync("src", { recursive: true, encoding: "utf8" })
      .filter((f) => f.endsWith(".svelte"))
      .map((f) => [f, readFileSync(join("src", f), "utf8")] as const);
    expect(
      files.flatMap(([f, s]) => frozen(s).map((x) => `${f}: ${x}`)),
    ).toEqual([]);
    const tags = files.flatMap(([, s]) => s.match(/\{const\s/g) ?? []);
    expect(tags.length).toBeGreaterThan(20);
  });

  it("is found when it is not", () => {
    expect(frozen("{const s = a.request.state}")).toEqual([
      "{const s = a.request.state}",
    ]);
    expect(frozen("{const { id, zone } = matched}")).toHaveLength(1);
    expect(frozen("{const { id: p } = $derived(matched)}")).toEqual([]);
    expect(frozen("{const n = $derived(\n  f(x),\n)}")).toEqual([]);
  });
});

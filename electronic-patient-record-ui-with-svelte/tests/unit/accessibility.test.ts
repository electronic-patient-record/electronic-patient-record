// @vitest-environment node
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { FEATURES } from "../../src/lib/accessibility";
import { STRINGS } from "../../src/lib/strings";

// The accessibility page (NA-19) names a feature only with the browser tests that hold it. A cited test renamed or
// removed fails here, and so does a feature with no test or no words.

describe("accessibility page", () => {
  it("every feature cites at least one browser test, and each cited test exists by its exact title", () => {
    for (const f of FEATURES) {
      expect(f.tests.length, f.feature).toBeGreaterThan(0);
      for (const t of f.tests) {
        const text = readFileSync(join(process.cwd(), t.file), "utf8");
        expect(
          text.includes(`test("${t.title}"`),
          `${f.feature}: ${t.file} has no test "${t.title}"`,
        ).toBe(true);
      }
    }
  });

  it("lists every feature that has words, once, and only those", () => {
    const listed = FEATURES.map((f) => f.feature);
    expect(new Set(listed).size).toBe(listed.length);
    expect([...listed].sort()).toEqual(
      Object.keys(STRINGS.a11y.features).sort(),
    );
  });
});

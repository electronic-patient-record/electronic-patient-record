// @vitest-environment node
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  NATIONAL_NUMBER_SYSTEM,
  nationalNumbersText,
  type PatientRecord,
} from "../../src/lib/patient";

// The same cases are run by the iOS and Android apps (CQ-65): the three banners must say the same thing.
interface Case {
  name: string;
  identifiers: { system: string; value: string }[];
  national: string | null;
  other: string | null;
}
const { cases } = JSON.parse(
  readFileSync(
    join(process.cwd(), "../spec/mobile-apps/fixtures/national-numbers.json"),
    "utf8",
  ),
) as { cases: Case[] };

describe("the banner's national health numbers, from the fixture shared with the mobile apps (CQ-65)", () => {
  it("runs the cases shared with the mobile apps", () =>
    expect(cases.length).toBeGreaterThan(5));
  for (const c of cases) {
    it(c.name, () => {
      const p = {
        names: [],
        identifiers: c.identifiers,
      } as unknown as PatientRecord;
      expect(nationalNumbersText(p)).toBe(c.national ?? "");
      // The banner's other identifier is the first of another system (PatientBanner.svelte).
      const other = c.identifiers.find(
        (i) => i.system !== NATIONAL_NUMBER_SYSTEM,
      );
      expect(other ? `${other.system} ${other.value}` : null).toBe(c.other);
    });
  }
});

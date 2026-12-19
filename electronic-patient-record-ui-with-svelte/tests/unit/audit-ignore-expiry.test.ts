import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// DEP-2. An ignored advisory is a decision to carry a known fault for a while. Each one in `pnpm-workspace.yaml` says
// "Review by YYYY-MM-DD" in the comment directly above it, and this fails when the date is missing, has passed, or is
// more than about six months away, as `advisory_expiry.rs` does for the Rust ones. It proves that a date is written,
// not that the reason beside it is right.

const MAX_DAYS_AHEAD = 190;
const DAY = 86_400_000;

/** Every entry of the `ignoreGhsas` list with the comment directly above it. */
function ignores(yaml: string): { entry: string; comment: string }[] {
  const out: { entry: string; comment: string }[] = [];
  let depth: number | undefined;
  let comment = "";
  for (const line of yaml.split("\n")) {
    const text = line.trim();
    const indent = line.length - line.trimStart().length;
    if (depth === undefined) {
      if (text.startsWith("ignoreGhsas:")) {
        depth = indent;
        // A list written on the line of its key has no room for a date.
        const rest = text.slice("ignoreGhsas:".length).trim();
        if (rest !== "" && rest !== "[]")
          out.push({ entry: rest, comment: "" });
      }
    } else if (text.startsWith("#")) {
      comment += ` ${text.slice(1).trim()}`;
    } else if (text.startsWith("- ") && indent >= depth) {
      out.push({ entry: text.slice(2), comment });
      comment = "";
    } else if (text !== "" && indent <= depth) {
      depth = undefined;
      comment = "";
    }
  }
  return out;
}

/** What is wrong with each ignore on `today`. */
function problems(yaml: string, today: Date): string[] {
  return ignores(yaml).flatMap(({ entry, comment }) => {
    const written = /Review by (\d{4}-\d{2}-\d{2})/.exec(comment)?.[1];
    const date = written ? new Date(`${written}T00:00:00Z`) : undefined;
    // A day that does not exist, such as 30 February, comes back as another day or as no date.
    if (
      !date ||
      Number.isNaN(date.getTime()) ||
      date.toISOString().slice(0, 10) !== written
    )
      return [`${entry}: no real "Review by YYYY-MM-DD" above it`];
    const days = Math.floor((date.getTime() - today.getTime()) / DAY) + 1;
    if (days < 0) return [`${entry}: its review date ${written} has passed`];
    if (days > MAX_DAYS_AHEAD)
      return [`${entry}: ${written} is more than ${MAX_DAYS_AHEAD} days away`];
    return [];
  });
}

const list = (comment: string, entry = "- GHSA-aaaa-bbbb-cccc") =>
  `auditConfig:\n  ignoreGhsas:\n${comment ? `    # ${comment}\n` : ""}    ${entry}\nother:\n  - "- not one"\n`;
const today = new Date("2026-12-19T12:00:00Z");

describe("ignored advisories are reviewed on a date (DEP-2)", () => {
  it("every ignore in pnpm-workspace.yaml has a date that has not passed", () => {
    const yaml = readFileSync(
      join(process.cwd(), "pnpm-workspace.yaml"),
      "utf8",
    );
    // The reader finds as many as the file names, so an entry in a form it does not know is not passed over.
    expect(ignores(yaml)).toHaveLength(yaml.match(/GHSA-/g)?.length ?? 0);
    expect(problems(yaml, new Date())).toEqual([]);
  });

  it("finds a date that is missing, not real, past or too far", () => {
    expect(problems(list("Review by 2027-02-17."), today)).toEqual([]);
    expect(problems(list("Review by 2026-12-19."), today)).toEqual([]);
    expect(problems(list(""), today)[0]).toContain("no real");
    expect(problems(list("Review by 2027-02-30."), today)[0]).toContain(
      "no real",
    );
    expect(problems(list("Review by 2026-12-18."), today)[0]).toContain(
      "has passed",
    );
    expect(problems(list("Review by 2027-12-01."), today)[0]).toContain(
      "days away",
    );
  });

  it("does not let one date stand for two entries, or a one-line list hide one", () => {
    const two = list("Review by 2027-02-17.", "- GHSA-a\n    - GHSA-b");
    expect(problems(two, today)).toEqual([
      'GHSA-b: no real "Review by YYYY-MM-DD" above it',
    ]);
    const inline = "auditConfig:\n  ignoreGhsas: [GHSA-a]\n";
    expect(problems(inline, today)).toHaveLength(1);
    expect(problems("auditConfig:\n  ignoreGhsas: []\n", today)).toEqual([]);
  });
});

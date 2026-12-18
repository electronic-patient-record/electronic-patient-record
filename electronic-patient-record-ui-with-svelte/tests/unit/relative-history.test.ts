// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { TEXT } from "../../src/lib/i18n";
import {
  askGestational,
  buildRelative,
  emptyRelative,
  ENVIRONMENTS,
  findingText,
  GENETIC,
  GESTATIONAL,
  hasLine,
  LINES,
  PRESENCES,
  relativeFormOf,
  relativeText,
  SOURCES,
  withheldText,
  type RelativeRecord,
} from "../../src/lib/relative-history.js";

const record = (over: Partial<RelativeRecord> = {}): RelativeRecord => ({
  genetic: "full-sibling",
  member: 1,
  environment: "childhood",
  condition: "Huntington disease",
  presence: "absent",
  source: "patient",
  status: "recorded",
  ...over,
});

describe("conditions in relatives (EH-3, EH-15, H-067)", () => {
  it("offers the words the service takes, no more and no fewer", () => {
    const rust = readFileSync(
      "../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/relative_history.rs",
      "utf8",
    );
    const words = (name: string) => {
      const body = new RegExp(
        `const ALL: \\[${name}; \\d+\\] =\\s*\\[([^\\]]*)\\]`,
      ).exec(rust)?.[1];
      return [...(body ?? "").matchAll(/::(\w+)/g)].map(([, w]) =>
        w === "Unrelated"
          ? "none"
          : w!.replace(/(?!^)([A-Z])/g, "-$1").toLowerCase(),
      );
    };
    expect(words("GeneticLink")).toEqual([...GENETIC]);
    expect(words("Line")).toEqual([...LINES]);
    expect(words("Gestational")).toEqual([...GESTATIONAL]);
    expect(words("Environment")).toEqual([...ENVIRONMENTS]);
    expect(words("Presence")).toEqual([...PRESENCES]);
    expect(words("Source")).toEqual([...SOURCES]);
  });

  it("asks for a side and for the pregnancy only where the service does", () => {
    expect(GENETIC.filter(hasLine)).toEqual([
      "genetic-parent",
      "half-sibling",
      "grandparent",
      "aunt-uncle",
      "cousin",
    ]);
    expect(askGestational("genetic-parent", "maternal")).toBe("required");
    expect(askGestational("genetic-parent", "unknown")).toBe("required");
    expect(askGestational("genetic-parent", "paternal")).toBe("no");
    // A surrogate can be an aunt, a grandmother or no relation.
    expect(askGestational("aunt-uncle", "maternal")).toBe("optional");
    expect(askGestational("none", "")).toBe("optional");
    for (const none of [
      "identical-twin",
      "fraternal-twin",
      "genetic-child",
    ] as const)
      expect(askGestational(none, "")).toBe("no");
  });

  it("names the relative by link and number, and says whether they had the condition", () => {
    expect(relativeText(record({ sex: "female" }))).toBe(
      "Full sibling 1, Female",
    );
    expect(
      relativeText(
        record({ genetic: "half-sibling", line: "maternal", member: null }),
      ),
    ).toBe("Half-sibling, maternal (egg)");
    expect(findingText(record())).toContain(
      "Huntington disease: did not have it",
    );
    expect(findingText(record({ presence: "unknown" }))).toContain(
      "not known whether they had it",
    );
    expect(
      findingText(record({ presence: "present", onset_age: 0 })),
    ).toContain("had it, from age 0");
  });

  it("says that a relative who shares no genes is not an inherited risk, and says it of nobody else", () => {
    for (const genetic of GENETIC)
      expect(
        findingText(record({ genetic })).includes("not an inherited risk"),
      ).toBe(genetic === "none");
  });

  it("a change sends back everything that was recorded, a code and when it was told included", () => {
    const was = record({
      genetic: "genetic-parent",
      line: "maternal",
      gestational: "no",
      sex: "female",
      presence: "present",
      onset_age: 0,
      coding: { system: "http://snomed.info/sct", code: "58756001" },
      late_entry: {
        occurred_at: "2026-12-13T22:15:00.000000Z",
        source: "downtime",
      },
    });
    expect(buildRelative(relativeFormOf(was), was)).toEqual({ record: was });
    // A new entry has neither.
    expect(buildRelative(relativeFormOf(was))).toEqual({
      record: { ...was, coding: undefined, late_entry: undefined },
    });
  });

  it("does not send an answer to a question that no longer arises", () => {
    const form = relativeFormOf(
      record({
        genetic: "genetic-parent",
        line: "maternal",
        gestational: "yes",
        presence: "present",
        onset_age: 40,
      }),
    );
    expect(
      buildRelative({ ...form, genetic: "full-sibling", presence: "absent" }),
    ).toEqual({
      record: record({ member: 1, gestational: "yes" }),
    });
    expect(buildRelative({ ...form, genetic: "identical-twin" })).toEqual({
      record: record({
        genetic: "identical-twin",
        presence: "present",
        onset_age: 40,
      }),
    });
  });

  it("names every question that has no answer, and assumes none", () => {
    const missing = (f: Parameters<typeof buildRelative>[0]) => {
      const built = buildRelative(f);
      return "problem" in built ? built.problem : "";
    };
    for (const label of [
      TEXT.rhGenetic,
      TEXT.rhEnvironment,
      TEXT.rhCondition,
      TEXT.rhPresence,
      TEXT.rhSource,
    ])
      expect(missing(emptyRelative())).toContain(label);
    expect(missing(emptyRelative())).not.toContain(TEXT.rhLine);
    const parent = { ...emptyRelative(), genetic: "genetic-parent" } as const;
    expect(missing(parent)).toContain(TEXT.rhLine);
    expect(missing({ ...parent, line: "maternal" })).toContain(
      TEXT.rhGestational,
    );
  });

  it("says when entries are withheld, and when the reader is not told", () => {
    expect(withheldText({ entries: [], completeness: "whole" })).toBeNull();
    expect(
      withheldText({ entries: [], completeness: "partial", withheld: 2 }),
    ).toContain("2 more withheld");
    expect(withheldText({ entries: [], completeness: "unstated" })).toContain(
      "may not be the whole list",
    );
  });
});

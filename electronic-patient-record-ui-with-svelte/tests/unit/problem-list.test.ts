// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  buildProblem,
  causeText,
  CERTAINTIES,
  detailText,
  emptyProblem,
  formOf,
  groupOf,
  problemText,
  SEVERITIES,
  STATUSES,
  statusesFor,
  type ProblemList,
  type ProblemRecord,
  type StoredProblem,
} from "../../src/lib/problem-list";
import { TEXT } from "../../src/lib/i18n";

const record = (over: Partial<ProblemRecord> = {}): ProblemRecord => ({
  title: "asthma",
  certainty: "confirmed",
  status: "active",
  ...over,
});
const stored = (
  id: string,
  over: Partial<ProblemRecord> = {},
): StoredProblem => ({
  id,
  patient_id: "p1",
  version: 1,
  record: record(over),
});
const listOf = (...entries: StoredProblem[]): ProblemList => ({
  entries,
  completeness: "whole",
  summary: { state: "active" },
});

describe("the problem list (EH-1, EH-15, H-066)", () => {
  it("offers the words the service takes, no more and no fewer", () => {
    const rust = readFileSync(
      "../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/problem.rs",
      "utf8",
    );
    const words = (name: string) =>
      [
        ...(new RegExp(`const ALL: \\[${name}; \\d+\\] =\\s*\\[([^\\]]*)\\]`)
          .exec(rust)?.[1]!
          .matchAll(/::(\w+)/g) ?? []),
      ].map(([, w]) => w!.replace(/(?!^)([A-Z])/g, "-$1").toLowerCase());
    expect(words("Certainty")).toEqual([...CERTAINTIES]);
    expect(words("Status")).toEqual([...STATUSES, "entered-in-error"]);
    expect(words("Severity")).toEqual([...SEVERITIES]);
  });

  it("says how sure the author was before it names the problem, for every certainty", () => {
    const said = CERTAINTIES.map((certainty) =>
      problemText(record({ certainty })),
    );
    for (const [i, line] of said.entries())
      expect(line).toBe(`${TEXT.plCertaintyWords[CERTAINTIES[i]!]}: asthma`);
    expect(new Set(said).size).toBe(CERTAINTIES.length);
  });

  it("says first that one was recorded by mistake, and never opens it with how sure its author was", () => {
    for (const certainty of CERTAINTIES) {
      const s = stored("a", { certainty, status: "entered-in-error" });
      expect(problemText(s.record)).toBe("Entered in error: asthma");
      expect(detailText(s.record, listOf(s))).toBe(
        `How sure: ${TEXT.plCertaintyWords[certainty]}`,
      );
    }
  });

  it("puts only a confirmed one among the confirmed, and a ruled out or mistaken one among neither", () => {
    for (const certainty of CERTAINTIES)
      for (const status of [...STATUSES, "entered-in-error"] as const) {
        const group = groupOf(record({ certainty, status }));
        const now = status === "active" || status === "remission";
        expect(group, `${certainty} ${status}`).toBe(
          status === "entered-in-error"
            ? "error"
            : certainty === "refuted"
              ? "refuted"
              : !now
                ? "past"
                : certainty === "confirmed"
                  ? "current"
                  : "unsure",
        );
      }
  });

  it("says what is known of a recorded cause, and nothing when none is recorded", () => {
    const effect = stored("b", { title: "cough", due_to: "A" });
    const said = (cause?: Partial<ProblemRecord>) =>
      causeText(
        effect.record,
        cause ? listOf(stored("a", cause), effect) : listOf(effect),
      );
    // Ids are compared without regard to case, as the service does.
    expect(said({})).toBe("caused by: asthma");
    expect(said({ certainty: "refuted", status: "inactive" })).toContain(
      TEXT.plCauseRefuted,
    );
    expect(said()).toBe(TEXT.plCauseMissing);
    expect(said({ status: "entered-in-error" })).toBe(TEXT.plCauseMissing);
    expect(causeText(record(), listOf())).toBeNull();
    // A title is text, whatever it holds.
    expect(said({ title: "$& {title}" })).toBe("caused by: $& {title}");
  });

  it("shows what was stated and nothing for what was not", () => {
    const bare = stored("a");
    expect(detailText(bare.record, listOf(bare))).toBe("active");
    const full = stored("a", {
      status: "resolved",
      onset: "2019",
      abated: "2020-05",
      severity: "severe",
      body_site: "left lung",
    });
    expect(detailText(full.record, listOf(full))).toBe(
      "resolved · since 2019 · until 2020-05 · severe · left lung",
    );
  });

  it("asks for the problem, how sure and whether it is current, and assumes none of them", () => {
    const built = buildProblem(emptyProblem());
    expect(built).toEqual({
      problem: TEXT.rfUnanswered.replace(
        "{fields}",
        [TEXT.plTitleField, TEXT.plCertainty, TEXT.plStatus].join(", "),
      ),
    });
  });

  it("does not offer a current status for one that was ruled out, nor send one chosen before", () => {
    expect(statusesFor("refuted")).toEqual(["inactive", "resolved"]);
    for (const c of CERTAINTIES.filter((x) => x !== "refuted"))
      expect(statusesFor(c)).toEqual(STATUSES);
    expect(
      buildProblem({
        ...emptyProblem(),
        title: "asthma",
        certainty: "refuted",
        status: "active",
      }),
    ).toHaveProperty("problem");
  });

  it("sends a date only as the service reads it, and no end for an active problem", () => {
    const form = { ...formOf(record()), onset: "2019-05", abated: "2020" };
    expect(buildProblem(form)).toEqual({
      record: record({ onset: "2019-05" }),
    });
    for (const onset of ["May 2019", "05/2019", "2019-5", "19"])
      expect(buildProblem({ ...form, onset })).toEqual({
        problem: TEXT.plDate,
      });
  });

  it("sends a severity and a body site only when they are given, and a change can take them away", () => {
    const was = record({ severity: "moderate", body_site: "left knee" });
    expect(
      buildProblem(
        { ...formOf(was), severity: "severe", bodySite: "  right knee " },
        was,
      ),
    ).toEqual({
      record: record({ severity: "severe", body_site: "right knee" }),
    });
    expect(
      buildProblem({ ...formOf(was), severity: "", bodySite: "  " }, was),
    ).toEqual({ record: record() });
  });

  it("a change sends back what the form does not show", () => {
    const was = record({
      coding: { system: "http://snomed.info/sct", code: "195967001" },
      severity: "moderate",
      body_site: "chest",
      onset: "2019",
      due_to: "z",
    });
    expect(buildProblem(formOf(was), was)).toEqual({ record: was });
    expect(
      buildProblem({ ...formOf(was), status: "resolved", abated: "2021" }, was),
    ).toEqual({ record: { ...was, status: "resolved", abated: "2021" } });
  });
});

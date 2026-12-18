// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  answerWords,
  blank,
  buildAssessment,
  newestForms,
  offered,
  type Form,
} from "../../src/lib/assessments";

const form = (version: number): Form => ({
  id: "skin-check",
  version,
  title: "Skin check",
  approved_by: "",
  approved_on: "",
  question: [
    { id: "intact", text: "Is the skin intact?", kind: "yes-no" },
    { id: "where", text: "Where?", kind: "choice", choices: ["none", "heels"] },
  ],
});

describe("recording an assessment (WL-3, H-052)", () => {
  it("is offered on the newest version of each form only", () => {
    const other = { ...form(1), id: "other" };
    expect(newestForms([form(1), form(3), other, form(2)])).toEqual([
      form(3),
      other,
    ]);
  });

  it("starts with nothing chosen, and a question not looked at is named, never sent as a no", () => {
    const f = form(2);
    const filled = blank(f);
    expect(Object.values(filled).map((x) => x.pick)).toEqual([null, null]);
    expect(buildAssessment(f, filled).problem).toContain("Is the skin intact?");
    filled.intact!.pick = { kind: "value", value: false };
    expect(buildAssessment(f, filled).problem).toContain("Where?");
  });

  it("sends each answer, or no answer with its reason, under the version asked", () => {
    const f = form(2);
    const filled = blank(f);
    filled.intact!.pick = { kind: "value", value: false };
    filled.where!.pick = { kind: "none" };
    filled.where!.why = "  ";
    expect(buildAssessment(f, filled).problem).toContain("why");
    filled.where!.why = " declined ";
    const late = {
      occurred_at: "2026-12-13T22:15:00Z",
      source: "downtime" as const,
    };
    expect(buildAssessment(f, filled, late)).toEqual({
      body: {
        assessment: {
          form: "skin-check",
          form_version: 2,
          answers: [
            { question: "intact", value: false },
            { question: "where", value: null, absent_reason: "declined" },
          ],
          late_entry: late,
        },
      },
    });
  });

  it("leaves out a reason typed before an answer was chosen after all", () => {
    const f = { ...form(1), question: [form(1).question[0]!] };
    const filled = blank(f);
    filled.intact = { pick: { kind: "value", value: true }, why: "declined" };
    expect(buildAssessment(f, filled)).toEqual({
      body: {
        assessment: {
          form: "skin-check",
          form_version: 1,
          answers: [{ question: "intact", value: true }],
        },
      },
    });
  });

  it("offers yes and no, or the form's own choices", () => {
    const [intact, where] = form(1).question;
    expect(offered(intact!).map((o) => [o.value, o.words])).toEqual([
      [true, "Yes"],
      [false, "No"],
    ]);
    expect(offered(where!).map((o) => o.value)).toEqual(["none", "heels"]);
  });

  it("says an answer in words, and that there is none with its reason", () => {
    const a = { question: "q", text: "Q?", absent_reason: null };
    expect(answerWords({ ...a, value: true })).toBe("Yes");
    expect(answerWords({ ...a, value: false })).toBe("No");
    expect(answerWords({ ...a, value: "heels" })).toBe("heels");
    expect(answerWords({ ...a, value: null, absent_reason: "asleep $&" })).toBe(
      "Not answered: asleep $&",
    );
  });
});

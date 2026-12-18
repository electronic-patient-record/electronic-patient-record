import { describe, expect, it } from "vitest";
import {
  flagText,
  inOrder,
  RESULTS,
  valueText,
  withdrawn,
  type Interpretation,
  type ResultView,
  type SignOffState,
} from "../../src/lib/results.js";

const view = (
  id: string,
  flag: Interpretation | null,
  sign_off: SignOffState = "unsigned",
  issued = "2026-12-01T08:00:00Z",
): ResultView => ({
  current: {
    id,
    patient_id: "p",
    version: 1,
    reason: null,
    result: {
      test: "Serum potassium",
      value: "6.9",
      unit: "mmol/L",
      reference_range: null,
      interpretation: flag,
      status: "final",
      issued,
      performer: null,
    },
  },
  sign_off,
  last_sign_off: null,
  signed_version: null,
});
const ids = (v: ResultView[]) => v.map((r) => r.current.id);

describe("results and their sign-off (OR-4, H-050)", () => {
  it("puts what waits first, critical, abnormal, no flag, normal, then the newest", () => {
    const { waiting, rest } = inOrder([
      view("normal", "normal"),
      view("signed-critical", "critical", "signed"),
      view("none", null),
      view("old-abnormal", "abnormal", "unsigned", "2026-11-01T08:00:00Z"),
      view("critical", "critical", "changed-since-sign-off"),
      view("abnormal", "abnormal"),
      view("wrong", "critical", "not-applicable", "2026-12-02T08:00:00Z"),
    ]);
    expect(ids(waiting)).toEqual([
      "critical",
      "abnormal",
      "old-abnormal",
      "none",
      "normal",
    ]);
    expect(ids(rest)).toEqual(["wrong", "signed-critical"]);
  });

  it("puts one withdrawn after it was signed before the rest, and only that one (EC-3)", () => {
    const signed = { version: 1, signed_by: "dr", signed_at: "x" };
    const gone = {
      ...view("gone", "normal", "not-applicable", "2026-10-01T08:00:00Z"),
      last_sign_off: signed,
    };
    const never = view("never", "critical", "not-applicable");
    const done = { ...view("done", null, "signed"), last_sign_off: signed };
    expect(ids(inOrder([never, done, gone]).rest)[0]).toBe("gone");
    expect([never, done, gone].map(withdrawn)).toEqual([false, false, true]);
  });

  it("never reads no flag as normal, or no value as an empty space", () => {
    const r = view("a", null).current.result;
    expect(flagText(r)).toBe("no flag given, which does not mean normal");
    expect(valueText(r)).toBe("6.9 mmol/L");
    expect(valueText({ ...r, value: null })).toBe("no value reported");
  });

  it("refuses a list that holds a flag or a state it does not know (CQ-32)", () => {
    expect(RESULTS({ results: [view("a", null)] })).toBe(true);
    const odd = (over: object) => {
      const v = view("a", null);
      return RESULTS({
        results: [
          {
            ...v,
            current: { ...v.current, result: { ...v.current.result, ...over } },
          },
        ],
      });
    };
    expect(odd({ interpretation: "panic" })).toBe(false);
    expect(odd({ status: "cancelled" })).toBe(false);
    expect(
      RESULTS({ results: [{ ...view("a", null), sign_off: "maybe" }] }),
    ).toBe(false);
  });
});

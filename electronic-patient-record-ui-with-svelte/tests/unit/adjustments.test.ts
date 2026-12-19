// @vitest-environment node
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  CATALOGUE,
  CATEGORIES,
  adjustmentDetail,
  adjustmentName,
  bannerAdjustments,
  changeBody,
  emptyAdjustment,
  loadAdjustments,
  recordBody,
  type StoredAdjustment,
} from "../../src/lib/adjustments";
import { STRINGS } from "../../src/lib/strings";

afterEach(() => vi.unstubAllGlobals());

const row = (over: Partial<StoredAdjustment["adjustment"]> = {}, top = {}) =>
  ({
    id: "a1",
    patient_id: "p1",
    version: 1,
    author: "nurse-1",
    recorded_at: "2026-11-05T10:00:00Z",
    adjustment: {
      code: "large-print",
      note: null,
      status: "active",
      review_by: null,
      reason: "they asked",
      ...over,
    },
    category: "communication",
    display: "Large print",
    overdue: false,
    ...top,
  }) as StoredAdjustment;

describe("the catalogue (PA-6)", () => {
  it("is the service's, code for code and category for category", () => {
    const rust = readFileSync(
      "../electronic-patient-record-service-with-rust/electronic-patient-record-domain/src/adjustments.rs",
      "utf8",
    );
    const block = rust.slice(
      rust.indexOf("pub const CATALOGUE"),
      rust.indexOf("/// The most characters"),
    );
    const service = [
      ...block.matchAll(/\(\s*"([a-z-]+)",\s*"([a-z-]+)",/g),
    ].map((m) => `${m[1]}/${m[2]}`);
    const here = CATEGORIES.flatMap((c) =>
      CATALOGUE[c].map((code) => `${c}/${code}`),
    );
    expect(here.sort()).toEqual(service.sort());
    expect(here).toHaveLength(23);
  });

  it("has words for every code and category", () => {
    for (const c of CATEGORIES) {
      expect(STRINGS.adjustmentCategories[c]).toBeTruthy();
      for (const code of CATALOGUE[c])
        expect(STRINGS.adjustmentCodes[code]).toBeTruthy();
    }
  });
});

describe("adjustmentName", () => {
  it("shows the note beside the need", () => {
    expect(
      adjustmentName(row({ code: "interpreter-spoken", note: "Polish" })),
    ).toBe("Spoken language interpreter (Polish)");
  });
  it("keeps the service's words for a code this page does not know", () => {
    expect(
      adjustmentName(row({ code: "new-code" }, { display: "A new need" })),
    ).toBe("A new need");
  });
});

describe("the banner (H-048)", () => {
  it("says nothing when the page did not ask", () => {
    expect(bannerAdjustments(null)).toEqual({ kind: "none" });
  });
  it("says none are recorded, in words, when the list is empty", () => {
    expect(bannerAdjustments({ status: 200, adjustments: [] })).toEqual({
      kind: "status",
      text: STRINGS.bannerNeedsNone,
    });
  });
  it("does not read a failed look as none", () => {
    expect(bannerAdjustments({ status: 500, adjustments: null })).toEqual({
      kind: "status",
      text: STRINGS.bannerNeedsFailed,
    });
  });
  it("says when a role may not see them", () => {
    expect(bannerAdjustments({ status: 403, adjustments: null })).toEqual({
      kind: "status",
      text: STRINGS.bannerNeedsNotShown,
    });
  });
  it("lists what stands, and leaves out what ended", () => {
    const b = bannerAdjustments({
      status: 200,
      adjustments: [
        row({ code: "braille" }),
        row({ code: "step-free", status: "ended" }),
      ],
    });
    expect(b.kind).toBe("needs");
    if (b.kind !== "needs") return;
    expect(b.text).toContain("Braille");
    expect(b.text).not.toContain("Step-free");
    expect(b.overdue).toBeNull();
  });
  it("says only ended needs are none standing", () => {
    expect(
      bannerAdjustments({
        status: 200,
        adjustments: [row({ status: "ended" })],
      }),
    ).toEqual({ kind: "status", text: STRINGS.bannerNeedsNone });
  });
  it("says when a review is overdue", () => {
    const b = bannerAdjustments({
      status: 200,
      adjustments: [row({}, { overdue: true })],
    });
    expect(b.kind === "needs" && b.overdue).toContain("1");
  });
});

describe("recordBody with a late entry (CA-9)", () => {
  const form = {
    ...emptyAdjustment(),
    code: "large-print" as const,
    reason: "from the paper",
  };
  it("sends nothing while the time is missing, and the time as UTC once given", () => {
    expect(recordBody({ ...form, late: true }, "Europe/London")).toEqual({
      ok: false,
      problem: STRINGS.allergyLateWhen,
    });
    const built = recordBody(
      { ...form, late: true, lateWhen: "2026-07-13T22:15" },
      "Europe/London",
    );
    expect(built.ok).toBe(true);
    const body = (built as { body: Record<string, unknown> }).body;
    expect(body.late_entry).toEqual({
      occurred_at: "2026-07-13T21:15:00Z",
      source: "downtime",
    });
    expect(recordBody(form)).not.toHaveProperty("body.late_entry");
  });
});

describe("recordBody", () => {
  const form = {
    ...emptyAdjustment(),
    code: "braille",
    reason: " they asked ",
  } as const;
  it("sends what the service needs, trimmed", () => {
    expect(recordBody({ ...form, note: " " })).toEqual({
      ok: true,
      body: {
        code: "braille",
        note: null,
        review_by: null,
        reason: "they asked",
      },
    });
  });
  it("needs a need", () => {
    expect(recordBody(emptyAdjustment())).toEqual({
      ok: false,
      problem: STRINGS.adjustmentCodeNeeded,
    });
  });
  it("needs a language for a spoken interpreter", () => {
    expect(recordBody({ ...form, code: "interpreter-spoken" })).toEqual({
      ok: false,
      problem: STRINGS.adjustmentLanguageNeeded,
    });
  });
  it("needs a reason", () => {
    expect(recordBody({ ...form, reason: " " })).toEqual({
      ok: false,
      problem: STRINGS.adjustmentReasonNeeded,
    });
  });
});

describe("changeBody", () => {
  it("carries the next date on a review", () => {
    expect(changeBody("review", 2, "2027-01-01", "checked")).toEqual({
      ok: true,
      body: {
        expected_version: 2,
        action: "review",
        review_by: "2027-01-01",
        reason: "checked",
      },
    });
  });
  it("drops any date on an ending, clears a blank review date, and needs a reason", () => {
    const built = changeBody("end", 2, "2027-01-01", "done");
    expect(built.ok && built.body.review_by).toBeNull();
    const blankReview = changeBody("review", 2, "   ", "checked");
    expect(blankReview.ok && blankReview.body.review_by).toBeNull();
    expect(changeBody("end", 2, "", " ").ok).toBe(false);
  });
});

describe("adjustmentDetail", () => {
  it("says there is no review date when none is set", () => {
    expect(adjustmentDetail(row())).toContain(STRINGS.adjustmentNoReview);
  });
  it("says a review is overdue, or names the future date when not overdue", () => {
    expect(
      adjustmentDetail(row({ review_by: "2020-01-01" }, { overdue: true })),
    ).toContain("2020-01-01");
    expect(
      adjustmentDetail(row({ review_by: "2020-01-01" }, { overdue: true })),
    ).toContain("overdue");
    const future = adjustmentDetail(
      row({ review_by: "2099-01-01" }, { overdue: false }),
    );
    expect(future).toContain("2099-01-01");
    expect(future).not.toContain("overdue");
  });
  it("says when an ended need ended", () => {
    expect(adjustmentDetail(row({ status: "ended" }))).toContain("Ended");
  });

  it("loads adjustments on 200 and returns null on failure", async () => {
    const sample = row();
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(JSON.stringify({ adjustments: [sample] }), {
            status: 200,
          }),
      ),
    );
    expect(
      await loadAdjustments("p1", { background: true, purpose: "treatment" }),
    ).toEqual({ status: 200, adjustments: [sample] });

    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("{}", { status: 500 })),
    );
    expect(await loadAdjustments("p1")).toEqual({
      status: 500,
      adjustments: null,
    });
  });
});

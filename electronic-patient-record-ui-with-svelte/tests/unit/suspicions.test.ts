// @vitest-environment node
import { describe, expect, it, vi } from "vitest";
import {
  EMPTY_FORM,
  EMPTY_OUTCOME,
  buildAmendment,
  buildOutcome,
  buildSuspicion,
  outcomeText,
  targetMark,
  type Due,
  type Pathway,
} from "../../src/lib/suspicions";
import { siteInput } from "../../src/lib/vitals";
import { STRINGS as STRINGS_EN } from "../../src/lib/strings";
import { STRINGS } from "../../src/lib/strings";
import { CY } from "../../src/lib/strings.cy";

// The site's zone; the tests' own process zone is not used (XP-18).
const ZONE = "America/New_York";

const due = (overdue: boolean): Due => ({
  id: "diagnosis",
  text: "Diagnosed",
  days: 28,
  due_on: "2026-12-07",
  overdue,
});

describe("suspicion on a referral", () => {
  it("reads a passed day as overdue while open, and as passed at the outcome once ended", () => {
    expect(targetMark(due(false), false)).toBe("due");
    expect(targetMark(due(true), false)).toBe("overdue");
    expect(targetMark(due(true), true)).toBe("passed-at-outcome");
    expect(targetMark(due(false), true)).toBe("due");
  });

  it("words each outcome from its own fields and invents none", () => {
    const w = STRINGS.suspicionOutcomes;
    expect(
      outcomeText(
        { kind: "confirmed", diagnosis: "Adenocarcinoma", detail: "biopsy" },
        w,
      ),
    ).toBe("Confirmed: Adenocarcinoma");
    expect(
      outcomeText({ kind: "ruled-out", by: "Dr Owen", detail: "echo" }, w),
    ).toBe("Ruled out by Dr Owen");
    expect(
      outcomeText({ kind: "withdrawn", detail: "patient moved away" }, w),
    ).toBe("Withdrawn: patient moved away");
    expect(outcomeText({ kind: "ruled-out", detail: "echo" }, w)).toBe(
      "Ruled out by ",
    );
  });

  it("has every outcome and clock word in Welsh too (machine-written, unreviewed)", () => {
    expect(Object.keys(CY.suspicionOutcomes).sort()).toEqual(
      Object.keys(STRINGS.suspicionOutcomes).sort(),
    );
    expect(Object.keys(CY.suspicionClockFrom).sort()).toEqual(
      Object.keys(STRINGS.suspicionClockFrom).sort(),
    );
  });
});

const WALES: Pathway = {
  id: "suspected-cancer-wales",
  version: 2,
  title: "Suspected cancer (Wales)",
  approved_by: "",
  priority: "urgent",
  needs_agreement: false,
  band: [],
  factor: [],
  subtypes: {
    scheme: "wales-primary-cancer-site",
    title: "Primary cancer site",
    required: true,
    code: [{ code: "03", name: "Lower GI" }],
  },
};
const DEMENTIA: Pathway = {
  ...WALES,
  id: "dementia",
  version: 2,
  needs_agreement: true,
  subtypes: {
    scheme: "generic-dementia-type",
    title: "Type of dementia",
    required: false,
    code: [{ code: "vascular", name: "Vascular dementia" }],
  },
};

describe("raising a suspicion", () => {
  const filled = {
    ...EMPTY_FORM,
    pathway: "suspected-cancer-wales",
    condition: " Suspected lower GI cancer ",
    point: "2026-11-09T09:30",
    source: "clinician" as const,
    by: "Dr Gwen Hughes",
    groundsKind: "criterion" as const,
    groundsDetail: "NG12",
    told: "not-told" as const,
    subtype: "03",
  };

  it("defaults nothing a clinician must decide", () => {
    const { problems } = buildSuspicion(
      { ...filled, told: "", subtype: "" },
      [WALES],
      ZONE,
    );
    expect(problems).toEqual(["told", "subtype"]);
    expect(buildSuspicion(EMPTY_FORM, [WALES], ZONE).problems).toContain(
      "pathway",
    );
    expect(
      buildSuspicion(
        { ...filled, pathway: "dementia", subtype: "" },
        [WALES, DEMENTIA],
        ZONE,
      ).problems,
    ).toEqual(["agreed"]);
    expect(
      buildSuspicion({ ...filled, groundsKind: "result" }, [WALES], ZONE)
        .problems,
    ).toEqual(["result"]);
  });

  it("sends the pathway's version, the subtype with its list, and the time as UTC", () => {
    const { body, problems } = buildSuspicion(filled, [WALES], ZONE);
    expect(problems).toEqual([]);
    const s = (body as { suspicion: Record<string, unknown> }).suspicion;
    expect(s.pathway_version).toBe(2);
    expect(s.subtype).toEqual({
      scheme: "wales-primary-cancer-site",
      code: "03",
    });
    expect(s.condition).toBe("Suspected lower GI cancer");
    expect(s.patient_told).toBe("not-told");
    expect(String(s.point_of_suspicion)).toMatch(/Z$/);
    expect(s.agreed).toBeUndefined();
    const declined = buildSuspicion(
      { ...filled, pathway: "dementia", subtype: "", agreed: "no" },
      [WALES, DEMENTIA],
      ZONE,
    ).body as { suspicion: Record<string, unknown> };
    expect(declined.suspicion.agreed).toBe(false);
    expect(declined.suspicion.subtype).toBeUndefined();
  });
});

describe("recording an outcome", () => {
  it("asks each kind for what it carries and sends only that, against the version seen", () => {
    expect(buildOutcome(EMPTY_OUTCOME, 1).problems).toEqual(["kind", "detail"]);
    expect(
      buildOutcome({ ...EMPTY_OUTCOME, kind: "confirmed", detail: "biopsy" }, 1)
        .problems,
    ).toEqual(["diagnosis"]);
    expect(
      buildOutcome({ ...EMPTY_OUTCOME, kind: "ruled-out", detail: "echo" }, 1)
        .problems,
    ).toEqual(["by"]);
    const { body } = buildOutcome(
      {
        kind: "ruled-out",
        diagnosis: "left over",
        by: " Dr Owen ",
        detail: "normal echo",
      },
      3,
    );
    expect(body).toEqual({
      outcome: { kind: "ruled-out", by: "Dr Owen", detail: "normal echo" },
      expected_version: 3,
    });
  });
});

describe("correcting a suspicion", () => {
  const current = {
    condition: "Suspected lower GI cancer",
    point_of_suspicion: "2026-11-09T09:30:00Z",
    patient_told: "not-told",
    pathway: "suspected-cancer-wales",
    pathway_version: 2,
    subtype: { scheme: "wales-primary-cancer-site", code: "03" },
  };
  const unchanged = {
    told: "not-told" as const,
    point: siteInput(current.point_of_suspicion, ZONE),
    instruction: "",
    reason: "",
  };

  it("needs a reason and a change", () => {
    expect(buildAmendment(current, 1, unchanged, ZONE).problems).toEqual([
      "reason",
      "unchanged",
    ]);
    expect(
      buildAmendment(
        current,
        1,
        {
          ...unchanged,
          point: "nonsense",
          reason: "x",
        },
        ZONE,
      ).problems,
    ).toEqual(["point"]);
  });

  it("sends the whole suspicion with only the changed field, the version seen and the reason", () => {
    const { body, problems } = buildAmendment(
      current,
      2,
      {
        ...unchanged,
        told: "told",
        reason: "discussed in clinic",
      },
      ZONE,
    );
    expect(problems).toEqual([]);
    expect(body).toEqual({
      suspicion: { ...current, patient_told: "told" },
      expected_version: 2,
      reason: "discussed in clinic",
    });
  });

  it("shows the point on the site's clock, and leaves an untouched one exactly as it was", () => {
    expect(siteInput("2026-11-09T09:30:45.5Z", ZONE)).toBe("2026-11-09T04:30");
    expect(siteInput("not a time", ZONE)).toBe("");
    const withSeconds = {
      ...current,
      point_of_suspicion: "2026-11-09T09:30:45.5Z",
    };
    const { body } = buildAmendment(
      withSeconds,
      1,
      {
        ...unchanged,
        point: "2026-11-09T04:30",
        told: "told",
        reason: "told",
      },
      ZONE,
    );
    expect(
      (body as { suspicion: Record<string, unknown> }).suspicion
        .point_of_suspicion,
    ).toBe("2026-11-09T09:30:45.5Z");
  });

  it("reads an edited point in the site's zone, and asks about a time the clock skipped or repeated (XP-18)", () => {
    const edit = (point: string, pointInstant?: string) =>
      buildAmendment(
        current,
        1,
        { ...unchanged, point, pointInstant, reason: "x" },
        ZONE,
      );
    const at = (r: ReturnType<typeof edit>) =>
      (r.body as { suspicion: Record<string, unknown> }).suspicion
        .point_of_suspicion;
    expect(at(edit("2026-11-10T10:15"))).toBe("2026-11-10T15:15:00Z");
    expect(edit("2026-03-08T02:30")).toMatchObject({
      problems: ["point"],
      time: STRINGS.vitalTimeSkipped,
    });
    expect(edit("2026-11-01T01:30")).toMatchObject({
      problems: ["point"],
      time: STRINGS.vitalTimeRepeated,
    });
    expect(at(edit("2026-11-01T01:30", "2026-11-01T06:30:00Z"))).toBe(
      "2026-11-01T06:30:00Z",
    );
  });

  it("updates point_of_suspicion and instruction when edited, and requires a band when the pathway defines bands", () => {
    const amended = buildAmendment(
      current,
      3,
      {
        ...unchanged,
        point: "2026-11-10T10:15",
        instruction: "Urgent endoscopy",
        reason: "corrected onset",
      },
      ZONE,
    );
    expect(amended.problems).toEqual([]);
    expect(
      (amended.body as { suspicion: Record<string, unknown> }).suspicion
        .instruction,
    ).toBe("Urgent endoscopy");

    const bandedPathway: Pathway = {
      id: "banded",
      version: 1,
      name: "Banded",
      band: [{ id: "high", name: "High", priority: "urgent", targets: [] }],
      factor: [{ id: "f1", name: "Factor 1" }],
      subtypes: null,
      needs_agreement: false,
    };
    const missingBand = buildSuspicion(
      {
        ...EMPTY_FORM,
        pathway: "banded",
        condition: "Suspicion",
        point: "2026-11-09T09:30",
        source: "gp",
        by: "Dr A",
        groundsKind: "clinical",
        groundsDetail: "findings",
        told: "told",
      },
      [bandedPathway],
      ZONE,
    );
    expect(missingBand.problems).toEqual(["band"]);

    const withBand = buildSuspicion(
      {
        ...EMPTY_FORM,
        pathway: "banded",
        condition: "Suspicion",
        point: "2026-11-09T09:30",
        source: "gp",
        by: "Dr A",
        groundsKind: "clinical",
        groundsDetail: "findings",
        told: "told",
        band: "high",
        factors: ["f1"],
        instruction: "Fast track",
      },
      [bandedPathway],
      ZONE,
    );
    expect(withBand.problems).toEqual([]);
    expect(
      (withBand.body as { suspicion: Record<string, unknown> }).suspicion,
    ).toMatchObject({
      band: "high",
      factors: ["f1"],
      instruction: "Fast track",
    });

    const withResult = buildSuspicion(
      {
        ...EMPTY_FORM,
        pathway: "banded",
        condition: "Suspicion",
        point: "2026-11-09T09:30",
        source: "result",
        by: "Lab",
        groundsKind: "result",
        groundsDetail: "FIT positive",
        resultId: " res-1 ",
        told: "told",
        band: "high",
      },
      [bandedPathway],
      ZONE,
    );
    expect(withResult.problems).toEqual([]);
    expect(
      (withResult.body as { suspicion: { grounds: Record<string, unknown> } })
        .suspicion.grounds,
    ).toEqual({ kind: "result", detail: "FIT positive", result_id: "res-1" });

    expect(
      buildOutcome(
        {
          kind: "confirmed",
          diagnosis: "Adenocarcinoma",
          by: "",
          detail: "biopsy",
        },
        1,
      ).body,
    ).toEqual({
      outcome: {
        kind: "confirmed",
        detail: "biopsy",
        diagnosis: "Adenocarcinoma",
      },
      expected_version: 1,
    });
    expect(
      buildOutcome(
        { kind: "ruled-out", diagnosis: "", by: "Dr Owen", detail: "echo" },
        2,
      ).body,
    ).toEqual({
      outcome: { kind: "ruled-out", detail: "echo", by: "Dr Owen" },
      expected_version: 2,
    });
    expect(
      buildOutcome(
        { kind: "withdrawn", diagnosis: "", by: "", detail: "moved away" },
        3,
      ).body,
    ).toEqual({
      outcome: { kind: "withdrawn", detail: "moved away" },
      expected_version: 3,
    });

    expect(
      buildAmendment(
        { patient_told: "not-told" },
        1,
        {
          told: "told",
          point: "",
          instruction: "",
          reason: "told",
        },
        ZONE,
      ).problems,
    ).toEqual([]);
    expect(
      buildAmendment(
        current,
        1,
        {
          ...unchanged,
          point: "",
          reason: "cleared",
        },
        ZONE,
      ).problems,
    ).toEqual(["point"]);
  });
});

// CQ-48: with no site zone set nothing typed is read, "Now" is sent in UTC, and a stored point is left alone.
describe("with no site time zone set", () => {
  it('takes "Now" as the moment of sending, to the minute, in UTC', () => {
    vi.useFakeTimers({ now: new Date("2026-12-05T10:07:45Z") });
    try {
      const current = {
        patient_told: "told",
        point_of_suspicion: "2026-11-09T09:30:00Z",
      };
      const { body } = buildAmendment(
        current,
        1,
        {
          told: "told",
          point: "",
          pointNow: true,
          instruction: "",
          reason: "seen now",
        },
        undefined,
      );
      expect(
        (body as { suspicion: { point_of_suspicion: string } }).suspicion
          .point_of_suspicion,
      ).toBe("2026-12-05T10:07:00Z");
      expect(
        buildSuspicion({ ...EMPTY_FORM, pointNow: true }, [WALES], undefined)
          .problems,
      ).not.toContain("point");
    } finally {
      vi.useRealTimers();
    }
  });

  it("refuses a new suspicion, saying why", () => {
    const built = buildSuspicion(EMPTY_FORM, [WALES], undefined);
    expect(built.problems).toContain("point");
    expect(built.time).toBe(STRINGS_EN.siteTimeNoZone);
  });
  it("amends other fields and sends the stored point unchanged", () => {
    const current = {
      patient_told: "not-told",
      point_of_suspicion: "2026-11-09T09:30:45.5Z",
    };
    const { body, problems } = buildAmendment(
      current,
      1,
      {
        told: "told",
        point: siteInput(current.point_of_suspicion, undefined),
        instruction: "",
        reason: "told today",
      },
      undefined,
    );
    expect(problems).toEqual([]);
    expect(
      (body as { suspicion: { point_of_suspicion: string } }).suspicion
        .point_of_suspicion,
    ).toBe(current.point_of_suspicion);
  });
});

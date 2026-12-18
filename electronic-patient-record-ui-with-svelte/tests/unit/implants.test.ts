// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  implantLine,
  inPlace,
  mriText,
  type ImplantList,
  type StoredImplant,
} from "../../src/lib/implants.js";

const stored = (
  id: string,
  over: Partial<StoredImplant["implant"]> = {},
): StoredImplant => ({
  id,
  patient_id: "p",
  version: 1,
  author: "a",
  state: "stands",
  reason: null,
  implant: {
    device: "dual-chamber pacemaker",
    site: "left chest",
    implanted_on: "2024-03-14",
    mri: "conditional",
    mri_conditions: "1.5 T only",
    source: "implant card",
    ...over,
  },
});

describe("implants on the summary (OM-8)", () => {
  it("words one implant: what, where, since when, and its MRI status with conditions", () => {
    expect(implantLine(stored("a"))).toBe(
      "dual-chamber pacemaker · left chest · in since 2024-03-14 · MR Conditional: 1.5 T only",
    );
  });

  it("says when the day in is not known, and gives the MRI status as recorded, never inferred", () => {
    const line = implantLine(
      stored("b", {
        implanted_on: null,
        implanted_on_not_known_because: "fitted abroad",
        mri: "not-known",
        mri_conditions: null,
      }),
    );
    expect(line).toContain("date in not known");
    expect(line).toContain("MRI safety not known");
    expect(mriText(stored("c", { mri: "unsafe" }).implant)).toBe("MR Unsafe");
  });

  it("shows in place only what the service says is in place", () => {
    const list: ImplantList = {
      implants: [stored("in"), stored("out", { removed_on: "2026-01-01" })],
      summary: {
        state: "recorded",
        in_place: ["in"],
        mri_unsafe_in_place: [],
        mri_not_known_in_place: [],
      },
    };
    expect(inPlace(list).map((i) => i.id)).toEqual(["in"]);
  });

  it("never sends where the facts are known from to the line", () => {
    expect(implantLine(stored("d"))).not.toContain("implant card");
  });
});

// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  NATIONAL_NUMBER_SYSTEM,
  comparisonRows,
  emptyForm,
  formToPatient,
  isRestricted,
  nationalNumberDigits,
  nationalNumbers,
  patientToForm,
  searchQuery,
  type PatientRecord,
} from "../../src/lib/patient";
import { commonProblem } from "../../src/lib/api";

const rich: PatientRecord = {
  id: "abc",
  names: [
    { family: "Smith", given: ["Ann", "Marie"] },
    { family: "Jones", given: ["Ann"] },
  ],
  birth_date: "1980-03-14",
  sex: "female",
  identifiers: [
    { system: "urn:example:mrn", value: "M-1" },
    { system: NATIONAL_NUMBER_SYSTEM, value: "9434765919" },
  ],
  addresses: [{ postal_code: "AB1 2CD" }, { postal_code: "ZZ9 9ZZ" }],
  telecom: [{ system: "email", value: "ann@example.org" }],
};

describe("patientToForm / formToPatient", () => {
  it("carries a temporary identity through an edit, and sends nothing for a real one", () => {
    const held = { ...rich, temporary_identity: true };
    const form = patientToForm(held);
    expect(form.temporaryIdentity).toBe(true);
    expect(formToPatient(form, held).temporary_identity).toBe(true);
    expect(
      "temporary_identity" in formToPatient(patientToForm(rich), rich),
    ).toBe(false);
  });

  it("round-trips the fields the form owns", () => {
    const form = patientToForm(rich);
    expect(form).toEqual({
      family: "Smith",
      given: "Ann Marie",
      birthDate: "1980-03-14",
      sex: "female",
      nationalNumber: "9434765919",
      postalCode: "AB1 2CD",
      temporaryIdentity: false,
    });
    expect(formToPatient(form, rich)).toEqual({ ...rich, id: undefined });
  });

  // CQ-47: the form shows one national number; an edit that does not touch it changes none.
  const two: PatientRecord = {
    ...rich,
    identifiers: [
      { system: NATIONAL_NUMBER_SYSTEM, value: "9434765919" },
      { system: "urn:example:mrn", value: "M-1" },
      { system: NATIONAL_NUMBER_SYSTEM, value: "4010232137" },
    ],
  };

  it("keeps every identifier when only another field changed", () => {
    const form = { ...patientToForm(two), postalCode: "NN1 1NN" };
    expect(formToPatient(form, two).identifiers).toEqual(two.identifiers);
    const spaced = { ...patientToForm(two), nationalNumber: "943 476 5919" };
    expect(formToPatient(spaced, two).identifiers).toEqual(two.identifiers);
  });

  it("corrects or removes only the national number that was chosen", () => {
    const mrn = two.identifiers[1];
    const nn = (value: string) => ({ system: NATIONAL_NUMBER_SYSTEM, value });
    const first = { ...patientToForm(two), nationalNumber: "1234567881" };
    expect(formToPatient(first, two).identifiers).toEqual([
      nn("1234567881"),
      mrn,
      nn("4010232137"),
    ]);
    const second = {
      ...patientToForm(two),
      correcting: "4010232137",
      nationalNumber: "",
    };
    expect(formToPatient(second, two).identifiers).toEqual([
      nn("9434765919"),
      mrn,
    ]);
    expect(nationalNumbers(two)).toEqual(["9434765919", "4010232137"]);
  });

  it("keeps what the form does not show when editing", () => {
    const form = { ...patientToForm(rich), family: "Smythe" };
    const out = formToPatient(form, rich);
    expect(out.names[0]).toEqual({ family: "Smythe", given: ["Ann", "Marie"] });
    expect(out.names[1]).toEqual({ family: "Jones", given: ["Ann"] });
    expect(out.identifiers).toContainEqual({
      system: "urn:example:mrn",
      value: "M-1",
    });
    expect(out.addresses[1]).toEqual({ postal_code: "ZZ9 9ZZ" });
    expect(out.telecom).toEqual(rich.telecom);
  });

  // CQ-70: what the form did not change goes back exactly as it was read, not rebuilt from the form's text.
  it("leaves every untouched field as it was stored", () => {
    const held: PatientRecord & { not_known_here: string } = {
      ...rich,
      names: [{ family: "Smith", given: ["Mary Ann", "Rose"] }],
      not_known_here: "kept",
    };
    const form = { ...patientToForm(held), postalCode: "NN1 1NN" };
    expect(formToPatient(form, held)).toEqual({
      ...held,
      id: undefined,
      addresses: [{ postal_code: "NN1 1NN" }, ...held.addresses.slice(1)],
    });
    const unnamed: PatientRecord = { ...held, names: [] };
    expect(formToPatient(patientToForm(unnamed), unnamed).names).toEqual([]);
  });

  it("changes the number chosen even to the one first shown, and nothing when only a number was chosen", () => {
    const chosen = { ...patientToForm(two), correcting: "4010232137" };
    expect(
      formToPatient({ ...chosen, nationalNumber: "4010232137" }, two)
        .identifiers,
    ).toEqual(two.identifiers);
    expect(
      formToPatient({ ...chosen, nationalNumber: "9434765919" }, two)
        .identifiers,
    ).toEqual([two.identifiers[0], two.identifiers[1], two.identifiers[0]]);
  });

  it("never sends an id", () => {
    expect(
      "id" in formToPatient(patientToForm(rich), rich) &&
        formToPatient(patientToForm(rich), rich).id,
    ).toBeFalsy();
  });

  it("sends blank fields as null, not empty strings", () => {
    const out = formToPatient({ ...emptyForm(), family: "  Smith " });
    expect(out.names).toEqual([{ family: "Smith", given: [] }]);
    expect(out.birth_date).toBeNull();
    expect(out.sex).toBeNull();
    expect(out.identifiers).toEqual([]);
    expect(out.addresses).toEqual([]);
  });

  it("clearing the national health number removes it and keeps other identifiers", () => {
    const out = formToPatient(
      { ...patientToForm(rich), nationalNumber: "" },
      rich,
    );
    expect(out.identifiers).toEqual([
      { system: "urn:example:mrn", value: "M-1" },
    ]);
  });

  it("clearing the postcode blanks it without deleting the address", () => {
    const out = formToPatient({ ...patientToForm(rich), postalCode: "" }, rich);
    expect(out.addresses[0]).toEqual({ postal_code: null });
    expect(out.addresses).toHaveLength(2);
  });

  it("drops the invisible direction marks a number or date copied from an Arabic page carries (CQ-74)", () => {
    const copied = (s: string) => `\u{2066}${s}\u{2069}`;
    const form = {
      ...emptyForm(),
      birthDate: copied("1980-03-14"),
      nationalNumber: copied("943 476 5919"),
    };
    const fresh = formToPatient(form);
    expect(fresh.birth_date).toBe("1980-03-14");
    expect(fresh.identifiers[0]?.value).toBe("9434765919");
    const edited = formToPatient({ ...patientToForm(rich), ...form }, rich);
    expect(edited.birth_date).toBe("1980-03-14");
    expect(edited.identifiers).toContainEqual({
      system: NATIONAL_NUMBER_SYSTEM,
      value: "9434765919",
    });
    const q = new URLSearchParams(searchQuery(form));
    expect(q.get("birth_date")).toBe("1980-03-14");
    expect(q.get("identifier")).toBe(`${NATIONAL_NUMBER_SYSTEM}|9434765919`);
  });

  it("strips spaces and hyphens from an national health number as written", () => {
    expect(nationalNumberDigits("943 476 5919")).toBe("9434765919");
    expect(
      formToPatient({ ...emptyForm(), nationalNumber: "943-476-5919" })
        .identifiers,
    ).toEqual([{ system: NATIONAL_NUMBER_SYSTEM, value: "9434765919" }]);
  });

  it("splits given names on any whitespace", () => {
    expect(
      formToPatient({ ...emptyForm(), given: " Ann   Marie " }).names[0]?.given,
    ).toEqual(["Ann", "Marie"]);
  });
});

describe("searchQuery", () => {
  it("is empty when nothing was entered, so no empty search is sent", () => {
    expect(searchQuery(emptyForm())).toBe("");
    expect(searchQuery({ ...emptyForm(), family: "   ", given: "Ann" })).toBe(
      "",
    );
  });
  it("encodes the family name, birth date and national health number", () => {
    const q = new URLSearchParams(
      searchQuery({
        ...emptyForm(),
        family: "O'Neil & Co",
        birthDate: "1980",
        nationalNumber: "943 476 5919",
      }),
    );
    expect(q.get("family")).toBe("O'Neil & Co");
    expect(q.get("birth_date")).toBe("1980");
    expect(q.get("identifier")).toBe(`${NATIONAL_NUMBER_SYSTEM}|9434765919`);
  });
});

describe("comparisonRows", () => {
  it("marks equal, non-empty values as the same, ignoring case and number spacing", () => {
    const rows = Object.fromEntries(
      comparisonRows(
        {
          ...emptyForm(),
          family: "smith",
          nationalNumber: "943 476 5919",
          given: "Bob",
        },
        rich,
      ).map((r) => [r.field, r]),
    );
    expect(rows.family?.same).toBe(true);
    expect(rows.nationalNumber?.same).toBe(true);
    expect(rows.given?.same).toBe(false);
  });
  it("never calls two missing values the same", () => {
    const rows = comparisonRows(emptyForm(), {
      names: [],
      identifiers: [],
      addresses: [],
      telecom: [],
    });
    expect(rows.every((r) => !r.same)).toBe(true);
  });
});

describe("commonProblem", () => {
  it("maps the statuses every page treats alike", () => {
    expect(commonProblem(401)).toBe("signInRequired");
    expect(commonProblem(403)).toBe("forbidden");
    expect(commonProblem(429)).toBe("rateLimited");
    expect(commonProblem(0)).toBe("error");
    expect(commonProblem(502)).toBe("error");
    expect(commonProblem(404)).toBeNull();
    expect(commonProblem(409)).toBeNull();
    expect(commonProblem(200)).toBeNull();
  });
});

describe("isRestricted", () => {
  it("tells a stand-in from a full candidate", () => {
    expect(isRestricted({ restricted: true })).toBe(true);
    expect(
      isRestricted({
        existing: { id: "x", version: 1, author: "a", patient: rich },
        score: 1,
        decision: "auto_link",
        fields: [],
        deterministic: null,
        conflicts: [],
      }),
    ).toBe(false);
  });
});

import { ageOn, nationalNumberDisplay } from "../../src/lib/patient";

describe("banner helpers", () => {
  const day = (s: string) => new Date(`${s}T12:00:00Z`);
  it("writes an national health number the way people read it, and leaves anything else alone", () => {
    expect(nationalNumberDisplay("9434765919")).toBe("943 476 5919");
    expect(nationalNumberDisplay("12345")).toBe("12345");
    expect(nationalNumberDisplay("")).toBe("");
  });
  it("gives whole years from a full birth date, counting the birthday itself", () => {
    expect(ageOn("1980-03-14", day("2026-03-13"))).toEqual({
      years: 45,
      approximate: false,
    });
    expect(ageOn("1980-03-14", day("2026-03-14"))).toEqual({
      years: 46,
      approximate: false,
    });
    expect(ageOn("2000-02-29", day("2026-02-28"))).toEqual({
      years: 25,
      approximate: false,
    });
    expect(ageOn("2000-02-29", day("2026-03-01"))).toEqual({
      years: 26,
      approximate: false,
    });
  });
  it("gives months under two years, never a fractional or negative age", () => {
    expect(ageOn("2026-02-01", day("2026-10-21"))).toEqual({
      months: 8,
      approximate: false,
    });
    expect(ageOn("2025-10-22", day("2026-10-21"))).toEqual({
      months: 11,
      approximate: false,
    });
    expect(ageOn("2026-10-21", day("2026-10-21"))).toEqual({
      months: 0,
      approximate: false,
    });
    expect(ageOn("2024-10-21", day("2026-10-21"))).toEqual({
      years: 2,
      approximate: false,
    });
  });
  it("marks a partial birth date approximate and refuses what it cannot read", () => {
    expect(ageOn("1980", day("2026-10-21"))).toEqual({
      years: 46,
      approximate: true,
    });
    expect(ageOn("1980-03", day("2026-10-21"))).toEqual({
      years: 46,
      approximate: true,
    });
    for (const bad of [
      undefined,
      "",
      "yesterday",
      "1980-13-01",
      "1980-02-30",
      "2999-01-01",
      "2026-12-25",
    ]) {
      expect(ageOn(bad, day("2026-10-21")), String(bad)).toBeNull();
    }
  });
  it("reads a year and month at month precision: no month 13, no month still to come (CQ-64)", () => {
    for (const bad of ["1980-13", "1980-00", "2026-13", "2026-11", "2026-12"]) {
      expect(ageOn(bad, day("2026-10-21")), bad).toBeNull();
    }
    // The month before, the month itself: the year only, marked approximate.
    for (const ok of ["2026-09", "2026-10", "2026-01"]) {
      expect(ageOn(ok, day("2026-10-21")), ok).toEqual({
        years: 0,
        approximate: true,
      });
    }
    expect(ageOn("2025-12", day("2026-10-21"))).toEqual({
      years: 1,
      approximate: true,
    });
    // The month is the site's month: 23:30 on 31 October in New York is already November in UTC.
    const late = new Date("2026-11-01T03:30:00Z");
    expect(ageOn("2026-11", late, "America/New_York")).toBeNull();
    expect(ageOn("2026-11", late, "UTC")).toEqual({
      years: 0,
      approximate: true,
    });
  });
});

import { bannerAllergies, type AllergyData } from "../../src/lib/allergies";

describe("banner allergy line", () => {
  const ok = (summary: AllergyData["summary"]) => ({
    status: 200,
    data: { allergies: [], statement: null, summary },
  });
  it("lists active allergies, naming the risk, and flags a high-risk one", () => {
    const l = bannerAllergies(
      ok({
        state: "active",
        items: [
          { substance: "Penicillin", criticality: "high" },
          { substance: "Latex", criticality: "low" },
          { substance: "Pollen", criticality: null },
          { substance: "Iodine", criticality: "unable-to-assess" },
        ],
      }),
    );
    expect(l.text).toBe(
      "Penicillin (high risk), Latex (low risk), Pollen, Iodine (risk not assessed)",
    );
    expect(l.high).toBe(true);
    expect(
      bannerAllergies(
        ok({
          state: "active",
          items: [{ substance: "Latex", criticality: "low" }],
        }),
      ).high,
    ).toBe(false);
  });
  it("says none known only when a clinician stated it, and with the time", () => {
    expect(
      bannerAllergies(
        ok({
          state: "no-known",
          asserted_at: "2026-10-21T09:00:12.000000Z",
          asserted_by: "x",
        }),
      ).text,
    ).toBe("No known allergies (stated 2026-10-21 09:00 UTC).");
  });
  it("never reads as none when the system does not know", () => {
    const unknown = [
      bannerAllergies(ok({ state: "not-recorded" })).text,
      bannerAllergies(ok({ state: "none-active", inactive: 2 })).text,
      bannerAllergies({ status: 403, data: null }).text,
      bannerAllergies({ status: 500, data: null }).text,
      bannerAllergies({ status: 0, data: null }).text,
    ];
    for (const t of unknown)
      expect(t.toLowerCase(), t).not.toMatch(/^no known allergies/);
    expect(unknown[0]).toContain("does not mean there are none");
    expect(unknown[2]).toContain("does not mean there are none");
    expect(unknown[3]).toContain("does not mean there are none");
    expect(unknown[1]).toContain("Not confirmed as none known");
    expect(bannerAllergies(null).text).toBe("Checking…");
  });
});

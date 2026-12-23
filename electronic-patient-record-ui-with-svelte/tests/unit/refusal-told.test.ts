import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  emptyConsentForm,
  formToConsent,
  refusesDisclosure,
} from "../../src/lib/access";
import PatientRefusals from "../../src/lib/PatientRefusals.svelte";
import { STRINGS } from "../../src/lib/strings";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const deny = {
  effect: "deny",
  actors: ["receptionist"],
  purposes: [],
  resources: [],
  labels: [],
};
const stored = (consent: object) => ({
  id: "c1",
  patient_id: "p1",
  version: 1,
  author: "a",
  from_merged_record: false,
  consent: {
    kind: "general",
    status: "active",
    provisions: [deny],
    ...consent,
  },
});
const answer = (status: number, body: unknown) =>
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(body), { status })),
  );

describe("telling the patient what a refusal does not stop (DR-13)", () => {
  it("is asked of a refusal only, and nothing is chosen beforehand", () => {
    const form = emptyConsentForm();
    expect(form.told).toBe("");
    expect(formToConsent(form)).not.toHaveProperty("writing_explained");
    form.told = "no";
    expect(formToConsent(form).writing_explained).toBe("no");
    form.effect = "permit";
    expect(formToConsent(form)).not.toHaveProperty("writing_explained");
    form.effect = "deny";
    form.nationalOptOut = true;
    expect(formToConsent(form)).not.toHaveProperty("writing_explained");
  });

  it("the patient reads it beside their own refusals in force", async () => {
    answer(200, { consents: [stored({})] });
    render(PatientRefusals, { patientId: "p1" });
    await screen.findByText(STRINGS.ownRefusal);
    screen.getByRole("heading", { name: STRINGS.ownRefusalTitle });
    expect(document.querySelectorAll("li")).toHaveLength(1);
  });

  it.each([
    ["withdrawn", 200, [stored({ status: "inactive" })]],
    [
      "a permission",
      200,
      [stored({ provisions: [{ ...deny, effect: "permit" }] })],
    ],
    ["none", 200, []],
    ["not theirs to read", 403, []],
  ])("says nothing when %s", async (_, status, consents) => {
    answer(status, { consents });
    render(PatientRefusals, { patientId: "p1" });
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(document.querySelector("section")).toBeNull();
  });

  it("says that it could not look, and never that there is no refusal", async () => {
    answer(500, {});
    render(PatientRefusals, { patientId: "p1" });
    await screen.findByText(STRINGS.error);
    expect(screen.queryByText(STRINGS.ownRefusal)).toBeNull();
  });

  it("an opt-out of secondary use is not a refusal to be seen", () => {
    expect(
      refusesDisclosure({
        kind: "national-data-opt-out",
        status: "active",
        provisions: [],
      }),
    ).toBe(false);
  });
});

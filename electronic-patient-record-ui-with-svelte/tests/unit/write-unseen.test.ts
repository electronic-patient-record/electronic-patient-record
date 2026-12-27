import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/svelte";
import type { Component } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AdjustmentsSection from "../../src/lib/AdjustmentsSection.svelte";
import AllergySection from "../../src/lib/AllergySection.svelte";
import AskingNowSection from "../../src/lib/AskingNowSection.svelte";
import DecisionAbilitySection from "../../src/lib/DecisionAbilitySection.svelte";
import DisclosuresSection from "../../src/lib/DisclosuresSection.svelte";
import ImplantsSection from "../../src/lib/ImplantsSection.svelte";
import ProblemListSection from "../../src/lib/ProblemListSection.svelte";
import ReferralsSection from "../../src/lib/ReferralsSection.svelte";
import RefusalSection from "../../src/lib/RefusalSection.svelte";
import RelativeHistorySection from "../../src/lib/RelativeHistorySection.svelte";
import SpeakersSection from "../../src/lib/SpeakersSection.svelte";
import VitalsSection from "../../src/lib/VitalsSection.svelte";
import WatchListSection from "../../src/lib/WatchListSection.svelte";
import { loadAdjustments } from "../../src/lib/adjustments";
import { loadAllergies } from "../../src/lib/allergies";
import { loadRefusals } from "../../src/lib/treatment-refusals";
import { STRINGS } from "../../src/lib/strings";

// OQ-DR14, H-107: a patient's refusal of disclosure closes looking and not writing. Only the network is replaced.
let refusal: Record<string, unknown>;
let written: { status: number; body: unknown };
let sent: { method: string; url: string; body: unknown; key: string | null }[];
beforeEach(() => {
  refusal = { may_write: true };
  written = { status: 201, body: { id: "e1" } };
  sent = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      if (method === "GET")
        return new Response(JSON.stringify(refusal), { status: 403 });
      sent.push({
        method,
        url,
        body: JSON.parse(String(init?.body)),
        key: new Headers(init?.headers).get("idempotency-key"),
      });
      return new Response(JSON.stringify(written.body), {
        status: written.status,
      });
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const onchange = async () => {};
/** Each section that records something, drawn as the patient page draws it, and what opens its form if anything does. */
const SECTIONS: [string, () => Promise<unknown>, string?][] = [
  ["vitals", async () => render(VitalsSection, { patientId: "p1" })],
  ["referrals", async () => render(ReferralsSection, { patientId: "p1" })],
  ["watch list", async () => render(WatchListSection, { patientId: "p1" })],
  ["problems", async () => render(ProblemListSection, { patientId: "p1" })],
  [
    "relatives",
    async () => render(RelativeHistorySection, { patientId: "p1" }),
    STRINGS.rhOpen,
  ],
  ["implants", async () => render(ImplantsSection, { patientId: "p1" })],
  ["speakers", async () => render(SpeakersSection, { patientId: "p1" })],
  ["asking now", async () => render(AskingNowSection, { patientId: "p1" })],
  [
    "decision ability",
    async () => render(DecisionAbilitySection, { patientId: "p1" }),
  ],
  [
    "adjustments",
    async () => {
      const load = await loadAdjustments("p1");
      render(AdjustmentsSection as Component<Record<string, unknown>>, {
        patientId: "p1",
        load,
        onchange,
      });
    },
    STRINGS.adjustmentAdd,
  ],
];

describe("a section that the patient's refusal closes", () => {
  it.each(SECTIONS)(
    "%s still records, and never says none",
    async (_, draw, opener) => {
      await draw();
      if (opener)
        await fireEvent.click(
          await screen.findByRole("button", { name: opener }),
        );
      await screen.findByText(STRINGS.writeUnseen);
      await waitFor(() =>
        expect(document.querySelectorAll("form")).toHaveLength(1),
      );
      expect(document.body.textContent).not.toContain(STRINGS.forbidden);
    },
  );

  it.each(SECTIONS)(
    "%s offers nothing on any other refusal",
    async (_, draw, opener) => {
      refusal = {};
      await draw();
      const button = opener && screen.queryByRole("button", { name: opener });
      if (button) await fireEvent.click(button);
      await waitFor(() => expect(fetch).toHaveBeenCalled());
      await new Promise((r) => setTimeout(r, 0));
      expect(document.querySelectorAll("form")).toHaveLength(0);
      expect(document.body.textContent).not.toContain(STRINGS.writeUnseen);
    },
  );

  it("allergies and refusals of treatment say on their load that they can still be recorded", async () => {
    const allergies = await loadAllergies("p1");
    expect(allergies).toEqual({ status: 403, data: null, may_write: true });
    expect((await loadRefusals("p1")).may_write).toBe(true);
    refusal = {};
    expect(await loadAllergies("p1")).toEqual({ status: 403, data: null });
    expect((await loadRefusals("p1")).may_write).toBeUndefined();
  });

  it("an allergy is recorded unseen, and nobody can say that there are none", async () => {
    render(AllergySection, { patientId: "p1", data: null, onchange });
    screen.getByText(STRINGS.writeUnseen);
    expect(screen.queryByText(STRINGS.allergyNone)).toBeNull();
    expect(
      screen.queryByRole("button", { name: STRINGS.allergyNoneKnown }),
    ).toBeNull();
    await fireEvent.input(screen.getByLabelText(STRINGS.allergySubstance), {
      target: { value: "penicillin" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.allergyAdd }),
    );
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({
      method: "POST",
      url: "/api/proxy/api/patients/p1/allergies",
      body: { allergy: { substance: "penicillin" } },
    });
  });

  it.each(["allergy", "referral"])(
    "keeps a pending %s but starts a new entry after a confirmed retry",
    async (kind) => {
      const allergy = kind === "allergy";
      if (allergy)
        render(AllergySection, { patientId: "p1", data: null, onchange });
      else render(ReferralsSection, { patientId: "p1" });
      const label = allergy
        ? STRINGS.allergySubstance
        : STRINGS.referralRecipient;
      const field = () => screen.getByLabelText<HTMLInputElement>(label);
      const save = async () => {
        const button = screen.getByRole<HTMLButtonElement>("button", {
          name: allergy ? STRINGS.allergyAdd : STRINGS.referralSend,
        });
        await waitFor(() => expect(button.disabled).toBe(false));
        await fireEvent.click(button);
      };
      const fill = async (value: string) => {
        await fireEvent.input(await screen.findByLabelText(label), {
          target: { value },
        });
        if (!allergy) {
          await fireEvent.input(screen.getByLabelText(STRINGS.referralReason), {
            target: { value: "chest pain" },
          });
          await fireEvent.input(
            screen.getByLabelText(STRINGS.referralQuestion),
            { target: { value: "please assess" } },
          );
        }
      };
      const first = allergy ? "penicillin" : "Cardiology";
      await fill(first);
      written = { status: 409, body: { code: "idempotency_in_progress" } };
      await save();
      await screen.findByText(STRINGS.saveUnknown);
      expect(field().value).toBe(first);
      expect(sent[0]?.key).toBeTruthy();

      written = { status: 403, body: { already_written: true } };
      await save();
      await screen.findByText(
        allergy ? STRINGS.allergySaved : STRINGS.referralSent,
      );
      expect(document.body.textContent).not.toContain(STRINGS.forbidden);
      expect(sent[1]).toEqual(sent[0]);
      expect(field().value).toBe("");

      await fill(allergy ? "latex" : "Neurology");
      written = { status: 201, body: { id: "e2" } };
      await save();
      await waitFor(() => expect(field().value).toBe(""));
      expect(sent[2]?.key).toBeTruthy();
      expect(sent[2]?.key).not.toBe(sent[0]?.key);
    },
  );

  it("a saved disclosure is not reported as unsaved", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url, init) =>
        init.method === "POST"
          ? new Response(JSON.stringify({ already_written: true }), {
              status: 403,
            })
          : new Response(JSON.stringify({ disclosures: [] })),
      ),
    );
    render(DisclosuresSection, { patientId: "p1" });
    await screen.findByText(STRINGS.dcRecord);
    const elem = (name: string) => document.getElementById("dc-" + name)!;
    for (const name of ["what", "to", "why", "decided"])
      await fireEvent.input(elem(name), { target: { value: "example" } });
    await fireEvent.change(elem("basis"), { target: { value: "law" } });
    await fireEvent.click(elem("at-now"));
    await fireEvent.change(elem("told"), { target: { value: "no" } });
    await fireEvent.input(elem("not-told"), { target: { value: "example" } });
    await fireEvent.input(elem("review"), { target: { value: "2026-12-26" } });
    await fireEvent.submit(document.querySelector("form")!);
    await screen.findByText(STRINGS.rfSaved);
    expect(document.body.textContent).not.toContain(STRINGS.dcTreatingTeamOnly);
  });
  it("a refusal of treatment is recorded unseen", () => {
    render(RefusalSection, { patientId: "p1", data: null, onchange });
    screen.getByText(STRINGS.writeUnseen);
    expect(document.querySelectorAll("form")).toHaveLength(1);
  });
});

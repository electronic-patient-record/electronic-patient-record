import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import AllergySection from "../../src/lib/AllergySection.svelte";
import { STRINGS } from "../../src/lib/strings";

afterEach(() => vi.unstubAllGlobals());

describe("AllergySection", () => {
  // AD-61: the box "why" belongs to the form that adds an allergy.
  it.each([
    [false, STRINGS.allergyNoneKnown, true],
    [true, STRINGS.allergyWithdrawNone, false],
  ])(
    "does not send the reason typed for a new allergy with the statement (stated: %s)",
    async (stated, button, noneKnown) => {
      const sent: unknown[] = [];
      vi.stubGlobal(
        "fetch",
        vi.fn(async (_url: string, init: RequestInit) => {
          sent.push(JSON.parse(String(init.body)));
          return new Response("{}", { status: 200 });
        }),
      );
      const onchange = vi.fn();
      render(AllergySection, {
        patientId: "p1",
        data: {
          allergies: [],
          statement: stated
            ? {
                no_known_allergies: true,
                version: 2,
                recorded_at: "2026-12-30T10:00:00Z",
              }
            : null,
        } as never,
        onchange,
      });
      await fireEvent.input(screen.getByLabelText(STRINGS.allergyWhy), {
        target: { value: "Seen on the referral letter" },
      });
      await fireEvent.click(screen.getByRole("button", { name: button }));
      await vi.waitFor(() => expect(onchange).toHaveBeenCalled());
      expect(sent).toEqual([
        { none_known: noneKnown, expected_version: stated ? 2 : 0 },
      ]);
    },
  );
});

import { fireEvent, render, screen } from "@testing-library/svelte";
import type { Component } from "svelte";
import { afterEach, expect, it, vi } from "vitest";
import { STRINGS } from "../../src/lib/strings";
import ImplantsSection from "../../src/lib/ImplantsSection.svelte";
import AskingNowSection from "../../src/lib/AskingNowSection.svelte";
import DecisionAbilitySection from "../../src/lib/DecisionAbilitySection.svelte";
import SpeakersSection from "../../src/lib/SpeakersSection.svelte";
import ReferralsSection from "../../src/lib/ReferralsSection.svelte";
import ProblemListSection from "../../src/lib/ProblemListSection.svelte";
import RelativeHistorySection from "../../src/lib/RelativeHistorySection.svelte";
import DisclosuresSection from "../../src/lib/DisclosuresSection.svelte";
import ResultsSection from "../../src/lib/ResultsSection.svelte";

// RV-3. A new access decision can take arbitrarily long. Only the network is replaced.
afterEach(() => vi.unstubAllGlobals());

const reply = (data: unknown, status = 200) =>
  new Response(JSON.stringify(data), { status });

function chart(component: Component<Record<string, unknown>>, first: Response) {
  let answer!: (response: Response) => void;
  const pending = new Promise<Response>((resolve) => (answer = resolve));
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(first)
    .mockReturnValueOnce(pending)
    .mockResolvedValueOnce(reply({}, 403));
  vi.stubGlobal("fetch", fetch);
  const { rerender } = render(component, {
    patientId: "p1",
    refresh: "initial",
  });
  return {
    fetch,
    refresh: (refresh: string) => rerender({ refresh }),
    finish: async (response = reply({ may_write: true }, 403)) => {
      answer(response);
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
  };
}

it.each([
  ["implant", ImplantsSection],
  ["asking now", AskingNowSection],
  ["decision ability", DecisionAbilitySection],
  ["speaker", SpeakersSection],
  ["referral", ReferralsSection],
  ["problem", ProblemListSection],
  ["relative history", RelativeHistorySection],
] as const)(
  "withdraws the previous %s write form while the new read is pending",
  async (_, component) => {
    const { fetch, refresh, finish } = chart(
      component as Component<Record<string, unknown>>,
      reply({ may_write: true }, 403),
    );
    if (component === RelativeHistorySection)
      await fireEvent.click(
        screen.getByRole("button", { name: STRINGS.rhOpen }),
      );
    await screen.findByText(STRINGS.writeUnseen);
    expect(document.querySelector("form")).not.toBeNull();
    await refresh("opened");
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(document.querySelector("form")).toBeNull();
    expect(screen.queryByText(STRINGS.writeUnseen)).toBeNull();
    await refresh("ended");
    expect(fetch).toHaveBeenCalledTimes(3);
    await finish();
    expect(document.querySelector("form")).toBeNull();
    expect(screen.queryByText(STRINGS.writeUnseen)).toBeNull();
  },
);

it.each([
  ["results", ResultsSection, { results: [] }, STRINGS.resNone],
  ["disclosures", DisclosuresSection, { disclosures: [] }, STRINGS.dcNone],
  [
    "problems",
    ProblemListSection,
    {
      entries: [
        {
          id: "one",
          patient_id: "p1",
          version: 1,
          record: {
            title: "example finding",
            certainty: "confirmed",
            status: "active",
          },
        },
      ],
      completeness: "whole",
      summary: { state: "active" },
    },
    /example finding/,
  ],
] as const)(
  "clears the prior %s list before the new answer arrives",
  async (_, component, data, visible) => {
    const { fetch, refresh, finish } = chart(
      component as Component<Record<string, unknown>>,
      reply(data),
    );
    await screen.findAllByText(visible);
    await refresh("ended");
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(screen.queryAllByText(visible)).toHaveLength(0);
    await finish();
    expect(screen.queryAllByText(visible)).toHaveLength(0);
  },
);

it("keeps a closed relative history private without requesting it on refresh", async () => {
  const { fetch, refresh } = chart(
    RelativeHistorySection as Component<Record<string, unknown>>,
    reply({}, 403),
  );
  await refresh("ended");
  expect(fetch).not.toHaveBeenCalled();
});

it("asks for a new sign-off choice when the same result returns with a different version", async () => {
  const result = (version: number) =>
    reply({
      results: [
        {
          current: {
            id: "r1",
            patient_id: "p1",
            version,
            result: {
              test: "Example",
              value: `reading ${version}`,
              issued: "2026-12-20T12:00:00Z",
              status: "final",
            },
          },
          sign_off: "unsigned",
        },
      ],
    });
  const { fetch, refresh, finish } = chart(
    ResultsSection as Component<Record<string, unknown>>,
    result(1),
  );
  const sign = { name: STRINGS.resSign };
  const confirm = { name: STRINGS.resConfirm };
  await fireEvent.click(await screen.findByRole("button", sign));
  expect(screen.getByRole("button", confirm)).toBeTruthy();
  await refresh("ended");
  await finish(result(2));
  await screen.findByText(/reading 2/);
  expect(screen.queryByRole("button", confirm)).toBeNull();
  await fireEvent.click(screen.getByRole("button", sign));
  expect(screen.getByRole("button", confirm)).toBeTruthy();
  expect(fetch).toHaveBeenCalledTimes(2);
});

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

function result(version: number, signed?: number, id = "r1") {
  return reply({
    results: [
      {
        current: {
          id,
          patient_id: "p1",
          version,
          result: {
            test: "Example",
            value: `reading ${version}`,
            issued: "2026-12-20T12:00:00Z",
            status: "final",
          },
        },
        sign_off: signed ? "signed" : "unsigned",
        last_sign_off: signed
          ? {
              version: signed,
              signed_by: "tester",
              signed_at: "2026-12-21T12:00:00Z",
            }
          : null,
      },
    ],
  });
}

it("asks for a new sign-off choice when the same result returns with a different version", async () => {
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

async function submit() {
  let resolve!: (response: Response) => void;
  const pending = new Promise<Response>((done) => (resolve = done));
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(result(1))
    .mockReturnValueOnce(pending);
  vi.stubGlobal("fetch", fetch);
  const view = render(ResultsSection, { patientId: "p1", refresh: "initial" });
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.resSign }),
  );
  await fireEvent.click(
    screen.getByRole("button", { name: STRINGS.resConfirm }),
  );
  expect(fetch).toHaveBeenCalledTimes(2);
  return {
    ...view,
    fetch,
    finish: async (status = 201) => {
      resolve(reply({}, status));
      await new Promise((done) => setTimeout(done, 0));
    },
  };
}

it("waits for the signed version before announcing success and clears it on access changes", async () => {
  const { fetch, finish, rerender } = await submit();
  let read!: (response: Response) => void;
  fetch.mockReturnValueOnce(new Promise<Response>((done) => (read = done)));
  await finish();
  expect(fetch).toHaveBeenCalledTimes(3);
  expect(
    screen
      .getByRole("button", { name: STRINGS.resSign })
      .hasAttribute("disabled"),
  ).toBe(true);
  expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
  read(result(1, 1));
  await screen.findByText(STRINGS.resSaved);
  fetch.mockResolvedValueOnce(result(2));
  await rerender({ refresh: "ended" });
  await screen.findByText(/reading 2/);
  expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
});

it.each([
  ["a different signed result", () => result(1, 1, "other")],
  ["a newer signed version", () => result(2, 2)],
  ["a mismatched signature", () => result(1, 2)],
  ["an unsigned version", () => result(1)],
  ["a failed read", () => reply({}, 500)],
] as const)("withholds the sign-off message after %s", async (_, after) => {
  const { fetch, finish } = await submit();
  fetch.mockResolvedValueOnce(after());
  await finish();
  expect(fetch).toHaveBeenCalledTimes(3);
  expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
});

it.each([
  ["answers 500", () => Promise.resolve(reply({}, 500))],
  ["gets no answer", () => Promise.reject(new TypeError("offline"))],
  ["cannot be read", () => Promise.resolve(reply({ nothing: true }))],
] as const)(
  "says the result was signed off when the list that follows %s (RV-63)",
  async (_, after) => {
    const { fetch, finish } = await submit();
    fetch.mockImplementationOnce(after);
    await finish();
    await screen.findByText(STRINGS.resSignedNotRead);
    expect(screen.getByText(STRINGS.resLoadFailed)).toBeTruthy();
    expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
  },
);

it("says nothing of the signature when access has ended by the time of the list (RV-63)", async () => {
  const { fetch, finish } = await submit();
  fetch.mockResolvedValueOnce(reply({}, 403));
  await finish();
  expect(fetch).toHaveBeenCalledTimes(3);
  expect(screen.queryByText(STRINGS.resSignedNotRead)).toBeNull();
});

it("ignores a confirming list superseded by a new access decision", async () => {
  const { fetch, finish, rerender } = await submit();
  let read!: (response: Response) => void;
  fetch
    .mockReturnValueOnce(new Promise<Response>((done) => (read = done)))
    .mockResolvedValueOnce(result(2));
  await finish();
  await rerender({ refresh: "ended" });
  await screen.findByText(/reading 2/);
  read(result(1, 1));
  await new Promise((done) => setTimeout(done, 0));
  expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
  expect(screen.getByText(/reading 2/)).toBeTruthy();
});

it.each([201, 409])(
  "rechecks the same patient after a late %i without repeating the old message",
  async (status) => {
    const { fetch, finish, rerender } = await submit();
    fetch.mockResolvedValueOnce(result(1)).mockResolvedValueOnce(result(1, 1));
    await rerender({ refresh: "ended" });
    await screen.findByText(/reading 1/);
    await finish(status);
    await screen.findByText(/tester/);
    expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
    expect(screen.queryByText(STRINGS.rfChanged)).toBeNull();
  },
);

it("discards an earlier visit's response on returning to that patient", async () => {
  const { fetch, finish, rerender } = await submit();
  fetch
    .mockResolvedValueOnce(reply({ results: [] }))
    .mockResolvedValueOnce(result(2))
    .mockResolvedValueOnce(result(3));
  await rerender({ patientId: "p2" });
  await screen.findByText(STRINGS.resNone);
  await rerender({ patientId: "p1" });
  await screen.findByText(/reading 2/);
  await finish();
  expect(fetch).toHaveBeenCalledTimes(4);
  expect(screen.queryByText(STRINGS.resSaved)).toBeNull();
});

it("does not start an audited read after the results section unmounts", async () => {
  const { fetch, finish, unmount } = await submit();
  unmount();
  await finish();
  expect(fetch).toHaveBeenCalledTimes(2);
});

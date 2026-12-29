import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";
import { STRINGS } from "../../src/lib/strings";
import VitalsSection from "../../src/lib/VitalsSection.svelte";

// RC-6, H-034. Hold only the network response so the real version list and write handlers run.
const reading = (patient: string, id = "o1") => ({
  id,
  patient_id: patient,
  version: 1,
  author: `author-${patient}-${id}`,
  recorded_at: "2026-12-24T09:00:00Z",
  code: "8867-4",
  value: 72,
  unit: "/min",
  effective_at: "2026-12-24T09:00:00Z",
  status: "final",
  site_zone: "UTC",
  flag: null,
});
const answer = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status });
const button = (name: string) => screen.getByRole("button", { name });
const input = (label: string | RegExp, value: string) =>
  fireEvent.input(
    within(
      screen.getByRole("region", { name: STRINGS.vitalsTitle }),
    ).getByLabelText(label),
    { target: { value } },
  );

function delayed() {
  let release!: (response: Response) => void;
  const response = new Promise<Response>((resolve) => (release = resolve));
  return { response, release };
}

afterEach(() => vi.unstubAllGlobals());

it("a closed history cannot replace a refusal on reopening the same observation", async () => {
  const first = delayed();
  const old = { ...reading("p1"), reason: "previous history" };
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(answer({ observations: [reading("p1")] }))
    .mockReturnValueOnce(first.response)
    .mockResolvedValueOnce(answer({}, 403));
  vi.stubGlobal("fetch", fetch);
  render(VitalsSection, { patientId: "p1" });
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.vitalHistory }),
  );
  expect(screen.getByText(STRINGS.vitalHistoryLoading)).toBeTruthy();
  await fireEvent.click(button(STRINGS.vitalHistoryHide));
  await fireEvent.click(button(STRINGS.vitalHistory));
  await screen.findByText(STRINGS.vitalHistoryNotShown);
  first.release(answer({ versions: [old] }));
  // Flush the fetch, body read and Svelte update before checking the late response.
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(fetch).toHaveBeenCalledTimes(3);
  expect(screen.queryByRole("list", { name: STRINGS.vitalHistory })).toBeNull();
  expect(screen.getByText(STRINGS.vitalHistoryNotShown)).toBeTruthy();
});

it("keeps two histories independent even when the second arrives first", async () => {
  const first = delayed();
  const a = reading("p1");
  const b = reading("p1", "o2");
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValueOnce(answer({ observations: [a, b] }))
      .mockReturnValueOnce(first.response)
      .mockResolvedValueOnce(
        answer({ versions: [{ ...b, reason: "second reason" }] }),
      ),
  );
  render(VitalsSection, { patientId: "p1" });
  const buttons = await screen.findAllByRole("button", {
    name: STRINGS.vitalHistory,
  });
  await fireEvent.click(buttons[0]!);
  await fireEvent.click(buttons[1]!);
  await screen.findByText(/second reason/);
  first.release(answer({ versions: [{ ...a, reason: "first reason" }] }));
  await screen.findByText(/first reason/);
  expect(
    screen.getAllByRole("list", { name: STRINGS.vitalHistory }),
  ).toHaveLength(2);
});

function openWithPendingWrite() {
  const write = delayed();
  const reads: string[] = [];
  const writes: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      if (init.method === "PUT") {
        writes.push(url);
        return write.response;
      }
      const patient = url.includes("/p2/") ? "p2" : "p1";
      reads.push(patient);
      return answer({ observations: [reading(patient)] });
    }),
  );
  const { rerender } = render(VitalsSection, {
    patientId: "p1",
    entryZone: "UTC",
  });
  const change = async (patientId: string) => {
    await rerender({ patientId, entryZone: "UTC" });
    await screen.findByText(`author-${patientId}-o1`);
  };
  const finish = async () => {
    expect(writes).toEqual(["/api/proxy/api/patients/p1/observations/o1"]);
    write.release(answer({}));
    await waitFor(() =>
      expect(button(STRINGS.vitalSubmit).hasAttribute("disabled")).toBe(false),
    );
  };
  return { reads, change, finish };
}

it("does not announce or reload a different chart after a late entered-in-error response", async () => {
  const { change, finish, reads } = openWithPendingWrite();
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.vitalMarkError }),
  );
  await input(STRINGS.vitalMarkErrorWhy, "duplicate");
  await fireEvent.click(button(STRINGS.vitalMarkErrorConfirm));
  await change("p2");
  await finish();
  expect(screen.queryByText(STRINGS.vitalMarkedError)).toBeNull();
  expect(reads).toEqual(["p1", "p2"]);
});

it("a late correction cannot clear a new draft after returning to the original patient", async () => {
  const { change, finish, reads } = openWithPendingWrite();
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.vitalCorrect }),
  );
  await input(/^Value \(/, "74");
  await input(STRINGS.vitalWhy, "transcription");
  await fireEvent.click(button(STRINGS.vitalCorrectSubmit));
  await change("p2");
  await change("p1");
  await input(/^Value \(/, "81");
  await finish();
  expect((screen.getByLabelText(/^Value \(/) as HTMLInputElement).value).toBe(
    "81",
  );
  expect(screen.queryByText(STRINGS.vitalsSaved)).toBeNull();
  expect(reads).toEqual(["p1", "p2", "p1"]);
});

it("keeps the new version history when an earlier request finishes after a refresh", async () => {
  const first = delayed();
  const old = reading("p1");
  const current = { ...old, version: 2, author: "updated author" };
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValueOnce(answer({ observations: [old] }))
      .mockReturnValueOnce(first.response)
      .mockResolvedValueOnce(answer({ observations: [current] }))
      .mockResolvedValueOnce(
        answer({ versions: [old, { ...current, reason: "updated reason" }] }),
      ),
  );
  const { rerender } = render(VitalsSection, { patientId: "p1", refresh: 0 });
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.vitalHistory }),
  );
  await rerender({ patientId: "p1", refresh: 1 });
  await screen.findByText("updated author");
  await fireEvent.click(button(STRINGS.vitalHistory));
  await screen.findByText(/updated reason/);
  first.release(answer({ versions: [old] }));
  await new Promise((resolve) => setTimeout(resolve, 0));
  const history = screen.getByRole("list", { name: STRINGS.vitalHistory });
  expect(within(history).getAllByRole("listitem")).toHaveLength(2);
  expect(history.textContent).toContain("updated reason");
});

it("still confirms an entered-in-error change and reloads the chart that submitted it", async () => {
  const { finish, reads } = openWithPendingWrite();
  await fireEvent.click(
    await screen.findByRole("button", { name: STRINGS.vitalMarkError }),
  );
  await fireEvent.click(button(STRINGS.vitalMarkErrorConfirm));
  await screen.findByText(STRINGS.vitalMarkErrorReasonNeeded);
  await input(STRINGS.vitalMarkErrorWhy, "duplicate");
  await fireEvent.click(button(STRINGS.vitalMarkErrorConfirm));
  await finish();
  await screen.findByText(STRINGS.vitalMarkedError);
  expect(reads).toEqual(["p1", "p1"]);
});

it("waits for the current patient and access decision before offering the form on a refused read", async () => {
  const access = delayed();
  const other = delayed();
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValueOnce(answer({ may_write: true }, 403))
      .mockReturnValueOnce(access.response)
      .mockReturnValueOnce(other.response),
  );
  const { rerender } = render(VitalsSection, { patientId: "p1", refresh: 0 });
  const form = { name: STRINGS.vitalSubmit };
  await screen.findByRole("button", form);
  await input(/^Value \(/, "75");
  await rerender({ patientId: "p1", refresh: 1 });
  expect(screen.queryByRole("button", form)).toBeNull();
  access.release(answer({ may_write: true }, 403));
  await screen.findByRole("button", form);
  expect((screen.getByLabelText(/^Value \(/) as HTMLInputElement).value).toBe(
    "75",
  );
  await rerender({ patientId: "p2", refresh: 1 });
  expect(screen.queryByRole("button", form)).toBeNull();
  other.release(answer({}, 403));
  await screen.findByText(STRINGS.vitalsNotShown);
  expect(screen.queryByRole("button", form)).toBeNull();
});

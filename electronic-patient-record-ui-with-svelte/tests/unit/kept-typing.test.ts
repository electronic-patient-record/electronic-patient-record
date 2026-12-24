import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ProblemListSection from "../../src/lib/ProblemListSection.svelte";
import RelativeHistorySection from "../../src/lib/RelativeHistorySection.svelte";
import { STRINGS } from "../../src/lib/strings";

// RV-6: an answer that says "not now" must not take away what was typed. Only the network is replaced.
let record: Record<string, unknown>;
let version: number;
let answer: { status: number; body: unknown };
let sent: { key: string | undefined; body: Record<string, unknown> }[];
beforeEach(() => {
  version = 1;
  sent = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (_url: string, init: RequestInit) => {
      if ((init.method ?? "GET") === "GET")
        return new Response(
          JSON.stringify({
            entries: [{ id: "e1", patient_id: "p1", version, record }],
            completeness: "unstated",
            summary: { state: "recorded" },
          }),
          { status: 200 },
        );
      sent.push({
        key: (init.headers as Record<string, string>)["idempotency-key"],
        body: JSON.parse(String(init.body)) as Record<string, unknown>,
      });
      return new Response(JSON.stringify(answer.body), {
        status: answer.status,
      });
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const box = (label: string) => screen.getByLabelText(label) as HTMLInputElement;
const type = (label: string, value: string) =>
  fireEvent.input(box(label), { target: { value } });

/** One write at a time: the button waits for the last. */
const ready = (name: string) =>
  waitFor(() =>
    expect(
      (screen.getByRole("button", { name }) as HTMLButtonElement).disabled,
    ).toBe(false),
  );

const PROBLEM = {
  title: "Asthma",
  certainty: "confirmed",
  status: "active",
};
const RELATIVE = {
  genetic: "full-sibling",
  member: 1,
  environment: "childhood",
  condition: "Huntington disease",
  presence: "absent",
  source: "patient",
  status: "recorded",
};

describe("a change that somebody else forestalled", () => {
  it.each([
    ["a problem", ProblemListSection, PROBLEM, STRINGS.plTitleField, null],
    [
      "a relative",
      RelativeHistorySection,
      RELATIVE,
      STRINGS.rhCondition,
      STRINGS.rhOpen,
    ],
  ])(
    "keeps the typing of %s, and never sends it over the newer version",
    async (_name, Section, was, field, opens) => {
      record = was;
      render(Section, { patientId: "p1" });
      if (opens) await press(opens);
      await waitFor(() =>
        screen.getByRole("button", { name: STRINGS.plChange }),
      );
      await press(STRINGS.plChange);
      await type(field, "What I typed");
      await type(STRINGS.plWhy, "Seen in clinic");
      answer = { status: 409, body: { detail: "changed" } };
      version = 2;
      await press(STRINGS.rfSaveChange);
      await screen.findByText(STRINGS.rfChanged);
      expect(box(field).value).toBe("What I typed");
      expect(box(STRINGS.plWhy).value).toBe("Seen in clinic");
      await ready(STRINGS.rfSaveChange);
      await press(STRINGS.rfSaveChange);
      await waitFor(() => expect(sent).toHaveLength(2));
      expect(sent.map((s) => s.body.expected_version)).toEqual([1, 1]);
    },
  );
});

describe("a new entry whose first sending still runs", () => {
  it("keeps the form and its key, and blames nobody else", async () => {
    record = PROBLEM;
    render(ProblemListSection, { patientId: "p1" });
    await screen.findByRole("heading", { name: STRINGS.plRecord });
    await type(STRINGS.plTitleField, "Migraine");
    await fireEvent.change(screen.getByLabelText(STRINGS.plCertainty), {
      target: { value: "confirmed" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.plStatus), {
      target: { value: "active" },
    });
    answer = { status: 409, body: { code: "idempotency_in_progress" } };
    const send = () =>
      fireEvent.submit(box(STRINGS.plTitleField).closest("form")!);
    await send();
    await screen.findByText(STRINGS.saveUnknown);
    expect(screen.queryByText(STRINGS.rfChanged)).toBeNull();
    expect(box(STRINGS.plTitleField).value).toBe("Migraine");
    await ready(STRINGS.plRecord);
    await send();
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[0]!.key).toBeTruthy();
    expect(sent[1]!.key).toBe(sent[0]!.key);
  });
});

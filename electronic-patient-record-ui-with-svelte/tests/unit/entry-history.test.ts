import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import EntryHistory from "../../src/lib/EntryHistory.svelte";
import {
  PROBLEM_RECORD,
  problemText,
  type ProblemRecord,
} from "../../src/lib/problem-list";
import {
  RELATIVE_RECORD,
  relativeLine,
  type RelativeRecord,
} from "../../src/lib/relative-history";
import { STRINGS } from "../../src/lib/strings";

// EH-15. Only the network is replaced.
let answer: { status: number; body: unknown };
let asked: string[];
let release: () => void;
let held: Promise<void>;
beforeEach(() => {
  asked = [];
  held = Promise.resolve();
  release = () => {};
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      asked.push(url);
      const { status, body } = answer;
      const mine = held;
      await mine;
      return new Response(JSON.stringify(body), { status });
    }),
  );
});
afterEach(() => vi.unstubAllGlobals());

const version = (n: number, record: unknown, over = {}) => ({
  version: n,
  author: `dr-${n}`,
  recorded_at: `2026-12-0${n}T09:00:00.000000Z`,
  reason: n === 1 ? null : `reason ${n}`,
  record,
  ...over,
});
const problem = (certainty: string) => ({
  title: "asthma",
  certainty,
  status: "active",
});
const show = () =>
  render(EntryHistory<ProblemRecord>, {
    patientId: "p1",
    kind: "problems",
    id: "e1",
    shape: PROBLEM_RECORD,
    line: problemText,
  });
const button = () => screen.getByRole("button");
const lines = () =>
  screen
    .queryAllByRole("listitem")
    .map((li) => li.textContent.replace(/\s+/g, " ").trim());

describe("the versions of an entry (EH-15)", () => {
  it("reads nothing until it is asked for, then says each version in the list's words, with who, when and why", async () => {
    answer = {
      status: 200,
      body: {
        versions: [
          version(1, problem("provisional")),
          version(2, problem("confirmed")),
        ],
      },
    };
    show();
    expect(asked).toEqual([]);
    expect(button().getAttribute("aria-expanded")).toBe("false");
    await fireEvent.click(button());
    await waitFor(() => expect(lines()).toHaveLength(2));
    expect(asked).toEqual(["/api/proxy/api/patients/p1/problems/e1/versions"]);
    expect(lines()[0]).toContain("Provisional (a working diagnosis): asthma");
    expect(lines()[0]).toContain("dr-1");
    expect(lines()[0]).toContain(STRINGS.vitalHistoryNoReason);
    expect(lines()[1]).toContain("Confirmed: asthma");
    expect(lines()[1]).toContain("2026-12-02");
    expect(lines()[1]).toContain("reason 2");
    // Closed: gone, and read again when it is opened again.
    await fireEvent.click(button());
    expect(lines()).toEqual([]);
    await fireEvent.click(button());
    await waitFor(() => expect(lines()).toHaveLength(2));
    expect(asked).toHaveLength(2);
  });

  it("says why there is nothing to show, and never shows part of an answer it cannot read", async () => {
    for (const [status, body, words] of [
      [403, {}, STRINGS.vitalHistoryNotShown],
      [404, {}, STRINGS.vitalHistoryCouldNot],
      [500, {}, STRINGS.vitalHistoryCouldNot],
      [
        200,
        {
          versions: [
            version(1, problem("confirmed")),
            version(2, problem("likely")),
          ],
        },
        STRINGS.vitalHistoryCouldNot,
      ],
    ] as const) {
      answer = { status, body };
      const { unmount } = show();
      await fireEvent.click(button());
      await waitFor(() =>
        expect(screen.getByRole("status").textContent).toBe(words),
      );
      expect(lines()).toEqual([]);
      unmount();
    }
  });

  it("drops an answer that comes after it was closed", async () => {
    answer = {
      status: 200,
      body: { versions: [version(1, problem("confirmed"))] },
    };
    held = new Promise((resolve) => (release = resolve));
    show();
    await fireEvent.click(button());
    await fireEvent.click(button());
    // Open again: the second request is answered first, and the answer to the first one changes nothing when it comes.
    answer = { status: 403, body: {} };
    held = Promise.resolve();
    await fireEvent.click(button());
    const said = () => screen.queryByRole("status")?.textContent;
    await waitFor(() => expect(said()).toBe(STRINGS.vitalHistoryNotShown));
    release();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(asked).toHaveLength(2);
    expect(said()).toBe(STRINGS.vitalHistoryNotShown);
    expect(lines()).toEqual([]);
  });

  it("starts every version about a relative with the relative, and says when it was a mistake", async () => {
    const record: RelativeRecord = {
      genetic: "full-sibling",
      member: 1,
      environment: "childhood",
      condition: "asthma",
      presence: "present",
      source: "patient",
      status: "entered-in-error",
    };
    answer = { status: 200, body: { versions: [version(1, record)] } };
    render(EntryHistory<RelativeRecord>, {
      patientId: "p1",
      kind: "relative-history",
      id: "r1",
      shape: RELATIVE_RECORD,
      line: relativeLine,
    });
    await fireEvent.click(button());
    await waitFor(() => expect(lines()).toHaveLength(1));
    expect(lines()[0]).toMatch(/^version 1 · Full sibling 1 · asthma/);
    expect(lines()[0]).toContain(STRINGS.anEnteredInError);
  });
});

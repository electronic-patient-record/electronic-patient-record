import type { WriteMessage } from "../../src/lib/answers";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import EntryLabels from "../../src/lib/EntryLabels.svelte";
import {
  actText,
  BASES,
  CHOICES,
  labelledText,
  type LabelAct,
} from "../../src/lib/entry-labels";
import { STRINGS } from "../../src/lib/strings";

// EH-8, EH-15, H-072, H-073. Only the network is replaced.
type Answer = { status: number; body: unknown };
let history: Answer;
let written: Answer;
let sent: { url: string; body: unknown }[];
let reads: string[];
let held: Promise<void>;
beforeEach(() => {
  history = { status: 200, body: { acts: [] } };
  written = { status: 200, body: {} };
  sent = [];
  reads = [];
  held = Promise.resolve();
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const post = init?.method === "POST";
      if (post) sent.push({ url, body: JSON.parse(String(init.body)) });
      else reads.push(url);
      const { status, body } = post ? written : history;
      if (post) await held;
      return new Response(JSON.stringify(body), { status });
    }),
  );
});
afterEach(() => vi.unstubAllGlobals());

const act = (over: Partial<LabelAct> = {}): LabelAct => ({
  seq: 1,
  recorded_at: "2026-12-01T09:00:00.000000Z",
  act: "added",
  label: "PSY",
  by: "dr-a",
  basis: "patient-asked",
  ...over,
});
const show = (labels: string[] = []) => {
  const say = vi.fn<(m: WriteMessage | null) => void>();
  const onchange = vi.fn(async () => {});
  const view = render(EntryLabels, {
    patientId: "p1",
    kind: "problems",
    id: "e1",
    labels,
    say,
    onchange,
  });
  return { say, onchange, ...view };
};
const open = async () => {
  await fireEvent.click(screen.getByRole("button", { name: STRINGS.elOpen }));
  await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
};
const pick = (select: HTMLElement, value: string) =>
  fireEvent.change(select, { target: { value } });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const options = (select: HTMLElement) =>
  [...select.querySelectorAll("option:not([disabled])")].map((o) =>
    o.getAttribute("value"),
  );

describe("who may see an entry (EH-8, EH-15)", () => {
  it("says that an entry is labelled, and reads no more until it is opened", async () => {
    show(["PSY", "R"]);
    expect(
      screen.getByText("Labelled: Mental health, Restricted"),
    ).toBeTruthy();
    expect(reads).toEqual([]);
    history.body = { acts: [act()] };
    await open();
    expect(reads).toEqual(["/api/proxy/api/patients/p1/problems/e1/labels"]);
    expect(screen.getByRole("listitem").textContent).toBe(
      "Mental health: added by dr-a, 2026-12-01 09:00 UTC · The patient asked",
    );
  });

  it("warns before a label is added, chooses nothing, and sends only what was chosen", async () => {
    const { say, onchange } = show();
    await open();
    const add = screen.getByRole("button", { name: STRINGS.elAdd });
    expect(
      document.getElementById(add.getAttribute("aria-describedby")!)!
        .textContent,
    ).toBe(STRINGS.elMayLose);
    await press(STRINGS.elAdd);
    expect(say).toHaveBeenLastCalledWith(
      expect.stringContaining(`${STRINGS.elLabel}, ${STRINGS.elBasis}`),
    );
    expect(sent).toEqual([]);
    await pick(screen.getByLabelText(STRINGS.elLabel), "SUD");
    await pick(screen.getByLabelText(STRINGS.elBasis), "clinical");
    await press(STRINGS.elAdd);
    await waitFor(() => expect(onchange).toHaveBeenCalledOnce());
    expect(sent).toEqual([
      {
        url: "/api/proxy/api/patients/p1/problems/e1/labels",
        body: { act: "add", label: "SUD", basis: "clinical" },
      },
    ]);
    expect(say).toHaveBeenLastCalledWith({
      kind: "saved",
      text: STRINGS.elSaved,
    });
    await waitFor(() => expect(reads).toHaveLength(2));
  });

  it("lifts one only with a reason, and offers only those that are there", async () => {
    const { say, onchange } = show(["ETH"]);
    await open();
    const [add, lift] = screen.getAllByLabelText(STRINGS.elLabel);
    // The older code for substance use is shown and can be lifted. It is never added.
    expect(options(add!)).toEqual([...CHOICES]);
    expect(options(lift!)).toEqual(["ETH"]);
    await pick(lift!, "ETH");
    await pick(screen.getAllByLabelText(STRINGS.elBasis)[1]!, "patient-asked");
    await press(STRINGS.elLift);
    expect(say).toHaveBeenLastCalledWith(
      expect.stringContaining(STRINGS.elLiftWhy),
    );
    expect(sent).toEqual([]);
    await fireEvent.input(screen.getByLabelText(STRINGS.elLiftWhy), {
      target: { value: " no longer wanted " },
    });
    await press(STRINGS.elLift);
    await waitFor(() => expect(onchange).toHaveBeenCalledOnce());
    expect(sent[0]!.body).toEqual({
      act: "lift",
      label: "ETH",
      basis: "patient-asked",
      reason: "no longer wanted",
    });
  });

  it("does not offer a label that is there already", async () => {
    show(["R", "V"]);
    await open();
    expect(options(screen.getAllByLabelText(STRINGS.elLabel)[0]!)).toEqual([
      "PSY",
      "HIV",
      "SUD",
    ]);
  });

  it("says so when it is refused, and reads the list again when someone else changed it", async () => {
    for (const [status, words, again] of [
      [403, STRINGS.forbidden, 0],
      [409, STRINGS.rfChanged, 1],
      [500, STRINGS.saveUnknown, 0],
    ] as const) {
      written = { status, body: {} };
      const { say, onchange, unmount } = show();
      await open();
      await pick(screen.getByLabelText(STRINGS.elLabel), "R");
      await pick(screen.getByLabelText(STRINGS.elBasis), "clinical");
      await press(STRINGS.elAdd);
      await waitFor(() => expect(say).toHaveBeenLastCalledWith(words));
      expect(onchange).toHaveBeenCalledTimes(again);
      unmount();
    }
  });

  it("says nothing on the page of another patient when its answer comes late", async () => {
    let release = () => {};
    held = new Promise((resolve) => (release = resolve));
    const { say, onchange, unmount } = show();
    await open();
    await pick(screen.getByLabelText(STRINGS.elLabel), "R");
    await pick(screen.getByLabelText(STRINGS.elBasis), "clinical");
    await press(STRINGS.elAdd);
    await waitFor(() => expect(sent).toHaveLength(1));
    unmount();
    say.mockClear();
    release();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(say).not.toHaveBeenCalled();
    expect(onchange).not.toHaveBeenCalled();
  });

  it("gives no form when what was done to the labels cannot be read", async () => {
    for (const [status, body, words] of [
      [403, {}, STRINGS.notShownToYou],
      [200, { acts: [{ ...act(), act: "moved" }] }, STRINGS.wsUnreadable],
    ] as const) {
      history = { status, body };
      const { unmount } = show(["R"]);
      await press(STRINGS.elOpen);
      await waitFor(() =>
        expect(screen.getByRole("status").textContent).toBe(words),
      );
      expect(screen.queryByRole("button", { name: STRINGS.elAdd })).toBeNull();
      unmount();
    }
  });
});

describe("a label in words", () => {
  it("names one it does not know as that, with its code, and the service when no person added it", () => {
    expect(labelledText(["QQ"])).toBe(
      "Labelled: a label this page does not know (QQ)",
    );
    expect(labelledText([])).toBeNull();
    expect(labelledText(undefined)).toBeNull();
    expect(actText(act({ label: "R", by: null, basis: "custody" }))).toContain(
      "Restricted: added by the service",
    );
    // A reason is shown as it was written, whatever it holds.
    expect(
      actText(act({ act: "lifted", by: "dr-b", reason: "{who} $& $1" })),
    ).toMatch(/lifted by dr-b.* · \{who\} \$& \$1$/);
  });

  it("knows every label and every ground that the service does", () => {
    const { LabelChange, LabelActs } = (
      JSON.parse(
        readFileSync(
          "../electronic-patient-record-service-with-rust/openapi.json",
          "utf8",
        ),
      ) as {
        components: {
          schemas: {
            LabelChange: {
              oneOf: {
                properties: Record<"label" | "basis", { enum: string[] }>;
              }[];
            };
            LabelActs: {
              properties: {
                acts: {
                  items: { properties: { basis: { enum: string[] } } };
                };
              };
            };
          };
        };
      }
    ).components.schemas;
    const codes = LabelChange.oneOf[0]!.properties.label.enum;
    expect(Object.keys(STRINGS.elWords).sort()).toEqual([...codes].sort());
    expect([...CHOICES, "ETH"].sort()).toEqual([...codes].sort());
    expect([...BASES]).toEqual(LabelChange.oneOf[0]!.properties.basis.enum);
    expect(Object.keys(STRINGS.elBasisWords)).toEqual(
      LabelActs.properties.acts.items.properties.basis.enum,
    );
  });
});

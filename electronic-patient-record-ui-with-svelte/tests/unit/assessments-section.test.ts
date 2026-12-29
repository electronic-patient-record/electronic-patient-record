import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AssessmentsSection from "../../src/lib/AssessmentsSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, WL-3, CQ-6, AD-24, H-052: versioned assessment forms, unanswered and late-entry checks,
// confirmed retries, version-bound entered-in-error confirmation, and visit isolation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const FORMS = [
  {
    id: "skin-check",
    version: 2,
    title: "Skin check",
    approved_by: "",
    approved_on: "",
    question: [
      { id: "intact", text: "Is the skin intact?", kind: "yes-no" },
      {
        id: "area",
        text: "Area checked",
        kind: "choice",
        choices: ["heels", "sacrum"],
      },
    ],
  },
];

function assessment(
  version = 1,
  overrides: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    id: "as-1",
    patient_id: "p1",
    version,
    author: "nurse-a",
    recorded_at: "2026-12-20T10:00:00Z",
    form: {
      id: "skin-check",
      version: 1,
      title: "Skin check",
      approved: true,
      approved_by: "Dr Lead",
      approved_on: "2026-12-01",
      latest_version: 2,
    },
    answers: [
      { question: "intact", text: "Is the skin intact?", value: true },
      {
        question: "area",
        text: "Area checked",
        value: null,
        absent_reason: "Dressing in place",
      },
    ],
    entered_in_error: null,
    ...overrides,
  };
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let listResponse: () => Response | Promise<Response>;
let writeResponse: () => Response | Promise<Response>;
let reads: string[];
let writes: { url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () =>
    json(200, { assessments: [assessment(1)], forms: FORMS });
  writeResponse = () => json(201, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      if ((init.method ?? "GET") !== "GET") {
        writes.push({ url, init });
        return writeResponse();
      }
      reads.push(url);
      return listResponse();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("AssessmentsSection (QA-15, WL-3, CQ-6, AD-24, H-052)", () => {
  it("renders 403, load failure, empty, approved/draft/newer-version, merged and entered-in-error states", async () => {
    listResponse = () => json(403, {});
    const v1 = render(AssessmentsSection, { patientId: "p1" });
    await screen.findByText(STRINGS.assessNotShown);
    v1.unmount();

    listResponse = () => json(500, {});
    const v2 = render(AssessmentsSection, { patientId: "p1" });
    await screen.findByText(STRINGS.assessCouldNot);
    v2.unmount();

    listResponse = () => json(200, { assessments: [], forms: [] });
    const v3 = render(AssessmentsSection, { patientId: "p1" });
    await screen.findByText(STRINGS.assessNone);
    v3.unmount();

    listResponse = () =>
      json(200, {
        assessments: [
          assessment(1, {
            patient_id: "merged-p",
            written_unseen: true,
            late_entry: {
              occurred_at: "2026-12-19T08:00:00Z",
              source: "downtime",
            },
          }),
          assessment(2, {
            id: "as-err",
            entered_in_error: {
              author: "dr-b",
              recorded_at: "2026-12-20T11:00:00Z",
              reason: "Wrong patient",
            },
          }),
        ],
        forms: FORMS,
      });
    render(AssessmentsSection, { patientId: "p1", siteZone: "UTC" });
    await screen.findByText(/Form approved by Dr Lead/);
    expect(screen.getByText(/newer version \(2\)/)).toBeTruthy();
    expect(
      screen.getByText(STRINGS.refusalFromMerged, { exact: false }),
    ).toBeTruthy();
    expect(screen.getByText(STRINGS.writtenUnseen)).toBeTruthy();
    expect(screen.getByTestId("late-entry")).toBeTruthy();
    expect(screen.getByText(/Entered in error, marked by dr-b/)).toBeTruthy();
    expect(screen.getByText(/Wrong patient/)).toBeTruthy();
    expect(screen.getByText(STRINGS.assessShow)).toBeTruthy();
  });

  it("validates unanswered and absent-reason fields, records with late entry, and retires idempotency key on confirmed retry", async () => {
    listResponse = () => json(200, { assessments: [], forms: FORMS });
    render(AssessmentsSection, {
      patientId: "p1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    const formSelect = (await screen.findByLabelText(
      STRINGS.assessForm,
    )) as HTMLSelectElement;
    await fireEvent.change(formSelect, { target: { value: "skin-check 2" } });
    expect(screen.getByText(STRINGS.assessDraft)).toBeTruthy();

    // Submit with nothing answered.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessSave }),
    );
    await screen.findByText(
      /Answer this, or choose no answer and say why: Is the skin intact\?/,
    );
    expect(writes).toHaveLength(0);

    // Answer yes-no and pick "No answer" for area without a reason.
    const radios = screen.getAllByRole("radio");
    await fireEvent.click(radios[0]!); // Yes
    await fireEvent.click(radios[5]!); // No answer on second question
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessSave }),
    );
    await screen.findByText(/Say why there is no answer: Area checked/);
    expect(writes).toHaveLength(0);

    // Fill absent reason and enable late entry with blank time -> validation message.
    const whyNot = document.getElementById(
      "assess-absent-area",
    ) as HTMLInputElement;
    await fireEvent.input(whyNot, { target: { value: "Dressing in place" } });
    await fireEvent.click(screen.getByLabelText(STRINGS.allergyLate));
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessSave }),
    );
    await screen.findByText(STRINGS.allergyLateWhen);
    expect(writes).toHaveLength(0);

    // Turn off late entry, fail with 503 (keeps key), then confirm retry with 403 already_written.
    await fireEvent.click(screen.getByLabelText(STRINGS.allergyLate));
    writeResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessSave }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const firstKey = new Headers(writes[0]!.init.headers).get(
      "idempotency-key",
    );
    expect(firstKey).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessSave }),
    );
    await screen.findByText(STRINGS.assessSaved);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      firstKey,
    );
    expect(formSelect.value).toBe("");
  });

  it("binds entered-in-error confirmation to version, closes on refresh or conflict, and drops late replies after leaving", async () => {
    let ver = 1;
    listResponse = () =>
      json(200, { assessments: [assessment(ver)], forms: FORMS });
    const view = render(AssessmentsSection, {
      patientId: "p1",
      refresh: "initial",
    });

    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    // Blank reason rejected locally.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessMark }),
    );
    await screen.findByText(STRINGS.rfWhyNeeded);
    expect(writes).toHaveLength(0);

    // Access refresh closes open marking form.
    ver = 2;
    await view.rerender({ patientId: "p1", refresh: "ended" });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: STRINGS.assessMark }),
      ).toBeNull(),
    );

    // Re-open on v2, submit, and receive 409 conflict -> closes form and reloads.
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    const whyInput = document.getElementById(
      "assess-why-as-1",
    ) as HTMLInputElement;
    await fireEvent.input(whyInput, { target: { value: "Duplicate entry" } });
    writeResponse = () => json(409, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessMark }),
    );
    await screen.findByText(STRINGS.rfChanged);
    expect(JSON.parse(String(writes[0]!.init.body))).toEqual({
      expected_version: 2,
      reason: "Duplicate entry",
    });
    expect(
      screen.queryByRole("button", { name: STRINGS.assessMark }),
    ).toBeNull();

    // Late mark reply after leaving p1 -> p2 -> p1 or unmounting must not fire extra reads.
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    await fireEvent.input(
      document.getElementById("assess-why-as-1") as HTMLInputElement,
      { target: { value: "Stale mark" } },
    );
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.assessMark }),
    );
    const readsBeforeUnmount = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBeforeUnmount);
  });
});

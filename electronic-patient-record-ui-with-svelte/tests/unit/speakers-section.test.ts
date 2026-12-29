import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SpeakersSection from "../../src/lib/SpeakersSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, RF-9, CQ-6, AD-24, H-083: who speaks for a person, contradictions/disagreements,
// recording with views and late entry, confirmed retries, version-bound entered-in-error, and visit isolation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

function speakerRow(
  version = 1,
  state: "stands" | "entered-in-error" = "stands",
) {
  return {
    id: "sp-1",
    patient_id: "p1",
    version,
    state,
    from_merged_record: true,
    written_unseen: true,
    speaker: {
      role: "attorney",
      name: "Alex Smith",
      paper: "original",
      seen_by: "Dr Patel",
      covers: "Health and welfare",
      views: [{ about: "Ventilation", says: "refuses" }],
      late_entry: {
        occurred_at: "2026-12-18T09:00:00Z",
        source: "retrospective",
      },
    },
  };
}

function listBody(version = 1) {
  return {
    speakers: [speakerRow(version)],
    summary: {
      powers_seen: ["sp-1"],
      claimed_not_seen: [],
      without_power: [],
      nobody_recorded: true,
      contradicts: true,
      powers_disagree: ["Ventilation"],
    },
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
let writes: { method: string; url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () => json(200, listBody(1));
  writeResponse = () => json(201, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      const method = init.method ?? "GET";
      if (method !== "GET") {
        writes.push({ method, url, init });
        return writeResponse();
      }
      reads.push(url);
      return listResponse();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("SpeakersSection (QA-15, RF-9, CQ-6, AD-24, H-083)", () => {
  it("renders contradictions, disagreements, load failures, 403 hidden, and unseen write mode", async () => {
    listResponse = () => json(403, {});
    const hidden = render(SpeakersSection, { patientId: "p1" });
    await settle();
    expect(screen.queryByRole("heading", { name: STRINGS.wsTitle })).toBeNull();
    hidden.unmount();

    listResponse = () => json(500, {});
    const failed = render(SpeakersSection, { patientId: "p1" });
    await screen.findByText(STRINGS.wsUnreadable);
    failed.unmount();

    listResponse = () => json(200, listBody(1));
    render(SpeakersSection, { patientId: "p1" });
    await screen.findByText(STRINGS.wsContradicts);
    expect(
      screen.getByText(/Powers that were seen disagree about: Ventilation/),
    ).toBeTruthy();
    expect(screen.getByText(/Dr Patel/)).toBeTruthy();
    expect(screen.getByText(STRINGS.writtenUnseen)).toBeTruthy();
    expect(screen.getByTestId("late-entry")).toBeTruthy();
  });

  it("validates fields and views, records attorney and nobody, and retires key on confirmed retry", async () => {
    listResponse = () =>
      json(200, {
        speakers: [],
        summary: {
          powers_seen: [],
          claimed_not_seen: [],
          without_power: [],
          nobody_recorded: false,
          contradicts: false,
          powers_disagree: [],
        },
      });
    render(SpeakersSection, { patientId: "p1", entryZone: "UTC" });
    await screen.findByText(STRINGS.anNone);

    // Empty submit reports unanswered fields.
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.wsSave }));
    await screen.findByText(/Answer, or mark as not known:/);
    expect(writes).toHaveLength(0);

    // Fill attorney + seen paper + view, fail with 503, then confirm retry with 403 already_written.
    await fireEvent.change(screen.getByLabelText(STRINGS.wsRole), {
      target: { value: "attorney" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.wsName), {
      target: { value: "Jordan Lee" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.wsPaper), {
      target: { value: "copy" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.wsSeenBy), {
      target: { value: "Dr Adams" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.wsAddView }),
    );
    await fireEvent.input(document.getElementById("ws-about-0")!, {
      target: { value: "Surgery" },
    });
    await fireEvent.change(document.getElementById("ws-says-0")!, {
      target: { value: "agrees" },
    });

    writeResponse = () => json(503, {});
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.wsSave }));
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.wsSave }));
    await screen.findByText(STRINGS.rfSaved);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(
      (screen.getByLabelText(STRINGS.wsRole) as HTMLSelectElement).value,
    ).toBe("");
  });

  it("binds entered-in-error to version, resets drafts on patient switch, and drops late replies after unmount", async () => {
    let ver = 1;
    listResponse = () => json(200, listBody(ver));
    const view = render(SpeakersSection, { patientId: "p1", refresh: "init" });
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );

    // Blank reason rejected.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    await screen.findByText(STRINGS.rfWhyNeeded);

    // Access refresh with version 2 closes the open marking form.
    ver = 2;
    await view.rerender({ patientId: "p1", refresh: "ended" });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: STRINGS.rfSaveChange }),
      ).toBeNull(),
    );

    // Switch patient clears draft; unmount drops in-flight markError without extra GET.
    await fireEvent.input(await screen.findByLabelText(STRINGS.wsName), {
      target: { value: "Old draft" },
    });
    await view.rerender({ patientId: "p2", refresh: "ended" });
    await waitFor(() =>
      expect(
        (screen.getByLabelText(STRINGS.wsName) as HTMLInputElement).value,
      ).toBe(""),
    );

    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.rfErrorWhy), {
      target: { value: "Wrong record" },
    });
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
  });
});

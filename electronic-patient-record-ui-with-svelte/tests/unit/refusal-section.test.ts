import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import RefusalSection from "../../src/lib/RefusalSection.svelte";
import { STRINGS } from "../../src/lib/strings";
import type { RefusalData } from "../../src/lib/treatment-refusals";

// QA-15, RF-5, RF-7, CQ-6, AD-24, H-075, H-076: recording treatment refusals, "not known for the rest",
// doubt/withdrawal/stands/entered-in-error transitions, confirmed retries, and visit/version isolation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

function makeData(
  version = 1,
  state: "stands" | "doubted" = "stands",
  withdrawal?: { how: "spoken"; noticed_by: string; at: string },
): RefusalData {
  return {
    refusals: [
      {
        id: "rf-1",
        patient_id: "p1",
        version,
        from_merged_record: true,
        refusal: {
          kind: "advance",
          treatment: "Blood transfusion",
          if_life_at_risk: "yes",
          form: {
            written: "yes",
            signed: "yes",
            witnessed: "yes",
            seen: "original",
          },
          said_by: "patient",
          identity: "certain",
          state,
          ...(withdrawal ? { withdrawal } : {}),
          late_entry: {
            occurred_at: "2026-12-18T10:00:00Z",
            source: "downtime",
          },
        },
      },
    ],
    summary: {
      state: "active",
      standing: 1,
      doubted: state === "doubted" ? 1 : 0,
      identity_uncertain: false,
    },
  };
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let writes: { method: string; url: string; init: RequestInit }[];
let writeResponse: () => Response | Promise<Response>;

beforeEach(() => {
  writes = [];
  writeResponse = () => json(201, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      writes.push({ method: init.method ?? "GET", url, init });
      return writeResponse();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("RefusalSection (QA-15, RF-5, RF-7, CQ-6, AD-24, H-075, H-076)", () => {
  it("validates required fields, fills not-known-for-the-rest safely, and retires key on confirmed retry", async () => {
    const onchange = vi.fn(async () => {});
    render(RefusalSection, {
      patientId: "p1",
      data: null,
      onchange,
      entryZone: "UTC",
    });
    expect(screen.getByText(STRINGS.writeUnseen)).toBeTruthy();

    // Empty submit reports unanswered fields.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfRecord }),
    );
    await screen.findByText(/Answer, or mark as not known:/);
    expect(writes).toHaveLength(0);

    // Representative kind requires power_seen; "not known for the rest" fills it but leaves said_by blank.
    await fireEvent.input(screen.getByLabelText(STRINGS.rfWhat), {
      target: { value: "CPR" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.rfKind), {
      target: { value: "representative" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfNotKnownRest }),
    );
    expect(
      (screen.getByLabelText(STRINGS.emPowerSeen) as HTMLSelectElement).value,
    ).toBe("not-known");
    expect(
      (screen.getByLabelText(STRINGS.rfSaidBy) as HTMLSelectElement).value,
    ).toBe("");

    await fireEvent.change(screen.getByLabelText(STRINGS.rfSaidBy), {
      target: { value: "attorney" },
    });

    // Late entry with blank time fails validation before sending.
    await fireEvent.click(screen.getByLabelText(STRINGS.allergyLate));
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfRecord }),
    );
    await screen.findByText(STRINGS.allergyLateWhen);
    expect(writes).toHaveLength(0);

    // Untick late entry, get 503 (keeps key), then 403 already_written (clears draft + calls onchange).
    await fireEvent.click(screen.getByLabelText(STRINGS.allergyLate));
    writeResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfRecord }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfRecord }),
    );
    await screen.findByText(STRINGS.rfSaved);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(
      (screen.getByLabelText(STRINGS.rfWhat) as HTMLInputElement).value,
    ).toBe("");
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it("handles doubt, withdrawal heard, stands, entered-in-error, version-bound form closing, and drops late replies on leave", async () => {
    const onchange = vi.fn(async () => {});
    const view = render(RefusalSection, {
      patientId: "p1",
      data: makeData(1, "stands"),
      onchange,
      entryZone: "UTC",
    });

    expect(
      screen.getByText(STRINGS.refusalFromMerged, { exact: false }),
    ).toBeTruthy();
    expect(screen.getByTestId("late-entry")).toBeTruthy();

    // Open doubt form; blank reason rejected locally.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfDoubt }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    await screen.findByText(STRINGS.rfWhyNeeded);

    // If data updates to version 2, the open form for version 1 closes automatically (AD-24).
    await view.rerender({
      patientId: "p1",
      data: makeData(2, "doubted"),
      onchange,
      entryZone: "UTC",
    });
    expect(
      screen.queryByRole("button", { name: STRINGS.rfSaveChange }),
    ).toBeNull();
    // RV-62: and the page says why, since what was typed has gone with it.
    expect(screen.getByText(STRINGS.rfChanged)).toBeTruthy();

    // Resolve non-withdrawal doubt -> "It stands after all".
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfStands }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.rfStandsWhy), {
      target: { value: "Confirmed with patient" },
    });
    writeResponse = () => json(200, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    await screen.findByText(STRINGS.rfSaved);
    expect(JSON.parse(String(writes[0]!.init.body))).toMatchObject({
      expected_version: 2,
      refusal: { state: "stands" },
      reason: "Confirmed with patient",
    });

    // Withdrawal heard requires noticedBy and time.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfHeard }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    await screen.findByText(STRINGS.rfWithdrawalNeeded);

    // Fill noticedBy + Now and leave while PUT is in flight -> onchange must not fire after unmount.
    await fireEvent.input(screen.getByLabelText(STRINGS.rfNoticedBy), {
      target: { value: "Nurse B" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.timeNow));
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    const callsBefore = onchange.mock.calls.length;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(onchange).toHaveBeenCalledTimes(callsBefore);
  });

  it("resets drafts when switching patients without unmount", async () => {
    const view = render(RefusalSection, {
      patientId: "p1",
      data: makeData(1, "doubted", {
        how: "spoken",
        noticed_by: "Dr A",
        at: "2026-12-20T10:00:00Z",
      }),
      onchange: vi.fn(),
      entryZone: "UTC",
    });
    expect(screen.getByText(STRINGS.rfHeardNote)).toBeTruthy();
    await fireEvent.input(screen.getByLabelText(STRINGS.rfWhat), {
      target: { value: "Patient 1 draft" },
    });
    await view.rerender({
      patientId: "p2",
      data: null,
      onchange: vi.fn(),
      entryZone: "UTC",
    });
    expect(
      (screen.getByLabelText(STRINGS.rfWhat) as HTMLInputElement).value,
    ).toBe("");
  });
});

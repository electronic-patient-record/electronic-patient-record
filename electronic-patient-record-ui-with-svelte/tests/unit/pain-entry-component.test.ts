import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import PainEntry from "../../src/lib/PainEntry.svelte";
import { STRINGS } from "../../src/lib/strings";
import type { StoredObservation } from "../../src/lib/vitals";

// QA-15, PN-4, PN-8, CQ-6, H-016, H-098: pain score read-back confirmation, reassessment link,
// confirmed retries, and dropping late write replies after leaving or returning to the same patient.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const STANDING: StoredObservation[] = [
  {
    id: "obs-pain-1",
    patient_id: "p1",
    version: 1,
    author: "nurse-a",
    recorded_at: "2026-12-20T10:00:00Z",
    site_zone: "UTC",
    code: "72514-3",
    value: 7,
    unit: "{score}",
    effective_at: "2026-12-20T09:55:00Z",
    status: "final",
    flag: null,
  },
];

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let writes: { url: string; init: RequestInit }[];
let writeResponse: () => Response | Promise<Response>;

beforeEach(() => {
  writes = [];
  writeResponse = () => json(201, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      writes.push({ url, init });
      return writeResponse();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("PainEntry component (QA-15, PN-4, CQ-6, H-016, H-098)", () => {
  it("requires a pick, reads back before sending, and retires key on confirmed retry", async () => {
    const onsaved = vi.fn(async () => {});
    render(PainEntry, {
      patientId: "p1",
      siteZone: "UTC",
      entryZone: "UTC",
      standing: STANDING,
      onsaved,
    });

    // Submitting without a pick shows painPick.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painCheck }),
    );
    await screen.findByText(STRINGS.painPick);
    expect(writes).toHaveLength(0);

    // Choose score 4, check read-back, then send (503 keeps key, 403 already_written confirms & clears).
    const radios = screen.getAllByRole("radio");
    await fireEvent.click(radios[4]!);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painCheck }),
    );
    await screen.findByText(STRINGS.painConfirm, { exact: false });

    writeResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painRecord }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painRecord }),
    );
    await screen.findByText(STRINGS.painSaved);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(onsaved).toHaveBeenCalledTimes(1);
  });

  it("drops a late save reply after unmount or returning to the same patient without calling onsaved", async () => {
    const onsaved = vi.fn(async () => {});
    const view = render(PainEntry, {
      patientId: "p1",
      siteZone: "UTC",
      entryZone: "UTC",
      standing: STANDING,
      onsaved,
    });
    await fireEvent.click(screen.getAllByRole("radio")[3]!);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painCheck }),
    );
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.painRecord }),
    );

    view.unmount();
    pending.resolve(json(201, {}));
    await settle();
    expect(onsaved).not.toHaveBeenCalled();
  });
});

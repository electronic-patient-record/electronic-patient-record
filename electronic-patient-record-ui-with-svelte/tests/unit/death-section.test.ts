import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import DeathSection from "../../src/lib/DeathSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, BV-1, CQ-6, AD-24, H-046: death assertions list, reporting with confirmed retry,
// version-bound status step confirmation, and dropping late replies after unmount or patient change.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

function assertion(version = 1) {
  return {
    id: "d-1",
    patient_id: "p1",
    version,
    author: "nurse-a",
    recorded_at: "2026-12-20T09:00:00Z",
    assertion: {
      status: "reported",
      source: "hospital",
      reported_by: { kind: "person", id: "nurse-a" },
      occurred: { kind: "known", at: "2026-12-20" },
      reason: "Ward report",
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
  listResponse = () => json(200, { assertions: [assertion(1)] });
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

describe("DeathSection (QA-15, BV-1, CQ-6, AD-24, H-046)", () => {
  it("renders 403, load failure, empty state, and reports a death with confirmed retry", async () => {
    listResponse = () => json(403, {});
    const v1 = render(DeathSection, { patientId: "p1", onchange: vi.fn() });
    await screen.findByText(STRINGS.deathNotShown);
    v1.unmount();

    listResponse = () => json(500, {});
    const v2 = render(DeathSection, { patientId: "p1", onchange: vi.fn() });
    await screen.findByText(STRINGS.deathCouldNot);
    v2.unmount();

    const onchange = vi.fn(async () => {});
    listResponse = () => json(200, { assertions: [] });
    render(DeathSection, { patientId: "p1", onchange });
    await screen.findByText(STRINGS.deathNone);

    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathReport }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathReportSend }),
    );
    await screen.findByText(STRINGS.deathSourceNeeded);

    await fireEvent.change(screen.getByLabelText(STRINGS.deathSource), {
      target: { value: "hospital" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.deathDate), {
      target: { value: "2026-12-20" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.deathReason), {
      target: { value: "Confirmed on ward" },
    });

    writeResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathReportSend }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathReportSend }),
    );
    await screen.findByText(STRINGS.deathReported);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it("verifies a report and drops late step replies after unmount without issuing extra reads", async () => {
    const onchange = vi.fn(async () => {});
    const view = render(DeathSection, { patientId: "p1", onchange });
    await screen.findByText(/Ward report/);

    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathStatuses.verified }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.deathReason), {
      target: { value: "Doctor verified" },
    });
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.deathConfirm }),
    );

    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
    expect(onchange).not.toHaveBeenCalled();
  });
});

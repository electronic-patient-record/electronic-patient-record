import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SuspicionRaise from "../../src/lib/SuspicionRaise.svelte";
import { STRINGS } from "../../src/lib/strings";
import type { Pathway } from "../../src/lib/suspicions";

// QA-15, RS-1, RS-8, HO-6, CQ-6, H-043, H-054: raising a suspicion on a referral, pathway-specific
// fields, latched "Now" across Idempotency-Key retries, confirmed retry, and unmount isolation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const PATHWAYS: Pathway[] = [
  {
    id: "suspected-cancer",
    version: 1,
    title: "Suspected cancer",
    approved_by: "",
    approved_on: "",
    author: "Clinical group",
    evidence: "NICE NG12",
    evidence_on: "2026-01-01",
    population: "Adults",
    limits: "Synthetic draft",
    predictive: false,
    needs_agreement: true,
    band: [{ id: "urgent", text: "Urgent 2-week" }],
    factor: [{ id: "red-flag", text: "Red flag symptom" }],
    subtypes: {
      scheme: "site",
      title: "Tumour site",
      required: true,
      code: [{ code: "lung", name: "Lung" }],
    },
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

describe("SuspicionRaise (QA-15, RS-1, RS-8, HO-6, CQ-6)", () => {
  it("validates required pathway fields, latches Now across Idempotency-Key retries, and retires key on 403 already_written", async () => {
    const done = vi.fn();
    render(SuspicionRaise, {
      patientId: "p1",
      referralId: "ref-1",
      pathways: PATHWAYS,
      entryZone: "UTC",
      done,
    });

    // Empty submit reports missing fields without sending.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.raiseSend }),
    );
    await screen.findByText(/Not sent\. Still needed:/);
    expect(writes).toHaveLength(0);

    // Select pathway -> band, factor, subtype, agreement appear.
    await fireEvent.change(screen.getByLabelText(STRINGS.raisePathway), {
      target: { value: "suspected-cancer" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseCondition), {
      target: { value: "Lung lesion" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.timeNow));
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseSource), {
      target: { value: "result" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseBy), {
      target: { value: "Dr Patel" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseGroundsKind), {
      target: { value: "result" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseResultId), {
      target: { value: "res-1" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseGroundsDetail), {
      target: { value: "CXR mass" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.raiseToldYes));
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseBand), {
      target: { value: "urgent" },
    });
    await fireEvent.click(screen.getByLabelText("Red flag symptom"));
    await fireEvent.change(screen.getByLabelText("Tumour site"), {
      target: { value: "lung" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.raiseAgreedYes));

    writeResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.raiseSend }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    const firstBody = JSON.parse(String(writes[0]!.init.body));
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.raiseSend }),
    );
    await screen.findByText(STRINGS.raiseDone);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(JSON.parse(String(writes[1]!.init.body)).point_of_suspicion).toBe(
      firstBody.point_of_suspicion,
    );
    expect(done).toHaveBeenCalledTimes(1);
  });

  it("drops a late reply after unmount without calling done", async () => {
    const done = vi.fn();
    const view = render(SuspicionRaise, {
      patientId: "p1",
      referralId: "ref-1",
      pathways: PATHWAYS,
      entryZone: "UTC",
      done,
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.raisePathway), {
      target: { value: "suspected-cancer" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseCondition), {
      target: { value: "Lung lesion" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.timeNow));
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseSource), {
      target: { value: "clinician" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseBy), {
      target: { value: "Dr Patel" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseGroundsKind), {
      target: { value: "judgement" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.raiseGroundsDetail), {
      target: { value: "Clinical signs" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.raiseToldNo));
    await fireEvent.change(screen.getByLabelText(STRINGS.raiseBand), {
      target: { value: "urgent" },
    });
    await fireEvent.change(screen.getByLabelText("Tumour site"), {
      target: { value: "lung" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.raiseAgreedYes));

    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.raiseSend }),
    );
    view.unmount();
    pending.resolve(json(201, {}));
    await settle();
    expect(done).not.toHaveBeenCalled();
  });
});

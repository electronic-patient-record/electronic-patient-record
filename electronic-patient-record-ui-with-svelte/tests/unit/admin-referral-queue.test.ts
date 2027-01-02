import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ReferralQueueAdmin from "../../src/routes/admin/referral-queue/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, PC-2, H-044, H-043: unmatched referral replies queue, on-demand message read,
// hand-match validation, idempotent clear, conflict reload, and unmount cancellation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const ENTRY = {
  id: "rq-1",
  received_at: "2026-12-20T09:00:00Z",
  agent: "integrator",
  kind: "unknown-id",
  referral_ref: "REF-99",
  event: "outcome",
  reasons: ["No referral matches REF-99"],
  note: "Clinic letter attached",
  message: "MSH|^~\\&\rOBX|1|TX||Seen in clinic",
};

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let listResponse: () => Response | Promise<Response>;
let detailResponse: () => Response | Promise<Response>;
let clearResponse: () => Response | Promise<Response>;
let reads: string[];
let writes: { url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () =>
    json(200, {
      entries: [ENTRY],
      limit: 50,
      more: true,
      site_time_zone: "UTC",
    });
  detailResponse = () => json(200, ENTRY);
  clearResponse = () => json(200, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      if ((init.method ?? "GET") !== "GET") {
        writes.push({ url, init });
        return clearResponse();
      }
      reads.push(url);
      if (url.endsWith("/api/referral-queue/rq-1")) return detailResponse();
      if (url.endsWith("/api/referral-queue")) return listResponse();
      return json(200, { count: 1 });
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("/admin/referral-queue page (QA-15, PC-2, H-044, H-043)", () => {
  it("renders 403, empty, and open entries with on-demand note/message toggle", async () => {
    listResponse = () => json(403, {});
    const v1 = render(ReferralQueueAdmin);
    await screen.findByText(STRINGS.forbidden);
    v1.unmount();

    listResponse = () => json(200, { entries: [], limit: 50, more: false });
    const v2 = render(ReferralQueueAdmin);
    await screen.findByText(STRINGS.rqNone);
    v2.unmount();

    listResponse = () =>
      json(200, {
        entries: [ENTRY],
        limit: 50,
        more: true,
        site_time_zone: "UTC",
      });
    render(ReferralQueueAdmin);
    await screen.findByText(/No referral matches REF-99/);
    expect(screen.getByText(/This is the oldest 50/)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: STRINGS.rqShow }));
    await screen.findByText("Clinic letter attached");
    expect(
      screen.getByRole("region", { name: STRINGS.rqNote }).textContent,
    ).toContain("Clinic letter attached");
    expect(screen.getByText(/Seen in clinic/)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: STRINGS.rqHide }));
    expect(screen.queryByText("Clinic letter attached")).toBeNull();
  });

  it("says why the form closed when somebody else dealt with the entry and the list is read again (RV-62)", async () => {
    render(ReferralQueueAdmin);
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rqShow }),
    );
    await screen.findByRole("button", { name: STRINGS.rqClear });
    listResponse = () => json(200, { entries: [], limit: 50, more: false });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    expect(await screen.findByText(STRINGS.rqAlready)).toBeTruthy();
    expect(screen.queryByRole("button", { name: STRINGS.rqClear })).toBeNull();
  });

  it("validates hand-match referral id and reason, retries with Idempotency-Key, and drops post-unmount clears", async () => {
    const view = render(ReferralQueueAdmin);
    await screen.findByText(/No referral matches REF-99/);
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.rqShow }));
    await screen.findByRole("button", { name: STRINGS.rqClear });

    // Matched requires referral id and reason.
    await fireEvent.change(screen.getByLabelText(STRINGS.rqHow), {
      target: { value: "matched" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.rqReason), {
      target: { value: "Matched by phone" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rqClear }),
    );
    await screen.findByText(STRINGS.rqNeeded);
    expect(writes).toHaveLength(0);

    await fireEvent.input(screen.getByLabelText(STRINGS.rqReferralId), {
      target: { value: "ref-real-1" },
    });
    clearResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rqClear }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    clearResponse = () => json(200, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rqClear }),
    );
    await screen.findByText(STRINGS.rqCleared);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(JSON.parse(String(writes[1]!.init.body))).toEqual({
      how: "matched",
      referral_id: "ref-real-1",
      reason: "Matched by phone",
    });

    // Unmount during clear must not issue extra GETs.
    const showBtn = screen.getByRole("button", { name: STRINGS.rqShow });
    await vi.waitFor(() =>
      expect(showBtn.hasAttribute("disabled")).toBe(false),
    );
    await fireEvent.click(showBtn);
    await fireEvent.input(await screen.findByLabelText(STRINGS.rqReason), {
      target: { value: "Dismissed" },
    });
    const pending = deferred<Response>();
    clearResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rqClear }),
    );
    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
  });
});

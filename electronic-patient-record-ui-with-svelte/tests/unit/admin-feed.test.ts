import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import FeedAdmin from "../../src/routes/admin/feed/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, IH-8, H-046, H-043: refused HL7 message queue, feed health banner, on-demand message read,
// idempotent resolve, conflict reload, and unmount cancellation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const REFUSAL = {
  id: "ref-1",
  received_at: "2026-12-20T09:00:00Z",
  agent: "mllp",
  event: "ADT^A08",
  control_id: "M-101",
  kind: "conflict",
  reasons: ["Missing family name"],
  message: "MSH|^~\\&\rPID|1||9434765919",
};

const HEALTH = {
  site_time_zone: "UTC",
  feeds: [
    {
      sender: "pas-a",
      state: "critical",
      window: "day",
      reasons: ["Refusal rate high"],
      since: "2026-12-20T08:00:00Z",
      last_message_at: "2026-12-20T08:55:00Z",
      refusals_last_hour: 12,
      open_refusals: 4,
    },
  ],
};

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let listResponse: () => Response | Promise<Response>;
let healthResponse: () => Response | Promise<Response>;
let detailResponse: () => Response | Promise<Response>;
let resolveResponse: () => Response | Promise<Response>;
let reads: string[];
let writes: { url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () =>
    json(200, {
      refusals: [REFUSAL],
      limit: 50,
      more: true,
      site_time_zone: "UTC",
    });
  healthResponse = () => json(200, HEALTH);
  detailResponse = () => json(200, REFUSAL);
  resolveResponse = () => json(200, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      if ((init.method ?? "GET") !== "GET") {
        writes.push({ url, init });
        return resolveResponse();
      }
      reads.push(url);
      if (url.endsWith("/api/feed/health")) return healthResponse();
      if (url.endsWith("/api/feed/refusals/ref-1")) return detailResponse();
      if (url.endsWith("/api/feed/refusals")) return listResponse();
      return json(200, { count: 1 });
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("/admin/feed page (QA-15, IH-8, H-046, H-043)", () => {
  it("renders feed health states (critical, off, failed), empty/403 list, and toggles message text", async () => {
    healthResponse = () => json(500, {});
    listResponse = () => json(403, {});
    const v1 = render(FeedAdmin);
    await screen.findByText(STRINGS.feedHealthFailed);
    await screen.findByText(STRINGS.forbidden);
    v1.unmount();

    healthResponse = () => json(200, { feeds: [] });
    listResponse = () => json(200, { refusals: [], limit: 50, more: false });
    const v2 = render(FeedAdmin);
    await screen.findByText(STRINGS.feedHealthOff);
    await screen.findByText(STRINGS.feedNone);
    v2.unmount();

    healthResponse = () => json(200, HEALTH);
    listResponse = () =>
      json(200, {
        refusals: [REFUSAL],
        limit: 50,
        more: true,
        site_time_zone: "UTC",
      });
    render(FeedAdmin);
    await screen.findByText(/Critical: pas-a/);
    expect(screen.getByText(/This is the oldest 50/)).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedShow }),
    );
    await screen.findByText(/PID\|1\|\|9434765919/);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedHide }),
    );
    expect(screen.queryByText(/PID\|1\|\|9434765919/)).toBeNull();
  });

  it("says why the form closed when somebody else dealt with the entry and the list is read again (RV-62)", async () => {
    render(FeedAdmin);
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.feedShow }),
    );
    await screen.findByRole("button", { name: STRINGS.feedClose });
    listResponse = () => json(200, { refusals: [], limit: 50, more: false });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    expect(await screen.findByText(STRINGS.feedAlready)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: STRINGS.feedClose }),
    ).toBeNull();
  });

  it("validates blank reason, sends Idempotency-Key on resolve, handles 409, and drops post-unmount resolves", async () => {
    const view = render(FeedAdmin);
    await screen.findByText(/Missing family name/);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedShow }),
    );
    await screen.findByRole("button", { name: STRINGS.feedClose });

    // Blank reason rejected locally.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedClose }),
    );
    await screen.findByText(STRINGS.feedReasonNeeded);
    expect(writes).toHaveLength(0);

    await fireEvent.input(screen.getByLabelText(STRINGS.feedReason), {
      target: { value: "Fixed in patient record" },
    });
    resolveResponse = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedClose }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    resolveResponse = () => json(409, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedClose }),
    );
    await screen.findByText(STRINGS.feedAlready);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );

    // Unmount during resolve must not issue extra GETs.
    const showBtn = screen.getByRole("button", { name: STRINGS.feedShow });
    await vi.waitFor(() =>
      expect(showBtn.hasAttribute("disabled")).toBe(false),
    );
    await fireEvent.click(showBtn);
    await fireEvent.input(await screen.findByLabelText(STRINGS.feedReason), {
      target: { value: "Dismissed" },
    });
    const pending = deferred<Response>();
    resolveResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.feedClose }),
    );
    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
  });
});

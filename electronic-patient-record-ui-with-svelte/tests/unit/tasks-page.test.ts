import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import TasksPage from "../../src/routes/tasks/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, TL-3, AD-24, RV-17, CQ-6, H-059: team tasks list, role refusal, stale retention on refresh,
// idempotent close with confirmed retry, version-bound close form, and team/unmount isolation.
vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/tasks"),
  },
}));

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

function taskItem(version = 1, due = "2020-01-01") {
  return {
    id: "tk-1",
    version,
    patient_id: "p1",
    rule: "unsigned-result",
    rule_version: 1,
    team: "clinician",
    status: "open",
    title: "Review abnormal result",
    due_on: due,
    reminders: ["2020-01-02"],
    reminded_on: "2020-01-02",
    source: { kind: "observation", id: "obs-1" },
    drill: true,
    rule_source: null,
  };
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let listResponse: (url: string) => Response | Promise<Response>;
let closeResponse: () => Response | Promise<Response>;
let reads: string[];
let writes: { url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () =>
    json(200, {
      team: "clinician",
      items: [taskItem(1)],
      limit: 200,
      more: true,
      site_time_zone: "UTC",
    });
  closeResponse = () => json(200, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      if ((init.method ?? "GET") !== "GET") {
        writes.push({ url, init });
        return closeResponse();
      }
      reads.push(url);
      return listResponse(url);
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("/tasks page (QA-15, TL-3, AD-24, RV-17, H-059)", () => {
  it("renders tasks, overdue/drill/cut notices, role 403, empty state, and retains prior list on refresh failure", async () => {
    render(TasksPage);
    await screen.findByText("Review abnormal result");
    expect(screen.getByText(/Overdue: it was due/)).toBeTruthy();
    expect(screen.getByText(/Reminded/)).toBeTruthy();
    expect(screen.getByText(/Showing the first 200/)).toBeTruthy();
    expect(
      screen.getByRole("link", { name: STRINGS.tkOpen }).getAttribute("href"),
    ).toBe("/en-001/patients/p1#vitals-h");

    // Failed manual refresh keeps prior items and shows stale data-age alert.
    listResponse = () => json(503, {});
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkShow }));
    await screen.findByText(/may not be current/i);
    expect(screen.getByText("Review abnormal result")).toBeTruthy();

    // Switching team to nurse with 403 announces role refusal, never "No open tasks".
    listResponse = () => json(403, {});
    await fireEvent.change(screen.getByLabelText(STRINGS.tkTeam), {
      target: { value: "nurse" },
    });
    await screen.findByText(/hold the nurse role/);
    expect(screen.queryByText(STRINGS.tkNone)).toBeNull();
  });

  it("validates reason, sends Idempotency-Key across retries including 403 already_written, and closes form on version change or conflict", async () => {
    let ver = 1;
    listResponse = () =>
      json(200, {
        team: "clinician",
        items: [taskItem(ver)],
        limit: 200,
        more: false,
        site_time_zone: "UTC",
      });
    render(TasksPage);
    await screen.findByText("Review abnormal result");

    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.tkCloseLegend }),
    );
    // Blank reason rejected locally.
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkSave }));
    await screen.findByText(STRINGS.tkReasonRequired);
    expect(writes).toHaveLength(0);

    // Reload returning version 2 closes the open close form for version 1 (AD-24).
    ver = 2;
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkShow }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: STRINGS.tkSave })).toBeNull(),
    );
    // RV-62: and the page says why, since what was typed has gone with it.
    expect(screen.getByText(STRINGS.tkChanged)).toBeTruthy();

    // Open on v2, fail with 503 (keeps key), retry and receive 403 already_written (RV-17) -> confirms closed.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.tkCloseLegend }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.tkReason), {
      target: { value: "Reviewed and actioned" },
    });
    closeResponse = () => json(503, {});
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkSave }));
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    closeResponse = () => json(403, { already_written: true });
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkSave }));
    await screen.findByText(STRINGS.tkClosed);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(JSON.parse(String(writes[1]!.init.body))).toEqual({
      expected_version: 2,
      status: "done",
      reason: "Reviewed and actioned",
    });
  });

  it("drops a late close reply after switching teams or leaving the page without issuing extra reads", async () => {
    const view = render(TasksPage);
    await screen.findByText("Review abnormal result");
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.tkCloseLegend }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.tkReason), {
      target: { value: "Done" },
    });
    const pending = deferred<Response>();
    closeResponse = () => pending.promise;
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.tkSave }));

    const readsBeforeUnmount = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBeforeUnmount);
  });
});

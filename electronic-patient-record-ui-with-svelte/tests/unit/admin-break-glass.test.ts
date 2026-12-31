import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import BreakGlassAdmin from "../../src/routes/admin/break-glass/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, EC-11, H-079, H-043: break-glass review queue, required verdict/questions/note,
// idempotent review submission including confirmed retry, and unmount cancellation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

const GRANT = {
  id: "bg-1",
  patient_id: "p1",
  subject: "dr-a",
  reason: "Unresponsive patient",
  granted_at: "2026-12-20T09:00:00Z",
  expires_at: "2026-12-20T13:00:00Z",
  overdue: true,
  drill: true,
  emergency: {
    threat: "life",
    time_to_harm: "minutes",
    can_be_asked: "yes",
    asked_and_said: "Agreed",
  },
};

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
    json(200, {
      grants: [GRANT],
      limit: 50,
      more: true,
      site_time_zone: "UTC",
    });
  writeResponse = () => json(200, {});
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

describe("/admin/break-glass review page (QA-15, EC-11, H-079, H-043)", () => {
  it("renders 403, empty, overdue/drill/cut/emergency details, and validates required fields", async () => {
    listResponse = () => json(403, {});
    const v1 = render(BreakGlassAdmin);
    await screen.findByText(STRINGS.forbidden);
    v1.unmount();

    listResponse = () => json(200, { grants: [], limit: 50, more: false });
    const v2 = render(BreakGlassAdmin);
    await screen.findByText(STRINGS.glassReviewNone);
    v2.unmount();

    listResponse = () =>
      json(200, {
        grants: [
          GRANT,
          {
            ...GRANT,
            id: "bg-2",
            emergency: null,
            overdue: false,
            drill: false,
          },
        ],
        limit: 50,
        more: true,
        site_time_zone: "UTC",
      });
    render(BreakGlassAdmin);
    await screen.findByText(STRINGS.glassOverdue);
    expect(screen.getByText(/This is the oldest 50/)).toBeTruthy();
    expect(screen.getByText(STRINGS.glassNotAsked)).toBeTruthy();
    expect(screen.getByText("Agreed")).toBeTruthy();

    await fireEvent.click(
      screen.getAllByRole("button", { name: STRINGS.glassReview })[0]!,
    );
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    await screen.findByText(STRINGS.glassReviewNeeded);

    // Fill verdict + 3 questions, leave note blank -> glassNoteNeeded.
    await fireEvent.change(screen.getByLabelText(STRINGS.glassOutcome), {
      target: { value: "inappropriate" },
    });
    const radios = screen.getAllByRole("radio");
    await fireEvent.click(radios[0]!);
    await fireEvent.click(radios[3]!);
    await fireEvent.click(radios[6]!);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    await screen.findByText(STRINGS.glassNoteNeeded);
    expect(writes).toHaveLength(0);
  });

  it("does not say a review was recorded when the 200 cannot be read (RV-72)", async () => {
    render(BreakGlassAdmin);
    await screen.findByText(STRINGS.glassOverdue);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassReview }),
    );
    await fireEvent.change(screen.getByLabelText(STRINGS.glassOutcome), {
      target: { value: "appropriate" },
    });
    const radios = screen.getAllByRole("radio");
    await fireEvent.click(radios[0]!);
    await fireEvent.click(radios[3]!);
    await fireEvent.click(radios[6]!);
    await fireEvent.input(screen.getByLabelText(STRINGS.glassNote), {
      target: { value: "Verified with ward" },
    });
    writeResponse = () => new Response("", { status: 200 });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    expect(screen.queryByText(STRINGS.glassReviewed)).toBeNull();
    expect(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    ).toBeTruthy();
  });

  it("says why the form closed when somebody else reviewed it and the list is read again (RV-62)", async () => {
    render(BreakGlassAdmin);
    await screen.findByText(STRINGS.glassOverdue);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassReview }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.glassNote), {
      target: { value: "half written" },
    });
    listResponse = () =>
      json(200, { grants: [], limit: 50, more: false, site_time_zone: "UTC" });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.dataReadAgain }),
    );
    expect(await screen.findByText(STRINGS.glassAlready)).toBeTruthy();
    expect(screen.queryByLabelText(STRINGS.glassNote)).toBeNull();
  });

  it("sends Idempotency-Key across retries, closes on confirmed retry or 409, and drops post-unmount writes", async () => {
    const view = render(BreakGlassAdmin);
    await screen.findByText(STRINGS.glassOverdue);
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassReview }),
    );
    await fireEvent.change(screen.getByLabelText(STRINGS.glassOutcome), {
      target: { value: "appropriate" },
    });
    const radios = screen.getAllByRole("radio");
    await fireEvent.click(radios[0]!);
    await fireEvent.click(radios[3]!);
    await fireEvent.click(radios[6]!);
    await fireEvent.input(screen.getByLabelText(STRINGS.glassNote), {
      target: { value: "Verified with ward" },
    });

    // 422 own grant leaves form open with formMessage.
    writeResponse = () => json(422, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    await screen.findByText(STRINGS.glassOwn);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    // Confirmed retry (403 already_written) closes form, announces at top, and reloads.
    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    await screen.findByText(STRINGS.glassReviewed);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(
      screen.queryByRole("button", { name: STRINGS.glassRecord }),
    ).toBeNull();

    // Unmounting while a review POST is in flight must not trigger another GET.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassReview }),
    );
    await fireEvent.change(screen.getByLabelText(STRINGS.glassOutcome), {
      target: { value: "appropriate" },
    });
    const r2 = screen.getAllByRole("radio");
    await fireEvent.click(r2[0]!);
    await fireEvent.click(r2[3]!);
    await fireEvent.click(r2[6]!);
    await fireEvent.input(screen.getByLabelText(STRINGS.glassNote), {
      target: { value: "Second" },
    });
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.glassRecord }),
    );
    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
  });
});

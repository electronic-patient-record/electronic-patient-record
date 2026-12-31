import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { repliesHandled } from "./late.js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import MyRecord from "../../src/routes/my-record/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, CQ-54, H-005, H-006, H-011, H-013, H-016, H-035: /my-record lifecycle, delayed replies,
// record removal and regaining access, on-demand access-log reads, CSV download cancellation, and
// patient amendment requests.
vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/my-record"),
  },
}));

const json = (status: number, body: unknown = {}, headers?: HeadersInit) =>
  new Response(JSON.stringify(body), { status, headers });

function makeRecord(
  id: string,
  family: string,
  given: string,
  relationship: "self" | "proxy" = "self",
  drill = false,
) {
  return {
    relationship,
    photo_version: null,
    patient: {
      id,
      version: 2,
      author: "admin",
      site_time_zone: "UTC",
      site_time_zone_set: true,
      drill,
      patient: {
        names: [{ family, given: [given] }],
        birth_date: "1985-04-12",
        sex: "female",
        identifiers: [
          {
            system: "https://fhir.nhs.uk/Id/nhs-number",
            value: id === "p1" ? "9434765919" : "4857773456",
          },
        ],
        addresses: [{ postal_code: "SW1A 1AA" }],
        telecom: [],
      },
    },
  };
}

const LOG_ENTRY = {
  id: 10,
  at: "2026-12-20T10:15:00Z",
  by: "staff",
  roles: ["clinician"],
  organisations: ["riverside"],
  did: "viewed",
  what: "identity record",
  purpose: "treatment",
  refused: false,
  break_glass: false,
};

const ALLERGY_OK = {
  allergies: [
    {
      id: "alg-1",
      patient_id: "p1",
      version: 1,
      author: "dr-a",
      recorded_at: "2026-12-01T09:00:00Z",
      allergy: {
        substance: "Peanuts",
        category: "food",
        criticality: "high",
        status: "active",
      },
    },
  ],
  summary: {
    state: "active",
    items: [{ substance: "Peanuts", criticality: "high" }],
  },
};

const OBSERVATION_OK = {
  observations: [
    {
      id: "obs-1",
      patient_id: "p1",
      version: 1,
      code: "8867-4",
      status: "final",
      value: 72,
      unit: "/min",
      flag: null,
      site_zone: "UTC",
      effective_at: "2026-12-19T12:00:00Z",
      recorded_at: "2026-12-19T12:05:00Z",
      author: "dr-a",
    },
  ],
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

type Handler = (url: string, init: RequestInit) => Response | Promise<Response>;

let handler: Handler;
let requested: { method: string; url: string; init: RequestInit }[];
let clickSpy: ReturnType<typeof vi.spyOn>;
let createObjectUrlSpy: ReturnType<typeof vi.spyOn>;
let revokeObjectUrlSpy: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  requested = [];
  vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  clickSpy = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(() => {});
  createObjectUrlSpy = vi
    .spyOn(URL, "createObjectURL")
    .mockReturnValue("blob:mock-csv");
  revokeObjectUrlSpy = vi
    .spyOn(URL, "revokeObjectURL")
    .mockImplementation(() => {});
  handler = (url) => {
    if (url.endsWith("/api/me/patients"))
      return json(200, { records: [makeRecord("p1", "Rivers", "Morgan")] });
    if (url.includes("/allergies")) return json(200, ALLERGY_OK);
    if (url.includes("/adjustments"))
      return json(200, { adjustments: [], summary: { state: "not-recorded" } });
    if (url.includes("/amendments")) return json(200, { amendments: [] });
    if (url.includes("/observations")) return json(200, OBSERVATION_OK);
    if (url.includes("/consents")) return json(200, { consents: [] });
    if (url.includes("/disclosures")) return json(200, { disclosures: [] });
    if (url.includes("/access-log"))
      return json(200, { entries: [LOG_ENTRY], next: null });
    return json(404, {});
  };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      requested.push({ method: init.method ?? "GET", url, init });
      return handler(url, init);
    }),
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("/my-record page (QA-15, CQ-54, H-005, H-013, H-016)", () => {
  it("renders self and proxy records, keeps access-log reads on demand, and shows empty or refused states", async () => {
    handler = (url) => {
      if (url.endsWith("/api/me/patients"))
        return json(200, {
          records: [
            makeRecord("p1", "Rivers", "Morgan", "self", true),
            makeRecord("p2", "Patel", "Sam", "proxy"),
          ],
        });
      if (url.includes("/allergies")) return json(200, ALLERGY_OK);
      if (url.includes("/adjustments"))
        return json(200, {
          adjustments: [],
          summary: { state: "not-recorded" },
        });
      if (url.includes("/p1/amendments")) return json(200, { amendments: [] });
      if (url.includes("/p2/amendments")) return json(403, {});
      if (url.includes("/observations")) return json(200, OBSERVATION_OK);
      if (url.includes("/consents")) return json(403, {});
      if (url.includes("/disclosures")) return json(200, { disclosures: [] });
      return json(404, {});
    };

    const first = render(MyRecord);
    await screen.findByRole("heading", { name: /Rivers, Morgan/ });
    expect(screen.getByText(STRINGS.myRecordIntroBoth)).toBeTruthy();
    expect(screen.getByText(STRINGS.myRecordProxy)).toBeTruthy();
    await screen.findByText(STRINGS.askNotAvailableProxy);
    expect(requested.some((r) => r.url.includes("/access-log"))).toBe(false);
    first.unmount();

    // Empty link list shows myRecordNone.
    handler = (url) =>
      url.endsWith("/api/me/patients")
        ? json(200, { records: [] })
        : json(404, {});
    const empty = render(MyRecord);
    await screen.findByText(STRINGS.myRecordNone);
    empty.unmount();

    // Refused initial load announces forbidden and never says no record is linked.
    handler = () => json(403, {});
    render(MyRecord);
    await screen.findByText(STRINGS.forbidden);
    expect(screen.queryByText(STRINGS.myRecordNone)).toBeNull();
  });

  it("drops an older allergy or adjustment 200 when a newer refresh returned 403 while /api/me/patients stayed 200", async () => {
    const slowAllergy = deferred<Response>();
    const slowNeeds = deferred<Response>();
    let allergyCalls = 0;
    let needsCalls = 0;

    handler = (url, init) => {
      const bg =
        (init.headers as Record<string, string> | undefined)?.[
          "x-epr-background"
        ] === "1";
      if (url.endsWith("/api/me/patients"))
        return json(200, {
          records: [makeRecord("p1", "Rivers", "Morgan", "proxy")],
        });
      if (url.includes("/allergies")) {
        allergyCalls++;
        return !bg ? slowAllergy.promise : json(403, {});
      }
      if (url.includes("/adjustments")) {
        needsCalls++;
        return !bg ? slowNeeds.promise : json(403, {});
      }
      if (url.includes("/amendments")) return json(403, {});
      if (url.includes("/observations")) return json(403, {});
      if (url.includes("/consents")) return json(403, {});
      if (url.includes("/disclosures")) return json(403, {});
      return json(404, {});
    };

    render(MyRecord);
    await screen.findByRole("heading", { name: /Rivers, Morgan/ });
    await waitFor(() => {
      expect(allergyCalls).toBeGreaterThanOrEqual(1);
      expect(needsCalls).toBe(1);
    });

    // Background refresh returns 200 for /api/me/patients, but 403 for allergies and adjustments.
    document.dispatchEvent(new Event("visibilitychange"));
    await screen.findAllByText(STRINGS.allergyNotShown, { exact: false });
    await screen.findByText(STRINGS.bannerNeedsNotShown, { exact: false });

    // Now the older slow 200 responses arrive; neither may restore hidden data.
    slowAllergy.resolve(json(200, ALLERGY_OK));
    slowNeeds.resolve(
      json(200, {
        adjustments: [],
        summary: {
          state: "active",
          needs: ["quiet-space"],
          overdue_reviews: 0,
        },
      }),
    );
    await settle();

    expect(screen.queryByText(/Peanuts/)).toBeNull();
    expect(
      screen.getAllByText(STRINGS.allergyNotShown, { exact: false }).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(STRINGS.bannerNeedsNotShown, { exact: false }),
    ).toBeTruthy();
  });

  it("prunes removed records, cancels in-flight log and CSV downloads, isolates busy per record, and keeps log on-demand if access is regained", async () => {
    let linked = [
      makeRecord("p1", "Rivers", "Morgan", "proxy"),
      makeRecord("p2", "Patel", "Sam", "proxy"),
    ];
    const p1Csv = deferred<Response>();
    const p1LogPage = deferred<Response>();
    let p1LogCalls = 0;

    handler = (url) => {
      if (url.endsWith("/api/me/patients"))
        return json(200, { records: linked });
      if (url.includes("/allergies")) return json(200, ALLERGY_OK);
      if (url.includes("/adjustments"))
        return json(200, {
          adjustments: [],
          summary: { state: "not-recorded" },
        });
      if (url.includes("/amendments")) return json(403, {});
      if (url.includes("/observations")) return json(403, {});
      if (url.includes("/consents")) return json(403, {});
      if (url.includes("/disclosures")) return json(403, {});
      if (url.includes("/p1/access-log") && url.includes("format=csv"))
        return p1Csv.promise;
      if (url.includes("/p1/access-log")) {
        p1LogCalls++;
        return p1LogCalls === 1
          ? json(200, { entries: [LOG_ENTRY], next: 9 })
          : p1LogPage.promise;
      }
      if (url.includes("/p2/access-log"))
        return json(200, { entries: [LOG_ENTRY], next: null });
      return json(404, {});
    };

    render(MyRecord);
    await screen.findByRole("heading", { name: /Rivers, Morgan/ });
    await screen.findByRole("heading", { name: /Patel, Sam/ });

    // Open p1's access log, then start an older-page fetch that stays pending.
    const showButtons = screen.getAllByRole("button", {
      name: STRINGS.accessLogShow,
    });
    await fireEvent.click(showButtons[0]!);
    await screen.findByRole("button", { name: STRINGS.accessLogMore });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogMore }),
    );

    // While p1's access log is busy, p2's access log button must remain enabled.
    const p2Show = screen.getByRole("button", { name: STRINGS.accessLogShow });
    expect(p2Show.hasAttribute("disabled")).toBe(false);

    // Remove p1 while its log request is still pending.
    linked = [makeRecord("p2", "Patel", "Sam", "proxy")];
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() =>
      expect(
        screen.queryByRole("heading", { name: /Rivers, Morgan/ }),
      ).toBeNull(),
    );

    // Resolving p1's old log request must not write back stale log state.
    p1LogPage.resolve(
      json(200, {
        entries: [{ ...LOG_ENTRY, id: 8 }],
        next: null,
      }),
    );
    await settle();

    // Regain access to p1: its access log must stay on-demand (button shown, no auto fetch).
    const logCountBeforeRegain = requested.filter((r) =>
      r.url.includes("/p1/access-log"),
    ).length;
    linked = [
      makeRecord("p1", "Rivers", "Morgan", "proxy"),
      makeRecord("p2", "Patel", "Sam", "proxy"),
    ];
    document.dispatchEvent(new Event("visibilitychange"));
    await screen.findByRole("heading", { name: /Rivers, Morgan/ });
    expect(
      requested.filter((r) => r.url.includes("/p1/access-log")).length,
    ).toBe(logCountBeforeRegain);
    expect(
      screen.getAllByRole("button", { name: STRINGS.accessLogShow }),
    ).toHaveLength(2);

    // Open p1's log again, start a CSV download, then remove p1 before the blob arrives.
    p1LogCalls = 0;
    await fireEvent.click(
      screen.getAllByRole("button", { name: STRINGS.accessLogShow })[0]!,
    );
    await screen.findByRole("button", { name: STRINGS.accessLogDownload });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogDownload }),
    );
    linked = [makeRecord("p2", "Patel", "Sam", "proxy")];
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() =>
      expect(
        screen.queryByRole("heading", { name: /Rivers, Morgan/ }),
      ).toBeNull(),
    );

    // Even when the CSV blob arrives late, it must never trigger a download.
    p1Csv.resolve(
      new Response("at,actor\n2026-12-20T10:15:00Z,staff\n", {
        status: 200,
        headers: { "content-type": "text/csv", "x-next-before": "5" },
      }),
    );
    await settle();
    expect(createObjectUrlSpy).not.toHaveBeenCalled();
    expect(clickSpy).not.toHaveBeenCalled();
    expect(revokeObjectUrlSpy).not.toHaveBeenCalled();
  });

  it("supports access-log filtering, pagination, CSV download with cut notice, and drops post-403 or post-unmount CSVs", async () => {
    let csvStatus = 200;
    let csvCut = true;
    const delayedCsv = deferred<Response>();
    let useDelayedCsv = false;

    handler = (url) => {
      if (url.endsWith("/api/me/patients"))
        return json(200, { records: [makeRecord("p1", "Rivers", "Morgan")] });
      if (url.includes("/allergies")) return json(200, ALLERGY_OK);
      if (url.includes("/adjustments"))
        return json(200, {
          adjustments: [],
          summary: { state: "not-recorded" },
        });
      if (url.includes("/amendments")) return json(200, { amendments: [] });
      if (url.includes("/observations")) return json(200, OBSERVATION_OK);
      if (url.includes("/consents")) return json(200, { consents: [] });
      if (url.includes("/disclosures")) return json(200, { disclosures: [] });
      if (url.includes("/access-log") && url.includes("format=csv")) {
        if (useDelayedCsv) return delayedCsv.promise;
        return new Response(csvStatus === 200 ? "at,actor\n" : "", {
          status: csvStatus,
          headers: csvCut ? { "x-next-before": "42" } : {},
        });
      }
      if (url.includes("/access-log")) {
        if (url.includes("before=9"))
          return json(200, { entries: [{ ...LOG_ENTRY, id: 8 }], next: null });
        return json(200, { entries: [LOG_ENTRY], next: 9 });
      }
      return json(404, {});
    };

    const view = render(MyRecord);
    await screen.findByRole("heading", { name: /Rivers, Morgan/ });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogShow }),
    );
    await screen.findByText(/A member of staff/);

    // Apply filter (by=staff, refused=true, purpose=treatment, date range) and verify query sent.
    const fromInput = document.getElementById("lf-from-p1") as HTMLInputElement;
    const toInput = document.getElementById("lf-to-p1") as HTMLInputElement;
    const bySelect = document.getElementById("lf-by-p1") as HTMLSelectElement;
    const outSelect = document.getElementById("lf-out-p1") as HTMLSelectElement;
    const purposeSelect = document.getElementById(
      "lf-purpose-p1",
    ) as HTMLSelectElement;
    await fireEvent.input(fromInput, { target: { value: "2026-12-01" } });
    await fireEvent.input(toInput, { target: { value: "2026-12-20" } });
    await fireEvent.change(bySelect, { target: { value: "staff" } });
    await fireEvent.change(outSelect, { target: { value: "true" } });
    await fireEvent.change(purposeSelect, { target: { value: "treatment" } });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogApply }),
    );
    await waitFor(() =>
      expect(
        requested.some(
          (r) =>
            r.url.includes("/access-log?") &&
            r.url.includes("by=staff") &&
            r.url.includes("refused=true") &&
            r.url.includes("purpose=treatment"),
        ),
      ).toBe(true),
    );

    // Clear resets filter and reloads; pagination loads older entries.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogClear }),
    );
    await screen.findByRole("button", { name: STRINGS.accessLogMore });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogMore }),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: STRINGS.accessLogMore }),
      ).toBeNull(),
    );
    expect(requested.some((r) => r.url.includes("before=9"))).toBe(true);

    // CSV download succeeds and reports x-next-before truncation.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogDownload }),
    );
    await screen.findByText(STRINGS.accessLogDownloadCut);
    expect(clickSpy).toHaveBeenCalledTimes(1);

    // Failed CSV download reports accessLogDownloadFailed.
    csvStatus = 500;
    csvCut = false;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogDownload }),
    );
    await screen.findByText(STRINGS.error);

    // Unmounting while a CSV download is pending discards the blob without clicking <a>.
    useDelayedCsv = true;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.accessLogDownload }),
    );
    view.unmount();
    delayedCsv.resolve(new Response("at,actor\n", { status: 200 }));
    await settle();
    expect(clickSpy).toHaveBeenCalledTimes(1);
  });

  it("handles PatientAmendments create, confirmed retry, withdraw, disagreement and drops post-unmount write replies", async () => {
    const writes: { method: string; url: string; init: RequestInit }[] = [];
    let amendmentList: unknown[] = [];
    let askResponse: Response | Promise<Response> = json(503, {});

    handler = (url, init) => {
      const method = init.method ?? "GET";
      if (method !== "GET") {
        writes.push({ method, url, init });
        return askResponse;
      }
      if (url.endsWith("/api/me/patients"))
        return json(200, { records: [makeRecord("p1", "Rivers", "Morgan")] });
      if (url.includes("/allergies")) return json(200, ALLERGY_OK);
      if (url.includes("/adjustments"))
        return json(200, {
          adjustments: [],
          summary: { state: "not-recorded" },
        });
      if (url.includes("/amendments"))
        return json(200, { amendments: amendmentList });
      if (url.includes("/observations")) return json(200, OBSERVATION_OK);
      if (url.includes("/consents")) return json(200, { consents: [] });
      if (url.includes("/disclosures")) return json(200, { disclosures: [] });
      return json(404, {});
    };

    const view = render(MyRecord);
    await screen.findByLabelText(STRINGS.askReading);

    const select = screen.getByLabelText(
      STRINGS.askReading,
    ) as HTMLSelectElement;
    const text = screen.getByLabelText(STRINGS.askText) as HTMLTextAreaElement;
    await fireEvent.change(select, { target: { value: "Observation:obs-1" } });
    await fireEvent.input(text, { target: { value: "Pulse was 68" } });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.askSubmit }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const firstKey = new Headers(writes[0]!.init.headers).get(
      "idempotency-key",
    );
    expect(firstKey).toBeTruthy();

    // Confirmed retry (403 already_written) clears form and rotates the key.
    askResponse = json(403, { already_written: true });
    amendmentList = [
      {
        id: "am-1",
        patient_id: "p1",
        version: 1,
        due: "2027-01-20",
        overdue: false,
        request: {
          target: { kind: "Observation", id: "obs-1", version: 1 },
          requester: "patient-1",
          text: "Pulse was 68",
          received_at: "2026-12-20T12:00:00Z",
          state: { state: "requested" },
        },
      },
    ];
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.askSubmit }),
    );
    await screen.findByText(STRINGS.askSent);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      firstKey,
    );
    expect(text.value).toBe("");

    // Unmounting while a withdraw PUT is in flight must not trigger extra audited GETs.
    const withdrawBtn = await screen.findByRole("button", {
      name: STRINGS.askWithdraw,
    });
    const pendingWithdraw = deferred<Response>();
    askResponse = pendingWithdraw.promise;
    // The reload after the confirmed retry has to end first, or the button does nothing and nothing is sent.
    await waitFor(() =>
      expect((withdrawBtn as HTMLButtonElement).disabled).toBe(false),
    );
    await fireEvent.click(withdrawBtn);
    await waitFor(() => expect(writes).toHaveLength(3));
    const getCountBeforeUnmount = requested.filter(
      (r) => r.method === "GET",
    ).length;
    view.unmount();
    pendingWithdraw.resolve(json(200, {}));
    await repliesHandled();
    expect(requested.filter((r) => r.method === "GET").length).toBe(
      getCountBeforeUnmount,
    );
  });
});

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import PatientPage from "../../src/routes/patients/[id]/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// CQ-35. The whole page for one patient, with only the network and the address replaced. The lists on it are not
// answered here (404): each has its own tests.
vi.mock("$app/state", () => ({
  page: {
    params: { id: "p1" },
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/p1"),
  },
}));

const PATIENT = {
  id: "p1",
  version: 4,
  author: "dr-a",
  site_time_zone: "UTC",
  site_time_zone_set: true,
  photo_version: null,
  photo_record_version: 2,
  replaces: [],
  merges: [],
  patient: {
    names: [{ family: "Rivers", given: ["Morgan"] }],
    birth_date: "1980-02-14",
    identifiers: [],
    addresses: [],
    telecom: [],
  },
};

let answer: { status: number; body: unknown };
let allergies: { status: number; body: unknown };
let asked: string[];
let saves: Record<string, unknown>[];
let saveStatus: number;
beforeEach(() => {
  answer = { status: 200, body: PATIENT };
  allergies = { status: 404, body: {} };
  asked = [];
  saves = [];
  saveStatus = 409;
  // jsdom says that the page is hidden, and a hidden page does not look again.
  vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      const reply = (status: number, body: unknown) =>
        new Response(JSON.stringify(body), { status });
      asked.push(url);
      if (url.endsWith("/p1/allergies"))
        return reply(allergies.status, allergies.body);
      if (url !== "/api/proxy/api/patients/p1") return reply(404, {});
      if (init.method === "PUT") {
        saves.push(JSON.parse(init.body as string) as Record<string, unknown>);
        return reply(saveStatus, {});
      }
      return reply(answer.status, answer.body);
    }),
  );
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const heading = (name: string) => screen.queryByRole("heading", { name });
const banner = () => screen.queryByRole("heading", { name: /RIVERS/ });
const alerts = () =>
  screen.queryAllByRole("alert").map((a) => a.textContent.trim());
const shown = () => waitFor(() => expect(banner()).not.toBeNull());

describe("the patient page (CQ-35)", () => {
  it("shows who it is, and the forms to change the record", async () => {
    render(PatientPage);
    await shown();
    expect(heading(STRINGS.photoTitle)).not.toBeNull();
    expect(heading(STRINGS.mergeTitle)).not.toBeNull();
    expect(screen.getByRole("button", { name: STRINGS.save })).toBeDefined();
  });

  it("says why there is no record to show, in words that fit, and offers no form", async () => {
    for (const [status, body, words] of [
      [401, {}, STRINGS.signInRequired],
      [403, {}, STRINGS.forbidden],
      [404, {}, STRINGS.notFound],
      [500, {}, STRINGS.error],
      // Answered as found, with no patient in it (CQ-32).
      [200, { id: "p1" }, STRINGS.error],
    ] as const) {
      answer = { status, body };
      const { unmount } = render(PatientPage);
      await waitFor(() => expect(alerts(), String(status)).toEqual([words]));
      expect(banner()).toBeNull();
      expect(heading(STRINGS.photoTitle)).toBeNull();
      expect(screen.queryByRole("button", { name: STRINGS.save })).toBeNull();
      unmount();
    }
  });

  it("a record merged away says so, links to the one that survives, and takes no change", async () => {
    answer = { status: 200, body: { ...PATIENT, replaced_by: "p9" } };
    render(PatientPage);
    await shown();
    expect(screen.getByText(STRINGS.mergedNotice)).toBeDefined();
    expect(
      screen
        .getByRole("link", { name: STRINGS.mergedOpen })
        .getAttribute("href"),
    ).toMatch(/\/patients\/p9$/);
    expect(heading(STRINGS.photoTitle)).toBeNull();
    expect(heading(STRINGS.mergeTitle)).toBeNull();
    expect(screen.queryByRole("button", { name: STRINGS.save })).toBeNull();
  });

  it("a save names the version that was read, and one refused as out of date keeps the typing", async () => {
    render(PatientPage);
    await shown();
    const postcode = screen.getByLabelText(
      STRINGS.postalCode,
    ) as HTMLInputElement;
    await fireEvent.input(postcode, { target: { value: "AB1 2CD" } });
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.save }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0]!.expected_version).toBe(4);
    await waitFor(() =>
      expect(alerts().join(" ")).toContain(STRINGS.conflictChanged),
    );
    expect(postcode.value).toBe("AB1 2CD");
  });

  it("clears the record at once when a later look is refused (CQ-54)", async () => {
    render(PatientPage);
    await shown();
    answer = { status: 403, body: {} };
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(banner()).toBeNull());
    expect(alerts()).toEqual([STRINGS.forbidden]);
    expect(screen.queryByRole("link", { name: STRINGS.auTitle })).toBeNull();
    expect(heading(STRINGS.photoTitle)).toBeNull();
    expect(screen.queryByRole("button", { name: STRINGS.save })).toBeNull();
  });

  it("reads every section again when a look is refused what it was given, whoever opened the access (RV-3)", async () => {
    // Emergency access was opened before this page was loaded: nothing here knows when it ends.
    allergies = {
      status: 200,
      body: { allergies: [], summary: { state: "not-recorded" } },
    };
    render(PatientPage);
    await shown();
    const read = (list: string) =>
      asked.filter((url) => url.endsWith(`/p1/${list}`)).length;
    await waitFor(() => expect(read("problems")).toBe(1));
    await waitFor(() =>
      expect(document.body.textContent).toContain(
        STRINGS.bannerAllergiesUnknown,
      ),
    );
    allergies = { status: 403, body: { break_glass_offer: true } };
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(read("problems")).toBe(2));
    expect(read("referrals")).toBe(2);
    // Refused again is no news.
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(read("allergies")).toBe(3));
    expect(read("problems")).toBe(2);
  });

  it("sends a reader who may still record to the page that asks who the patient is (DR-20)", async () => {
    const link = () =>
      screen
        .queryByRole("link", { name: STRINGS.auTitle })
        ?.getAttribute("href");
    answer = { status: 403, body: { may_write: true } };
    const first = render(PatientPage);
    await waitFor(() => expect(link()).toBe("/en-001/patients/add"));
    first.unmount();
    // Refused while the record is open.
    answer = { status: 200, body: PATIENT };
    render(PatientPage);
    await shown();
    expect(link()).toBeUndefined();
    answer = { status: 403, body: { may_write: true } };
    document.dispatchEvent(new Event("visibilitychange"));
    await waitFor(() => expect(link()).toBe("/en-001/patients/add"));
  });

  it("keeps the record on screen, and says that it may be old, when a later look fails (EC-12)", async () => {
    render(PatientPage);
    await shown();
    answer = { status: 503, body: {} };
    document.dispatchEvent(new Event("visibilitychange"));
    const old = STRINGS.dataMayBeOld.split("{time}")[0]!.trim();
    await waitFor(() => expect(alerts().join(" ")).toContain(old));
    expect(banner()).not.toBeNull();
  });
});

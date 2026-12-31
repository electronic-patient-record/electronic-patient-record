import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AddPage from "../../src/routes/patients/add/+page.svelte";
import { setDefaultPurpose } from "../../src/lib/api";
import { STRINGS } from "../../src/lib/strings";
import { repliesHandled } from "./late.js";

// DR-20, H-107, H-108: adding to the record of a patient whom no search finds. Only the network is replaced.
vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/add"),
  },
}));

const MATCH = {
  result: "match",
  id: "p1",
  site_time_zone: "UTC",
  site_time_zone_set: true,
};
let confirmed: { status: number; body: unknown };
let read: { status: number; body: unknown };
let lists: { status: number; body: unknown } | null;
let sent: { method: string; url: string; body: unknown; purpose?: string }[];
beforeEach(() => {
  confirmed = { status: 200, body: MATCH };
  read = { status: 403, body: { may_write: true } };
  lists = null;
  sent = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      const reply = ({ status, body }: { status: number; body: unknown }) =>
        new Response(JSON.stringify(body), { status });
      if (method === "GET")
        return reply(lists && !url.endsWith("/p1") ? lists : read);
      sent.push({
        method,
        url,
        body: JSON.parse(String(init?.body)),
        purpose: (init?.headers as Record<string, string>)["x-purpose-of-use"],
      });
      return url.endsWith("/confirm")
        ? reply(confirmed)
        : reply({
            status: 201,
            body: { id: "e1", version: 1, withheld: "refusal-of-disclosure" },
          });
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
async function check(number = "943 476 5919") {
  await type(STRINGS.family, "Rivers");
  await type(STRINGS.given, "Morgan");
  await type(STRINGS.birthDate, "1980-02-14");
  await type(STRINGS.nationalNumber, number);
  await press(STRINGS.auCheck);
}
const forms = () => document.querySelectorAll("form").length;

describe("adding to a record that the reader may not see", () => {
  it("asks for all four, and sends nothing before they are there", async () => {
    render(AddPage);
    await check(" ");
    screen.getByText(STRINGS.auMissing);
    expect(sent).toEqual([]);
  });

  it("says no match and no more, whatever the reason, and offers no form", async () => {
    confirmed.body = { result: "no_match" };
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auNoMatch);
    expect(sent.map((s) => s.body)).toEqual([
      {
        family: "Rivers",
        given: "Morgan",
        birth_date: "1980-02-14",
        identifier: "https://fhir.nhs.uk/Id/nhs-number|9434765919",
      },
    ]);
    expect(forms()).toBe(1);
    expect(document.body.textContent).not.toContain(STRINGS.auMatch);
  });

  it("asks as treatment whatever the picker says, since the service answers for nothing else (RV-1)", async () => {
    setDefaultPurpose("operations");
    try {
      render(AddPage);
      await check();
      await screen.findByText(STRINGS.auMatch);
      expect(sent.map((s) => s.purpose)).toEqual(["treatment"]);
    } finally {
      setDefaultPurpose(undefined);
    }
  });

  it("says that allergies and refusals of treatment could not be read, where their forms would be (RV-5)", async () => {
    lists = { status: 503, body: {} };
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auMatch);
    await screen.findByText(STRINGS.allergyLoadFailed, { exact: false });
    await screen.findByText(STRINGS.refusalLoadFailed, { exact: false });
  });

  it("offers the forms on a match, shows only what was typed, and records an allergy", async () => {
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auMatch);
    screen.getByText("Rivers");
    // Every section says that something may be recorded already, and none says that there is nothing.
    await waitFor(() =>
      expect(
        screen.getAllByText(STRINGS.writeUnseen).length,
      ).toBeGreaterThanOrEqual(10),
    );
    expect(screen.queryByText(STRINGS.allergyNone)).toBeNull();
    // Nothing that changes who the patient is, or joins records.
    for (const name of [STRINGS.identityEdit, STRINGS.mergeTitle])
      expect(screen.queryByRole("heading", { name })).toBeNull();
    await type(STRINGS.allergySubstance, "penicillin");
    await press(STRINGS.allergyAdd);
    await waitFor(() =>
      expect(sent.at(-1)).toMatchObject({
        method: "POST",
        url: "/api/proxy/api/patients/p1/allergies",
        body: { allergy: { substance: "penicillin" } },
      }),
    );
    await screen.findByText(STRINGS.allergySaved);
    // The id is in no address and no storage.
    expect(location.href).not.toContain("p1");
    expect(JSON.stringify({ ...localStorage, ...sessionStorage })).not.toMatch(
      /p1|Rivers|9434765919/,
    );
  });

  it("leaves nothing of one patient when the next is checked", async () => {
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auMatch);
    await press(STRINGS.auAnother);
    expect(document.body.textContent).not.toContain("Rivers");
    expect(forms()).toBe(1);
    expect(
      (screen.getByLabelText(STRINGS.family) as HTMLInputElement).value,
    ).toBe("");
  });

  it("opens the record instead for somebody who may read it", async () => {
    read = {
      status: 200,
      body: {
        id: "p1",
        version: 1,
        author: "a",
        patient: { names: [], identifiers: [], addresses: [], telecom: [] },
      },
    };
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auReadable, { exact: false });
    expect(
      screen.getByRole("link", { name: STRINGS.open }).getAttribute("href"),
    ).toBe("/en-001/patients/p1");
    expect(forms()).toBe(0);
  });

  it.each([
    [500, {}, STRINGS.error],
    [200, { result: "perhaps" }, STRINGS.error],
    [403, {}, STRINGS.forbidden],
  ])("offers no form when the answer is %i %j", async (status, body, words) => {
    confirmed = { status, body };
    render(AddPage);
    await check();
    await screen.findByText(words);
    expect(forms()).toBe(1);
    expect(document.body.textContent).not.toContain(STRINGS.auMatch);
  });

  it("offers no form when nobody can say whether the record may be written", async () => {
    read = { status: 403, body: {} };
    render(AddPage);
    await check();
    await screen.findByText(STRINGS.forbidden);
    expect(forms()).toBe(1);
  });

  it("drops a late blind refusal reply after Another patient without starting extra audited reads", async () => {
    let finishWrite!: (r: Response) => void;
    let getsAfterAnother = 0;
    let left = false;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        const method = init?.method ?? "GET";
        if (method === "GET") {
          if (left) getsAfterAnother++;
          return new Response(JSON.stringify(read.body), {
            status: read.status,
          });
        }
        if (url.endsWith("/confirm"))
          return new Response(JSON.stringify(confirmed.body), {
            status: confirmed.status,
          });
        return new Promise<Response>((done) => (finishWrite = done));
      }),
    );

    render(AddPage);
    await check();
    await screen.findByText(STRINGS.auMatch);
    await fireEvent.input(await screen.findByLabelText(STRINGS.rfWhat), {
      target: { value: "Blood" },
    });
    await fireEvent.change(screen.getByLabelText(STRINGS.rfKind), {
      target: { value: "reported" },
    });
    await fireEvent.click(
      screen.getAllByRole("button", { name: STRINGS.rfNotKnownRest })[0]!,
    );
    await press(STRINGS.rfRecord);
    await waitFor(() => expect(finishWrite).toBeTruthy());

    await press(STRINGS.auAnother);
    // The same patient again, so that the page has someone whose lists a late reply could read once more.
    await check();
    await screen.findByText(STRINGS.auMatch);
    await screen.findByLabelText(STRINGS.rfWhat);
    await repliesHandled();
    left = true;
    finishWrite(
      new Response(
        JSON.stringify({
          id: "rf-1",
          version: 1,
          withheld: "refusal-of-disclosure",
        }),
        { status: 201 },
      ),
    );
    await repliesHandled();
    expect(getsAfterAnother).toBe(0);
  });
});

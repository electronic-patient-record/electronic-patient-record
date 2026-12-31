import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { page } from "$app/state";
import Access from "../../src/routes/patients/[id]/access/+page.svelte";
import { STRINGS } from "../../src/lib/strings";
import { loadConsents, loadRelationships } from "#lib/access.js";
import { readPatient } from "#lib/patient.js";
import { repliesHandled, watched } from "./late.js";

vi.mock("#lib/access.js", async (original) => {
  const actual = await original<typeof import("#lib/access.js")>();
  return {
    ...actual,
    loadRelationships: vi.fn(actual.loadRelationships),
    loadConsents: vi.fn(actual.loadConsents),
  };
});
vi.mock("#lib/patient.js", async (original) => {
  const actual = await original<typeof import("#lib/patient.js")>();
  return { ...actual, readPatient: vi.fn(actual.readPatient) };
});

// CQ-6. Keep the same page mounted across a change of patient.
vi.mock("$app/state", async () => {
  const { SvelteMap } = await import("svelte/reactivity");
  const route = new SvelteMap<string, string>();
  return {
    page: {
      data: { locale: "en-001" },
      params: {
        get id() {
          return route.get("id");
        },
        set id(value: string) {
          route.set("id", value);
        },
      },
    },
  };
});

const response = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });
const relationship = (version: number) => ({
  id: "rel",
  patient_id: "p1",
  version,
  author: "admin",
  relationship: {
    subject: "reader-" + version,
    kind: "care-team",
    status: "active",
  },
});
const consent = (version: number) => ({
  id: "decision",
  patient_id: "merged",
  version,
  author: "admin",
  from_merged_record: true,
  consent: {
    kind: "general",
    status: "active",
    writing_explained: "no",
    provisions: [
      {
        effect: "deny",
        actors: ["reader-" + version],
        purposes: [],
        resources: [],
        labels: [],
      },
    ],
  },
});
const root = "/api/proxy/api/patients/";
let version: number;
let listStatus: number;
let reads: string[];
let writes: { url: string; init: RequestInit }[];
let reply: (answer: Response) => void;
beforeEach(() => {
  page.params.id = "p1";
  version = 1;
  listStatus = 200;
  reads = [];
  writes = [];
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    if (init.method !== "GET") {
      writes.push({ url, init });
      return new Promise<Response>((done) => (reply = done));
    }
    reads.push(url);
    if (url.endsWith("/relationships"))
      return response(listStatus, { relationships: [relationship(version)] });
    if (url.endsWith("/consents"))
      return response(listStatus, { consents: [consent(version)] });
    return response(404);
  });
});
afterEach(() => vi.unstubAllGlobals());

const input = (id: string) => document.getElementById(id) as HTMLInputElement;
const fill = (id: string, value: string) =>
  fireEvent.input(input(id), { target: { value } });
const select = (id: string, value: string) =>
  fireEvent.change(input(id), { target: { value } });
const click = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const submit = (id: string) => fireEvent.submit(input(id).form!);
async function finish(status: number, body: unknown = {}) {
  reply(response(status, body));
  await new Promise((done) => setTimeout(done, 0));
}
async function ready() {
  await waitFor(() => {
    expect(input("r-subject")).toBeTruthy();
    expect(input("c-why")).toBeTruthy();
  });
}
async function visit(id: string) {
  page.params.id = id;
  await waitFor(() => expect(reads).toContain(root + id + "/relationships"));
  await ready();
}
async function open() {
  const view = render(Access);
  await ready();
  return view;
}

it("starts each patient with the original relationship kind and proxy choices", async () => {
  await open();
  await select("r-kind", "proxy");
  await select("r-basis", "deputyship");
  await fill("r-subject", "previous");
  await fireEvent.click(screen.getByLabelText(STRINGS.proxyScopes.identity));
  await visit("p2");
  expect(input("r-kind").value).toBe("care-team");
  expect(input("r-subject").value).toBe("");
  await select("r-kind", "proxy");
  expect(input("r-basis").value).toBe("parental-responsibility");
  expect(
    (screen.getByLabelText(STRINGS.proxyScopes.identity) as HTMLInputElement)
      .checked,
  ).toBe(false);
});

it.each([
  [
    "relationship",
    "p1/relationships",
    201,
    async () => {
      await fill("r-subject", "first");
      await submit("r-subject");
    },
  ],
  [
    "consent",
    "p1/consents",
    201,
    async () => {
      await select("c-told", "no");
      await submit("c-why");
    },
  ],
  [
    "ending",
    "p1/relationships/rel",
    200,
    async () => {
      await click(STRINGS.relEnd_);
      await submit("r-end-why");
    },
  ],
  [
    "withdrawal",
    "merged/consents/decision",
    200,
    async () => {
      await click(STRINGS.consentWithdraw);
      await submit("c-change-why");
    },
  ],
  [
    "explanation",
    "merged/consents/decision",
    409,
    async () => {
      await click(STRINGS.consentToldNow);
    },
  ],
] as const)(
  "ignores a late %s answer even on returning to the original patient",
  async (_, path, status, send) => {
    await open();
    await send();
    expect(writes.map((w) => w.url)).toEqual([root + path]);
    await visit("p2");
    reads = [];
    await visit("p1");
    await fill("r-subject", "next reader");
    await fill("c-why", "new decision");
    const count = reads.length;
    await finish(status);
    expect(reads).toHaveLength(count);
    expect(input("r-subject").value).toBe("next reader");
    expect(input("c-why").value).toBe("new decision");
    expect(screen.queryByRole("status")).toBeNull();
  },
);

it("does not issue an audited list read after leaving the page", async () => {
  const view = await open();
  await click(STRINGS.consentToldNow);
  view.unmount();
  const count = reads.length;
  await finish(200);
  expect(reads).toHaveLength(count);
});

it("drops in-flight reads when leaving the access page for the same patient", async () => {
  const later = <T>() => {
    let resolve!: (value: T) => void;
    const promise = new Promise<T>((done) => (resolve = done));
    return { promise, resolve };
  };
  const person = later<Awaited<ReturnType<typeof readPatient>>>();
  const links = later<Awaited<ReturnType<typeof loadRelationships>>>();
  const permits = later<Awaited<ReturnType<typeof loadConsents>>>();
  vi.mocked(readPatient).mockReturnValueOnce(person.promise);
  vi.mocked(loadRelationships).mockReturnValueOnce(links.promise);
  vi.mocked(loadConsents).mockReturnValueOnce(permits.promise);
  const view = render(Access);
  await waitFor(() => expect(loadConsents).toHaveBeenCalled());
  view.unmount();
  // A page that has gone does not look at what comes back: the words on it could not show either way.
  const looked = [vi.fn(), vi.fn(), vi.fn()];
  const late = <T>(at: number) =>
    watched({ status: 404, body: null }, looked[at]!) as unknown as T;
  person.resolve(late(0));
  links.resolve(late(1));
  permits.resolve(late(2));
  await repliesHandled();
  for (const reply of looked) expect(reply).not.toHaveBeenCalled();
});

it.each([
  [STRINGS.relEnd_, "r-end-why", "r-subject"],
  [STRINGS.consentWithdraw, "c-change-why", "c-why"],
  [STRINGS.consentMistake, "c-change-why", "c-why"],
] as const)(
  "requires a fresh choice for %s after a version conflict",
  async (action, reason, draft) => {
    await open();
    await fill(draft, "unrelated draft");
    await click(action);
    await fill(reason, "old reason");
    await submit(reason);
    expect(JSON.parse(String(writes[0].init.body))).toMatchObject({
      expected_version: 1,
      reason: "old reason",
    });
    version = 2;
    await finish(409);
    expect(screen.getByText(STRINGS.accessChanged)).toBeTruthy();
    expect(input(reason)).toBeNull();
    expect(input(draft).value).toBe("unrelated draft");
    await click(action);
    expect(input(reason).value).toBe("");
    await fill(reason, "new reason");
    await submit(reason);
    expect(JSON.parse(String(writes[1].init.body))).toMatchObject({
      expected_version: 2,
      reason: "new reason",
    });
    await finish(200);
    expect(input(reason)).toBeNull();
    expect(screen.getByText(STRINGS.accessSaved)).toBeTruthy();
  },
);

it("closes a pending withdrawal when recording an explanation changes the consent", async () => {
  await open();
  await click(STRINGS.consentWithdraw);
  await fill("c-change-why", "for the old version");
  await click(STRINGS.consentToldNow);
  expect(JSON.parse(String(writes[0].init.body))).toMatchObject({
    expected_version: 1,
    consent: { writing_explained: "yes" },
  });
  version = 2;
  await finish(200);
  expect(input("c-change-why")).toBeNull();
});

it("keeps an unrelated pending reason when the same entry is still current", async () => {
  await open();
  await click(STRINGS.relEnd_);
  await fill("r-end-why", "keep this");
  await fill("r-subject", "new reader");
  await submit("r-subject");
  await finish(201);
  expect(input("r-end-why").value).toBe("keep this");
  expect(input("r-subject").value).toBe("");
});

it.each([
  [STRINGS.relEnd_, "r-end-why", "r-subject"],
  [STRINGS.consentMistake, "c-change-why", "c-why"],
] as const)(
  "removes %s and its previous list when a reload finds no record",
  async (action, reason, draft) => {
    await open();
    await click(action);
    await submit(reason);
    listStatus = 404;
    await finish(409);
    expect(screen.getByText(STRINGS.notFound)).toBeTruthy();
    expect(input(reason)).toBeNull();
    expect(input(draft)).toBeNull();
    expect(screen.queryByRole("button", { name: action })).toBeNull();
  },
);

function key(index: number) {
  return new Headers(writes[index].init.headers).get("idempotency-key");
}

it.each([
  ["relationship", "r-subject"],
  ["consent", "c-why"],
] as const)(
  "keeps the %s draft on failure and retires its key when the service confirms a retry",
  async (_, field) => {
    await open();
    const fillDraft = async (name: string) => {
      await fill(field, name);
      if (field === "c-why") await select("c-told", "yes");
    };
    await fillDraft("first");
    await submit(field);
    await finish(503);
    expect(screen.getByText(STRINGS.saveUnknown)).toBeTruthy();
    expect(input(field).value).toBe("first");
    expect(key(0)).toBeTruthy();
    await submit(field);
    await finish(403);
    expect(screen.getByText(STRINGS.forbidden)).toBeTruthy();
    expect(input(field).value).toBe("first");
    expect(key(1)).toBe(key(0));
    await submit(field);
    expect(key(2)).toBe(key(0));
    expect(writes[2].init.body).toBe(writes[0].init.body);
    await finish(403, { already_written: true });
    expect(screen.getByText(STRINGS.accessSaved)).toBeTruthy();
    expect(input(field).value).toBe("");
    if (field === "c-why") expect(input("c-told").value).toBe("");
    await fillDraft("second");
    await submit(field);
    expect(key(3)).toBeTruthy();
    expect(key(3)).not.toBe(key(0));
    expect(writes[3].init.body).not.toBe(writes[0].init.body);
    await finish(201);
    expect(input(field).value).toBe("");
  },
);

it.each([
  ["relationship", "r-subject"],
  ["consent", "c-why"],
] as const)(
  "does not say a %s was saved when the 201 cannot be read (RV-72)",
  async (_, field) => {
    await open();
    await fill(field, "first");
    if (field === "c-why") await select("c-told", "yes");
    await submit(field);
    await finish(201, null);
    expect(screen.getByText(STRINGS.saveUnknown)).toBeTruthy();
    expect(screen.queryByText(STRINGS.accessSaved)).toBeNull();
    expect(input(field).value).toBe("first");
    await submit(field);
    expect(key(1)).toBe(key(0));
    await finish(201);
    expect(input(field).value).toBe("");
  },
);

it.each([
  [STRINGS.relEnd_, "r-end-why"],
  [STRINGS.consentWithdraw, "c-change-why"],
] as const)(
  "keeps the %s form when the 200 cannot be read (RV-72)",
  async (action, reason) => {
    await open();
    await click(action);
    await fill(reason, "why");
    await submit(reason);
    await finish(200, null);
    expect(screen.getByText(STRINGS.saveUnknown)).toBeTruthy();
    expect(screen.queryByText(STRINGS.accessSaved)).toBeNull();
    expect(input(reason).value).toBe("why");
  },
);

it("retains a separate consent retry while a relationship is created", async () => {
  await open();
  await select("c-told", "no");
  await fill("c-why", "my reason");
  await submit("c-why");
  await finish(503);
  await fill("r-subject", "reader");
  await submit("r-subject");
  await finish(201);
  expect(input("c-why").value).toBe("my reason");
  await submit("c-why");
  expect(key(0)).not.toBe(key(1));
  expect(key(0)).toBe(key(2));
  expect(writes[2].init.body).toBe(writes[0].init.body);
  await finish(201);
});

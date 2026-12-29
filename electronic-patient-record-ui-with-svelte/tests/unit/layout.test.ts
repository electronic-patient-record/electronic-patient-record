import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { reroute } from "../../src/hooks";
import { load as server } from "../../src/routes/+layout.server";
import { load as client } from "../../src/routes/+layout";
import Layout from "../../src/routes/+layout.svelte";
import { STRINGS } from "../../src/lib/strings";
import { setLocaleSource } from "../../src/lib/i18n";
import { THEME_COOKIE } from "../../src/lib/theme";

type Move = { to: { url: URL }; willUnload: boolean; cancel: () => void };
const kit = vi.hoisted(() => ({
  env: { EPR_ENVIRONMENT: "", EPR_THEME_COOKIE: "" },
  page: { url: new URL("https://example.test/"), data: {} as unknown },
  beforeNavigate: vi.fn<(handler: (nav: Move) => void) => void>(),
  afterNavigate: vi.fn(),
  goto: vi.fn(),
}));
vi.mock("$app/env/private", () => kit.env);
vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/navigation", () => kit);
vi.mock("$app/state", () => ({ page: kit.page }));
vi.mock("#lib/auth-instance.js", () => ({ getAuth: () => null }));

beforeEach(() => {
  vi.clearAllMocks();
  kit.env.EPR_THEME_COOKIE = "";
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
});
afterEach(() => {
  cleanup();
  setLocaleSource(() => undefined);
  document.documentElement.removeAttribute("data-hydrated");
  vi.unstubAllGlobals();
});

// Exercise the same server data, URL locale and layout that reach the reader.
async function show(environment: string, path = "/en-001/patients?tab=work") {
  const url = new URL(path, "https://example.test");
  kit.env.EPR_ENVIRONMENT = environment;
  const get = vi.fn(() => "dark");
  const data = await server({ locals: {}, cookies: { get } } as never);
  const loaded = await client({ url, data } as never);
  kit.page.url = url;
  kit.page.data = loaded;
  const children = createRawSnippet(() => ({
    render: () => "<label>Draft<input /></label>",
  }));
  render(Layout, { children });
  return { data, get };
}

it("keeps an unknown deployment visibly separate from production without displaying its raw setting", async () => {
  const { get } = await show("not valid!");
  expect(screen.getByTestId("environment").textContent).toContain(
    STRINGS.envUnknown,
  );
  expect(document.body.textContent).not.toContain("not valid!");
  expect(get).not.toHaveBeenCalled();
});

it("shows the training notice in Welsh and English, with a route back to the same page in English", async () => {
  const path = "/cy-001/patients?tab=work";
  await show("training", path);
  const notice = screen.getByTestId("environment");
  const fallback = STRINGS.envNotLive.replace("{name}", "training");
  expect(notice.querySelector("strong")?.textContent).toContain("training");
  expect(notice.querySelector("strong")?.textContent).not.toContain(fallback);
  expect(notice.querySelector('[lang="en"]')?.textContent).toContain(fallback);
  const warning = screen.getByTestId("machine-translated");
  expect(
    within(warning)
      .getByRole("link", { name: STRINGS.readInEnglish })
      .getAttribute("href"),
  ).toBe("/en-001/patients?tab=work");
  const { url } = kit.page;
  expect(await reroute({ url } as never)).toBe("/patients");
  expect(url.pathname + url.search).toBe(path);
  expect(
    await reroute({
      url: new URL("https://example.test/en/patients"),
    } as never),
  ).toBeUndefined();
});

it("omits only the deployment notice on production and uses the enabled theme cookie", async () => {
  kit.env.EPR_THEME_COOKIE = "true";
  const { data, get } = await show("production");
  expect(screen.queryByTestId("environment")).toBeNull();
  expect(document.body.textContent).toContain(STRINGS.notClinical);
  expect(get).toHaveBeenCalledWith(THEME_COOKIE);
  expect(data).toEqual({
    theme: "dark",
    themeCookie: true,
    environment: { kind: "live" },
    signIn: { enabled: false, name: null, idleSeconds: null },
  });
});

it("protects typed work on a language change and preserves the destination if the reader confirms", async () => {
  await show("training");
  const field = screen.getByLabelText<HTMLInputElement>("Draft");
  await fireEvent.input(field, { target: { value: "unfinished" } });
  const before = kit.beforeNavigate.mock.calls[0]![0];
  const cancel = vi.fn();
  const visit = (path: string) =>
    before({
      to: { url: new URL(path, kit.page.url) },
      willUnload: false,
      cancel,
    });
  visit("/en-001/other");
  expect(cancel).not.toHaveBeenCalled();
  const destination = "/cy-001/patients?tab=work#new";
  visit(destination);
  await tick();
  expect(cancel).toHaveBeenCalledOnce();
  await fireEvent.click(
    screen.getByRole("button", { name: STRINGS.languageTypedStay }),
  );
  expect(kit.goto).not.toHaveBeenCalled();
  expect(field.value).toBe("unfinished");
  expect(screen.queryByRole("alert")).toBeNull();
  visit(destination);
  await tick();
  await fireEvent.click(
    screen.getByRole("button", { name: STRINGS.languageTypedGo }),
  );
  expect(kit.goto).toHaveBeenCalledExactlyOnceWith(destination);
});

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "./fixtures";
import { PRODUCTION_STEPS } from "../../src/lib/path-to-production";
// A page in another locale has that locale's labels: find its controls by the words of its own table.
import { AR } from "../../src/lib/strings.ar";
import { DE } from "../../src/lib/strings.de";
import { FR } from "../../src/lib/strings.fr";

const RESULT = {
  score: 0.5,
  decision: "review",
  fields: [
    {
      field: "family_name",
      similarity: 1,
      weight: 0.25,
      note: "similarity 1.00",
    },
    {
      field: "sex",
      similarity: null,
      weight: 0.05,
      note: "sex unknown on one or both records",
    },
  ],
  deterministic: null,
  conflicts: ["given name not available to confirm the link"],
};

test("a bare URL gains the locale prefix", async ({ page }) => {
  await page.goto("/");
  // The browser here prefers `en-US`, which has a locale of its own.
  await expect(page).toHaveURL(/\/en-us\/?$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Electronic Patient Record",
  );
  await expect(page.getByRole("note")).toContainText("Not for clinical use");
});

// WL-8: Welsh has a full table of words (machine-written, not reviewed). The server renders it, and
// it stays Welsh after a client-side navigation; the axe audit runs on the Welsh page too.
test("cy-001 is rendered in Welsh, on the server and after navigating", async ({
  page,
  request,
}) => {
  const html = await (await request.get("/cy-001")).text();
  expect(html).toContain("Cofnod Electronig y Claf");
  expect(html).toContain('lang="cy-001"');
  await page.goto("/cy-001");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Cofnod Electronig y Claf",
  );
  await expect(
    page.getByRole("note").filter({ hasText: "Nid at ddefnydd clinigol" }),
  ).toBeVisible();
  // The Welsh is machine-written and unreviewed, and every page says so in English too (H-051).
  const machine = page.getByTestId("machine-translated");
  await expect(machine).toContainText("translated by machine");
  await expect(machine).toContainText("Peiriant a gyfieithodd");
  await expect(
    machine.getByRole("link", { name: "Read this page in English" }),
  ).toHaveAttribute("href", "/en-001");
  await page
    .getByRole("navigation", { name: "Main" })
    .getByRole("link", { name: "Cleifion" })
    .click();
  await expect(page).toHaveURL(/\/cy-001\/patients$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Dod o hyd i glaf",
  );
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});

test("the language list in the header changes the language and keeps the page and query", async ({
  page,
}) => {
  await page.goto("/en-001/patients?q=zz");
  const header = page.locator("header.site");
  await header.getByLabel("Language").selectOption("cy-001");
  // Choosing alone does not move the page (WCAG 3.2.2); the button does.
  await expect(page).toHaveURL(/\/en-001\/patients\?q=zz$/);
  await header.getByRole("button", { name: "Change" }).click();
  await expect(page).toHaveURL(/\/cy-001\/patients\?q=zz$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Dod o hyd i glaf",
  );
  // Welsh is machine-written, and the page still says so (H-051).
  await expect(page.getByTestId("machine-translated")).toBeVisible();
  await page.goto("/cy-001/accessibility");
  await header.getByLabel("Iaith").selectOption("en-gb");
  await header.getByRole("button", { name: "Newid" }).click();
  await expect(page).toHaveURL(/\/en-gb\/accessibility$/);
  await expect(header.getByLabel("Language")).toHaveValue("en-gb");
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});

test("English carries no machine-translation notice", async ({ page }) => {
  await page.goto("/en-001");
  await expect(page.getByTestId("machine-translated")).toHaveCount(0);
});

test("security headers are set", async ({ page }) => {
  const res = await page.goto("/en-001");
  const h = res!.headers();
  expect(h["x-content-type-options"]).toBe("nosniff");
  expect(h["x-frame-options"]).toBe("DENY");
  expect(h["content-security-policy"]).toContain("default-src 'self'");
});

for (const path of [
  "/en-001",
  "/en-001/patients",
  "/en-001/patients/new",
  "/en-001/patients/compare",
]) {
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
      .analyze();
    expect(results.violations).toEqual([]);
  });
}

test("compare shows the explainable result and 'not available', never zero", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/compare", (route) =>
    route.fulfill({ json: RESULT }),
  );
  await page.goto("/en-001/patients/compare");
  await page.getByLabel("Family name").first().fill("Smith");
  await page.getByRole("button", { name: "Compare" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toContainText(
    "Needs human review",
  );
  await expect(page.getByRole("cell", { name: "not available" })).toBeVisible();
  await expect(
    page.getByText("given name not available to confirm the link"),
  ).toBeVisible();
});

test("a failed comparison is announced", async ({ page }) => {
  await page.route("**/api/proxy/api/patients/compare", (route) =>
    route.fulfill({ status: 500, body: "x" }),
  );
  await page.goto("/en-001/patients/compare");
  await page.getByRole("button", { name: "Compare" }).click();
  await expect(page.getByRole("alert")).toHaveText("The comparison failed.");
});

// RFC 9116: the contact file is served at the root, as text, with no locale redirect.
test("security.txt is served at /.well-known/security.txt", async ({
  request,
}) => {
  const answer = await request.get("/.well-known/security.txt", {
    maxRedirects: 0,
  });
  expect(answer.status()).toBe(200);
  expect(answer.headers()["content-type"]).toMatch(/^text\/plain/);
  expect(await answer.text()).toMatch(/^Contact: mailto:/m);
});

test("the proxy refuses paths outside /api", async ({ request }) => {
  expect((await request.get("/api/proxy/fhir/R4/Patient")).status()).toBe(404);
  expect((await request.get("/api/proxy/_health/live")).status()).toBe(404);
});

// CQ-38: the reasons a link cannot be automatic arrive as codes and are shown in the page's language
// (machine-written words, not reviewed); a code the page does not know shows its English text.
const WITH_CODES = {
  ...RESULT,
  conflicts: [
    "different verified national health numbers",
    "birth date not available to confirm the link",
    "a reason from a newer matcher",
  ],
  conflict_codes: [
    { code: "different_national_numbers" },
    { code: "field_unavailable", field: "birth_date" },
    { code: "brand_new_reason" },
  ],
};

for (const [locale, words, first, second] of [
  [
    "de-001",
    DE,
    "unterschiedliche geprüfte nationale Gesundheitsnummern",
    "Geburtsdatum nicht verfügbar, um die Verknüpfung zu bestätigen",
  ],
  [
    "ar-001",
    AR,
    "أرقام الصحة الوطنية الموثّقة مختلفة",
    "تاريخ الميلاد غير متوفر لتأكيد الربط",
  ],
] as const) {
  test(`compare shows the reasons in ${locale}, and an unknown code in English`, async ({
    page,
  }) => {
    await page.route("**/api/proxy/api/patients/compare", (route) =>
      route.fulfill({ json: WITH_CODES }),
    );
    await page.goto(`/${locale}/patients/compare`);
    await page.getByLabel(words.family).first().fill("Smith");
    await page.getByRole("button", { name: words.compare }).click();
    await expect(page.getByText(first, { exact: true })).toBeVisible();
    await expect(page.getByText(second, { exact: true })).toBeVisible();
    await expect(
      page.getByText("a reason from a newer matcher", { exact: true }),
    ).toBeVisible();
    await expect(
      page.getByText("different verified national health numbers"),
    ).toHaveCount(0);
    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
      .analyze();
    expect(results.violations).toEqual([]);
  });
}

test("registering shows a possible duplicate's reasons in French", async ({
  page,
}) => {
  const patient = {
    id: "11111111-1111-4111-8111-111111111111",
    names: [{ family: "Smith", given: ["Ann"] }],
    birth_date: "1980-03-14",
    sex: "female",
    identifiers: [],
    addresses: [],
    telecom: [],
  };
  await page.route("**/api/proxy/api/patients", (route) =>
    route.fulfill({
      status: 409,
      json: {
        detail: "possible duplicate",
        candidates: [
          {
            existing: { id: patient.id, version: 1, author: "x", patient },
            score: 0.9,
            decision: "review",
            fields: [],
            deterministic: null,
            conflicts: ["names sound alike but are spelled differently"],
            conflict_codes: [{ code: "names_sound_alike" }],
          },
        ],
      },
    }),
  );
  await page.goto("/fr-001/patients/new");
  await page.getByLabel(FR.family).fill("Smyth");
  await page.getByRole("button", { name: FR.register, exact: true }).click();
  await expect(
    page.getByText(
      "les noms se prononcent de façon proche mais s'écrivent différemment",
    ),
  ).toBeVisible();
});

// PR-7: what production means, and one disabled Lily slider per line of the evidence checklist, each with its
// estimate as text too. The warning banner on every page links here, and its words are unchanged.
test("the path to production lists each line with its estimate", async ({
  page,
}) => {
  await page.goto("/en-001/path-to-production");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Path to production",
  );
  await expect(page.getByText(/^Production means/)).toBeVisible();
  const steps = page.getByTestId("production-step");
  await expect(steps).toHaveCount(PRODUCTION_STEPS.length);
  const sliders = page.getByRole("slider");
  await expect(sliders).toHaveCount(PRODUCTION_STEPS.length);
  for (const [i, step] of PRODUCTION_STEPS.entries()) {
    await expect(sliders.nth(i)).toHaveValue(String(step.estimate));
    await expect(sliders.nth(i)).toBeDisabled();
    await expect(steps.nth(i)).toContainText(`${step.estimate}%`);
  }
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});

test("the warning banner links to the path to production", async ({ page }) => {
  await page.goto("/en-001/patients");
  const note = page.getByRole("note").first();
  await expect(note).toContainText(
    "Not for clinical use. Do not enter real patient data.",
  );
  await note.getByRole("link", { name: "Path to production" }).click();
  await expect(page).toHaveURL(/\/en-001\/path-to-production$/);
});

// TH-1: the page follows the device's light or dark setting, so the dark project's axe runs check the dark theme,
// not the light one again.
test("the theme follows the device's light or dark setting", async ({
  page,
}, info) => {
  await page.goto("/en-001");
  const background = await page.evaluate(
    () => getComputedStyle(document.body).backgroundColor,
  );
  const dark = info.project.use.colorScheme === "dark";
  expect(background).toBe(dark ? "rgb(20, 22, 26)" : "rgb(255, 255, 255)");
});

// TH-1: the theme control, Lily's ThemePicker as a native select. A choice applies at once, is kept for the next
// page (the server puts it on <html>, so there is no flash of the other theme), and "Follow this device" hands the
// decision back to the browser.
const LIGHT_BG = "rgb(255, 255, 255)";
const DARK_BG = "rgb(20, 22, 26)";
const background = (page: import("@playwright/test").Page) =>
  page.evaluate(() => getComputedStyle(document.body).backgroundColor);
/** The <html> tag the server sends, before any script runs. */
const servedHtmlTag = async (page: import("@playwright/test").Page) =>
  ((await (await page.request.get("/en-001")).text()).match(/<html[^>]*>/) ?? [
    "",
  ])[0];

test("the theme control overrides the device, keeps the choice, and can follow the device again", async ({
  page,
  context,
}, info) => {
  const deviceDark = info.project.use.colorScheme === "dark";
  const device = deviceDark ? DARK_BG : LIGHT_BG;
  const deviceTheme = deviceDark ? "dark" : "light";
  const other = deviceDark ? "light" : "dark";
  const stylesheets: number[] = [];
  page.on("response", (r) => {
    if (r.url().includes("/themes/")) stylesheets.push(r.status());
  });
  await page.goto("/en-001");
  const control = page.getByLabel("Theme");
  await expect(control).toHaveValue("system");
  await expect(page.locator("html")).toHaveAttribute("data-theme", deviceTheme);
  expect(await background(page)).toBe(device);
  // A first visit keeps nothing: no cookie until the user chooses.
  expect((await context.cookies()).some((c) => c.name === "epr-theme")).toBe(
    false,
  );

  await control.selectOption(other);
  await expect
    .poll(() => background(page))
    .toBe(deviceDark ? LIGHT_BG : DARK_BG);
  expect(
    (await context.cookies()).find((c) => c.name === "epr-theme")?.value,
  ).toBe(other);
  expect(await servedHtmlTag(page)).toContain(`data-theme="${other}"`);
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", other);
  await expect(page.getByLabel("Theme")).toHaveValue(other);
  expect(await background(page)).toBe(deviceDark ? LIGHT_BG : DARK_BG);
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);

  await page.getByLabel("Theme").selectOption("system");
  await expect.poll(() => background(page)).toBe(device);
  expect(await servedHtmlTag(page)).not.toMatch(/data-theme/);
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", deviceTheme);
  expect(await background(page)).toBe(device);
  expect(stylesheets.length).toBeGreaterThan(0);
  expect(stylesheets.every((s) => s === 200 || s === 304)).toBe(true);
});

test("a forged or old theme cookie is read as following the device", async ({
  page,
  context,
}, info) => {
  for (const value of ['"><script>', "device", "..%2Fx"]) {
    await context.addCookies([
      { name: "epr-theme", value, url: info.project.use.baseURL! },
    ]);
    expect(await servedHtmlTag(page)).not.toMatch(/data-theme/);
    await page.goto("/en-001");
    await expect(page.getByLabel("Theme")).toHaveValue("system");
    expect(await background(page)).toBe(
      info.project.use.colorScheme === "dark" ? DARK_BG : LIGHT_BG,
    );
  }
});

// The privacy notice: linked from every page's footer, listing everything the app keeps in the browser.
test("every page's footer links to the privacy notice, which lists what is kept and passes axe", async ({
  page,
}) => {
  for (const path of ["/en-001", "/en-001/path-to-production"]) {
    await page.goto(path);
    const link = page
      .getByRole("contentinfo")
      .getByRole("link", { name: "Privacy" });
    await expect(link).toHaveAttribute("href", "/en-001/privacy");
  }
  await page
    .getByRole("contentinfo")
    .getByRole("link", { name: "Privacy" })
    .click();
  await expect(page).toHaveURL(/\/en-001\/privacy$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Privacy");
  const table = page.getByRole("table", {
    name: "Cookies and storage this app uses",
  });
  for (const name of [
    "epr-theme",
    "locale",
    "epr.purpose",
    "epr_login",
    "epr_session",
  ])
    await expect(table.getByRole("rowheader", { name })).toBeVisible();
  await expect(page.getByTestId("privacy-row")).toHaveCount(5);
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});

// NA-19: the keyboard's way past the menu, which the accessibility page names.
test("the first Tab reaches Skip to main content, which moves past the menu", async ({
  page,
}) => {
  await page.goto("/en-001/privacy");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to main content" });
  await expect(skip).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#main$/);
  // The next Tab lands inside the main content, not on the menu.
  await page.keyboard.press("Tab");
  const inMain = await page.evaluate(
    () =>
      document.getElementById("main")?.contains(document.activeElement) ??
      false,
  );
  expect(inMain).toBe(true);
});

// NA-19: the accessibility page, linked from every page's footer, lists each feature and passes axe.
test("every page's footer links to the accessibility page, which lists each feature and passes axe", async ({
  page,
}) => {
  for (const path of ["/en-001", "/en-001/privacy"]) {
    await page.goto(path);
    await expect(
      page
        .getByRole("contentinfo")
        .getByRole("link", { name: "Accessibility" }),
    ).toHaveAttribute("href", "/en-001/accessibility");
  }
  await page.goto("/en-001/accessibility");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Accessibility",
  );
  await expect(page.getByTestId("a11y-feature")).toHaveCount(7);
  await expect(
    page.getByText("Skip to main content, takes you past the menu"),
  ).toBeVisible();
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
  await page.goto("/cy-001/accessibility");
  await expect(page.getByTestId("machine-translated")).toBeVisible();
});

test("the privacy notice is in Welsh on a Welsh page, marked as machine-written", async ({
  page,
}) => {
  await page.goto("/cy-001/privacy");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Preifatrwydd",
  );
  await expect(page.getByTestId("machine-translated")).toBeVisible();
  await expect(
    page.getByRole("contentinfo").getByRole("link", { name: "Preifatrwydd" }),
  ).toHaveAttribute("href", "/cy-001/privacy");
});

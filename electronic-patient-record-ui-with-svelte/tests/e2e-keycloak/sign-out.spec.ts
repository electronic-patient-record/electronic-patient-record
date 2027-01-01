// AD-47: after sign-out, nothing of a patient comes back with Back, and another tab lets go of what it shows.
// Needs the stack of playwright.keycloak.config.ts; the password grant makes the made-up patient.
import type { Page } from "@playwright/test";
import { expect, test } from "../e2e/fixtures";

const USERNAME = process.env.EPR_E2E_USERNAME ?? "dev.clinician";
const PASSWORD = process.env.EPR_E2E_PASSWORD ?? "";
const API = process.env.EPR_E2E_API_URL ?? "http://127.0.0.1:1241";
const ISSUER = process.env.EPR_E2E_ISSUER ?? "http://127.0.0.1:8081/realms/epr";

// Playwright turns the browser's back/forward cache off, and its small headless build has none: the fault needs it.
test.use({
  channel: "chromium",
  launchOptions: { ignoreDefaultArgs: ["--disable-back-forward-cache"] },
});

test.skip(
  !PASSWORD,
  "set EPR_E2E_PASSWORD (and see playwright.keycloak.config.ts)",
);

async function signIn(page: Page) {
  await page.goto("/en-001/patients");
  await page.getByRole("link", { name: "Sign in" }).click();
  await page.locator("#username").fill(USERNAME);
  await page.locator("#password").fill(PASSWORD);
  await page.locator("#kc-login").click();
  await expect(page.getByRole("button", { name: "Sign out" })).toBeVisible();
}

async function madeUpPatient(family: string): Promise<string> {
  const token = (await (
    await fetch(`${ISSUER}/protocol/openid-connect/token`, {
      method: "POST",
      headers: { "content-type": "application/x-www-form-urlencoded" },
      body: new URLSearchParams({
        grant_type: "password",
        client_id: "epr-dev-cli",
        username: USERNAME,
        password: PASSWORD,
      }),
    })
  ).json()) as { access_token: string };
  const made = await fetch(`${API}/api/patients`, {
    method: "POST",
    headers: {
      authorization: `Bearer ${token.access_token}`,
      "content-type": "application/json",
    },
    body: JSON.stringify({
      patient: {
        names: [{ family, given: ["Out"] }],
        birth_date: "1969-09-09",
      },
      override_reason: "test: a made-up patient for the sign-out check (AD-47)",
    }),
  });
  expect(made.status).toBe(201);
  return ((await made.json()) as { id: string }).id;
}

// The pages that show a patient and do not look again by themselves, so only this fix takes them away.
for (const view of ["search", "summary", "emergency", "as-at"] as const) {
  test(`after sign-out, Back does not bring the ${view} page's patient back`, async ({
    page,
  }) => {
    const family = `Zout${Date.now()}`;
    const id = await madeUpPatient(family);
    await signIn(page);
    if (view === "search") {
      await page.goto("/en-001/patients");
      await page.getByLabel("Family name").fill(family);
      await page.getByRole("button", { name: "Search" }).click();
    } else {
      await page.goto(`/en-001/patients/${id}/${view}`);
    }
    await expect(page.getByText(family).first()).toBeVisible();
    const shown = page.url();

    await page.getByRole("button", { name: "Sign out" }).click();
    await expect(page.getByRole("link", { name: "Sign in" })).toBeVisible();

    // Not `goBack`, which waits for a load that a page restored from the cache never has.
    await page.evaluate(() => history.back());
    await expect(page).toHaveURL(shown);
    await expect(page.getByRole("link", { name: "Sign in" })).toBeVisible();
    await expect(page.getByText(family)).toHaveCount(0);
  });
}

test("signing out in one tab takes the patient off the others", async ({
  page,
  context,
}) => {
  const family = `Zout${Date.now()}`;
  const id = await madeUpPatient(family);
  await signIn(page);
  const other = await context.newPage();
  await other.goto(`/en-001/patients/${id}/summary`);
  await expect(other.getByText(family).first()).toBeVisible();

  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(other.getByText(family)).toHaveCount(0);
});

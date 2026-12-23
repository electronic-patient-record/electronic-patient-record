import type { Page } from "@playwright/test";
// The page waits for hydration after each navigation: a field filled before it is cleared (seen 2026-12-11).
import { expect, test } from "../e2e/fixtures";
import { NATIONAL_NUMBER_SYSTEM } from "../../src/lib/patient";

/** One audit row, as far as these tests read it. */
interface AuditEvent {
  resource: string;
  outcome: number;
  detail?: { search?: string; break_glass_grant?: string };
  [key: string]: unknown;
}
interface Grant {
  id: string;
  [key: string]: unknown;
}
/** An API answer, as far as these tests read it. */
interface Api {
  id: string;
  grants: Grant[];
  events: AuditEvent[];
  results: { id: string }[];
  entry: { resource: { resourceType: string } }[];
  errors: string[];
  summary: { state: string };
  allergies: { patient_id: string }[];
  link: unknown[];
  consent: Record<string, unknown>;
  expires_at: string;
  review: { outcome: string };
  [key: string]: unknown;
}

const USERNAME = process.env.EPR_E2E_USERNAME ?? "dev.clinician";
const PASSWORD = process.env.EPR_E2E_PASSWORD ?? "";
// A second user who can sign in but holds no role (optional).
const NOROLE = process.env.EPR_E2E_NOROLE_USERNAME ?? "";

test.skip(
  !PASSWORD,
  "set EPR_E2E_PASSWORD (and see playwright.keycloak.config.ts)",
);

async function compare(page: Page) {
  // Same-origin fetch from the page, as the Patients page does.
  return page.evaluate(async () => {
    const res = await fetch("/api/proxy/api/patients/compare", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ a: {}, b: {} }),
    });
    return res.status;
  });
}

async function signIn(page: Page, username = USERNAME) {
  await page.goto("/en-001/patients");
  await page.getByRole("link", { name: "Sign in" }).click();
  await page.locator("#username").fill(username);
  await page.locator("#password").fill(PASSWORD);
  await page.locator("#kc-login").click();
  await expect(page).toHaveURL(/\/en-001\/patients$/);
  await expect(page.getByRole("button", { name: "Sign out" })).toBeVisible();
}

test("signed out, the API route is refused and the page offers sign-in", async ({
  page,
}) => {
  await page.goto("/en-001/patients");
  await expect(page.getByRole("link", { name: "Sign in" })).toBeVisible();
  expect(await compare(page)).toBe(401);
});

test("signs in, calls the protected route, and signs out", async ({
  page,
  context,
}) => {
  await signIn(page);

  // The API accepted the reader's token.
  expect(await compare(page)).toBe(200);

  // One httpOnly session cookie; no token is readable by page scripts.
  const cookies = await context.cookies();
  const session = cookies.find((c) => c.name === "epr_session");
  expect(session?.httpOnly).toBe(true);
  expect(session?.sameSite).toBe("Lax");
  expect(session?.value).not.toContain(".");
  expect(await page.evaluate(() => document.cookie)).not.toContain(
    "epr_session",
  );
  const pageSeesToken = await page.evaluate(() =>
    JSON.stringify([localStorage, sessionStorage, document.cookie]).includes(
      "eyJ",
    ),
  );
  expect(pageSeesToken).toBe(false);

  // Sign out ends the session: the same cookie no longer works.
  const stale = session!.value;
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page.getByRole("link", { name: "Sign in" })).toBeVisible();
  expect(await compare(page)).toBe(401);
  await context.addCookies([{ ...session!, value: stale }]);
  expect(await compare(page)).toBe(401);
});

test("a signed-in user with no role is refused by the API, and the page says so", async ({
  page,
}) => {
  test.skip(
    !NOROLE,
    "set EPR_E2E_NOROLE_USERNAME to a user with no realm role",
  );
  await signIn(page, NOROLE);
  // Authenticated (the token is valid) but not authorized: 403, not 401.
  expect(await compare(page)).toBe(403);
  // The page has no Compare button now; a search is refused the same way, and the page says why.
  await page.getByLabel("Family name").fill("Sandbox");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "Your role does not allow this.",
  );
});

test("registers a patient, catches the duplicate, overrides it, and edits with a version check", async ({
  page,
  browser,
}) => {
  await signIn(page);
  const family = `Zz${Date.now()}`;
  const fill = async (p: Page) => {
    await p.goto("/en-001/patients/new");
    await p.getByLabel("Family name").fill(family);
    await p.getByLabel("Given name").fill("Ann");
    await p.getByLabel("Birth date").fill("1980-03-14");
    await p.getByLabel("National health number").fill("943 476 5919");
    await p.getByRole("button", { name: "Register", exact: true }).click();
  };

  // A bad national health number is refused with the reason.
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill(family);
  await page.getByLabel("National health number").fill("9434765910");
  await page.getByRole("button", { name: "Register", exact: true }).click();
  await expect(
    page.getByText("National health number fails the modulus 11 check"),
  ).toBeVisible();

  // Registered: the page moves to the new record, version 1.
  await fill(page);
  await expect(page).toHaveURL(/\/en-001\/patients\/[0-9a-f-]{36}$/);
  await expect(page.getByText("Version: 1")).toBeVisible();
  const first = page.url();

  // The same person again is a possible duplicate, shown side by side.
  await fill(page);
  await expect(
    page.getByRole("heading", {
      name: "This patient may already be registered",
    }),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the existing record" }),
  ).toHaveAttribute("href", new URL(first).pathname);
  await page.getByRole("button", { name: "Register anyway" }).click();
  await expect(
    page.getByText("Give the reason this is a different person."),
  ).toBeVisible();
  await page.getByLabel(/This is a different person/).fill("test: twin");
  await page.getByRole("button", { name: "Register anyway" }).click();
  await expect(page).toHaveURL(/\/en-001\/patients\/[0-9a-f-]{36}$/);
  expect(page.url()).not.toBe(first);

  // Edit the first record in two windows: the second save is stale.
  const other = await browser.newPage({
    storageState: await page.context().storageState(),
  });
  await other.goto(first);
  await page.goto(first);
  await page.getByLabel("Birth date").fill("1980-03-15");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 2.");
  await other.getByLabel("Birth date").fill("1980-03-16");
  await other.getByRole("button", { name: "Save changes" }).click();
  await expect(other.getByRole("alert")).toContainText(
    "Someone else changed this record",
  );
  await other.getByRole("button", { name: "Reload the record" }).click();
  await expect(other.getByLabel("Birth date")).toHaveValue("1980-03-15");

  // Search finds both records by family name.
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill(family);
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("link", { name: /^Open/ })).toHaveCount(2);
  await other.close();
});

// Needs a user with realm role `clinical-admin` and one with `patient`, and the dev-only password
// grant (`epr-dev-cli`). The administrator links the patient user to a new record through the API;
// the patient then signs in through the UI and reads it.
const ADMIN = process.env.EPR_E2E_ADMIN_USERNAME ?? "";
const PATIENT = process.env.EPR_E2E_PATIENT_USERNAME ?? "";
const API = process.env.EPR_E2E_API_URL ?? "http://127.0.0.1:1241";
const ISSUER = process.env.EPR_E2E_ISSUER ?? "http://127.0.0.1:8081/realms/epr";

async function devToken(username: string): Promise<string> {
  const res = await fetch(`${ISSUER}/protocol/openid-connect/token`, {
    method: "POST",
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "password",
      client_id: "epr-dev-cli",
      username,
      password: PASSWORD,
    }),
  });
  return ((await res.json()) as { access_token: string }).access_token;
}

// CQ-47, against the real API: an edit keeps the identifiers its author did not change, in order, and a correction
// of one national number changes that one only. The browser suite stubs the API for the same case.
test("an identity edit keeps both national numbers in order, and a correction changes only the one chosen", async ({
  page,
}) => {
  const token = await devToken(USERNAME);
  const call = async (method: string, path: string, body?: unknown) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return { status: res.status, body: (await res.json()) as Api };
  };
  const identifiers = [
    { system: NATIONAL_NUMBER_SYSTEM, value: "9434765919" },
    { system: "urn:example:mrn", value: `M-${Date.now()}` },
    { system: NATIONAL_NUMBER_SYSTEM, value: "4010232137" },
  ];
  const made = await call("POST", "/api/patients", {
    patient: {
      names: [{ family: `Zids${Date.now()}`, given: ["Two"] }],
      birth_date: "1966-06-16",
      identifiers,
    },
    override_reason: "test: two national numbers on purpose (CQ-47)",
  });
  expect(made.status, JSON.stringify(made.body)).toBe(201);
  const id = made.body.id;
  const held = async () =>
    (
      (await call("GET", `/api/patients/${id}`)).body.patient as {
        identifiers: unknown[];
      }
    ).identifiers;

  await signIn(page);
  await page.goto(`/en-001/patients/${id}`);
  await page.getByLabel("Postcode").fill("NN1 1NN");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 2.");
  expect(await held()).toEqual(identifiers);

  await page
    .getByLabel(/^More than one national health number/)
    .selectOption("4010232137");
  await page
    .getByRole("textbox", { name: "National health number" })
    .fill("1234567881");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 3.");
  expect(await held()).toEqual([
    identifiers[0],
    identifiers[1],
    { system: NATIONAL_NUMBER_SYSTEM, value: "1234567881" },
  ]);
});

test("a patient signs in, sees only the record an administrator linked to them, and loses it when it ends", async ({
  page,
}) => {
  test.skip(
    !ADMIN || !PATIENT,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_PATIENT_USERNAME",
  );
  const admin = await devToken(ADMIN);
  const patientToken = await devToken(PATIENT);
  const sub = JSON.parse(
    Buffer.from(patientToken.split(".")[1]!, "base64url").toString(),
  ).sub as string;
  const api = async (method: string, path: string, body?: unknown) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${admin}`,
        "content-type": "application/json",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return { status: res.status, body: (await res.json()) as Api };
  };
  const family = `Zmine${Date.now()}`;
  const made = await api("POST", "/api/patients", {
    patient: { names: [{ family, given: ["Pat"] }], birth_date: "1975-05-05" },
  });
  expect(made.status).toBe(201);
  const other = await api("POST", "/api/patients", {
    patient: { names: [{ family: family + "x" }], birth_date: "1976-06-06" },
  });
  expect(other.status).toBe(201);

  // Before the link: signed in, but nothing to show.
  await signIn(page, PATIENT);
  await page.goto("/en-001/my-record");
  await expect(page.getByRole("status")).toContainText(
    "No record is linked to your sign-in",
  );

  const link = await api(
    "POST",
    `/api/patients/${made.body.id}/relationships`,
    {
      relationship: { subject: sub, kind: "self", status: "active" },
      reason: "e2e",
    },
  );
  expect(link.status).toBe(201);
  await page.reload();
  await expect(
    page.getByRole("heading", {
      level: 2,
      name: `${family}, Pat`,
      exact: true,
    }),
  ).toBeVisible();
  await expect(page.getByText(family + "x")).toHaveCount(0);

  // The patient cannot open the other record, or the staff pages' data.
  const status = await page.evaluate(async (id) => {
    const r = await fetch(`/api/proxy/api/patients/${id}`, {
      headers: { "x-purpose-of-use": "patient-access" },
    });
    return r.status;
  }, other.body.id);
  expect(status).toBe(403);

  const ended = await api(
    "PUT",
    `/api/patients/${made.body.id}/relationships/${link.body.id}`,
    {
      relationship: { subject: sub, kind: "self", status: "ended" },
      expected_version: 1,
    },
  );
  expect(ended.status).toBe(200);
  await page.reload();
  await expect(page.getByRole("status")).toContainText(
    "No record is linked to your sign-in",
  );
});

test("a clinician declares treatment and the API accepts it", async ({
  page,
}) => {
  await signIn(page);
  const purposes: string[] = [];
  page.on("request", (r) => {
    const p = r.headers()["x-purpose-of-use"];
    // The search only: other requests on the page (counts in the menu) are not the clinician's search.
    if (r.url().includes("/api/proxy/api/patients?") && p) purposes.push(p);
  });
  await page.getByLabel("Purpose of use").selectOption("treatment");
  await page.getByLabel("Family name").fill(`Zp${Date.now()}`);
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByText("No patient matches.")).toBeVisible();
  expect(purposes).toEqual(["treatment"]);
});

test("a tampered session cookie is refused", async ({ page, context }) => {
  await signIn(page);
  const session = (await context.cookies()).find(
    (c) => c.name === "epr_session",
  )!;
  await context.addCookies([
    { ...session, value: session.value.slice(0, -2) + "AA" },
  ]);
  expect(await compare(page)).toBe(401);
});

test("a cross-site POST to the proxy and to sign-out is refused", async ({
  page,
  request,
}) => {
  await signIn(page);
  const evil = { origin: "http://evil.example" };
  const post = await page.request.post("/api/proxy/api/patients/compare", {
    headers: { ...evil, "content-type": "application/json" },
    data: { a: {}, b: {} },
  });
  expect(post.status()).toBe(403);
  const out = await page.request.post("/auth/logout", {
    headers: evil,
    maxRedirects: 0,
  });
  expect(out.status()).toBe(403);
  // Still signed in afterwards.
  expect(await compare(page)).toBe(200);
  void request;
});

test("sign-in with a forged state or no login in progress fails", async ({
  page,
}) => {
  const res = await page.goto("/auth/callback?code=x&state=y");
  expect(res!.status()).toBe(400);
  await expect(page.locator("body")).not.toContainText("mismatch");
});

test("an idle session ends", async ({ page }) => {
  test.skip(
    true,
    "idle expiry is covered by unit tests; a 900 s wait is not run here",
  );
  void page;
});

test("a patient sees that a clinician viewed their record, as staff without a name", async ({
  page,
}) => {
  test.skip(
    !ADMIN || !PATIENT,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_PATIENT_USERNAME",
  );
  const sub = async (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const admin = await devToken(ADMIN);
  const clinician = await devToken(USERNAME);
  const patientToken = await devToken(PATIENT);
  const call = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
    purpose = "operations",
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": purpose,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return { status: res.status, body: (await res.json()) as Api };
  };
  const made = await call(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zlog${Date.now()}`, given: ["Lou"] }],
      birth_date: "1962-02-02",
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  for (const [who, kind] of [
    [await sub(patientToken), "self"],
    [await sub(clinician), "care-team"],
  ] as const) {
    const r = await call(admin, "POST", `/api/patients/${id}/relationships`, {
      relationship: { subject: who, kind, status: "active" },
      reason: "e2e",
    });
    expect(r.status).toBe(201);
  }
  // The clinician opens the record, declaring treatment.
  const seen = await call(
    clinician,
    "GET",
    `/api/patients/${id}`,
    undefined,
    "treatment",
  );
  expect(seen.status).toBe(200);

  await signIn(page, PATIENT);
  await page.goto("/en-001/my-record");
  await page
    .getByRole("button", { name: "Show who has accessed this record" })
    .click();
  await expect(
    page.getByText(
      /A member of staff \(clinician(, [a-z-]+)?\) viewed your identity record\. Purpose: treatment\./,
    ),
  ).toBeVisible();
  // No staff identifier reaches the page.
  expect(await page.content()).not.toContain(await sub(clinician));
});

test("the FHIR Patient endpoint creates, reads, searches and refuses a stale update", async () => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const admin = await devToken(ADMIN);
  const fhir = async (
    method: string,
    path: string,
    body?: unknown,
    headers: Record<string, string> = {},
  ) => {
    const res = await fetch(`${API}/fhir/R4${path}`, {
      method,
      headers: {
        authorization: `Bearer ${admin}`,
        "content-type": "application/fhir+json",
        ...headers,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return {
      status: res.status,
      etag: res.headers.get("etag"),
      body: (await res.json()) as Api,
    };
  };
  const family = `Zfhir${Date.now()}`;
  const patient = {
    resourceType: "Patient",
    name: [{ family, given: ["Ada"] }],
    birthDate: "1971-01-02",
  };
  const made = await fhir("POST", "/Patient", patient);
  expect(made.status).toBe(201);
  expect(made.etag).toBe('W/"1"');
  const id = made.body.id as string;

  const read = await fhir("GET", `/Patient/${id}`);
  expect(read.status).toBe(200);
  expect(read.body.resourceType).toBe("Patient");

  const found = await fhir("GET", `/Patient?family=${family}`);
  expect(found.body.resourceType).toBe("Bundle");
  expect(found.body.entry).toHaveLength(1);

  // A possible duplicate is refused without showing the other record.
  const dup = await fhir("POST", "/Patient", patient);
  expect(dup.status).toBe(409);
  expect(JSON.stringify(dup.body)).not.toContain(id);

  // Elements the record cannot hold are refused, not dropped.
  const extra = await fhir("POST", "/Patient", {
    ...patient,
    name: [{ family: family + "x" }],
    maritalStatus: { text: "M" },
  });
  expect(extra.status).toBe(422);

  const changed = { ...patient, birthDate: "1971-01-03" };
  expect((await fhir("PUT", `/Patient/${id}`, changed)).status).toBe(428);
  const ok = await fhir("PUT", `/Patient/${id}`, changed, {
    "if-match": 'W/"1"',
  });
  expect(ok.status).toBe(200);
  expect(ok.etag).toBe('W/"2"');
  const stale = await fhir("PUT", `/Patient/${id}`, changed, {
    "if-match": 'W/"1"',
  });
  expect(stale.status).toBe(412);
});

const AUDITOR = process.env.EPR_E2E_AUDITOR_USERNAME ?? "";

test("only an auditor can search the audit trail, and each search is itself recorded", async () => {
  test.skip(
    !ADMIN || !AUDITOR,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_AUDITOR_USERNAME",
  );
  const get = async (user: string, path: string) => {
    const res = await fetch(`${API}${path}`, {
      headers: { authorization: `Bearer ${await devToken(user)}` },
    });
    return {
      status: res.status,
      body: (await res.json().catch(() => null)) as Api,
    };
  };
  // A non-auditor is refused, and the refusal is in the trail the auditor then reads.
  expect((await get(ADMIN, "/api/audit")).status).toBe(403);
  expect((await get(ADMIN, "/fhir/R4/AuditEvent")).status).toBe(403);
  const refused = await get(AUDITOR, "/api/audit?outcome=4&purpose=");
  expect(refused.status).toBe(200);
  expect(
    refused.body.events.some(
      (e: AuditEvent) => e.resource === "/api/audit" && e.outcome === 4,
    ),
  ).toBe(true);

  // The auditor's own search wrote a row naming the criteria, not their values.
  const mine = await get(AUDITOR, "/api/audit?action=R");
  const search = mine.body.events.find(
    (e: AuditEvent) =>
      e.resource === "AuditLog" && e.detail?.search?.includes("outcome"),
  );
  expect(search?.detail?.search).toEqual(["outcome"]);

  const fhir = await get(AUDITOR, "/fhir/R4/AuditEvent?outcome=4");
  expect(fhir.body.resourceType).toBe("Bundle");
  expect(fhir.body.entry[0].resource.resourceType).toBe("AuditEvent");
});

test("a patient's photo is stored as bytes, refused if it is not an image, and shown in their banner", async ({
  page,
}) => {
  test.skip(
    !ADMIN || !PATIENT,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_PATIENT_USERNAME",
  );
  const admin = await devToken(ADMIN);
  const patientToken = await devToken(PATIENT);
  const sub = JSON.parse(
    Buffer.from(patientToken.split(".")[1]!, "base64url").toString(),
  ).sub as string;
  const json = async (method: string, path: string, body?: unknown) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${admin}`,
        "content-type": "application/json",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return { status: res.status, body: (await res.json()) as Api };
  };
  const made = await json("POST", "/api/patients", {
    patient: {
      names: [{ family: `Zphoto${Date.now()}`, given: ["Pic"] }],
      birth_date: "1955-05-05",
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  expect(
    (
      await json("POST", `/api/patients/${id}/relationships`, {
        relationship: { subject: sub, kind: "self", status: "active" },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);

  const png = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
    "base64",
  );
  const put = (bytes: Buffer, v = 0) =>
    fetch(`${API}/api/patients/${id}/photo?expected_version=${v}`, {
      method: "PUT",
      headers: {
        authorization: `Bearer ${admin}`,
        "content-type": "image/png",
      },
      body: new Uint8Array(bytes),
    });
  // Not an image, whatever the header claims.
  const svg = await put(Buffer.from("<svg onload=alert(1)>"));
  expect(svg.status).toBe(422);
  const ok = await put(png);
  expect(ok.status).toBe(200);
  expect((await put(png)).status).toBe(409);

  // The patient's own banner shows it, fetched under patient-access through the proxy.
  await signIn(page, PATIENT);
  await page.goto("/en-001/my-record");
  const img = page.getByRole("img", { name: /^Photo of / });
  await expect(img).toBeVisible();
  expect(await img.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(1);

  // The raw route is private and unsniffed.
  const raw = await fetch(`${API}/api/patients/${id}/photo`, {
    headers: { authorization: `Bearer ${admin}` },
  });
  expect(raw.headers.get("content-type")).toBe("image/png");
  expect(raw.headers.get("x-content-type-options")).toBe("nosniff");
  expect(raw.headers.get("cache-control")).toContain("no-store");
  expect(Buffer.from(await raw.arrayBuffer()).equals(png)).toBe(true);
});

test("allergies are clinical content: a care relationship is needed, the patient sees them in their banner, and the audit rows hold no substance", async ({
  page,
}) => {
  test.skip(
    !ADMIN || !PATIENT || !AUDITOR,
    "set EPR_E2E_ADMIN_USERNAME, EPR_E2E_PATIENT_USERNAME and EPR_E2E_AUDITOR_USERNAME",
  );
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician, patientToken, auditor] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
    devToken(PATIENT),
    devToken(AUDITOR),
  ]);
  const api = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
    purpose = "operations",
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": purpose,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    // The route gate answers a plain "forbidden", not JSON.
    const text = await res.text();
    let parsed: unknown = text;
    try {
      parsed = JSON.parse(text);
    } catch {
      /* plain text */
    }
    return { status: res.status, body: parsed as Api };
  };
  // A birth date no earlier run used, so the duplicate check stays quiet.
  const dob = () =>
    `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`;
  const make = async (given: string, _unused?: string) => {
    const r = await api(admin, "POST", "/api/patients", {
      patient: {
        names: [{ family: `Zallergy${Date.now()}${given}`, given: [given] }],
        birth_date: dob(),
      },
    });
    expect(r.status).toBe(201);
    return r.body.id as string;
  };
  const withRel = async (id: string, subject: string, kind: string) =>
    expect(
      (
        await api(admin, "POST", `/api/patients/${id}/relationships`, {
          relationship: { subject, kind, status: "active" },
          reason: "e2e",
        })
      ).status,
    ).toBe(201);

  const id = await make("Alex", "1949-04-04");
  const stranger = await make("Blair", "1950-05-05");
  await withRel(id, subOf(patientToken), "self");
  await withRel(id, subOf(clinician), "care-team");

  // The clinician with a relationship records a high-risk allergy, declaring treatment.
  const made = await api(
    clinician,
    "POST",
    `/api/patients/${id}/allergies`,
    {
      allergy: {
        substance: "Penicillin",
        criticality: "high",
        category: "medication",
        status: "active",
      },
    },
    "treatment",
  );
  expect(made.status).toBe(201);
  const read = await api(
    clinician,
    "GET",
    `/api/patients/${id}/allergies`,
    undefined,
    "treatment",
  );
  expect(read.body.summary.state).toBe("active");
  // "No known allergies" cannot contradict the record.
  const none = await api(
    clinician,
    "PUT",
    `/api/patients/${id}/allergy-statement`,
    { none_known: true, expected_version: 0 },
    "treatment",
  );
  expect(none.status).toBe(422);

  // An administrator has no allergy permission; a clinician with no relationship is refused.
  expect(
    (await api(admin, "GET", `/api/patients/${id}/allergies`)).status,
  ).toBe(403);
  expect(
    (
      await api(
        clinician,
        "GET",
        `/api/patients/${stranger}/allergies`,
        undefined,
        "treatment",
      )
    ).status,
  ).toBe(403);

  // The patient's own banner carries it.
  await signIn(page, PATIENT);
  await page.goto("/en-001/my-record");
  await expect(
    page
      .locator(`section[aria-labelledby="rec-${id}"]`)
      .getByRole("region", { name: "Patient banner" })
      .locator("p.allergies"),
  ).toHaveText("Allergies: Penicillin (high risk)");

  // The trail records the access, and not the substance.
  const trail = await api(
    auditor,
    "GET",
    `/api/audit?patient=${id}`,
    undefined,
    "audit",
  );
  const rows = trail.body.events.filter((e: AuditEvent) =>
    e.resource?.startsWith("AllergyIntolerance"),
  );
  expect(rows.length).toBeGreaterThanOrEqual(3);
  expect(JSON.stringify(trail.body)).not.toContain("Penicillin");
  // The clinician's refused read of a stranger's allergies is in the trail too.
  const refused = await api(
    auditor,
    "GET",
    `/api/audit?patient=${stranger}&outcome=4`,
    undefined,
    "audit",
  );
  expect(
    refused.body.events.some((e: AuditEvent) =>
      String(e.resource).startsWith("AllergyIntolerance"),
    ),
  ).toBe(true);
});

test("an administrator grants, ends and restricts access through the page, and the API follows", async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const clinicianSub = JSON.parse(
    Buffer.from(clinician.split(".")[1]!, "base64url").toString(),
  ).sub as string;
  const dob = `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`;
  const made = await fetch(`${API}/api/patients`, {
    method: "POST",
    headers: {
      authorization: `Bearer ${admin}`,
      "content-type": "application/json",
    },
    body: JSON.stringify({
      patient: {
        names: [{ family: `Zaccess${Date.now()}`, given: ["Pat"] }],
        birth_date: dob,
      },
    }),
  });
  expect(made.status).toBe(201);
  const id = ((await made.json()) as Api).id as string;
  const read = async () =>
    (
      await fetch(`${API}/api/patients/${id}/allergies`, {
        headers: {
          authorization: `Bearer ${clinician}`,
          "x-purpose-of-use": "treatment",
        },
      })
    ).status;
  // Allergies are clinical content: no relationship, no access.
  expect(await read()).toBe(403);

  await signIn(page, ADMIN);
  await page.goto(`/en-001/patients/${id}/access`);
  await page.getByLabel(/^Person/).fill(clinicianSub);
  await page.getByRole("button", { name: "Record relationship" }).click();
  await expect(page.getByText("Saved.").first()).toBeVisible();
  await expect(page.locator("li", { hasText: clinicianSub })).toContainText(
    "In force",
  );
  expect(await read()).toBe(200);

  // The patient's consent beats the relationship: deny clinicians, and the same read is refused.
  await page.getByLabel("clinician", { exact: true }).check();
  await page.getByLabel("Was the patient told this?").selectOption("yes");
  await page.getByRole("button", { name: "Record consent" }).click();
  await expect(
    page.locator("li", { hasText: "Deny: clinician" }),
  ).toBeVisible();
  expect(await read()).toBe(403);
  const denied = page.locator("li", { hasText: "Deny: clinician" });
  await denied.getByRole("button", { name: "Withdraw" }).click();
  // The second press, in the form that asks why (AD-24).
  await denied
    .getByRole("form", { name: "Withdraw" })
    .getByRole("button", { name: "Withdraw" })
    .click();
  await expect(page.locator("li", { hasText: "Withdrawn" })).toBeVisible();
  expect(await read()).toBe(200);

  // Ending the relationship takes the access away again.
  await page.getByRole("button", { name: "End relationship" }).click();
  await page
    .getByRole("form", { name: "End relationship" })
    .getByRole("button", { name: "End relationship" })
    .click();
  await expect(page.locator("li", { hasText: clinicianSub })).toContainText(
    "Ended",
  );
  expect(await read()).toBe(403);
});

test("merging two records is a link: allergies and consent follow it, the old record goes read-only, and unmerging restores both", async () => {
  test.skip(
    !ADMIN || !AUDITOR,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_AUDITOR_USERNAME",
  );
  const [admin, clinician, auditor] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
    devToken(AUDITOR),
  ]);
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const api = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
    purpose = "operations",
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": purpose,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    let parsed: unknown = text;
    try {
      parsed = JSON.parse(text);
    } catch {
      /* plain text */
    }
    return { status: res.status, body: parsed as Api };
  };
  const family = `Zmerge${Date.now()}`;
  const dob = `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`;
  const person = { names: [{ family, given: ["Robin"] }], birth_date: dob };
  const first = await api(admin, "POST", "/api/patients", { patient: person });
  expect(first.status).toBe(201);
  // The second registration is a duplicate; registering anyway needs a reason.
  const second = await api(admin, "POST", "/api/patients", {
    patient: person,
    override_reason: "e2e: a deliberate duplicate to merge",
  });
  expect(second.status).toBe(201);
  const [target, source] = [first.body.id as string, second.body.id as string];
  const link = (id: string) =>
    api(admin, "POST", `/api/patients/${id}/relationships`, {
      relationship: {
        subject: subOf(clinician),
        kind: "care-team",
        status: "active",
      },
      reason: "e2e",
    });
  expect((await link(target)).status).toBe(201);
  expect((await link(source)).status).toBe(201);

  // An allergy is recorded on the record that will be merged away.
  const allergy = await api(
    clinician,
    "POST",
    `/api/patients/${source}/allergies`,
    {
      allergy: {
        substance: "Penicillin",
        criticality: "high",
        status: "active",
      },
    },
    "treatment",
  );
  expect(allergy.status).toBe(201);
  const allergiesOf = async (id: string) =>
    (
      await api(
        clinician,
        "GET",
        `/api/patients/${id}/allergies`,
        undefined,
        "treatment",
      )
    ).body;
  expect((await allergiesOf(target)).allergies).toHaveLength(0);

  // Only an administrator merges; a clinician is refused by the gate.
  expect(
    (
      await api(clinician, "POST", `/api/patients/${target}/merge`, {
        source,
        reason: "x",
      })
    ).status,
  ).toBe(403);
  // A reason is required, and a different person is refused with the matcher's words.
  expect(
    (
      await api(admin, "POST", `/api/patients/${target}/merge`, {
        source,
        reason: "  ",
      })
    ).status,
  ).toBe(422);
  const stranger = await api(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zother${Date.now()}`, given: ["Quinn"] }],
      birth_date: "1999-12-31",
    },
  });
  const refused = await api(admin, "POST", `/api/patients/${target}/merge`, {
    source: stranger.body.id,
    reason: "wrong",
  });
  expect(refused.status).toBe(422);
  expect(refused.body.errors[0]).toContain("do not look like the same person");

  const merged = await api(admin, "POST", `/api/patients/${target}/merge`, {
    source,
    reason: "e2e: same person registered twice",
  });
  expect(merged.status).toBe(201);
  expect(merged.body.status).toBe("active");

  // The surviving record now shows the allergy, which still names the record it was made on.
  const after = await allergiesOf(target);
  expect(after.summary.state).toBe("active");
  expect(after.allergies[0].patient_id).toBe(source);
  // The old record says where it went, is not found by search, and refuses changes.
  const old = await api(admin, "GET", `/api/patients/${source}`);
  expect(old.body.replaced_by).toBe(target);
  expect(
    (await api(admin, "GET", `/api/patients/${target}`)).body.replaces,
  ).toEqual([source]);
  const found = await api(admin, "GET", `/api/patients?family=${family}`);
  expect(found.body.results.map((r: { id: string }) => r.id)).toEqual([target]);
  const edit = await api(admin, "PUT", `/api/patients/${source}`, {
    patient: person,
    expected_version: 1,
  });
  expect(edit.status).toBe(409);
  expect(edit.body.replaced_by).toBe(target);
  // FHIR says the same.
  const fhir = await fetch(`${API}/fhir/R4/Patient/${source}`, {
    headers: { authorization: `Bearer ${admin}` },
  });
  const fhirBody = (await fhir.json()) as Api;
  expect(fhirBody.active).toBe(false);
  expect(fhirBody.link[0]).toMatchObject({
    type: "replaced-by",
    other: { reference: `Patient/${target}` },
  });

  // A refusal recorded on the old record still protects the surviving one.
  const deny = await api(admin, "POST", `/api/patients/${source}/consents`, {
    consent: {
      kind: "general",
      status: "active",
      provisions: [
        {
          effect: "deny",
          actors: ["clinician"],
          purposes: [],
          resources: [],
          labels: [],
        },
      ],
    },
  });
  expect(deny.status).toBe(201);
  expect(
    (
      await api(
        clinician,
        "GET",
        `/api/patients/${target}/allergies`,
        undefined,
        "treatment",
      )
    ).status,
  ).toBe(403);
  const withdrawn = await api(
    admin,
    "PUT",
    `/api/patients/${source}/consents/${deny.body.id}`,
    {
      consent: { ...deny.body.consent, status: "inactive" },
      expected_version: 1,
    },
  );
  expect(withdrawn.status).toBe(200);
  expect((await allergiesOf(target)).allergies).toHaveLength(1);

  // Unmerge: both records are exactly as they were.
  const undone = await api(admin, "POST", `/api/patients/${target}/unmerge`, {
    source,
    reason: "e2e: undo",
  });
  expect(undone.status).toBe(200);
  expect(undone.body.status).toBe("reversed");
  expect((await allergiesOf(target)).allergies).toHaveLength(0);
  expect((await allergiesOf(source)).allergies).toHaveLength(1);
  expect(
    (await api(admin, "GET", `/api/patients/${source}`)).body.replaced_by,
  ).toBeNull();
  const again = await api(admin, "GET", `/api/patients?family=${family}`);
  expect(again.body.results).toHaveLength(2);
  expect(
    (
      await api(admin, "PUT", `/api/patients/${source}`, {
        patient: person,
        expected_version: 1,
      })
    ).status,
  ).toBe(200);

  // Merge and unmerge are in the trail, with no demographics and no reason text.
  const trail = await api(
    auditor,
    "GET",
    `/api/audit?patient=${target}`,
    undefined,
    "audit",
  );
  const rows = trail.body.events.filter(
    (e: AuditEvent) => e.resource === "PatientLink",
  );
  expect(rows.length).toBeGreaterThanOrEqual(2);
  const text = JSON.stringify(trail.body);
  expect(text).not.toContain(family);
  expect(text).not.toContain("same person registered twice");
});

// The refused-message queue (OR-3). Needs the API started with EPR_MLLP_BIND=127.0.0.1:<port>, and that
// port in EPR_E2E_MLLP_PORT. An ORU message is refused by the feed; the administrator finds it in the
// queue, reads it and closes it; a clinician is refused the queue.
const MLLP_PORT = Number(process.env.EPR_E2E_MLLP_PORT ?? 0);

test("a refused HL7 message waits in the queue for an administrator, and a clinician cannot see it", async ({
  page,
}) => {
  test.skip(
    !ADMIN || !MLLP_PORT,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_MLLP_PORT",
  );
  const { connect } = await import("node:net");
  const control = `E2E${Date.now()}`;
  const message = `MSH|^~\\&|LAB|CLINIC|EPR|HOSP|20261021090000||ORU^R01^ORU_R01|${control}|P|2.5\rPID|1||X1^^^LOCAL||Zqueue^Test||19800101|F\r`;
  const ack = await new Promise<string>((resolve, reject) => {
    const socket = connect(MLLP_PORT, "127.0.0.1", () =>
      socket.write(
        Buffer.concat([
          Buffer.from([0x0b]),
          Buffer.from(message),
          Buffer.from([0x1c, 0x0d]),
        ]),
      ),
    );
    socket.once("data", (d) => {
      socket.end();
      resolve(d.toString());
    });
    socket.once("error", reject);
  });
  expect(ack).toContain("MSA|AR|" + control);

  const clinician = await devToken(USERNAME);
  const asClinician = await fetch(`${API}/api/feed/refusals`, {
    headers: { authorization: `Bearer ${clinician}` },
  });
  expect(asClinician.status).toBe(403);

  await signIn(page, ADMIN);
  await page.goto("/en-001/admin/feed");
  // The list does not show the control id: the newest ORU entry is this one, and its message proves it.
  const entry = page
    .locator("li", { hasText: "Not a message type the feed handles" })
    .filter({ hasText: "message type ORU^R01 is not handled" })
    .first();
  await entry.getByRole("button", { name: "Show the message" }).click();
  await expect(page.locator("pre")).toContainText(control);
  await expect(page.locator("pre")).toContainText("PID|1||X1^^^LOCAL");
  await page.getByLabel("Outcome").selectOption("dismissed");
  await page
    .getByLabel("Reason (required)")
    .fill("laboratory results are not handled here");
  await page.getByRole("button", { name: "Close this entry" }).click();
  await expect(page.getByText("Closed.")).toBeVisible();
  await expect(page.locator("li", { hasText: control })).toHaveCount(0);
});

// Break-the-glass (SE-3) over the real stack. A clinician with no care relationship is refused the
// allergies with an offer, opens a grant with a reason, then reads; every audit row of the read is
// flagged and names the grant; the grant waits for review; the clinician can not review it; the auditor
// can, once.
test("break-the-glass: refused with an offer, opened with a reason, read and audited with the flag, reviewed once by the auditor", async () => {
  test.skip(
    !ADMIN || !AUDITOR,
    "set EPR_E2E_ADMIN_USERNAME and EPR_E2E_AUDITOR_USERNAME",
  );
  const admin = await devToken(ADMIN);
  const clinician = await devToken(USERNAME);
  const auditor = await devToken(AUDITOR);
  const call = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
    purpose = "operations",
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": purpose,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return {
      status: res.status,
      body: (await res.json().catch(() => null)) as Api,
    };
  };
  const made = await call(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zglass${Date.now()}`, given: ["Gus"] }],
      birth_date: `19${50 + (Date.now() % 40)}-0${1 + (Date.now() % 9)}-1${Date.now() % 9}`,
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;

  // No relationship: refused, and break-the-glass is offered.
  const refused = await call(
    clinician,
    "GET",
    `/api/patients/${id}/allergies`,
    undefined,
    "treatment",
  );
  expect(refused.status).toBe(403);
  expect(refused.body.break_glass_offer).toBe(true);

  // A reason is required; a role with no treating duty can not open a grant.
  expect(
    (
      await call(clinician, "POST", `/api/patients/${id}/break-glass`, {
        reason: "  ",
        emergency: {
          threat: "life",
          time_to_harm: "minutes",
          can_be_asked: "no",
        },
      })
    ).status,
  ).toBe(422);
  expect(
    (
      await call(admin, "POST", `/api/patients/${id}/break-glass`, {
        reason: "curious",
        emergency: {
          threat: "life",
          time_to_harm: "minutes",
          can_be_asked: "no",
        },
      })
    ).status,
  ).toBe(403);
  expect(
    (
      await call(auditor, "POST", `/api/patients/${id}/break-glass`, {
        reason: "curious",
        emergency: {
          threat: "life",
          time_to_harm: "minutes",
          can_be_asked: "no",
        },
      })
    ).status,
  ).toBe(403);

  const opened = await call(
    clinician,
    "POST",
    `/api/patients/${id}/break-glass`,
    {
      reason: "collapsed in the corridor",
      emergency: {
        threat: "life",
        time_to_harm: "minutes",
        can_be_asked: "no",
      },
    },
  );
  expect(opened.status).toBe(201);
  const left = Date.parse(opened.body.expires_at) - Date.now();
  expect(left).toBeGreaterThan(3.9 * 3600 * 1000);
  expect(left).toBeLessThan(4.01 * 3600 * 1000);
  // Asking again returns the same grant, not a longer one.
  const again = await call(
    clinician,
    "POST",
    `/api/patients/${id}/break-glass`,
    {
      reason: "again",
      emergency: {
        threat: "life",
        time_to_harm: "minutes",
        can_be_asked: "no",
      },
    },
  );
  expect(again.status).toBe(200);
  expect(again.body.id).toBe(opened.body.id);
  expect(again.body.expires_at).toBe(opened.body.expires_at);

  // Now the read is allowed.
  const read = await call(
    clinician,
    "GET",
    `/api/patients/${id}/allergies`,
    undefined,
    "treatment",
  );
  expect(read.status).toBe(200);
  // The grant does not open anything else that needs a relationship the clinician lacks: writing.
  const write = await call(
    clinician,
    "POST",
    `/api/patients/${id}/allergies`,
    {
      allergy: { substance: "Latex", status: "active" },
    },
    "treatment",
  );
  expect(write.status).toBe(403);

  // The trail: the read is flagged and names the grant; the refusal before it is not.
  const trail = await call(
    auditor,
    "GET",
    `/api/audit?patient=${id}`,
    undefined,
    "audit",
  );
  expect(trail.status).toBe(200);
  const rows = trail.body.events as AuditEvent[];
  const flagged = rows.filter((r) => r.break_glass === true);
  expect(flagged.length).toBeGreaterThanOrEqual(2); // the opening and the read
  expect(
    flagged.every((r) => r.detail?.break_glass_grant === opened.body.id),
  ).toBe(true);
  expect(rows.some((r) => r.outcome === 4 && r.break_glass === false)).toBe(
    true,
  );
  // The successful read of the allergies is itself flagged and names the grant.
  const reads = rows.filter(
    (r) => r.resource?.startsWith("AllergyIntolerance") && r.outcome === 0,
  );
  expect(reads.length).toBeGreaterThanOrEqual(1);
  expect(
    reads.every(
      (r) =>
        r.break_glass === true &&
        r.detail?.break_glass_grant === opened.body.id,
    ),
  ).toBe(true);

  // Review: the clinician can not; the auditor can, once, with a note.
  expect(
    (await call(clinician, "GET", "/api/break-glass/reviews")).status,
  ).toBe(403);
  const queue = await call(
    auditor,
    "GET",
    "/api/break-glass/reviews",
    undefined,
    "audit",
  );
  expect(queue.status).toBe(200);
  expect(queue.body.grants.some((g: Grant) => g.id === opened.body.id)).toBe(
    true,
  );
  expect(
    (
      await call(
        auditor,
        "POST",
        `/api/break-glass/reviews/${opened.body.id}`,
        { outcome: "appropriate", note: " " },
        "audit",
      )
    ).status,
  ).toBe(422);
  const done = await call(
    auditor,
    "POST",
    `/api/break-glass/reviews/${opened.body.id}`,
    {
      outcome: "appropriate",
      note: "ward round confirms a collapse",
    },
    "audit",
  );
  expect(done.status).toBe(200);
  expect(done.body.review.outcome).toBe("appropriate");
  expect(
    (
      await call(
        auditor,
        "POST",
        `/api/break-glass/reviews/${opened.body.id}`,
        { outcome: "appropriate", note: "again" },
        "audit",
      )
    ).status,
  ).toBe(409);
  const after = await call(
    auditor,
    "GET",
    "/api/break-glass/reviews",
    undefined,
    "audit",
  );
  expect(after.body.grants.some((g: Grant) => g.id === opened.body.id)).toBe(
    false,
  );
});

// A grant lifts the missing care relationship and nothing else: the patient's refusal still holds.
test("break-the-glass does not override a patient's refusal of disclosure", async () => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const admin = await devToken(ADMIN);
  const clinician = await devToken(USERNAME);
  const call = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": "treatment",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return {
      status: res.status,
      body: (await res.json().catch(() => null)) as Api,
    };
  };
  const made = await call(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zrefuse${Date.now()}`, given: ["Rae"] }],
      birth_date: `19${40 + (Date.now() % 50)}-1${Date.now() % 3}-0${1 + (Date.now() % 9)}`,
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  const consent = await call(admin, "POST", `/api/patients/${id}/consents`, {
    consent: {
      kind: "general",
      status: "active",
      provisions: [
        {
          effect: "deny",
          actors: ["clinician"],
          purposes: [],
          resources: [],
          labels: [],
          period: null,
        },
      ],
    },
  });
  expect(consent.status).toBe(201);
  expect(
    (
      await call(clinician, "POST", `/api/patients/${id}/break-glass`, {
        reason: "emergency",
        emergency: {
          threat: "life",
          time_to_harm: "minutes",
          can_be_asked: "no",
        },
      })
    ).status,
  ).toBe(201);
  const read = await call(clinician, "GET", `/api/patients/${id}/allergies`);
  expect(read.status).toBe(403);
  // No offer: break-the-glass can not lift this one.
  expect(read.body.break_glass_offer).toBeUndefined();
});

// CQ-8: needs a short idle limit, e.g. EPR_E2E_IDLE_SECONDS=140 (the warning shows 120 s before the end).
test("the idle warning shows, and one press on Stay signed in clears it and keeps the session", async ({
  page,
}) => {
  test.skip(
    !process.env.EPR_E2E_IDLE_SECONDS,
    "set EPR_E2E_IDLE_SECONDS (140) so the warning is due within seconds",
  );
  await signIn(page);
  const warning = page.getByRole("alert").filter({ hasText: "Stay signed in" });
  await expect(warning).toBeVisible({ timeout: 45_000 });
  await warning.getByRole("button", { name: "Stay signed in" }).click();
  await expect(warning).toHaveCount(0);
  // The server agrees the session is alive.
  expect(await compare(page)).toBe(200);
});

test("a clinician records a vital sign through the page; it is read back with its words and the site's time, and a patient with no care relationship shows none", async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const api = async (method: string, path: string, body?: unknown) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${admin}`,
        "content-type": "application/json",
        "x-purpose-of-use": "operations",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  const dob = () =>
    `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`;
  const make = async (given: string) => {
    const r = await api("POST", "/api/patients", {
      patient: {
        names: [{ family: `Zvitals${Date.now()}${given}`, given: [given] }],
        birth_date: dob(),
      },
    });
    expect(r.status).toBe(201);
    return r.body.id as string;
  };
  const id = await make("Alex");
  const stranger = await make("Blair");
  expect(
    (
      await api("POST", `/api/patients/${id}/relationships`, {
        relationship: {
          subject: subOf(clinician),
          kind: "care-team",
          status: "active",
        },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);

  await signIn(page);
  await page.goto(`/en-001/patients/${id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await expect(section).toContainText("No vital signs recorded");

  // A measurement from a little while ago, typed as UTC. The try-it stack's site zone is Europe/London, which is UTC
  // in winter only; with no zone set the field cannot be typed in (HO-6, seen 2026-12-12).
  const at = new Date(Date.now() - 10 * 60_000).toISOString().slice(0, 16);
  await section.getByLabel("Value (/min)").fill("131");
  await section.getByLabel(/^Measured at/).fill(at);
  await section.getByLabel("Range from (optional)").fill("60");
  await section.getByLabel("Range up to (optional)").fill("100");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText("Vital sign recorded.")).toBeVisible();
  const row = section.getByRole("listitem").filter({ hasText: "Heart rate" });
  await expect(row).toContainText("131 /min");
  await expect(row).toContainText("· High ·");
  await expect(row).toContainText("Range given: 60 to 100");

  // No range: not assessed, never normal.
  await section.getByLabel("Value (/min)").fill("70");
  await section.getByLabel(/^Measured at/).fill(at);
  await section.getByLabel("Range from (optional)").fill("");
  await section.getByLabel("Range up to (optional)").fill("");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  const bare = section.getByRole("listitem").filter({ hasText: "70 /min" });
  await expect(bare).toContainText("Not assessed (no range given)");
  await expect(bare).not.toContainText(/within|normal/i);

  // A measured time in the future is refused by the real API, and the page shows why.
  const future = new Date(Date.now() + 3 * 3600_000).toISOString().slice(0, 16);
  await section.getByLabel("Value (/min)").fill("72");
  await section.getByLabel(/^Measured at/).fill(future);
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText(/in the future/)).toBeVisible();

  // A patient the clinician has no relationship with: refused, in words that do not say "none".
  await page.goto(`/en-001/patients/${stranger}`);
  await expect(page.getByRole("region", { name: "Vital signs" })).toContainText(
    "not shown to your role",
  );
});

test('"Now" sent again after a lost answer, two minutes later, is a replay to the real idempotency layer: one record, at the first minute (HO-6)', async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const api = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": "treatment",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  const made = await api(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zreplay${Date.now()}`, given: ["Robin"] }],
      birth_date: `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`,
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  expect(
    (
      await api(admin, "POST", `/api/patients/${id}/relationships`, {
        relationship: {
          subject: subOf(clinician),
          kind: "care-team",
          status: "active",
        },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);

  await signIn(page);
  // The page's clock runs from now, so it can be moved on without waiting.
  await page.clock.install({ time: new Date() });
  await page.goto(`/en-001/patients/${id}`);
  const sent: { at: string; key: string | undefined }[] = [];
  await page.route("**/api/proxy/api/patients/*/asking-now", async (route) => {
    const req = route.request();
    if (req.method() !== "POST") return route.continue();
    sent.push({
      at: (req.postDataJSON() as { asked: { at: string } }).asked.at,
      key: req.headers()["idempotency-key"],
    });
    if (sent.length > 1) return route.continue();
    // The service stores it, and its answer is lost on the way back.
    await route.fetch();
    return route.abort("connectionreset");
  });
  const asking = page.getByRole("region", {
    name: "Asked now, or leaving against advice",
  });
  await asking.getByRole("checkbox", { name: /^Now/ }).check();
  await asking.getByLabel("What was offered").fill("admission");
  await asking.getByLabel("Risks explained").selectOption("yes");
  await asking.getByRole("button", { name: /^Mark every question/ }).click();
  await asking.getByLabel("Refused", { exact: true }).fill("admission");
  await asking.getByLabel(/^Who asked/).fill("Dr A");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => sent.length).toBe(1);
  await expect(asking.getByRole("status")).toBeVisible();
  await expect(asking.getByText("Recorded.")).toHaveCount(0);

  await page.clock.fastForward("02:00");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect(asking.getByText("Recorded.")).toBeVisible();
  expect(sent).toHaveLength(2);
  expect(sent[1]).toEqual(sent[0]);
  // The service kept one record, at the minute first sent.
  const listed = await api(clinician, "GET", `/api/patients/${id}/asking-now`);
  expect(listed.status).toBe(200);
  const records = listed.body.records as { asked: { at: string } }[];
  expect(records).toHaveLength(1);
  expect(records[0]?.asked.at).toBe(sent[0]?.at);
});

test("a form changed after a lost answer is refused by the real idempotency layer, and the page says the first may be saved (HO-6)", async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const api = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": "treatment",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  const made = await api(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zreused${Date.now()}`, given: ["Robin"] }],
      birth_date: `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`,
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  expect(
    (
      await api(admin, "POST", `/api/patients/${id}/relationships`, {
        relationship: {
          subject: subOf(clinician),
          kind: "care-team",
          status: "active",
        },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);

  await signIn(page);
  // The page's clock runs from now, so it can be moved on without waiting.
  await page.clock.install({ time: new Date() });
  await page.goto(`/en-001/patients/${id}`);
  const sent: { at: string; key: string | undefined }[] = [];
  await page.route("**/api/proxy/api/patients/*/asking-now", async (route) => {
    const req = route.request();
    if (req.method() !== "POST") return route.continue();
    sent.push({
      at: (req.postDataJSON() as { asked: { at: string } }).asked.at,
      key: req.headers()["idempotency-key"],
    });
    if (sent.length > 1) return route.continue();
    // The service stores it, and its answer is lost on the way back.
    await route.fetch();
    return route.abort("connectionreset");
  });
  const asking = page.getByRole("region", {
    name: "Asked now, or leaving against advice",
  });
  await asking.getByRole("checkbox", { name: /^Now/ }).check();
  await asking.getByLabel("What was offered").fill("admission");
  await asking.getByLabel("Risks explained").selectOption("yes");
  await asking.getByRole("button", { name: /^Mark every question/ }).click();
  await asking.getByLabel("Refused", { exact: true }).fill("admission");
  await asking.getByLabel(/^Who asked/).fill("Dr A");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => sent.length).toBe(1);
  await expect(asking.getByRole("status")).toBeVisible();
  await expect(asking.getByText("Recorded.")).toHaveCount(0);

  await asking.getByLabel(/^Who asked/).fill("Dr B, registrar");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect(asking.getByRole("status")).toHaveText(
    "This form was sent before with different details, and that first sending may have been saved. Reload the page to see what was recorded before you send it again.",
  );
  expect(sent).toHaveLength(2);
  // The first was stored; the changed form was not.
  const listed = await api(clinician, "GET", `/api/patients/${id}/asking-now`);
  expect(listed.status).toBe(200);
  const records = listed.body.records as { asked: { by: string } }[];
  expect(records).toHaveLength(1);
  expect(records[0]?.asked.by).toBe("Dr A");
});

test("a clinician corrects a vital sign and then marks it entered in error; the real API ends at version 3, entered in error, value kept", async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const call = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": "operations",
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  const made = await call(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zcorrect${Date.now()}`, given: ["Casey"] }],
      birth_date: "1971-03-14",
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  expect(
    (
      await call(admin, "POST", `/api/patients/${id}/relationships`, {
        relationship: {
          subject: subOf(clinician),
          kind: "care-team",
          status: "active",
        },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);

  await signIn(page);
  await page.goto(`/en-001/patients/${id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  const at = new Date(Date.now() - 10 * 60_000).toISOString().slice(0, 16);
  await section.getByLabel("Value (/min)").fill("172");
  await section.getByLabel(/^Measured at/).fill(at);
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText("Vital sign recorded.")).toBeVisible();

  // Correct it: a reason is needed, then the real API stores version 2.
  await section.getByRole("button", { name: "Correct", exact: true }).click();
  await expect(section.getByLabel("Value (/min)")).toHaveValue("172");
  await section.getByLabel("Value (/min)").fill("72");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect(
    section.getByText("Say what you are correcting and why."),
  ).toBeVisible();
  await section
    .getByLabel("Reason for this entry (needed for an old reading)")
    .fill("keyed 172 for 72");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect(
    section.getByText("Correction saved as a new version."),
  ).toBeVisible();
  const row = section.getByRole("listitem").filter({ hasText: "Heart rate" });
  await expect(row).toContainText("72 /min");
  await expect(row).toContainText("version 2");
  await expect(row).not.toContainText("172");

  // Mark it entered in error: it leaves the main list and is kept, struck through.
  await row.getByRole("button", { name: "Mark entered in error" }).click();
  await section
    .getByLabel("Why this entry was a mistake")
    .fill("wrong patient");
  await section
    .getByRole("button", { name: "Confirm entered in error" })
    .click();
  await expect(
    section.getByText("Marked entered in error. It is kept, not deleted."),
  ).toBeVisible();
  await expect(section.getByText("Entered in error (1)")).toBeVisible();
  await expect(
    section.getByRole("button", { name: "Mark entered in error" }),
  ).toHaveCount(0);

  // The real API agrees: one observation, version 3, entered in error, value kept.
  const list = await call(clinician, "GET", `/api/patients/${id}/observations`);
  expect(list.body.observations).toHaveLength(1);
  expect(list.body.observations[0]).toMatchObject({
    version: 3,
    status: "entered-in-error",
    value: 72,
  });
});

test("a clinician records, corrects, ends and reopens a suspicion through the page; the real API keeps every version and outcome", async ({
  page,
}) => {
  test.skip(!ADMIN, "set EPR_E2E_ADMIN_USERNAME");
  const subOf = (t: string) =>
    JSON.parse(Buffer.from(t.split(".")[1]!, "base64url").toString())
      .sub as string;
  const [admin, clinician] = await Promise.all([
    devToken(ADMIN),
    devToken(USERNAME),
  ]);
  const api = async (
    token: string,
    method: string,
    path: string,
    body?: unknown,
    purpose = "operations",
  ) => {
    const res = await fetch(`${API}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        "x-purpose-of-use": purpose,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  const made = await api(admin, "POST", "/api/patients", {
    patient: {
      names: [{ family: `Zsuspicion${Date.now()}`, given: ["Cerys"] }],
      birth_date: `19${40 + Math.floor(Math.random() * 40)}-0${1 + Math.floor(Math.random() * 9)}-${10 + Math.floor(Math.random() * 18)}`,
    },
  });
  expect(made.status).toBe(201);
  const id = made.body.id as string;
  expect(
    (
      await api(admin, "POST", `/api/patients/${id}/relationships`, {
        relationship: {
          subject: subOf(clinician),
          kind: "care-team",
          status: "active",
        },
        reason: "e2e",
      })
    ).status,
  ).toBe(201);
  const sent = await api(
    clinician,
    "POST",
    `/api/patients/${id}/referrals`,
    {
      referral: {
        recipient: "Colorectal clinic",
        reason: "Rectal bleeding",
        question: "Please assess",
        priority: "urgent",
      },
    },
    "treatment",
  );
  expect(sent.status, JSON.stringify(sent.body)).toBe(201);
  const rid = sent.body.id as string;

  await signIn(page);
  await page.goto(`/en-001/patients/${id}`);
  const section = page.getByRole("region", { name: "Referrals" });
  await section.getByText("Record a suspicion on this referral").click();
  await section.getByLabel("Pathway").selectOption("suspected-cancer-wales");
  await section
    .getByLabel("Suspected condition, in your words")
    .fill("Suspected lower GI cancer");
  // The form asks for the site's time (try-it and the README's stack use Europe/London).
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat("en-GB", {
      timeZone: "Europe/London",
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    })
      .formatToParts(new Date(Date.now() - 60 * 60_000))
      .map((x) => [x.type, x.value]),
  );
  await section
    .getByLabel("Point of suspicion (site time, Europe/London)")
    .fill(
      `${parts.year}-${parts.month}-${parts.day}T${parts.hour}:${parts.minute}`,
    );
  await section.getByLabel("Raised by").selectOption("clinician");
  await section.getByLabel("Who or what, named").fill("Dr Gwen Hughes");
  await section
    .getByLabel("Grounds", { exact: true })
    .selectOption("criterion");
  await section
    .getByLabel("Grounds, in words")
    .fill("NG12 unexplained rectal bleeding");
  await section.getByLabel("No, not told").check();
  await section.getByLabel("Primary cancer site").selectOption("03");
  await section.getByRole("button", { name: "Record suspicion" }).click();
  await expect(
    section.getByText("Suspected: Suspected lower GI cancer"),
  ).toBeVisible();
  await expect(section.getByText(/has NOT been told/)).toBeVisible();
  await expect(
    section.getByText(/Primary cancer site: Lower GI \(03/),
  ).toBeVisible();
  await expect(section.getByText(/This pathway is a draft/)).toBeVisible();

  await section.getByText("Correct this suspicion").click();
  await section.getByLabel("Yes, told").check();
  await section
    .getByLabel("Why it is corrected")
    .fill("Discussed with the patient");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect(
    section.getByText("The patient has been told what is suspected."),
  ).toBeVisible();

  await section.getByText("Record the outcome").click();
  await section
    .getByLabel("Outcome", { exact: true })
    .selectOption("ruled-out");
  await section.getByLabel("Who ruled it out").fill("Mr Jones");
  await section
    .getByLabel("What it rests on, or why it was withdrawn")
    .fill("Normal colonoscopy");
  await section.getByRole("button", { name: "Record outcome" }).click();
  await expect(section.getByText("Ruled out by Mr Jones")).toBeVisible();

  await section.getByText("This outcome was entered in error").click();
  await section
    .getByLabel("Why it was entered in error")
    .fill("Another patient's report");
  await section.getByRole("button", { name: "Mark entered in error" }).click();
  await expect(
    section.getByText("Earlier outcomes entered in error: 1."),
  ).toBeVisible();
  await expect(
    section.getByText(/^Open: no outcome is recorded/),
  ).toBeVisible();

  const history = await api(
    clinician,
    "GET",
    `/api/patients/${id}/referrals/${rid}/suspicion`,
    undefined,
    "treatment",
  );
  expect(history.status).toBe(200);
  expect(history.body.versions).toHaveLength(2);
  expect(history.body.current.suspicion.patient_told).toBe("told");
  expect(history.body.current.changed).toEqual(["patient_told"]);
  expect(history.body.current.suspicion.subtype).toEqual({
    scheme: "wales-primary-cancer-site",
    code: "03",
  });
  expect(history.body.open).toBe(true);
  expect(history.body.outcomes_in_error[0].reason).toBe(
    "Another patient's report",
  );
});

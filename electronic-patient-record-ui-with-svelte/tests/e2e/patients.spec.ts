import AxeBuilder from "@axe-core/playwright";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { Page, Route } from "@playwright/test";
import { expect, test } from "./fixtures";
import type { Json } from "./json";
import { mobileAudit } from "./mobile";
import { NATIONAL_NUMBER_SYSTEM } from "../../src/lib/patient";
// A page in another locale has that locale's labels: find its controls by the words of its own table.
import { AR } from "../../src/lib/strings.ar";
import { DE } from "../../src/lib/strings.de";
import { ZH } from "../../src/lib/strings.zh";

const NATIONAL = NATIONAL_NUMBER_SYSTEM;
const ANN = {
  id: "11111111-1111-4111-8111-111111111111",
  version: 2,
  author: "dr-who",
  patient: {
    id: "11111111-1111-4111-8111-111111111111",
    names: [
      { family: "Smith", given: ["Ann"] },
      { family: "Jones", given: [] },
    ],
    birth_date: "1980-03-14",
    sex: "female",
    identifiers: [{ system: NATIONAL, value: "9434765919" }],
    addresses: [],
    telecom: [{ system: "email", value: "ann@example.org" }],
  },
  // A site that has set its zone; without this no time can be typed (CQ-48).
  site_time_zone: "UTC",
  site_time_zone_set: true,
};
const CANDIDATE = {
  existing: ANN,
  score: 0.97,
  decision: "auto_link",
  fields: [],
  deterministic: "same national health number",
  conflicts: [],
};

// What the API answers a PUT with: the stored version only, none of the view fields a GET adds (CQ-48).
const saved = (version: number, patient: unknown) => ({
  id: ANN.id,
  version,
  author: ANN.author,
  patient,
  drill: false,
});

const json = (route: Route, status: number, body: unknown) =>
  route.fulfill({ status, json: body });

const NOT_RECORDED = {
  allergies: [],
  statement: null,
  summary: { state: "not-recorded" },
};
const stubAllergies = (
  page: Page,
  body: unknown = NOT_RECORDED,
  status = 200,
) =>
  page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    route.request().method() === "GET"
      ? json(route, status, body)
      : route.fallback(),
  );

// XP-2: wherever a test looks with axe, the page is also looked at 320 CSS px wide (WCAG 1.4.10): it does not scroll
// sideways, and no link or button is under 24 px high (2.5.8), but a link inside a sentence.
async function reflow(page: Page) {
  const size = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 640 });
  const found = await page.evaluate(() => {
    const doc = document.documentElement;
    const wide = [...document.body.querySelectorAll("*")]
      .filter((e) => {
        const r = e.getBoundingClientRect();
        return (
          r.width > 0 &&
          r.right > doc.clientWidth + 1 &&
          !e.closest(".table-scroll, .sr-only, thead")
        );
      })
      .map((e) => e.outerHTML.slice(0, 80));
    const low = [...document.querySelectorAll("a[href], button, summary")]
      .filter((e) => {
        const r = e.getBoundingClientRect();
        const sentence =
          e.tagName === "A" &&
          [...(e.parentElement?.childNodes ?? [])].some(
            (n) =>
              n.nodeType === Node.TEXT_NODE &&
              (n.textContent ?? "").trim().length > 3,
          );
        return (
          r.width > 0 &&
          r.height > 1 &&
          r.height < 24 &&
          !sentence &&
          !e.closest(".sr-only")
        );
      })
      .map(
        (e) =>
          `${e.outerHTML.slice(0, 80)} ${e.getBoundingClientRect().height}`,
      );
    // A tick box or radio button is its own size, on the line where its words begin (CQ-43): never stretched like a field.
    const apart = [
      ...document.querySelectorAll<HTMLElement>(
        "input[type=checkbox], input[type=radio]",
      ),
    ]
      .filter((e) => {
        const box = e.getBoundingClientRect();
        if (box.width === 0 || e.closest(".sr-only")) return false;
        if (box.width > 32) return true;
        const words = [...(e.closest("label")?.childNodes ?? [])].find(
          (n) => n.nodeType === Node.TEXT_NODE && (n.textContent ?? "").trim(),
        );
        if (!words) return false;
        const range = document.createRange();
        range.selectNodeContents(words);
        const line = [...range.getClientRects()].find((r) => r.width > 1);
        return !!line && (line.top >= box.bottom || line.bottom <= box.top);
      })
      .map((e) => `${e.outerHTML.slice(0, 80)} ${e.offsetWidth}`);
    return {
      apart: apart.slice(0, 5),
      // The number, since text that sticks out of its box sticks no box out; and the boxes that do, to say where.
      sideways: Math.max(0, doc.scrollWidth - doc.clientWidth - 1),
      boxes: doc.scrollWidth - doc.clientWidth > 1 ? wide.slice(0, 5) : [],
      low: low.slice(0, 5),
    };
  });
  if (size) await page.setViewportSize(size);
  expect(found, `${page.url()} at 320 px`).toEqual({
    apart: [],
    sideways: 0,
    boxes: [],
    low: [],
  });
}

async function axe(page: Page) {
  const { title, project } = test.info();
  await mobileAudit(page, title, project.name);
  const r = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag22aa"])
    .analyze();
  expect(r.violations).toEqual([]);
  await reflow(page);
}

test("an empty search sends nothing and says why", async ({ page }) => {
  let requests = 0;
  await page.route("**/api/proxy/api/patients?**", (route) => {
    requests += 1;
    return json(route, 200, { results: [], limit: 50 });
  });
  await page.goto("/en-001/patients");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "Enter at least one search term.",
  );
  expect(requests).toBe(0);
});

test("a search lists matches and links to each record", async ({ page }) => {
  let url = "";
  await page.route("**/api/proxy/api/patients?**", (route) => {
    url = route.request().url();
    return json(route, 200, { results: [ANN], limit: 50 });
  });
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smi");
  await page.getByLabel("National health number").fill("943 476 5919");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(
    page.getByRole("cell", { name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  const q = new URL(url).searchParams;
  expect(q.get("family")).toBe("Smi");
  expect(q.get("identifier")).toBe(`${NATIONAL}|9434765919`);
  await axe(page);
  await expect(page.getByRole("link", { name: /^Open/ })).toHaveAttribute(
    "href",
    `/en-001/patients/${ANN.id}`,
  );
});

test("a search follows the API's next link with Show more, and stops when there is none", async ({
  page,
}) => {
  const BOB = {
    ...ANN,
    id: "00000000-0000-4000-8000-0000000000b2",
    patient: { ...ANN.patient, names: [{ family: "Smith", given: ["Bob"] }] },
  };
  const asked: string[] = [];
  await page.route("**/api/proxy/api/patients?**", (route) => {
    const url = new URL(route.request().url());
    asked.push(url.search);
    if (url.searchParams.get("cursor") === "c1")
      return json(route, 200, { results: [BOB], limit: 50 });
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      headers: { link: '</api/patients?family=Smi&cursor=c1>; rel="next"' },
      body: JSON.stringify({ results: [ANN], limit: 50 }),
    });
  });
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smi");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(
    page.getByRole("cell", { name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  await expect(page.getByText(/More may match than are shown/)).toBeVisible();
  await axe(page);
  await page.getByRole("button", { name: "Show more results" }).click();
  // The next page is added below; the first stays.
  await expect(
    page.getByRole("cell", { name: "Smith, Bob", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("cell", { name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Show more results" }),
  ).toHaveCount(0);
  await expect(page.getByText(/More may match than are shown/)).toHaveCount(0);
  expect(asked).toEqual(["?family=Smi", "?family=Smi&cursor=c1"]);
});

// CQ-49: a page can be empty with more to follow (the API stops after so many rows it may not show).
test("an empty page with a next link offers it and says nothing matches only on an empty last page", async ({
  page,
}) => {
  const asked: string[] = [];
  let last: unknown[] = [ANN];
  await page.route("**/api/proxy/api/patients?**", (route) => {
    const url = new URL(route.request().url());
    asked.push(url.search);
    if (url.searchParams.get("cursor") === "c1")
      return json(route, 200, { results: last, limit: 50 });
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      headers: { link: '</api/patients?family=Smi&cursor=c1>; rel="next"' },
      body: JSON.stringify({ results: [], limit: 50 }),
    });
  });
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smi");
  const search = page.getByRole("button", { name: "Search", exact: true });
  const more = page.getByRole("button", { name: "Show more results" });
  const nothing = page.getByText("No patient matches.");
  await search.click();
  await expect(more).toBeVisible();
  await expect(page.getByText(/More may match than are shown/)).toBeVisible();
  await expect(nothing).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
  await axe(page);
  await more.click();
  await expect(
    page.getByRole("cell", { name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  await expect(more).toHaveCount(0);
  await expect(nothing).toHaveCount(0);

  last = [];
  await search.click();
  await expect(nothing).toHaveCount(0);
  await more.click();
  await expect(nothing).toBeVisible();
  await expect(more).toHaveCount(0);
  expect(asked).toHaveLength(4);
});

test("the banner names a refusal of treatment in its words, says none recorded and never none, and is loud when it cannot read", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await stubAllergies(page, {
    allergies: [],
    statement: null,
    summary: { state: "none" },
  });
  const answers: Array<[number, unknown]> = [
    [
      200,
      {
        summary: { state: "recorded" },
        refusals: [
          {
            id: "r1",
            from_merged_record: false,
            refusal: {
              treatment: "blood products",
              state: "stands",
              identity: "certain",
            },
          },
          {
            id: "r2",
            from_merged_record: true,
            refusal: {
              treatment: "ventilation",
              state: "doubted",
              identity: "certain",
            },
          },
        ],
      },
    ],
    [200, { refusals: [], summary: { state: "none-recorded" } }],
    [500, {}],
    [403, { detail: "forbidden" }],
  ];
  let answer = 0;
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals",
    (route) => {
      const [status, body] = answers[answer]!;
      return json(route, status, body);
    },
  );
  const banner = page.getByRole("region", { name: "Patient banner" });
  const line = banner.locator(".refusals");

  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(line).toHaveText(
    "Refusal of treatment recorded (wording unreviewed): blood products; ventilation (doubted, on a merged record)",
  );
  await expect(line).toHaveClass(/high/);
  await axe(page);

  answer = 1;
  await page.reload();
  await expect(line).toContainText(
    "none recorded here. This does not mean there are none.",
  );
  await expect(line).not.toHaveClass(/high/);

  answer = 2;
  await page.reload();
  await expect(line).toContainText(
    "could not be read. Treat refusals as not known, not as none.",
  );
  await expect(line).toHaveClass(/high/);

  // A role that may not read refusals is shown no line, rather than a line that reads as none.
  answer = 3;
  await page.reload();
  await expect(banner).toContainText("Allergies");
  await expect(line).toHaveCount(0);
});

test("the emergency sheet shows each refusal of treatment in full, says none recorded and never none, and is loud when it cannot read", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const full = {
    id: "r1",
    from_merged_record: false,
    refusal: {
      kind: "advance",
      treatment: "blood products",
      accepts: "albumin",
      circumstances: "any surgery",
      if_life_at_risk: "yes",
      form: {
        written: "yes",
        signed: "yes",
        witnessed: "yes",
        witnesses: 2,
        seen: "copy",
        kept: "with the patient's daughter",
      },
      made_on: "2024-05",
      confirmed_on: "2026-01-10",
      said_by: "patient",
      identity: "certain",
      state: "stands",
      late_entry: {
        occurred_at: "2026-12-13T21:15:00.000000Z",
        source: "downtime",
      },
    },
  };
  const answers: Array<[number, unknown]> = [
    [
      200,
      {
        summary: { state: "recorded" },
        refusals: [
          full,
          {
            id: "r2",
            from_merged_record: false,
            refusal: {
              treatment: "dialysis",
              state: "entered-in-error",
              identity: "certain",
            },
          },
        ],
      },
    ],
    [200, { refusals: [], summary: { state: "none-recorded" } }],
    [500, {}],
    [403, { detail: "forbidden" }],
  ];
  // Implants are their own section (OM-8), answered here so that only the refusals speak.
  await page.route("**/api/proxy/api/patients/*/implants", (route) =>
    json(route, 200, {
      implants: [],
      summary: {
        state: "none-recorded",
        in_place: [],
        mri_unsafe_in_place: [],
        mri_not_known_in_place: [],
      },
    }),
  );
  let answer = 0;
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals",
    (route) => {
      const [status, body] = answers[answer]!;
      return json(route, status, body);
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}/emergency`);
  await expect(
    page.getByRole("heading", {
      name: "Emergency sheet: refusals of treatment",
    }),
  ).toBeVisible();
  await expect(page.getByText(/^Unreviewed: this sheet/)).toBeVisible();
  const card = page.getByRole("article");
  await expect(card).toHaveCount(1);
  await expect(
    card.getByRole("heading", { name: "blood products" }),
  ).toBeVisible();
  for (const words of [
    "Stands",
    "made in advance",
    "albumin",
    "any surgery",
    "it says so",
    "the person",
    "2024-05",
    "2026-01-10",
    "witnessed: yes (2)",
    "a copy",
    "with the patient's daughter",
  ]) {
    await expect(card).toContainText(words);
  }
  // CA-9: written down after a downtime, with when it was told beside it.
  await expect(card.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  await expect(page.getByRole("button", { name: "Print" })).toBeVisible();
  // OM-5: the Print button records the print first; the paper says whether it was recorded.
  let printedStatus = 201;
  const printedBodies: unknown[] = [];
  await page.route("**/api/proxy/api/patients/*/printed", (route) => {
    printedBodies.push(route.request().postDataJSON());
    return printedStatus === 201
      ? json(route, 201, {
          page: "emergency",
          printed_at: "2026-12-08T10:00:00Z",
        })
      : json(route, 500, { code: "audit" });
  });
  await page.evaluate(() => {
    window.print = () => {};
  });
  await page.getByRole("button", { name: "Print" }).click();
  await page.emulateMedia({ media: "print" });
  await expect(
    page.getByText(/This print is recorded in the record's access log/),
  ).toBeVisible();
  expect(printedBodies).toEqual([{ page: "emergency", version: ANN.version }]);
  // Sign-in is off here, so the paper names nobody.
  await expect(page.getByText(/Printed by/)).toHaveCount(0);
  printedStatus = 500;
  await page.emulateMedia({ media: "screen" });
  await expect(page.getByText(/This print is recorded/)).toBeHidden();
  await page.getByRole("button", { name: "Print" }).click();
  await page.emulateMedia({ media: "print" });
  await expect(
    page.getByText(/could not be recorded in the record's access log/),
  ).toBeVisible();
  await page.emulateMedia({ media: "screen" });
  await axe(page);

  answer = 1;
  await page.reload();
  await expect(
    page.getByText(/None recorded here. This does not mean there are none/),
  ).toBeVisible();
  answer = 2;
  await page.reload();
  await expect(page.getByRole("alert")).toContainText(
    "could not be read. Treat refusals as not known, not as none.",
  );
  answer = 3;
  await page.reload();
  await expect(
    page.getByText("Your role does not show refusals of treatment."),
  ).toBeVisible();

  // One link from the record.
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("link", { name: /emergency sheet/ }),
  ).toHaveAttribute("href", `/en-001/patients/${ANN.id}/emergency`);
});

test("a refusal of treatment is recorded from the person's words, with not known for the rest and nothing guessed", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let recorded = false;
  const sent: Json[] = [];
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals",
    (route) => {
      if (route.request().method() === "POST") {
        sent.push(route.request().postDataJSON());
        if (sent.length === 1)
          return json(route, 422, {
            errors: ["made_on must be YYYY, YYYY-MM or YYYY-MM-DD"],
          });
        recorded = true;
        return json(route, 201, { id: "r1", version: 1 });
      }
      return json(
        route,
        200,
        recorded
          ? {
              summary: { state: "recorded" },
              refusals: [
                {
                  id: "r1",
                  from_merged_record: false,
                  refusal: {
                    treatment: "blood products",
                    state: "stands",
                    identity: "certain",
                  },
                },
              ],
            }
          : { refusals: [], summary: { state: "none-recorded" } },
      );
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Record a refusal of treatment",
  });
  await expect(section).toBeVisible();
  await axe(page);

  // Nothing is sent while a question is unanswered, and the screen names each.
  await section
    .getByLabel(/What is refused, in their words/)
    .fill("blood products");
  await section.getByRole("button", { name: "Record the refusal" }).click();
  await expect(section.getByRole("status")).toContainText(
    "Answer, or mark as not known:",
  );
  await expect(section.getByRole("status")).toContainText(
    "What kind of refusal",
  );
  expect(sent).toHaveLength(0);

  // Not known for the rest fills only what is unanswered; the kind is never guessed.
  await section.getByLabel(/^Who said it/).selectOption("patient");
  await section
    .getByRole("button", {
      name: /Mark every question not yet answered as not known/,
    })
    .click();
  await section.getByRole("button", { name: "Record the refusal" }).click();
  await expect(section.getByRole("status")).toContainText(
    "What kind of refusal",
  );
  expect(sent).toHaveLength(0);
  await section.getByLabel(/^What kind of refusal/).selectOption("spoken-now");
  await section.getByLabel(/^Made on/).fill("last spring");
  await section.getByRole("button", { name: "Record the refusal" }).click();
  // The API's reason is shown as it says it.
  await expect(section.getByRole("status")).toHaveText(
    "made_on must be YYYY, YYYY-MM or YYYY-MM-DD",
  );
  await section.getByLabel(/^Made on/).fill("");
  await section.getByRole("button", { name: "Record the refusal" }).click();
  await expect(section.getByRole("status")).toHaveText("Recorded.");
  expect(sent[1]).toEqual({
    refusal: {
      kind: "spoken-now",
      treatment: "blood products",
      if_life_at_risk: "not-stated",
      form: {
        written: "not-known",
        signed: "not-known",
        witnessed: "not-known",
        seen: "not-seen",
      },
      said_by: "patient",
      identity: "certain",
      state: "stands",
    },
  });
  // The banner follows.
  await expect(
    page.getByRole("region", { name: "Patient banner" }).locator(".refusals"),
  ).toContainText("blood products");
});

// XP-18: a device in another zone than the site.
test.describe("typed time of a withdrawal heard", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  test("a refusal on record is doubted, a withdrawal heard is kept as doubted, and each change says why", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
    );
    const onRecord = {
      id: "r1",
      version: 1,
      from_merged_record: false,
      refusal: {
        kind: "spoken-now",
        treatment: "blood products",
        if_life_at_risk: "not-stated",
        form: {
          written: "no",
          signed: "no",
          witnessed: "no",
          seen: "not-seen",
        },
        said_by: "patient",
        identity: "certain",
        state: "stands",
      },
    };
    const puts: Json[] = [];
    const answers = [200, 200, 409, 403];
    await page.route(
      "**/api/proxy/api/patients/*/treatment-refusals**",
      (route) => {
        if (route.request().method() === "PUT") {
          puts.push(route.request().postDataJSON());
          const status = answers[puts.length - 1]!;
          return json(
            route,
            status,
            status === 200
              ? { id: "r1", version: puts.length + 1 }
              : { detail: "x" },
          );
        }
        return json(route, 200, {
          summary: { state: "recorded" },
          refusals: [onRecord],
        });
      },
    );
    await page.goto(`/en-001/patients/${ANN.id}`);
    const section = page.getByRole("region", {
      name: "Record a refusal of treatment",
    });
    const item = section
      .getByRole("listitem")
      .filter({ hasText: "blood products" });
    await expect(item).toContainText("Stands");

    // A doubt needs why, and is the whole record with the doubt, from the version on screen.
    await item.getByRole("button", { name: "Doubt it" }).click();
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText(
      "Say why: it is kept with the new version.",
    );
    expect(puts).toHaveLength(0);
    await item.getByLabel(/^Why it is doubted/).fill("said while in pain");
    await axe(page);
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText("Recorded.");
    expect(puts[0]).toEqual({
      refusal: {
        ...onRecord.refusal,
        state: "doubted",
        doubt: "said while in pain",
      },
      expected_version: 1,
      reason: "said while in pain",
    });

    // A withdrawal heard is kept as heard, and doubted: no rule in force ends a refusal.
    await item.getByRole("button", { name: "A withdrawal was heard" }).click();
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText(
      "Say who heard it and when.",
    );
    await item.getByLabel(/^Who heard, read or saw it/).fill("the night nurse");
    await item
      .getByLabel("When (required) (site time, America/New_York)")
      .fill("2026-11-26T22:15");
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText("Recorded.");
    const heard = puts[1] as unknown as {
      refusal: {
        state: string;
        doubt: string;
        withdrawal: { how: string; noticed_by: string; at: string };
      };
    };
    expect(heard.refusal.state).toBe("doubted");
    expect(heard.refusal.doubt).toMatch(
      /No rule in force says it ends the refusal/,
    );
    expect(heard.refusal.withdrawal.how).toBe("spoken");
    expect(heard.refusal.withdrawal.noticed_by).toBe("the night nurse");
    expect(heard.refusal.withdrawal.at).toBe("2026-11-27T03:15:00Z");

    // Someone else first: said, and the list reloaded.
    await item.getByRole("button", { name: "Doubt it" }).click();
    await item.getByLabel(/^Why it is doubted/).fill("again");
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText(
      "Someone changed this meanwhile. The list was reloaded.",
    );

    // Entered in error by a role that may not: the API's refusal is said.
    await item.getByRole("button", { name: "Entered in error" }).click();
    await item.getByLabel(/^Why it was entered in error/).fill("wrong patient");
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("status")).toHaveText(
      "Your role does not allow this.",
    );
    expect(
      (puts[3] as unknown as { refusal: { state: string } }).refusal.state,
    ).toBe("entered-in-error");
  });
});

test("a doubted refusal can stand again with why, and one with a withdrawal heard cannot", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const base = {
    kind: "spoken-now",
    if_life_at_risk: "not-stated",
    form: { written: "no", signed: "no", witnessed: "no", seen: "not-seen" },
    said_by: "patient",
    identity: "certain",
    state: "doubted",
  };
  const puts: Json[] = [];
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals**",
    (route) => {
      if (route.request().method() === "PUT") {
        puts.push(route.request().postDataJSON());
        return json(route, 200, { id: "r1", version: 3 });
      }
      return json(route, 200, {
        summary: { state: "recorded" },
        refusals: [
          {
            id: "r1",
            version: 2,
            from_merged_record: false,
            refusal: {
              ...base,
              treatment: "blood products",
              doubt: "said in pain",
            },
          },
          {
            id: "r2",
            version: 2,
            from_merged_record: false,
            refusal: {
              ...base,
              treatment: "ventilation",
              doubt: "heard",
              withdrawal: {
                how: "spoken",
                noticed_by: "a nurse",
                at: "2026-11-26T10:00:00Z",
              },
            },
          },
        ],
      });
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Record a refusal of treatment",
  });
  const doubted = section
    .getByRole("listitem")
    .filter({ hasText: "blood products" });
  const heard = section
    .getByRole("listitem")
    .filter({ hasText: "ventilation" });
  await expect(heard).toContainText("it cannot stand again");
  await expect(
    heard.getByRole("button", { name: "It stands after all" }),
  ).toHaveCount(0);
  await doubted.getByRole("button", { name: "It stands after all" }).click();
  await doubted
    .getByLabel(/^Why the doubt is resolved/)
    .fill("asked again, calm, the same answer");
  await doubted.getByRole("button", { name: "Save the change" }).click();
  await expect(section.getByRole("status")).toHaveText("Recorded.");
  // The doubt leaves the record and stays in the history, with why.
  expect(puts[0]).toEqual({
    refusal: { ...base, treatment: "blood products", state: "stands" },
    expected_version: 2,
    reason: "asked again, calm, the same answer",
  });
});

test("a search with no match says so; a refusal is announced", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients?**", (route) =>
    json(route, 200, { results: [], limit: 50 }),
  );
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Nobody");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByText("No patient matches.")).toBeVisible();

  await page.unroute("**/api/proxy/api/patients?**");
  await page.route("**/api/proxy/api/patients?**", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "Your role does not allow this.",
  );
});

test("a birth date the service cannot read is said, and never that nobody matches (RV-20)", async ({
  page,
}) => {
  const english =
    "birth_date is not a real date written YYYY, YYYY-MM or YYYY-MM-DD, from the year 1800";
  await page.route("**/api/proxy/api/patients?**", (route) =>
    json(route, 400, {
      detail: english,
      errors: [english],
      error_codes: ["birth_date_invalid"],
    }),
  );
  for (const [locale, name, search, words] of [
    ["en-001", /^Birth date/, "Search", english],
    ["de-de", /^Geburtsdatum/, "Suchen", "ein echtes Datum sein"],
  ] as const) {
    await page.goto(`/${locale}/patients`);
    await page.getByLabel(name).fill("14/03/1980");
    await page.getByRole("button", { name: search, exact: true }).click();
    const said = page.getByRole("alert");
    await expect(said).toContainText(words);
    if (locale === "en-001") {
      await expect(said).toContainText(
        "This does not mean that the person has no record here.",
      );
      await expect(page.getByText("No patient matches.")).toHaveCount(0);
    }
  }
});

test("registering shows the server's validation problems", async ({ page }) => {
  await page.route("**/api/proxy/api/patients", (route) =>
    json(route, 422, {
      errors: ["National health number fails the modulus 11 check"],
    }),
  );
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByLabel("National health number").fill("9434765910");
  await page.getByRole("button", { name: "Register" }).click();
  await expect(
    page.getByText("National health number fails the modulus 11 check"),
  ).toBeVisible();
  await axe(page);
});

test("registration problems come by code, in the page's language, with the API's English for an unknown code", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients", (route) =>
    json(route, 422, {
      errors: [
        "National health number fails the modulus 11 check",
        "something new the UI has no code for",
      ],
      error_codes: ["national_number_check_digit", "brand_new"],
    }),
  );
  await page.goto("/de-001/patients/new");
  await page.getByLabel(DE.family).fill("Smith");
  await page.locator("main form button[type=submit]").click();
  await expect(
    page.getByText(
      "Die nationale Gesundheitsnummer besteht die Prüfziffernprüfung nicht.",
    ),
  ).toBeVisible();
  await expect(
    page.getByText("something new the UI has no code for"),
  ).toBeVisible();
  await expect(
    page.getByText("National health number fails the modulus 11 check"),
  ).toHaveCount(0);
});

test("a possible duplicate is shown side by side and needs a reason to override", async ({
  page,
}) => {
  const bodies: Record<string, unknown>[] = [];
  await page.route("**/api/proxy/api/patients", async (route) => {
    const body = route.request().postDataJSON() as Record<string, unknown>;
    bodies.push(body);
    if (body.override_reason)
      return json(route, 201, {
        ...ANN,
        id: "22222222-2222-4222-8222-222222222222",
        version: 1,
      });
    return json(route, 409, {
      detail: "possible duplicate",
      candidates: [CANDIDATE],
    });
  });
  await page.route(
    "**/api/proxy/api/patients/22222222-2222-4222-8222-222222222222",
    (route) =>
      json(route, 200, {
        ...ANN,
        id: "22222222-2222-4222-8222-222222222222",
        version: 1,
      }),
  );
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByLabel("Given name").fill("Ann");
  await page.getByLabel("Birth date").fill("1980-03-14");
  await page.getByLabel("National health number").fill("943 476 5919");
  await page.getByRole("button", { name: "Register", exact: true }).click();

  await expect(
    page.getByRole("heading", {
      name: "This patient may already be registered",
    }),
  ).toBeVisible();
  await expect(
    page.getByText("Very alike. A person must decide"),
  ).toBeVisible();
  await expect(page.getByText(/automatic/i)).toHaveCount(0);
  await expect(page.getByText("same national health number")).toBeVisible();
  const table = page.getByRole("table");
  await expect(
    table.getByRole("columnheader", { name: "As entered" }),
  ).toBeVisible();
  await expect(
    table.getByRole("row", { name: /Family name Smith Smith \(same\)/ }),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the existing record" }),
  ).toHaveAttribute("href", `/en-001/patients/${ANN.id}`);
  await axe(page);

  // No reason: nothing is sent.
  await page.getByRole("button", { name: "Register anyway" }).click();
  await expect(
    page.getByRole("alert").filter({ hasText: "Give the reason" }),
  ).toBeVisible();
  expect(bodies).toHaveLength(1);

  await page
    .getByLabel(/This is a different person/)
    .fill("twin brother, same birth date");
  await page.getByRole("button", { name: "Register anyway" }).click();
  await expect(page).toHaveURL(/\/en-001\/patients\/22222222-/);
  expect(bodies).toHaveLength(2);
  expect(bodies[1]?.override_reason).toBe("twin brother, same birth date");
  expect(bodies[0]?.override_reason).toBeUndefined();
});

test("editing sends the expected version and keeps what the form does not show", async ({
  page,
}) => {
  let put: Json | null = null;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, async (route) => {
    if (route.request().method() === "PUT") {
      put = route.request().postDataJSON();
      return json(route, 200, saved(3, put!.patient));
    }
    return json(route, 200, ANN);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByLabel("Family name")).toHaveValue("Smith");
  await expect(page.getByText("Version: 2")).toBeVisible();
  await axe(page);
  await page.getByLabel("Birth date").fill("1980-03-15");
  await page.getByRole("textbox", { name: "Reason" }).fill("corrected");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 3.");
  expect(put!.expected_version).toBe(2);
  expect(put!.reason).toBe("corrected");
  expect(put!.patient.birth_date).toBe("1980-03-15");
  expect(put!.patient.id).toBeUndefined();
  expect(put!.patient.names[1]).toEqual({ family: "Jones", given: [] });
  expect(put!.patient.telecom).toEqual(ANN.patient.telecom);
});

// CQ-70: the form shows given names as one line, and once sent them back split at every space, changed or not.
test("an identity edit sends back every field it did not change exactly as it was read", async ({
  page,
}) => {
  const patient = {
    ...ANN.patient,
    names: [
      { family: "Smith", given: ["Mary Ann", "Rose"] },
      { family: "Jones", given: [] },
    ],
    addresses: [{ postal_code: "AB1 2CD" }, { postal_code: "ZZ9 9ZZ" }],
  };
  const puts: Json[] = [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, async (route) => {
    if (route.request().method() === "PUT") {
      puts.push(route.request().postDataJSON());
      return json(route, 200, saved(2 + puts.length, puts.at(-1)!.patient));
    }
    return json(route, 200, { ...ANN, version: 2 + puts.length, patient });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByLabel("Given name")).toHaveValue("Mary Ann Rose");
  // Typed and put back: not a change.
  await page.getByLabel("Family name").fill("Smythe");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByLabel("Postcode").fill("NN1 1NN");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 3.");
  const read: Partial<typeof patient> = { ...patient };
  delete read.id;
  expect(puts[0].patient).toEqual({
    ...read,
    addresses: [{ postal_code: "NN1 1NN" }, { postal_code: "ZZ9 9ZZ" }],
  });
});

// CQ-47: the form once read the first national number and wrote it over every one.
test("a record with two national numbers shows both, an edit keeps both, and a correction names which", async ({
  page,
}) => {
  const identifiers = [
    { system: NATIONAL, value: "9434765919" },
    { system: "urn:example:mrn", value: "M-1" },
    { system: NATIONAL, value: "4010232137" },
  ];
  const held = { ...ANN, patient: { ...ANN.patient, identifiers } };
  const puts: Json[] = [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, async (route) => {
    if (route.request().method() === "PUT") {
      puts.push(route.request().postDataJSON());
      return json(route, 200, { ...held, version: 2 + puts.length });
    }
    return json(route, 200, held);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByText("943 476 5919, 401 023 2137").first(),
  ).toBeVisible();
  await axe(page);
  await page.getByLabel("Postcode").fill("NN1 1NN");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 3.");
  expect(puts[0].patient.identifiers).toEqual(identifiers);

  await page
    .getByLabel(/^More than one national health number/)
    .selectOption("4010232137");
  const field = page.getByRole("textbox", { name: "National health number" });
  await expect(field).toHaveValue("4010232137");
  await field.fill("1234567881");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 4.");
  expect(puts[1].patient.identifiers).toEqual([
    identifiers[0],
    identifiers[1],
    { system: NATIONAL, value: "1234567881" },
  ]);
});

// CQ-48: the answer to a save once replaced the whole chart, so the zone fell back to UTC.
test("saving identity keeps the site's time zone, the photo and the merged records", async ({
  page,
}) => {
  await stubAllergies(page);
  const view = {
    ...ANN,
    site_time_zone: "America/New_York",
    photo_version: 4,
    replaces: ["22222222-2222-4222-8222-222222222222"],
  };
  let version = ANN.version;
  let current = ANN.patient;
  let gets = 0;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, async (route) => {
    if (route.request().method() === "PUT") {
      version += 1;
      current = route.request().postDataJSON().patient;
      return json(route, 200, saved(version, current));
    }
    gets += 1;
    // The read after a save is held back: the chart must be right without it.
    if (gets > 1) return;
    return json(route, 200, { ...view, version, patient: current });
  });
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/patients/*/observations", (route) => {
    if (route.request().method() !== "POST")
      return json(route, 200, { observations: [] });
    sent.push(route.request().postDataJSON());
    return json(route, 201, OBS({}));
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("button", { name: "Remove photo" }),
  ).toBeVisible();
  await page.getByLabel("Postcode").fill("NN1 1NN");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toHaveText("Saved. Version 3.");
  await expect(
    page.getByRole("button", { name: "Remove photo" }),
  ).toBeVisible();
  await expect(page.getByText(view.replaces[0]!)).toBeVisible();
  const vitals = page.getByRole("region", { name: "Vital signs" });
  await vitals.getByLabel("Value (/min)").fill("72");
  await vitals.getByLabel(/^Measured at/).fill("2026-12-01T09:30");
  await vitals.getByRole("button", { name: "Record vital sign" }).click();
  await expect(vitals.getByText("Vital sign recorded.")).toBeVisible();
  expect(sent[0].observation.effective_at).toBe("2026-12-01T14:30:00Z");
  // And the page reads again, for what only a read says.
  expect(gets).toBe(2);
});

test("a stale edit says the record changed and offers a reload", async ({
  page,
}) => {
  let gets = 0;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
    if (route.request().method() === "PUT")
      return json(route, 409, {
        detail: "version conflict",
        current_version: 3,
      });
    gets += 1;
    return json(route, 200, ANN);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("alert")).toContainText(
    "Someone else changed this record",
  );
  await page.getByRole("button", { name: "Reload the record" }).click();
  await expect.poll(() => gets).toBe(2);
});

test("a missing patient and a signed-out reader get a message, not a form", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/*", (route) =>
    json(route, 404, { detail: "not found" }),
  );
  await page.goto("/en-001/patients/33333333-3333-4333-8333-333333333333");
  await expect(page.getByRole("alert")).toHaveText("No such patient.");
  await expect(page.getByRole("button", { name: "Save changes" })).toHaveCount(
    0,
  );

  await page.unroute("**/api/proxy/api/patients/*");
  await page.route("**/api/proxy/api/patients/*", (route) =>
    json(route, 401, { detail: "sign in required" }),
  );
  await page.reload();
  await expect(page.getByRole("alert")).toHaveText("Sign in to continue.");
});

test("a restricted candidate blocks registration without showing the record", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients", (route) =>
    json(route, 409, {
      detail: "possible duplicate",
      candidates: [{ restricted: true }],
    }),
  );
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByRole("button", { name: "Register", exact: true }).click();
  await expect(
    page.getByText("its owner has restricted who can see it"),
  ).toBeVisible();
  await expect(page.getByRole("table")).toHaveCount(0);
  await expect(
    page.getByRole("link", { name: "Open the existing record" }),
  ).toHaveCount(0);
  await expect(page.getByLabel(/This is a different person/)).toBeVisible();
  await axe(page);
});

test("my record lists what was shared outside that the patient was told about, and nothing of the rest (OM-4, H-090)", async ({
  page,
}) => {
  const SAM = "44444444-4444-4444-8444-444444444444";
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, {
      records: [
        { relationship: "self", patient: ANN },
        {
          relationship: "proxy",
          patient: {
            ...ANN,
            id: SAM,
            patient: {
              ...ANN.patient,
              names: [{ family: "Young", given: ["Sam"] }],
              identifiers: [],
            },
          },
        },
      ],
    }),
  );
  const told = {
    what: "the discharge summary",
    to: "the coroner",
    why: "an inquest",
    basis: "court-order",
    compelled: true,
    decided_by: "Dr Caldicott",
    disclosed_at: "2026-11-02T09:00:00Z",
    told: "yes",
    told_at: "2026-11-20T15:00:00Z",
  };
  const entry = (id: string, state: string, disclosure: object) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    author: "dr",
    state,
    reason: null,
    from_merged_record: false,
    disclosure,
  });
  await page.route("**/api/proxy/api/patients/*/disclosures", (route) =>
    route.request().url().includes(SAM)
      ? json(route, 403, { error: "forbidden" })
      : json(route, 200, {
          disclosures: [
            entry("d1", "recorded", told),
            // The API never sends these to a patient; if it did, the page would still not show them.
            entry("d2", "recorded", {
              ...told,
              to: "the police",
              told: "not-yet",
              told_at: null,
              not_told_because: "an investigation",
              review_on: "2027-01-10",
            }),
            entry("d3", "entered-in-error", { ...told, to: "a newspaper" }),
          ],
        }),
  );
  await page.goto("/en-001/my-record");
  const shared = page.getByRole("region", { name: "Shared outside" });
  await expect(shared).toHaveCount(1);
  await expect(shared).toContainText("the coroner");
  await expect(shared).toContainText("a court order · compelled by law");
  await expect(shared).toContainText("When you were told");
  await expect(shared).not.toContainText("the police");
  await expect(shared).not.toContainText("an investigation");
  await expect(shared).not.toContainText("a newspaper");
  // Their own record and one held as a proxy: the introduction speaks of both.
  await expect(
    page.getByText(
      "The details held about you, and about the people whose records you hold as a proxy",
    ),
  ).toBeVisible();
  await axe(page);
});

test("a proxy whose terms list the access log reads what was shared, worded about the person, not you (OM-4, decided 2026-12-09)", async ({
  page,
}) => {
  const SAM = "44444444-4444-4444-8444-444444444444";
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, {
      records: [
        {
          relationship: "proxy",
          patient: {
            ...ANN,
            id: SAM,
            patient: {
              ...ANN.patient,
              names: [{ family: "Young", given: ["Sam"] }],
              identifiers: [],
            },
          },
        },
      ],
    }),
  );
  // The API takes no correction request from a proxy.
  await page.route("**/api/proxy/api/patients/*/amendments", (route) =>
    json(route, 403, { error: "forbidden" }),
  );
  await page.route("**/api/proxy/api/patients/*/disclosures", (route) =>
    json(route, 200, {
      disclosures: [
        {
          id: "d1",
          patient_id: SAM,
          version: 1,
          author: "dr",
          state: "recorded",
          reason: null,
          from_merged_record: false,
          disclosure: {
            what: "the vaccination record",
            to: "the school nurse",
            why: "an outbreak",
            basis: "law",
            compelled: true,
            decided_by: "Dr Caldicott",
            disclosed_at: "2026-11-02T09:00:00Z",
            told: "yes",
            told_at: "2026-11-20T15:00:00Z",
          },
        },
      ],
    }),
  );
  await page.goto("/en-001/my-record");
  const shared = page.getByRole("region", { name: "Shared outside" });
  await expect(shared).toHaveCount(1);
  await expect(shared).toContainText("the school nurse");
  await expect(shared).toContainText("this person's information");
  await expect(shared).toContainText("When they were told");
  await expect(shared).not.toContainText("your information");
  await expect(shared).not.toContainText("When you were told");
  // A reader who holds only proxy records is not told the details are about them, nor that "your record" is correct.
  await expect(
    page.getByText(
      "The details held about the people whose records you hold as a proxy",
    ),
  ).toBeVisible();
  await expect(page.getByText("The details held about you")).toHaveCount(0);
  await expect(
    page.getByText(
      "Asking for a correction is not available for a record you hold as a proxy",
    ),
  ).toBeVisible();
  await expect(
    page.getByText("This does not mean your record is correct"),
  ).toHaveCount(0);
  await axe(page);
});

test("my record asks for patient-access and shows the linked record read-only", async ({
  page,
}) => {
  let purpose: string | null = null;
  await page.route("**/api/proxy/api/me/patients", (route) => {
    purpose = route.request().headers()["x-purpose-of-use"] ?? null;
    return json(route, 200, {
      records: [
        { relationship: "self", patient: ANN },
        {
          relationship: "proxy",
          patient: {
            ...ANN,
            id: "44444444-4444-4444-8444-444444444444",
            patient: {
              ...ANN.patient,
              names: [{ family: "Young", given: ["Sam"] }],
              identifiers: [],
            },
          },
        },
      ],
    });
  });
  await page.goto("/en-001/my-record");
  await expect(
    page.getByRole("heading", { level: 2, name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  // The same banner as on the staff page: two records, two banners.
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toHaveCount(2);
  await expect(
    page.getByText("You are viewing this record as a proxy."),
  ).toBeVisible();
  await expect(
    page
      .getByRole("term")
      .filter({ hasText: "National health number" })
      .first(),
  ).toBeVisible();
  await expect(page.getByRole("textbox")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Save changes" })).toHaveCount(
    0,
  );
  expect(purpose).toBe("patient-access");
  await axe(page);
});

test("a patient corrects their own needs on my record, and a proxy only reads", async ({
  page,
}) => {
  let relationship = "self";
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship, patient: ANN }] }),
  );
  const need = {
    id: "n-1",
    patient_id: ANN.id,
    version: 1,
    author: "desk",
    recorded_at: "2026-11-02T09:00:00Z",
    category: "communication",
    display: "Large print",
    overdue: false,
    adjustment: {
      code: "large-print",
      note: null,
      status: "active",
      review_by: null,
      reason: "the desk asked",
    },
  };
  const sent: { purpose: string | undefined; body: unknown }[] = [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}/adjustments`, (route) =>
    json(route, 200, { adjustments: [need] }),
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/adjustments/n-1`,
    (route) => {
      sent.push({
        purpose: route.request().headers()["x-purpose-of-use"],
        body: route.request().postDataJSON(),
      });
      return json(route, 200, need);
    },
  );
  await page.goto("/en-001/my-record");
  const section = page.getByRole("region", {
    name: "Needs and reasonable adjustments",
  });
  await expect(section).toContainText("Large print");
  await expect(section).toContainText("you can correct it");
  await section.getByRole("button", { name: "End this need" }).click();
  await section
    .getByLabel("Reason (kept in the history)")
    .fill("I no longer need this");
  await section.getByRole("button", { name: "Confirm the ending" }).click();
  await expect(section.getByText("Saved.")).toBeVisible();
  expect(sent).toEqual([
    {
      purpose: "patient-access",
      body: {
        expected_version: 1,
        action: "end",
        review_by: null,
        reason: "I no longer need this",
      },
    },
  ]);
  await axe(page);

  relationship = "proxy";
  await page.reload();
  await expect(section).toContainText("Large print");
  await expect(section.getByRole("button")).toHaveCount(0);
});

test("my record says plainly when nothing is linked, or the reader may not use it", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [] }),
  );
  await page.goto("/en-001/my-record");
  await expect(page.getByRole("status")).toContainText(
    "No record is linked to your sign-in",
  );
  await axe(page);

  await page.unroute("**/api/proxy/api/me/patients");
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.reload();
  await expect(page.getByRole("alert")).toHaveText(
    "Your role does not allow this.",
  );
});

test("a clinician can declare treatment; it is sent, remembered for the tab, and not sent from my record", async ({
  page,
}) => {
  const seen: (string | null)[] = [];
  await page.route("**/api/proxy/api/patients?**", (route) => {
    seen.push(route.request().headers()["x-purpose-of-use"] ?? null);
    return json(route, 200, { results: [], limit: 50 });
  });
  await page.route("**/api/proxy/api/me/patients", (route) => {
    seen.push(route.request().headers()["x-purpose-of-use"] ?? null);
    return json(route, 200, { records: [] });
  });
  const search = async () => {
    await page.getByLabel("Family name").fill("Smith");
    await page.getByRole("button", { name: "Search" }).click();
    await expect(page.getByText("No patient matches.")).toBeVisible();
  };

  await page.goto("/en-001/patients");
  await expect(page.getByLabel("Purpose of use")).toHaveValue("operations");
  await search();
  await page.getByLabel("Purpose of use").selectOption("treatment");
  await search();

  // Remembered across a reload in this tab.
  await page.reload();
  await expect(page.getByLabel("Purpose of use")).toHaveValue("treatment");
  await search();
  expect(seen).toEqual(["operations", "treatment", "treatment"]);

  // A page that reads as it opens declares it too, from its first request (AD-23).
  const opened: (string | null)[] = [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}**`, (route) => {
    opened.push(route.request().headers()["x-purpose-of-use"] ?? null);
    return json(route, 200, ANN);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByRole("heading", { name: "SMITH, Ann" })).toBeVisible();
  expect(opened.length).toBeGreaterThan(0);
  expect(new Set(opened)).toEqual(new Set(["treatment"]));

  // "My record" declares patient access whatever the staff choice, and shows no picker.
  await page.goto("/en-001/my-record");
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByLabel("Purpose of use")).toHaveCount(0);
  // The request follows the loading text a moment later: wait for it rather than race it.
  await expect.poll(() => seen.at(-1)).toBe("patient-access");
  await axe(page);
});

test("my record shows who has accessed it, on request, as staff without names", async ({
  page,
}) => {
  const ID = ANN.id;
  const urls: string[] = [];
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  await page.route(
    `**/api/proxy/api/me/patients/${ID}/access-log*`,
    (route) => {
      urls.push(route.request().url());
      const older = route.request().url().includes("before=");
      return json(
        route,
        200,
        older
          ? {
              entries: [
                {
                  id: 3,
                  at: "2026-10-20T08:00:00.000000Z",
                  by: "staff",
                  did: "was refused access to",
                  what: "identity record",
                  refused: true,
                  purpose: "operations",
                  break_glass: false,
                },
              ],
              next: null,
            }
          : {
              entries: [
                {
                  id: 9,
                  at: "2026-10-21T09:00:12.000000Z",
                  by: "staff",
                  roles: ["clinician"],
                  organisations: ["riverside"],
                  did: "viewed",
                  what: "identity record",
                  refused: false,
                  purpose: "treatment",
                  break_glass: false,
                },
              ],
              next: 9,
            },
      );
    },
  );
  await page.goto("/en-001/my-record");
  // Not fetched until asked: reading the log is itself recorded.
  expect(urls).toHaveLength(0);
  await page
    .getByRole("button", { name: "Show who has accessed this record" })
    .click();
  await expect(
    page.getByText(
      "A member of staff (clinician, riverside) viewed your identity record. Purpose: treatment.",
    ),
  ).toBeVisible();
  await expect(page.getByText("2026-10-21 09:00 UTC")).toBeVisible();
  await axe(page);
  await page.getByRole("button", { name: "Show older entries" }).click();
  await expect(
    page.getByText("was refused access to your identity record"),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Show older entries" }),
  ).toHaveCount(0);
  expect(urls[1]).toContain("before=9");
});

test("the patient banner shows who is on record, says allergies are unknown, and ignores what is being typed", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toBeVisible();
  await expect(
    banner.getByRole("heading", { name: "SMITH, Ann" }),
  ).toBeVisible();
  await expect(banner).toContainText("Born: 1980-03-14");
  await expect(banner).toContainText("Age: ");
  await expect(banner).toContainText("National health number: 943 476 5919");
  await expect(banner).toContainText("Other identifier: none recorded");
  await expect(banner).toContainText("No photo held");
  // Not "none": the system holds no allergy data, and the banner says that in words.
  await expect(banner).toContainText(
    "Allergies: Not recorded in this system. This does not mean there are none.",
  );
  // The banner is what is on record: typing in the form does not change it.
  await page.getByLabel("Family name").fill("Someone Else");
  await expect(
    banner.getByRole("heading", { name: "SMITH, Ann" }),
  ).toBeVisible();
  await axe(page);
});

test("a record with little on it still gets a banner that says what is missing", async ({
  page,
}) => {
  await stubAllergies(page);
  const bare = {
    ...ANN,
    patient: {
      id: ANN.id,
      names: [],
      identifiers: [],
      addresses: [],
      telecom: [],
    },
  };
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, bare),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("Birth date not recorded");
  await expect(banner).toContainText("National health number: none recorded");
  await expect(banner).toContainText("Allergies: Not recorded");
  await axe(page);
});

test("the page says when the record was read, and says so loudly when it could not be refreshed", async ({
  page,
}) => {
  let up = true;
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    up ? json(route, 200, ANN) : json(route, 503, { detail: "unavailable" }),
  );
  const show = () =>
    page.evaluate(() => {
      Object.defineProperty(document, "hidden", {
        value: false,
        configurable: true,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByText(/^Record read at \d{1,2}:\d{2}/)).toBeVisible();
  await expect(page.getByText("may not be current")).toHaveCount(0);

  // The next look fails: the same record stays on screen, with a warning that it may be out of date.
  up = false;
  await show();
  await expect(
    page.getByRole("alert").filter({ hasText: "may not be current" }),
  ).toBeVisible();
  await expect(page.getByRole("heading", { name: "SMITH, Ann" })).toBeVisible();
  await axe(page);

  // A good look clears it.
  up = true;
  await show();
  await expect(page.getByText("may not be current")).toHaveCount(0);
  await expect(page.getByText(/^Record read at/)).toBeVisible();
});

test("the banner picks up another person's edit when the tab is shown again, and never overwrites typing", async ({
  page,
}) => {
  let current = ANN;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, current),
  );
  const show = () =>
    page.evaluate(() => {
      Object.defineProperty(document, "hidden", {
        value: false,
        configurable: true,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(
    banner.getByRole("heading", { name: "SMITH, Ann" }),
  ).toBeVisible();

  // Clean form: the page simply catches up, form and banner.
  current = {
    ...ANN,
    version: 3,
    patient: { ...ANN.patient, names: [{ family: "Smythe", given: ["Ann"] }] },
  };
  await show();
  await expect(
    banner.getByRole("heading", { name: "SMYTHE, Ann" }),
  ).toBeVisible();
  await expect(page.getByLabel("Family name")).toHaveValue("Smythe");
  await expect(page.getByText("Version: 3")).toBeVisible();

  // Dirty form: typing is kept, the banner shows the newer record, and the page says so.
  await page.getByLabel("Given name").fill("Annie");
  current = {
    ...current,
    version: 4,
    patient: {
      ...current.patient,
      names: [{ family: "Smith-Jones", given: ["Ann"] }],
    },
  };
  await show();
  await expect(
    banner.getByRole("heading", { name: "SMITH-JONES, Ann" }),
  ).toBeVisible();
  await expect(page.getByRole("alert")).toContainText(
    "Someone else changed this record (now version 4)",
  );
  await expect(page.getByLabel("Given name")).toHaveValue("Annie");
  await axe(page);

  // Reloading is the explicit way to drop the typing.
  await page
    .getByRole("button", { name: "Reload and discard my changes" })
    .click();
  await expect(page.getByLabel("Given name")).toHaveValue("Ann");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

// A 1x1 PNG.
const PNG_BYTES = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
  "base64",
);

// CQ-53: after a withdrawal the page once sent version 0 and every upload was refused. This stub numbers
// photo records as the store does: a withdrawal is a version, and a stale writer is refused.
test("a photo can be added again after one is withdrawn and the page reloaded", async ({
  page,
}) => {
  let record = 1;
  let held = true;
  const expected: string[] = [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      photo_version: held ? record : null,
      photo_record_version: record,
    }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/photo**`, (route) => {
    const req = route.request();
    if (req.method() === "GET")
      return route.fulfill({
        status: 200,
        contentType: "image/png",
        body: PNG_BYTES,
      });
    const sent = new URL(req.url()).searchParams.get("expected_version")!;
    expected.push(sent);
    if (sent !== String(record))
      return json(route, 409, { current_version: record });
    record += 1;
    held = !req.url().includes("/withdraw");
    return json(route, 200, { version: record, withdrawn: !held });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByRole("button", { name: "Remove photo" }).click();
  await expect(page.getByText(/Photo removed/)).toBeVisible();
  await page.reload();
  const upload = async () => {
    await page.getByLabel(/Photo file/).setInputFiles({
      name: "ann.png",
      mimeType: "image/png",
      buffer: PNG_BYTES,
    });
    await page.getByRole("button", { name: "Upload photo" }).click();
  };
  await expect(page.getByRole("button", { name: "Remove photo" })).toHaveCount(
    0,
  );
  await upload();
  await expect(page.getByText("Photo saved.")).toBeVisible();
  // And once more straight after, without a reload.
  await upload();
  await expect.poll(() => expected).toEqual(["1", "2", "3"]);
});

// QA-9, ASVS V5: a phone photo carries the place it was taken. The fixture is a made-up 8x4 JPEG with GPS, a camera make,
// a comment, XMP, a thumbnail and an orientation of 6 (turned a quarter): what is sent keeps none of the first five and
// still draws upright, 4 wide and 8 high.
test("an uploaded photo leaves without its place, camera or comment, and still draws upright", async ({
  page,
}) => {
  const jpeg = readFileSync(resolve("tests/fixtures/photo-gps-rotated.jpg"));
  let sent: Buffer | null = null;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, photo_version: null }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/photo**`, (route) => {
    if (route.request().method() === "GET")
      return route.fulfill({ status: 404 });
    sent = route.request().postDataBuffer();
    return json(route, 200, { version: 1, withdrawn: false });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/Photo file/).setInputFiles({
    name: "ann.jpg",
    mimeType: "image/jpeg",
    buffer: jpeg,
  });
  await page.getByRole("button", { name: "Upload photo" }).click();
  await expect(page.getByText("Photo saved.")).toBeVisible();
  expect(jpeg.includes("TestCam")).toBe(true);
  const body = sent as Buffer | null;
  expect(body).not.toBeNull();
  for (const s of [
    "TestCam",
    "made-up test photo",
    "http://ns.adobe.com/xap",
  ]) {
    expect(body!.includes(s)).toBe(false);
  }
  expect(body!.length).toBeLessThan(jpeg.length);
  // The browser draws what was sent turned by its orientation, as it would draw the original.
  const drawn = async (b: Buffer) =>
    page.evaluate(async (b64) => {
      const img = new Image();
      img.src = `data:image/jpeg;base64,${b64}`;
      await img.decode();
      return [img.naturalWidth, img.naturalHeight];
    }, b.toString("base64"));
  expect(await drawn(body!)).toEqual([4, 8]);
  expect(await drawn(jpeg)).toEqual([4, 8]);
});

test("the banner shows the photo, fetched under the declared purpose; the page uploads and removes one", async ({
  page,
}) => {
  let version: number | null = 1;
  const purposes: string[] = [];
  const writes: { method: string; url: string; type: string; size: number }[] =
    [];
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, photo_version: version }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/photo**`, (route) => {
    const req = route.request();
    if (req.method() === "GET") {
      purposes.push(req.headers()["x-purpose-of-use"] ?? "");
      return route.fulfill({
        status: 200,
        contentType: "image/png",
        body: PNG_BYTES,
      });
    }
    writes.push({
      method: req.method(),
      url: req.url(),
      type: req.headers()["content-type"] ?? "",
      size: req.postDataBuffer()?.length ?? 0,
    });
    version = req.url().includes("/withdraw") ? null : (version ?? 0) + 1;
    return json(route, 200, { version, withdrawn: version === null });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(
    banner.getByRole("img", { name: "Photo of SMITH, Ann" }),
  ).toBeVisible();
  await expect(banner).not.toContainText("No photo held");
  expect(purposes[0]).toBe("operations");
  await axe(page);

  // Upload: the bytes go as bytes, with the version the page last saw.
  await page.getByLabel(/Photo file/).setInputFiles({
    name: "ann.png",
    mimeType: "image/png",
    buffer: PNG_BYTES,
  });
  await page.getByRole("button", { name: "Upload photo" }).click();
  await expect(page.getByText("Photo saved.")).toBeVisible();
  expect(writes[0].method).toBe("PUT");
  expect(writes[0].url).toContain("expected_version=1");
  expect(writes[0].type).toBe("image/png");
  expect(writes[0].size).toBe(PNG_BYTES.length);

  // Remove: a POST to withdraw, and the banner goes back to saying there is no photo.
  await page.getByRole("button", { name: "Remove photo" }).click();
  await expect(page.getByText(/Photo removed/)).toBeVisible();
  expect(writes[1].method).toBe("POST");
  expect(writes[1].url).toContain("/photo/withdraw");
  await expect(banner).toContainText("No photo held");
  await expect(page.getByRole("button", { name: "Remove photo" })).toHaveCount(
    0,
  );
});

test("a file that is not a small PNG or JPEG is refused in the page before it is sent", async ({
  page,
}) => {
  let sent = 0;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/photo**`, (route) => {
    sent++;
    return json(route, 200, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByRole("button", { name: "Upload photo" }).click();
  await expect(page.getByText("Choose a file first.")).toBeVisible();
  await page.getByLabel(/Photo file/).setInputFiles({
    name: "a.gif",
    mimeType: "image/gif",
    buffer: Buffer.from("GIF89a"),
  });
  await page.getByRole("button", { name: "Upload photo" }).click();
  await expect(
    page.getByText("The photo must be a PNG or a JPEG."),
  ).toBeVisible();
  await page.getByLabel(/Photo file/).setInputFiles({
    name: "big.png",
    mimeType: "image/png",
    buffer: Buffer.alloc(512 * 1024 + 1),
  });
  await page.getByRole("button", { name: "Upload photo" }).click();
  await expect(
    page.getByText("That file is larger than 512 KiB."),
  ).toBeVisible();
  expect(sent).toBe(0);
});

test("the banner's allergy line says exactly what is known, and never reads as none when it is not", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const banner = page.getByRole("region", { name: "Patient banner" });
  const line = banner.locator("p.allergies");
  const data = (summary: unknown, allergies: unknown[] = []) => ({
    allergies,
    statement: null,
    summary,
  });
  const cases: [number, unknown, RegExp, boolean][] = [
    [
      200,
      data({
        state: "active",
        items: [
          { substance: "Penicillin", criticality: "high" },
          { substance: "Latex", criticality: null },
        ],
      }),
      /^Allergies: Penicillin \(high risk\), Latex$/,
      true,
    ],
    [
      200,
      data({
        state: "no-known",
        asserted_at: "2026-10-21T09:00:12.000000Z",
        asserted_by: "x",
      }),
      /^Allergies: No known allergies \(stated 2026-10-21 09:00 UTC\)\.$/,
      false,
    ],
    [
      200,
      data({ state: "none-active", inactive: 2 }),
      /Not confirmed as none known/,
      false,
    ],
    [
      200,
      data({ state: "not-recorded" }),
      /does not mean there are none/,
      false,
    ],
    [
      403,
      { detail: "forbidden" },
      /Not shown to you for this patient\. This does not mean/,
      false,
    ],
    [
      500,
      { detail: "internal error" },
      /Could not be loaded\. This does not mean/,
      false,
    ],
  ];
  for (const [status, body, expected, high] of cases) {
    await page.unroute("**/api/proxy/api/patients/*/allergies");
    await stubAllergies(page, body, status);
    await page.goto(`/en-001/patients/${ANN.id}`);
    await expect(line).toHaveText(expected);
    await expect(line).toHaveClass(high ? /high/ : /^((?!high).)*$/);
    await axe(page);
  }
});

// TH-1 points 6 and 7: under forced colours (a Windows contrast theme) the browser's colours win: no element opts
// out, and what a colour meant is still there in words, or in a border that forced colours keep and recolour.
test("forced colours: the banner, a high-risk allergy, the warning and the theme control stay, in words and edges", async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await stubAllergies(page, {
    allergies: [],
    statement: null,
    summary: {
      state: "active",
      items: [{ substance: "Penicillin", criticality: "high" }],
    },
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  expect(
    await page.evaluate(() => matchMedia("(forced-colors: active)").matches),
  ).toBe(true);

  const banner = page.getByRole("region", { name: "Patient banner" });
  const allergy = banner.locator("p.allergies");
  await expect(allergy).toHaveText("Allergies: Penicillin (high risk)");
  const notice = page
    .getByRole("note")
    .filter({ hasText: "Not for clinical use" });
  await expect(notice).toBeVisible();
  const control = page.getByLabel("Theme");
  await expect(control).toBeVisible();
  await control.focus();
  await expect(control).toBeFocused();

  for (const [what, el, side] of [
    ["the high-risk allergy line", allergy, "inline-start"],
    ["the warning", notice, "top"],
  ] as const) {
    const style = await el.evaluate((e, side) => {
      const s = getComputedStyle(e);
      const edge = side === "top" ? "Top" : "Left";
      return {
        adjust: s.getPropertyValue("forced-color-adjust"),
        width: s.getPropertyValue(`border-${edge.toLowerCase()}-width`),
        style: s.getPropertyValue(`border-${edge.toLowerCase()}-style`),
      };
    }, side);
    expect(style.adjust, `${what} opts out of forced colours`).toBe("auto");
    expect(style.style, `${what} keeps its edge`).toBe("solid");
    expect(parseFloat(style.width), `${what} keeps its edge`).toBeGreaterThan(
      1,
    );
  }
  for (const el of [banner, control]) {
    expect(
      await el.evaluate((e) =>
        getComputedStyle(e).getPropertyValue("forced-color-adjust"),
      ),
    ).toBe("auto");
  }
});

// CA-9: an allergy copied from paper after a downtime says when it was found, and the list shows it beside the entry.
test("a refusal of treatment written down after a downtime carries when it was told and why it is late", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let sent: unknown = undefined;
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals",
    (route) => {
      if (route.request().method() === "POST") {
        sent = route.request().postDataJSON();
        return json(route, 201, { id: "r1", version: 1 });
      }
      return json(
        route,
        200,
        sent
          ? {
              summary: { state: "recorded" },
              refusals: [
                {
                  id: "r1",
                  from_merged_record: false,
                  refusal: {
                    treatment: "blood products",
                    state: "stands",
                    identity: "certain",
                    late_entry: {
                      occurred_at: "2026-12-13T21:15:00.000000Z",
                      source: "downtime",
                    },
                  },
                },
              ],
            }
          : { refusals: [], summary: { state: "none-recorded" } },
      );
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Record a refusal of treatment",
  });
  await section
    .getByLabel(/What is refused, in their words/)
    .fill("blood products");
  await section.getByLabel(/^What kind of refusal/).selectOption("spoken-now");
  await section.getByLabel(/^Who said it/).selectOption("patient");
  await section
    .getByRole("button", {
      name: /Mark every question not yet answered as not known/,
    })
    .click();
  await expect(section.getByLabel("When it happened")).toHaveCount(0);
  await section
    .getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    )
    .check();
  // Ticked with no time: nothing is sent, and the screen says what is missing.
  await section.getByRole("button", { name: "Record the refusal" }).click();
  expect(sent).toBeUndefined();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await section.getByRole("button", { name: "Record the refusal" }).click();
  await expect(section.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  const late = (
    sent as {
      refusal: { late_entry: { occurred_at: string; source: string } };
    }
  ).refusal.late_entry;
  expect(late.source).toBe("downtime");
  expect(late.occurred_at).toBe("2026-12-13T22:15:00Z");
});

test("a need written down after a downtime carries when it was said and why it is late", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let sent: unknown = undefined;
  const stored = {
    id: "ad1",
    patient_id: ANN.id,
    version: 1,
    author: "nurse",
    recorded_at: "2026-12-14T08:00:00.000000Z",
    adjustment: {
      code: "large-print",
      note: null,
      status: "active",
      review_by: null,
      reason: "from the paper",
      late_entry: {
        occurred_at: "2026-12-13T21:15:00.000000Z",
        source: "downtime",
      },
    },
    category: "information",
    display: "Large print",
    overdue: false,
  };
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/adjustments`,
    (route) => {
      if (route.request().method() === "POST") {
        sent = route.request().postDataJSON();
        return json(route, 201, stored);
      }
      return json(route, 200, { adjustments: sent ? [stored] : [] });
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Needs and reasonable adjustments",
  });
  await section.getByRole("button", { name: "Record a need" }).click();
  await section.getByLabel("Need", { exact: true }).selectOption("large-print");
  await section
    .getByLabel("Reason (kept in the history)")
    .fill("from the paper");
  await section
    .getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    )
    .check();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await section.getByRole("button", { name: "Save the need" }).click();
  await expect(section.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  const late = (sent as { late_entry: { occurred_at: string; source: string } })
    .late_entry;
  expect(late.source).toBe("downtime");
  expect(late.occurred_at).toBe("2026-12-13T22:15:00Z");
});

test("an allergy entered after a downtime carries when it was found and why it is late", async ({
  page,
}) => {
  let body: unknown = undefined;
  const stored = {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab",
    patient_id: ANN.id,
    version: 1,
    author: "nurse",
    recorded_at: "2026-12-14T08:00:00.000000Z",
    allergy: {
      substance: "Latex",
      status: "active",
      late_entry: {
        occurred_at: "2026-12-13T21:15:00.000000Z",
        source: "downtime",
      },
    },
  };
  let state: Record<string, unknown> = {
    allergies: [],
    statement: null,
    summary: { state: "not-recorded" },
  };
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/allergies**", (route) => {
    const req = route.request();
    if (req.method() === "GET") return json(route, 200, state);
    body = req.postDataJSON();
    state = {
      allergies: [stored],
      statement: null,
      summary: { state: "active", items: [{ substance: "Latex" }] },
    };
    return json(route, 201, stored);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel("Substance").fill("Latex");
  await expect(page.getByLabel("When it happened")).toHaveCount(0);
  await page
    .getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    )
    .check();
  await page.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await page.getByRole("button", { name: "Record allergy" }).click();
  await expect(page.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  const sent = (
    body as { allergy: { late_entry: { occurred_at: string; source: string } } }
  ).allergy.late_entry;
  expect(sent.source).toBe("downtime");
  // Read on the site's clock, which is UTC here, whatever this browser's zone is (AC-7).
  expect(sent.occurred_at).toBe("2026-12-13T22:15:00Z");
});

// AC-7, H-103: a device in another zone than the site, over both clock changes.
test.describe("a time entered late, from a device in another zone", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  const LATE =
    "Recorded after it happened (for example, from paper after a downtime)";
  const WHEN = "When it happened (site time, Europe/London)";

  test("an allergy: a skipped time is refused, a repeated one asks which, and the site's clock is used", async ({
    page,
  }) => {
    const sent: { allergy: { late_entry?: Json } }[] = [];
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, { ...ANN, site_time_zone: "Europe/London" }),
    );
    await page.route("**/api/proxy/api/patients/*/allergies**", (route) => {
      if (route.request().method() === "POST") {
        sent.push(route.request().postDataJSON());
        return json(route, 201, {});
      }
      return json(route, 200, {
        allergies: [],
        statement: null,
        summary: { state: "not-recorded" },
      });
    });
    await page.goto(`/en-001/patients/${ANN.id}`);
    const add = page.getByRole("button", { name: "Record allergy" });
    await page.getByLabel("Substance").fill("Latex");
    await page.getByLabel(LATE).check();
    // It happened already: "now" is not offered.
    await expect(page.locator("#al-late-when-now")).toHaveCount(0);
    const at = page.getByLabel(WHEN);
    await at.fill("2026-03-29T01:30");
    await add.click();
    await expect(page.getByText(/That time did not happen/)).toBeVisible();
    await at.fill("2026-10-25T01:30");
    await add.click();
    await expect(page.getByText(/That time happened twice/)).toBeVisible();
    expect(sent).toHaveLength(0);
    await axe(page);
    await page
      .getByLabel("Which of the two times")
      .selectOption({ label: "01:30 (UTC+00:00)" });
    await add.click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]?.allergy.late_entry).toEqual({
      occurred_at: "2026-10-25T01:30:00Z",
      source: "downtime",
    });
    // The next one, in summer time, with nothing left over from the last: the form is emptied once the answer is in.
    await expect(page.getByLabel("Substance")).toHaveValue("");
    await page.getByLabel("Substance").fill("Penicillin");
    await page.getByLabel(LATE).check();
    await expect(at).toHaveValue("");
    await at.fill("2026-07-13T22:15");
    await add.click();
    await expect.poll(() => sent.length).toBe(2);
    expect(sent[1]?.allergy.late_entry).toEqual({
      occurred_at: "2026-07-13T21:15:00Z",
      source: "downtime",
    });
  });

  test("a need: the site's clock is used; and with no site zone no time can be given", async ({
    page,
  }) => {
    let zoned = true;
    const sent: Json[] = [];
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, {
        ...ANN,
        site_time_zone: zoned ? "Europe/London" : "UTC",
        site_time_zone_set: zoned,
      }),
    );
    await page.route("**/api/proxy/api/patients/*/adjustments", (route) => {
      if (route.request().method() === "POST") {
        sent.push(route.request().postDataJSON());
        return json(route, 201, {});
      }
      return json(route, 200, { adjustments: [] });
    });
    const section = page.getByRole("region", {
      name: "Needs and reasonable adjustments",
    });
    const fill = async () => {
      await page.goto(`/en-001/patients/${ANN.id}`);
      await section.getByRole("button", { name: "Record a need" }).click();
      await section
        .getByLabel("Need", { exact: true })
        .selectOption("large-print");
      await section
        .getByLabel("Reason (kept in the history)")
        .fill("from the paper");
      await section.getByLabel(LATE).check();
    };
    const save = section.getByRole("button", { name: "Save the need" });
    await fill();
    await section.getByLabel(WHEN).fill("2026-07-13T22:15");
    await save.click();
    await expect.poll(() => sent.length).toBe(1);
    expect(sent[0]).toMatchObject({
      late_entry: { occurred_at: "2026-07-13T21:15:00Z", source: "downtime" },
    });

    zoned = false;
    await fill();
    await expect(section.getByRole("note")).toContainText(
      "No time can be typed",
    );
    await expect(section.locator('input[type="datetime-local"]')).toHaveCount(
      0,
    );
    await axe(page);
    await save.click();
    await expect(section.getByRole("status")).toContainText(
      "No time can be typed",
    );
    expect(sent).toHaveLength(1);
  });
});

test("a clinician records, ends and retracts an allergy and states none known; the banner follows", async ({
  page,
}) => {
  const sent: { method: string; url: string; body: Json }[] = [];
  let state: Record<string, unknown> = {
    allergies: [],
    statement: null,
    summary: { state: "not-recorded" },
  };
  const A = (status: string, version: number) => ({
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    patient_id: ANN.id,
    version,
    author: "dr",
    recorded_at: "2026-10-21T09:00:00.000000Z",
    allergy: { substance: "Penicillin", criticality: "high", status },
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/allergies**", (route) => {
    const req = route.request();
    if (req.method() === "GET") return json(route, 200, state);
    sent.push({
      method: req.method(),
      url: req.url(),
      body: req.postDataJSON(),
    });
    state = {
      allergies: [A("active", 1)],
      statement: null,
      summary: {
        state: "active",
        items: [{ substance: "Penicillin", criticality: "high" }],
      },
    };
    return json(route, 201, A("active", 1));
  });
  await page.route("**/api/proxy/api/patients/*/allergies/*", (route) => {
    const req = route.request();
    sent.push({
      method: req.method(),
      url: req.url(),
      body: req.postDataJSON(),
    });
    const status = req.postDataJSON().allergy.status;
    state = {
      allergies: [A(status, 2)],
      statement: null,
      summary: {
        state: status === "inactive" ? "none-active" : "not-recorded",
        inactive: 1,
      },
    };
    return json(route, 200, A(status, 2));
  });
  await page.route("**/api/proxy/api/patients/*/allergy-statement", (route) => {
    sent.push({
      method: "PUT",
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    state = {
      allergies: [],
      statement: {
        version: 1,
        author: "dr",
        recorded_at: "2026-10-21T11:00:00.000000Z",
        no_known_allergies: true,
      },
      summary: {
        state: "no-known",
        asserted_at: "2026-10-21T11:00:00.000000Z",
        asserted_by: "dr",
      },
    };
    return json(route, 200, state.statement);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const line = page
    .getByRole("region", { name: "Patient banner" })
    .locator("p.allergies");
  await expect(line).toContainText("Not recorded in this system");
  await axe(page);

  await page.getByLabel("Substance").fill("Penicillin");
  await page.getByLabel("Risk").selectOption("high");
  await page.getByRole("button", { name: "Record allergy" }).click();
  await expect(line).toHaveText("Allergies: Penicillin (high risk)");
  expect(sent[0].method).toBe("POST");
  expect(sent[0].body.allergy).toEqual({
    substance: "Penicillin",
    status: "active",
    criticality: "high",
  });

  await page.getByRole("button", { name: "No longer applies" }).click();
  await expect(line).toContainText(
    "No active allergies are recorded (1 inactive)",
  );
  expect(sent[1].method).toBe("PUT");
  expect(sent[1].body.expected_version).toBe(1);
  expect(sent[1].body.allergy.status).toBe("inactive");

  await page.getByRole("button", { name: "Entered in error" }).click();
  await expect(line).toContainText("Not recorded in this system");
  // The page sends the version it last saw: the list had been reloaded at version 2.
  expect(sent[2].body.expected_version).toBe(2);
  expect(sent[2].body.allergy.status).toBe("entered-in-error");

  await page
    .getByRole("button", { name: "Record: no known allergies" })
    .click();
  await expect(line).toContainText(
    "No known allergies (stated 2026-10-21 11:00 UTC)",
  );
  expect(sent[3].body).toEqual({ none_known: true, expected_version: 0 });
  await expect(
    page.getByRole("button", {
      name: "Withdraw the no-known-allergies statement",
    }),
  ).toBeVisible();
  await axe(page);
});

test("a role that may not read allergies sees no allergy section and a banner that says so", async ({
  page,
}) => {
  await stubAllergies(page, { detail: "forbidden" }, 403);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toContainText("Not shown to you for this patient");
  await expect(
    page.getByRole("heading", { name: "Allergies and intolerances" }),
  ).toHaveCount(0);
});

test("an administrator records and ends a care relationship, and records and withdraws consent", async ({
  page,
}) => {
  const sent: { method: string; url: string; body: Json }[] = [];
  let rels: unknown[] = [];
  let consents: unknown[] = [];
  const REL = (status: string, version: number) => ({
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    patient_id: ANN.id,
    version,
    author: "admin",
    relationship: {
      subject: "sub-clin-1",
      kind: "care-team",
      status,
      period: null,
    },
  });
  const CON = (status: string, version: number) => ({
    id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    patient_id: ANN.id,
    version,
    author: "admin",
    from_merged_record: false,
    consent: {
      kind: "general",
      status,
      provisions: [
        {
          effect: "deny",
          actors: ["receptionist"],
          purposes: [],
          resources: [],
          labels: [],
        },
      ],
    },
  });
  await page.route("**/api/proxy/api/patients/*/relationships", (route) => {
    const req = route.request();
    if (req.method() === "GET")
      return json(route, 200, { relationships: rels });
    sent.push({ method: "POST", url: req.url(), body: req.postDataJSON() });
    rels = [REL("active", 1)];
    return json(route, 201, rels[0]);
  });
  await page.route("**/api/proxy/api/patients/*/relationships/*", (route) => {
    sent.push({
      method: "PUT",
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    rels = [REL("ended", 2)];
    return json(route, 200, rels[0]);
  });
  await page.route("**/api/proxy/api/patients/*/consents", (route) => {
    const req = route.request();
    if (req.method() === "GET") return json(route, 200, { consents });
    sent.push({ method: "POST", url: req.url(), body: req.postDataJSON() });
    consents = [CON("active", 1)];
    return json(route, 201, consents[0]);
  });
  await page.route("**/api/proxy/api/patients/*/consents/*", (route) => {
    sent.push({
      method: "PUT",
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    consents = [CON(route.request().postDataJSON().consent.status, 2)];
    return json(route, 200, consents[0]);
  });
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  await expect(page.getByText("No relationships recorded.")).toBeVisible();
  await expect(page.getByText(/No consent recorded/)).toBeVisible();
  await axe(page);

  await page.getByLabel(/^Person/).fill("sub-clin-1");
  await page
    .getByLabel("Relationship", { exact: true })
    .selectOption("care-team");
  await page.getByRole("button", { name: "Record relationship" }).click();
  await expect(page.locator("strong", { hasText: "Care team" })).toBeVisible();
  expect(sent[0].body.relationship).toEqual({
    subject: "sub-clin-1",
    kind: "care-team",
    status: "active",
    period: null,
  });
  // Ending it asks for its own reason. What is typed for the next entry is not sent with it (AD-24).
  await page
    .getByLabel(/^Reason \(for the patient or a proxy/)
    .fill("next one");
  await page.getByRole("button", { name: "End relationship" }).click();
  expect(sent).toHaveLength(1);
  const end = page.getByRole("form", { name: "End relationship" });
  await expect(end.getByLabel("Reason (optional)")).toBeFocused();
  await axe(page);
  await end.getByRole("button", { name: "Cancel" }).click();
  await expect(end).toHaveCount(0);
  await page.getByRole("button", { name: "End relationship" }).click();
  await end.getByLabel("Reason (optional)").fill("moved ward");
  await end.getByRole("button", { name: "End relationship" }).click();
  await expect(page.locator("li", { hasText: "Ended" })).toBeVisible();
  expect(sent[1].body.reason).toBe("moved ward");
  await expect(
    page.getByLabel(/^Reason \(for the patient or a proxy/),
  ).toHaveValue("next one");
  expect(sent[1].body.expected_version).toBe(1);
  expect(sent[1].body.relationship.status).toBe("ended");

  await page.getByLabel("receptionist").check();
  // Whose day it is is the person's to say: nothing is chosen for them, and without it nothing is sent (AD-9).
  const consentForm = page.locator("form", {
    has: page.getByRole("button", { name: "Record consent" }),
  });
  const zone = consentForm.getByLabel(/^Time zone of these days/);
  await expect(zone).toHaveValue("");
  await consentForm.getByLabel(/^From/).fill("2026-12-23");
  // Whether the patient was told that staff can still write is asked, and not chosen beforehand (DR-13).
  const told = consentForm.getByLabel("Was the patient told this?");
  await expect(told).toHaveValue("");
  await page.getByRole("button", { name: "Record consent" }).click();
  await expect(told).toBeFocused();
  expect(sent).toHaveLength(2);
  await told.selectOption("no");
  await page.getByRole("button", { name: "Record consent" }).click();
  await expect(
    page.getByText("Choose the time zone of the days you gave."),
  ).toBeVisible();
  expect(sent).toHaveLength(2);
  await zone.selectOption("Pacific/Auckland");
  await page.getByRole("button", { name: "Record consent" }).click();
  await expect(
    page.getByText(
      "Deny: receptionist · for any purpose · any record · any label",
    ),
  ).toBeVisible();
  expect(sent[2].body.consent.writing_explained).toBe("no");
  await expect(
    page.getByRole("button", { name: "Record that they were told" }),
  ).toBeVisible();
  expect(sent[2].body.consent.provisions[0].actors).toEqual(["receptionist"]);
  expect(sent[2].body.consent.provisions[0].period).toEqual({
    start: "2026-12-23",
    time_zone: "Pacific/Auckland",
  });
  await expect(zone).toHaveValue("");
  await axe(page);
  await page.getByLabel("Reason (optional)").fill("for another consent");
  await page.getByRole("button", { name: "Withdraw" }).click();
  expect(sent).toHaveLength(3);
  await page
    .getByRole("form", { name: "Withdraw" })
    .getByRole("button", { name: "Withdraw" })
    .click();
  await expect(page.getByText("Withdrawn", { exact: true })).toBeVisible();
  expect(sent[3].body.expected_version).toBe(1);
  expect(sent[3].body.consent.status).toBe("inactive");
  expect(sent[3].body.reason).toBeUndefined();
});

test("a refusal on a record merged with this one is shown, and withdrawn on that record (AD-17)", async ({
  page,
}) => {
  const other = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
  const sent: string[] = [];
  await page.route("**/api/proxy/api/patients/*/relationships", (route) =>
    json(route, 200, { relationships: [] }),
  );
  await page.route("**/api/proxy/api/patients/*/consents", (route) =>
    json(route, 200, {
      consents: [
        {
          id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
          patient_id: other,
          version: 1,
          author: "admin",
          from_merged_record: true,
          consent: {
            kind: "general",
            status: "active",
            provisions: [
              {
                effect: "deny",
                actors: [],
                purposes: [],
                resources: [],
                labels: [],
              },
            ],
          },
        },
      ],
    }),
  );
  await page.route("**/api/proxy/api/patients/*/consents/*", (route) => {
    sent.push(new URL(route.request().url()).pathname);
    return json(route, 200, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  const one = page.locator("li", { hasText: "Deny" });
  await expect(one).toContainText("on a merged record");
  await axe(page);
  await one.getByRole("button", { name: "Withdraw" }).click();
  await page
    .getByRole("form", { name: "Withdraw" })
    .getByRole("button", { name: "Withdraw" })
    .click();
  await expect.poll(() => sent).toHaveLength(1);
  expect(sent[0]).toContain(`/api/patients/${other}/consents/`);
});

test("the access page's banner says what the chart's banner says (AD-22)", async ({
  page,
}) => {
  await stubAllergies(page, {
    allergies: [],
    statement: null,
    summary: {
      state: "active",
      items: [{ substance: "Penicillin", criticality: "high" }],
    },
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/treatment-refusals", (route) =>
    json(route, 403, {}),
  );
  const banner = page.getByRole("region", { name: "Patient banner" });
  const said: string[] = [];
  for (const at of ["", "/access"]) {
    await page.goto(`/en-001/patients/${ANN.id}${at}`);
    await expect(banner).toContainText("Penicillin");
    await expect(banner).not.toContainText("Checking");
    // A check for a death that got no answer is said here too: before, this page did not ask.
    await expect(banner).toContainText(
      "Could not check whether this person has been reported as having died.",
    );
    await expect(banner).toContainText("Needs could not be loaded.");
    said.push(await banner.innerText());
  }
  expect(said[1]).toBe(said[0]);
});

test("a role that may not manage access is told so instead of seeing forms", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/*/relationships", (r) =>
    json(r, 403, { detail: "forbidden" }),
  );
  await page.route("**/api/proxy/api/patients/*/consents", (r) =>
    json(r, 403, { detail: "forbidden" }),
  );
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  await expect(page.getByRole("status")).toHaveCount(2);
  await expect(
    page.getByRole("button", { name: "Record relationship" }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "Record consent" }),
  ).toHaveCount(0);
  await axe(page);
});

test("a drill record says so at the top of its banner, and a real one does not", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, drill: true }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("DRILL — NOT A REAL PATIENT");
  await expect(banner.getByRole("alert")).toHaveText(/DRILL/);
  await axe(page);
  // And in the tab, on every page of that record.
  for (const part of ["", "/access", "/as-at", "/emergency", "/summary"]) {
    await page.goto(`/en-001/patients/${ANN.id}${part}`);
    await expect(page).toHaveTitle(/^DRILL — NOT A REAL PATIENT · \S/);
  }
  let drill = true;
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, {
      records: [{ relationship: "self", patient: { ...ANN, drill } }],
    }),
  );
  await page.goto("/en-001/my-record");
  await expect(page).toHaveTitle(/^DRILL — NOT A REAL PATIENT · \S/);
  drill = false;
  await page.reload();
  await expect(page.getByText("SMITH, Ann").first()).toBeVisible();
  await expect(page).not.toHaveTitle(/DRILL/);

  // The same record from an API that does not send the flag, or sends false, carries no notice.
  for (const body of [ANN, { ...ANN, drill: false }]) {
    await page.unroute(`**/api/proxy/api/patients/${ANN.id}`);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, body),
    );
    await page.goto(`/en-001/patients/${ANN.id}`);
    await expect(banner).toContainText("SMITH, Ann");
    await expect(banner).not.toContainText("DRILL");
    await expect(page).not.toHaveTitle(/DRILL/);
  }
});

test("a need shows in the banner, an overdue check says so, and a spoken interpreter needs a language", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/p-1", (route) =>
    json(route, 200, {
      id: "p-1",
      version: 1,
      author: "a",
      recorded_at: "2026-11-01T00:00:00Z",
      patient: {
        names: [{ family: "Smith", given: ["Ann"] }],
        identifiers: [],
        addresses: [],
        telecom: [],
      },
    }),
  );
  const row = (over: Record<string, unknown>) => ({
    id: "n-1",
    patient_id: "p-1",
    version: 1,
    author: "desk",
    recorded_at: "2026-11-02T09:00:00Z",
    category: "interpreting",
    display: "Spoken language interpreter",
    overdue: true,
    adjustment: {
      code: "interpreter-spoken",
      note: "Polish",
      status: "active",
      review_by: "2020-01-01",
      reason: "<b>the daughter rang</b>",
    },
    ...over,
  });
  let rows: unknown[] = [];
  const sent: unknown[] = [];
  await page.route(
    "**/api/proxy/api/patients/p-1/adjustments",
    async (route) => {
      if (route.request().method() === "POST") {
        sent.push(route.request().postDataJSON());
        rows = [row({})];
        return json(route, 201, rows[0]);
      }
      return json(route, 200, { adjustments: rows });
    },
  );
  await page.goto("/en-001/patients/p-1");
  await expect(
    page
      .getByText("Needs: none recorded. This does not mean there are none.")
      .first(),
  ).toBeVisible();

  const section = page.getByRole("region", {
    name: "Needs and reasonable adjustments",
  });
  await section.getByRole("button", { name: "Record a need" }).click();
  await section
    .getByLabel("Need", { exact: true })
    .selectOption("interpreter-spoken");
  await section.getByLabel("Reason (kept in the history)").fill("she asked");
  await section.getByRole("button", { name: "Save the need" }).click();
  await expect(
    section.getByText("Say which language the interpreter is for."),
  ).toBeVisible();
  expect(sent).toEqual([]);

  await section
    .getByLabel("Note (for a spoken interpreter, the language)")
    .fill("Polish");
  await section.getByRole("button", { name: "Save the need" }).click();
  await expect(
    page.getByText("Needs: Spoken language interpreter (Polish)."),
  ).toBeVisible();
  await expect(page.getByText("Reviews overdue: 1.")).toBeVisible();
  expect(sent).toEqual([
    {
      code: "interpreter-spoken",
      note: "Polish",
      review_by: null,
      reason: "she asked",
    },
  ]);
  // Text from a person is shown as text, never as markup.
  await expect(section.getByText("<b>the daughter rang</b>")).toBeVisible();
  await axe(page);
});

test("a failed look at needs is said, not read as none", async ({ page }) => {
  await page.route("**/api/proxy/api/patients/p-1", (route) =>
    json(route, 200, {
      id: "p-1",
      version: 1,
      author: "a",
      recorded_at: "2026-11-01T00:00:00Z",
      patient: {
        names: [{ family: "Smith", given: ["Ann"] }],
        identifiers: [],
        addresses: [],
        telecom: [],
      },
    }),
  );
  await page.route("**/api/proxy/api/patients/p-1/adjustments", (route) =>
    json(route, 500, { detail: "no" }),
  );
  await page.goto("/en-001/patients/p-1");
  await expect(
    page.getByText("Needs could not be loaded. There may be some.").first(),
  ).toBeVisible();
  await expect(page.getByText("Needs: none recorded")).toHaveCount(0);
});

test("a report of death shows in the banner, holds contact, and a step needs a reason", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/p-1", (route) =>
    json(route, 200, {
      id: "p-1",
      version: 1,
      author: "a",
      recorded_at: "2026-11-01T00:00:00Z",
      patient: {
        names: [{ family: "Smith", given: ["Ann"] }],
        identifiers: [],
        addresses: [],
        telecom: [],
      },
    }),
  );
  let answer: Record<string, unknown> = {
    answer: "not-known-to-have-died",
    holds_contact: false,
  };
  const row = {
    id: "d-1",
    patient_id: "p-1",
    version: 1,
    author: "desk",
    recorded_at: "2026-11-02T09:00:00Z",
    assertion: {
      source: "family-member",
      reported_by: { kind: "person", id: "desk" },
      occurred: { kind: "known", at: "2026-11-01" },
      status: "reported",
      reason: "<b>the daughter rang</b>",
    },
  };
  let rows: unknown[] = [];
  const sent: unknown[] = [];
  await page.route("**/api/proxy/api/patients/p-1/death", (route) =>
    json(route, 200, answer),
  );
  await page.route(
    "**/api/proxy/api/patients/p-1/death/assertions",
    (route) => {
      if (route.request().method() !== "POST")
        return json(route, 200, { assertions: rows });
      sent.push(route.request().postDataJSON());
      rows = [row];
      answer = {
        answer: "asserted",
        status: "reported",
        confirmed: false,
        occurred: "2026-11-01",
        dates_differ: false,
        holds_contact: true,
      };
      return json(route, 201, row);
    },
  );
  await page.route(
    "**/api/proxy/api/patients/p-1/death/assertions/d-1",
    (route) => {
      sent.push(route.request().postDataJSON());
      rows = [];
      answer = { answer: "not-known-to-have-died", holds_contact: false };
      return json(route, 200, row);
    },
  );
  await page.goto("/en-001/patients/p-1");
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toBeVisible();
  await expect(banner.getByRole("alert")).toHaveCount(0);
  await expect(
    page.getByText("This does not confirm that the person is living."),
  ).toBeVisible();

  // Nothing is sent without who told us.
  await page.getByRole("button", { name: "Report a death" }).click();
  await page.getByRole("button", { name: "Save the report" }).click();
  await expect(page.getByText("Say who told us.")).toBeVisible();
  await page.getByLabel("Who told us").selectOption("family-member");
  await page.getByLabel("Date of death").fill("2026-11-01");
  await page
    .getByLabel("Reason (kept in the history)")
    .fill("the daughter rang");
  await page.getByRole("button", { name: "Save the report" }).click();
  await expect(banner.getByRole("alert")).toContainText("Not confirmed");
  await expect(banner.getByRole("alert")).toContainText(
    "Contact is held until a person checks this.",
  );
  // Words from a report are text.
  await expect(page.getByText("<b>the daughter rang</b>")).toBeVisible();
  await axe(page);

  await page
    .getByRole("button", { name: "Withdrawn, recorded in error" })
    .click();
  await page.getByRole("button", { name: "Confirm" }).click();
  await expect(page.getByText("Give a reason.", { exact: true })).toBeVisible();
  await page
    .getByLabel("Reason (kept in the history)")
    .first()
    .fill("wrong record");
  await page.getByRole("button", { name: "Confirm" }).click();
  await expect(banner.getByRole("alert")).toHaveCount(0);
  expect(sent).toEqual([
    {
      source: "family-member",
      occurred: { kind: "known", at: "2026-11-01" },
      reason: "the daughter rang",
    },
    { expected_version: 1, to: "withdrawn-in-error", reason: "wrong record" },
  ]);
});

test("a failed look at a death is said, not read as nothing reported", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/p-1", (route) =>
    json(route, 200, {
      id: "p-1",
      version: 1,
      author: "a",
      recorded_at: "2026-11-01T00:00:00Z",
      patient: {
        names: [{ family: "Smith", given: ["Ann"] }],
        identifiers: [],
        addresses: [],
        telecom: [],
      },
    }),
  );
  await page.route("**/api/proxy/api/patients/p-1/death", (route) =>
    json(route, 500, {}),
  );
  await page.goto("/en-001/patients/p-1");
  await expect(
    page
      .getByRole("region", { name: "Patient banner" })
      .getByText(
        "Could not check whether this person has been reported as having died.",
      ),
  ).toBeVisible();
});

test("a temporary identity says so in the banner and in search, and an edit keeps it", async ({
  page,
}) => {
  const UNKNOWN = {
    ...ANN,
    patient: {
      ...ANN.patient,
      names: [{ family: "Whisky", given: ["Foxtrot"] }],
      birth_date: "1980",
      identifiers: [],
      temporary_identity: true,
    },
  };
  let put: { patient?: { temporary_identity?: boolean } } = {};
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
    if (route.request().method() === "PUT") {
      put = route.request().postDataJSON();
      return json(route, 200, { ...UNKNOWN, version: UNKNOWN.version + 1 });
    }
    return json(route, 200, UNKNOWN);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("WHISKY, Foxtrot");
  await expect(banner.getByRole("alert")).toHaveText(/TEMPORARY IDENTITY/);
  await axe(page);

  // An edit that leaves the box alone keeps the flag.
  await expect(page.getByLabel("Temporary identity")).toBeChecked();
  await page
    .getByLabel("Reason (kept in the version history)")
    .fill("corrected the sex");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect.poll(() => put.patient?.temporary_identity).toBe(true);

  await page.route(`**/api/proxy/api/patients?*`, (route) =>
    json(route, 200, { results: [UNKNOWN], limit: 50 }),
  );
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Whisky");
  await page.getByRole("button", { name: "Search" }).click();
  await expect(page.getByRole("table")).toContainText("(Temporary identity)");
});

test("the break-the-glass review list marks a grant that has waited too long", async ({
  page,
}) => {
  const grant = (id: string, overdue?: boolean) => ({
    id,
    patient_id: ANN.id,
    subject: "dr-who",
    reason: "collapsed",
    // The first holds the opener's answers (RF-6); the second was opened before they were asked.
    emergency:
      id === "a"
        ? {
            threat: "limb",
            time_to_harm: "hours",
            can_be_asked: "yes",
            asked_and_said: "said to go ahead",
          }
        : null,
    granted_at: "2026-10-20T10:00:00.000000Z",
    expires_at: "2026-10-20T14:00:00.000000Z",
    ...(overdue === undefined ? {} : { overdue }),
  });
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, {
      grants: [grant("a", true), grant("b", false), grant("c")],
      limit: 50,
    }),
  );
  await page.goto("/en-001/admin/break-glass");
  const items = page.getByRole("listitem").filter({ hasText: "collapsed" });
  await expect(items).toHaveCount(3);
  await expect(items.nth(0)).toContainText("OVERDUE FOR REVIEW");
  await expect(items.nth(1)).not.toContainText("OVERDUE");
  await expect(items.nth(2)).not.toContainText("OVERDUE");
  await expect(items.nth(0)).toContainText("A limb, or a function as serious");
  await expect(items.nth(0)).toContainText("Within hours");
  await expect(items.nth(0)).toContainText("said to go ahead");
  await expect(items.nth(1)).toContainText("Not asked");
  await axe(page);
});

test("a break-glass review list that was cut short says so, and one that was not does not", async ({
  page,
}) => {
  const grants = [
    {
      id: "a",
      patient_id: ANN.id,
      subject: "dr-who",
      reason: "collapsed",
      granted_at: "2026-10-20T10:00:00.000000Z",
      expires_at: "2026-10-20T14:00:00.000000Z",
    },
  ];
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, { grants, limit: 50, more: true }),
  );
  await page.goto("/en-001/admin/break-glass");
  await expect(
    page.getByText("More are waiting, newer than these"),
  ).toBeVisible();
  await page.unroute("**/api/proxy/api/break-glass/reviews");
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, { grants, limit: 50, more: false }),
  );
  await page.goto("/en-001/admin/break-glass");
  await expect(page.getByText("collapsed")).toBeVisible();
  await expect(page.getByText("More are waiting")).toHaveCount(0);
});

// IH-8: the feed's health above the queue, in words, never by colour alone.
test("the feed page says the feed's health in words, and when the listener is off", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: [], limit: 50, more: false }),
  );
  await page.route("**/api/proxy/api/feed/health", (route) =>
    json(route, 200, {
      feeds: [
        {
          sender: "mllp:adt-feed",
          state: "critical",
          window: "day",
          reasons: ["no message for longer than this window allows"],
          since: "2026-11-17T09:00:00.000000Z",
          last_message_at: "2026-11-17T07:30:00.000000Z",
          refusals_last_hour: 0,
          open_refusals: 0,
          thresholds: {},
        },
      ],
      site_time_zone: "UTC",
    }),
  );
  await page.goto("/en-001/admin/feed");
  const section = page.getByRole("region", { name: "Feed health" });
  await expect(section.getByText("Critical: mllp:adt-feed")).toBeVisible();
  await expect(
    section.getByText("no message for longer than this window allows"),
  ).toBeVisible();
  await axe(page);

  await page.unroute("**/api/proxy/api/feed/health");
  await page.route("**/api/proxy/api/feed/health", (route) =>
    json(route, 200, { feeds: [], site_time_zone: "UTC" }),
  );
  await page.goto("/en-001/admin/feed");
  await expect(page.getByText("The HL7 listener is off")).toBeVisible();

  await page.unroute("**/api/proxy/api/feed/health");
  await page.route("**/api/proxy/api/feed/health", (route) =>
    json(route, 500, { detail: "internal error" }),
  );
  await page.goto("/en-001/admin/feed");
  await expect(
    page.getByText("The feed's health could not be read."),
  ).toBeVisible();
});

test("the refused-message queue says it was cut short when the service says so, even with few rows", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: [REFUSAL()], limit: 50, more: true }),
  );
  await page.goto("/en-001/admin/feed");
  await expect(page.getByText("This is the oldest 50.")).toBeVisible();
});

test("break-the-glass and allergy-statement times are on the site's clock, with UTC beside them", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, {
      grants: [
        {
          id: "a",
          patient_id: ANN.id,
          subject: "dr-who",
          reason: "collapsed",
          granted_at: "2026-10-20T10:00:00.000000Z",
          expires_at: "2026-10-20T14:00:00.000000Z",
        },
      ],
      limit: 50,
      site_time_zone: "America/New_York",
    }),
  );
  await page.goto("/en-001/admin/break-glass");
  await expect(
    page.getByText(/2026-10-20 06:00 EDT \(10:00 UTC\)/),
  ).toBeVisible();
  await expect(
    page.getByText(/2026-10-20 10:00 EDT \(14:00 UTC\)/),
  ).toBeVisible();

  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    json(route, 200, {
      allergies: [],
      statement: null,
      summary: {
        state: "no-known",
        asserted_at: "2026-10-21T13:00:00.000000Z",
        asserted_by: "dr-who",
      },
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toContainText(
    "No known allergies (stated 2026-10-21 09:00 EDT (13:00 UTC))",
  );
});

test("the refused-message queue shows when a message arrived on the site's clock", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, {
      refusals: [REFUSAL()],
      limit: 50,
      site_time_zone: "America/New_York",
    }),
  );
  await page.goto("/en-001/admin/feed");
  await expect(
    page.getByText(/received 2026-10-21 05:00 EDT \(09:00 UTC\)/),
  ).toBeVisible();
});

const OBS = (over: Record<string, unknown>) => ({
  id: "o-" + Math.random().toString(36).slice(2),
  patient_id: ANN.id,
  version: 1,
  author: "nurse-1",
  recorded_at: "2026-10-26T14:00:00.000000Z",
  site_zone: "America/New_York",
  code: "8867-4",
  value: 72,
  unit: "/min",
  effective_at: "2026-10-26T13:30:00.000000Z",
  status: "final",
  flag: null,
  ...over,
});

test("the vital signs list says where each value sits in words, and never calls a missing range normal", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        OBS({ value: 130, range: { low: 60, high: 100 }, flag: "high" }),
        OBS({
          code: "8310-5",
          value: 36.6,
          unit: "Cel",
          effective_at: "2026-10-26T13:00:00.000000Z",
        }),
        OBS({
          code: "59408-5",
          value: null,
          unit: null,
          absent_reason: "failed",
          effective_at: "2026-10-26T12:30:00.000000Z",
        }),
        OBS({
          code: "8480-6",
          value: 150,
          unit: "mm[Hg]",
          range: { low: 90, high: 140 },
          flag: "critical-high",
          version: 2,
        }),
        OBS({
          code: "29463-7",
          value: 700,
          unit: "kg",
          status: "entered-in-error",
        }),
      ],
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await expect(
    section.getByRole("list").first().getByText("Heart rate"),
  ).toBeVisible();
  await expect(section.getByText("130 /min")).toBeVisible();
  const heart = section.getByRole("listitem").filter({ hasText: "Heart rate" });
  await expect(heart).toContainText("· High ·");
  await expect(heart).toContainText("Range given: 60 to 100");
  // No range: not assessed, in words, never normal.
  const temp = section.getByRole("listitem").filter({ hasText: "Temperature" });
  await expect(temp).toContainText("36.6 °C");
  await expect(temp).toContainText("Not assessed (no range given)");
  await expect(temp).not.toContainText(/within|normal/i);
  // No value: why, never 0 or a dash.
  const spo2 = section
    .getByRole("listitem")
    .filter({ hasText: "Oxygen saturation" });
  await expect(spo2).toContainText("No value: attempt failed");
  await expect(spo2).toContainText("Not assessed (no value)");
  await expect(
    section
      .getByRole("listitem")
      .filter({ hasText: "Blood pressure, systolic" }),
  ).toContainText("Critically high");
  await expect(
    section
      .getByRole("listitem")
      .filter({ hasText: "Blood pressure, systolic" }),
  ).toContainText("version 2");
  // The time is the site's clock with UTC beside it.
  await expect(
    section.getByText(/2026-10-26 09:30 EDT \(13:30 UTC\)/).first(),
  ).toBeVisible();
  // A mistake is collapsed, struck through, and not in the main list.
  const mistaken = section
    .getByRole("group")
    .filter({ hasText: "Entered in error (1)" });
  await expect(mistaken).toBeVisible();
  await expect(section.getByRole("list").first()).not.toContainText("Weight");
  await axe(page);
});

test("a reading under an amendment request carries the notice, including a refusal with the patient's statement", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        OBS({ id: "o-a", value: 72 }),
        OBS({ id: "o-b", code: "8310-5", value: 36.6, unit: "Cel" }),
        OBS({ id: "o-c", code: "29463-7", value: 70, unit: "kg" }),
      ],
      amendment_notices: {
        "o-a": [{ notice: "pending" }],
        "o-b": [
          {
            notice: "refused",
            ground: "accurate-and-complete",
            disagreement: "<b>I was not feverish.</b>",
          },
        ],
      },
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  const heart = section.getByRole("listitem").filter({ hasText: "Heart rate" });
  await expect(heart.getByRole("note")).toContainText(
    "No decision has been recorded.",
  );
  const temp = section.getByRole("listitem").filter({ hasText: "Temperature" });
  await expect(temp.getByRole("note")).toContainText("The request was refused");
  // The statement is shown as text, never as markup.
  await expect(temp.getByRole("note")).toContainText(
    "<b>I was not feverish.</b>",
  );
  await expect(
    section
      .getByRole("listitem")
      .filter({ hasText: "Weight" })
      .getByRole("note"),
  ).toHaveCount(0);
  await axe(page);
});

test("a patient asks for a reading to be corrected, withdraws, and states disagreement with a refusal", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: [OBS({ id: "o-1", value: 72 })] }),
  );
  const sent: { method: string; body: unknown; purpose: string | null }[] = [];
  const req = (state: Record<string, unknown>, id: string, text: string) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    request: {
      target: { kind: "Observation", id: "o-1", version: 1 },
      requester: "me",
      text,
      received_at: "2026-10-26T13:00:00Z",
      extension: null,
      state,
    },
    notice: null,
    due: "2026-12-25T13:00:00Z",
    overdue: false,
  });
  let list = [
    req({ state: "requested" }, "am-1", "<b>too fast</b>"),
    req(
      {
        state: "denied",
        by: "dr",
        ground: "other",
        reason: "the chart agrees",
        disagreement: null,
      },
      "am-2",
      "wrong",
    ),
  ];
  await page.route("**/api/proxy/api/patients/*/amendments/*", (route) => {
    sent.push({
      method: route.request().method(),
      body: route.request().postDataJSON(),
      purpose: route.request().headers()["x-purpose-of-use"] ?? null,
    });
    return json(route, 200, {});
  });
  await page.route("**/api/proxy/api/patients/*/amendments", (route) => {
    if (route.request().method() === "POST") {
      sent.push({
        method: "POST",
        body: route.request().postDataJSON(),
        purpose: route.request().headers()["x-purpose-of-use"] ?? null,
      });
      return json(route, 201, {});
    }
    return json(route, 200, { amendments: list });
  });
  await page.goto("/en-001/my-record");
  const ask = page.getByRole("heading", {
    name: "Ask for a record to be corrected",
  });
  await expect(ask).toBeVisible();
  // Each request says which reading it is about, and shows the patient's words as text.
  await expect(page.getByText("About Heart rate").first()).toBeVisible();
  await expect(page.getByText("<b>too fast</b>")).toBeVisible();
  await axe(page);

  // Nothing is sent without a reading and words.
  await page.getByRole("button", { name: "Send the request" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "Choose a record." }),
  ).toBeVisible();
  await page.getByLabel("Which record").selectOption("Observation:o-1");
  await page.getByLabel("What should change").fill("it was 62");
  await page.getByRole("button", { name: "Send the request" }).click();
  await expect(page.getByText("Your request was sent.")).toBeVisible();
  expect(sent).toEqual([
    {
      method: "POST",
      body: {
        kind: "Observation",
        target_id: "o-1",
        version: 1,
        text: "it was 62",
      },
      purpose: "patient-access",
    },
  ]);

  // Withdraw, then a statement of disagreement with the refusal.
  await page.getByRole("button", { name: "Withdraw this request" }).click();
  await expect(page.getByText("Your request was withdrawn.")).toBeVisible();
  expect(sent.at(-1)).toEqual({
    method: "PUT",
    body: { expected_version: 1, step: "withdraw" },
    purpose: "patient-access",
  });
  await page
    .getByRole("button", { name: "Add a statement that you disagree" })
    .click();
  await page.getByRole("button", { name: "Add my statement" }).click();
  await expect(page.getByText("Write your statement.")).toBeVisible();
  await page.getByLabel(/^Your statement\./).fill("I disagree.");
  await page.getByRole("button", { name: "Add my statement" }).click();
  // Nothing on the page confirms this step, so wait for the request itself: read at once, a slow runner still saw
  // the withdrawal as the last request (CI, 2026-11-15).
  await expect
    .poll(() => sent.at(-1))
    .toEqual({
      method: "PUT",
      body: { expected_version: 1, step: "disagree", statement: "I disagree." },
      purpose: "patient-access",
    });
  list = [];
  await axe(page);
});

test("an allergy can be asked about, and its request shows beside it", async ({
  page,
}) => {
  const allergy = {
    id: "g-1",
    patient_id: ANN.id,
    version: 3,
    author: "nurse-1",
    recorded_at: "2026-10-26T14:00:00.000000Z",
    allergy: { substance: "penicillin", criticality: "high", status: "active" },
  };
  await stubAllergies(page, {
    allergies: [allergy],
    statement: null,
    summary: {
      state: "active",
      items: [{ substance: "penicillin", criticality: "high" }],
    },
    amendment_notices: { "g-1": [{ notice: "pending" }] },
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: [] }),
  );
  await page.route("**/api/proxy/api/patients/*/amendments", (route) =>
    json(route, 200, { amendments: [] }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const list = page.getByRole("region", { name: "Allergies" });
  await expect(list.getByRole("note")).toContainText(
    "No decision has been recorded.",
  );
  await axe(page);

  // The patient can choose it, and the request names the allergy and the version read.
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  let sent: unknown = null;
  await page.unroute("**/api/proxy/api/patients/*/amendments");
  await page.route("**/api/proxy/api/patients/*/amendments", (route) => {
    if (route.request().method() === "POST") {
      sent = route.request().postDataJSON();
      return json(route, 201, {});
    }
    return json(route, 200, { amendments: [] });
  });
  await page.goto("/en-001/my-record");
  await page.getByLabel("Which record").selectOption("AllergyIntolerance:g-1");
  await page.getByLabel("What should change").fill("I am not allergic");
  await page.getByRole("button", { name: "Send the request" }).click();
  await expect(page.getByText("Your request was sent.")).toBeVisible();
  expect(sent).toEqual({
    kind: "AllergyIntolerance",
    target_id: "g-1",
    version: 3,
    text: "I am not allergic",
  });
});

test("a clinician reads a request to correct a record and refuses it with a ground and a reason", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: [OBS({ id: "o-1", value: 72 })] }),
  );
  let sent: Record<string, unknown> | null = null;
  let state: Record<string, unknown> = { state: "requested" };
  await page.route("**/api/proxy/api/patients/*/amendments/am-1", (route) => {
    sent = route.request().postDataJSON();
    state = {
      state: "denied",
      by: "dr-1",
      ground: "accurate-and-complete",
      reason: "the chart shows 72",
      disagreement: null,
    };
    return json(route, 200, {});
  });
  await page.route("**/api/proxy/api/patients/*/amendments", (route) =>
    json(route, 200, {
      amendments: [
        {
          id: "am-1",
          patient_id: ANN.id,
          version: 1,
          request: {
            target: { kind: "Observation", id: "o-1", version: 1 },
            requester: "pat-1",
            text: "<i>my pulse was never that fast</i>",
            received_at: "2026-10-26T13:00:00Z",
            extension: null,
            state,
          },
          notice: { notice: "pending" },
          due: "2026-12-25T13:00:00Z",
          overdue: true,
        },
      ],
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Requests to correct a record",
  });
  await expect(section).toContainText("<i>my pulse was never that fast</i>");
  // It says which reading it is about, and what waits: the count is in words, overdue included.
  await expect(section).toContainText("About Heart rate");
  await expect(section.getByRole("status")).toContainText(
    "1 waiting for a decision. 1 overdue.",
  );
  await expect(section).toContainText("Waiting for a decision.");
  await expect(section).toContainText("This is overdue.");
  await axe(page);
  // No reason, nothing sent.
  await section.getByRole("button", { name: "Refuse" }).click();
  await section.getByRole("button", { name: "Send" }).click();
  await expect(
    section.getByRole("status").filter({ hasText: "Give a reason." }),
  ).toBeVisible();
  expect(sent).toBeNull();
  await section.getByLabel("Reason").fill("the chart shows 72");
  await section.getByRole("button", { name: "Send" }).click();
  await expect(
    section.getByRole("status").filter({ hasText: "Choose a ground." }),
  ).toBeVisible();
  await section
    .getByLabel("Ground for refusing")
    .selectOption("accurate-and-complete");
  await section.getByRole("button", { name: "Send" }).click();
  await expect(section).toContainText("Refused.");
  expect(sent).toEqual({
    expected_version: 1,
    step: "deny",
    ground: "accurate-and-complete",
    reason: "the chart shows 72",
  });
  await expect(section.getByRole("button", { name: "Refuse" })).toHaveCount(0);
  await axe(page);
});

test("the vital signs say so when there are none, when the role may not see them, and when they could not be loaded", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let state: [number, unknown] = [200, { observations: [] }];
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, state[0], state[1]),
  );
  const section = () => page.getByRole("region", { name: "Vital signs" });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(section()).toContainText(
    "No vital signs recorded in this system. This does not mean none were taken.",
  );
  state = [403, { detail: "forbidden" }];
  await page.reload();
  await expect(section()).toContainText(
    "Vital signs are not shown to your role. This does not mean none are recorded.",
  );
  await expect(
    section().getByRole("button", { name: "Record vital sign" }),
  ).toHaveCount(0);
  state = [500, { detail: "internal error" }];
  await page.reload();
  await expect(section()).toContainText(
    "Vital signs could not be loaded. This does not mean none are recorded.",
  );
  await expect(section()).not.toContainText("No vital signs recorded");
});

test("recording a vital sends its own unit and the site's time as UTC, never an empty value as zero, and shows the API's refusals", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const sent: Json[] = [];
  let answer: [number, unknown] = [201, OBS({})];
  let rows: unknown[] = [];
  await page.route("**/api/proxy/api/patients/*/observations", (route) => {
    if (route.request().method() === "POST") {
      sent.push(route.request().postDataJSON());
      if (answer[0] === 201) rows = [OBS({})];
      return json(route, answer[0], answer[1]);
    }
    return json(route, 200, { observations: rows });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await expect(section).toContainText("No vital signs recorded");
  await axe(page);

  // The unit is fixed text beside the value, and follows the vital chosen.
  await expect(section.getByLabel("Value (/min)")).toBeVisible();
  await section.getByLabel("Vital sign").selectOption({ label: "Temperature" });
  await expect(section.getByLabel("Value (°C)")).toBeVisible();

  // An empty or unreadable value sends nothing (the box also refuses it).
  await section.getByLabel("Vital sign").selectOption({ label: "Heart rate" });
  await section.getByLabel("Value (/min)").fill("seventy");
  await section.getByLabel(/^Measured at/).fill("2026-10-26T09:30");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText("Give the value as a number.")).toBeVisible();
  expect(sent).toHaveLength(0);

  // A good one: its own unit, the number, and 09:30 in New York as 13:30 UTC.
  await section.getByLabel("Value (/min)").fill("72");
  await section.getByLabel("Range from (optional)").fill("60");
  await section.getByLabel("Range up to (optional)").fill("100");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText("Vital sign recorded.")).toBeVisible();
  expect(sent).toEqual([
    {
      observation: {
        code: "8867-4",
        effective_at: "2026-10-26T13:30:00Z",
        status: "final",
        value: 72,
        unit: "/min",
        range: { low: 60, high: 100 },
      },
    },
  ]);
  await expect(section.getByRole("listitem")).toHaveCount(1);

  // No value: a reason is needed, and the value is not sent at all.
  await section.getByLabel("No value").check();
  await section.getByLabel(/^Measured at/).fill("2026-10-26T09:45");
  await section.getByLabel("Why there is no value").selectOption("");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  // The browser's own required check refuses it, so no message shows; the exact count after the next send backs this up.
  expect(
    await section
      .getByLabel("Why there is no value")
      .evaluate((el) => (el as HTMLSelectElement).validity.valueMissing),
  ).toBe(true);
  expect(sent).toHaveLength(1);
  await section
    .getByLabel("Why there is no value")
    .selectOption({ label: "declined" });
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText("Vital sign recorded.")).toBeVisible();
  expect(sent).toHaveLength(2);
  expect(sent[1].observation).toEqual({
    code: "8867-4",
    effective_at: "2026-10-26T13:45:00Z",
    status: "final",
    absent_reason: "declined",
  });

  // The API's refusals are shown whole.
  answer = [
    422,
    {
      errors: ['the unit "x" does not fit this code'],
      error_codes: ["unit_mismatch"],
    },
  ];
  await section.getByLabel("No value").uncheck();
  await section.getByLabel(/^Value/).fill("72");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(
    section.getByText('the unit "x" does not fit this code'),
  ).toBeVisible();
  answer = [409, { detail: "version conflict" }];
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(section.getByText(/changed or was merged/)).toBeVisible();
});

test("a record merged away says so everywhere and cannot be edited; the surviving record merges and unmerges", async ({
  page,
}) => {
  const TARGET = "33333333-3333-4333-8333-333333333333";
  await stubAllergies(page);
  // The merged-away record.
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: TARGET, replaces: [] }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("THIS RECORD WAS MERGED INTO ANOTHER");
  await expect(
    page.getByRole("link", { name: "Open the surviving record" }),
  ).toHaveAttribute("href", `/en-001/patients/${TARGET}`);
  await expect(page.getByRole("button", { name: "Save changes" })).toHaveCount(
    0,
  );
  await expect(
    page.getByRole("button", { name: "Merge into this record" }),
  ).toHaveCount(0);
  await axe(page);
});

test("disclosures: the record page lists each with whether the patient was told, records one, a telling later, and an entry in error (OM-4)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const sent: { method: string; url: string; body: Json }[] = [];
  // The service takes a disclosure not told only from the treating team (decided 2026-12-09): this reader is not on it.
  let refusedNotTold = 0;
  await page.route("**/api/proxy/api/patients/*/disclosures**", (route) => {
    const method = route.request().method();
    const posted = route.request().postDataJSON() as {
      disclosure?: { told?: string };
    } | null;
    if (
      method === "POST" &&
      posted?.disclosure &&
      posted.disclosure.told !== "yes"
    ) {
      refusedNotTold += 1;
      return json(route, 403, {
        error: "only the patient's treating team decides not to tell them",
      });
    }
    if (method !== "GET") {
      sent.push({
        method,
        url: route.request().url(),
        body: route.request().postDataJSON() as Json,
      });
      return json(route, method === "POST" ? 201 : 200, {
        id: "d9",
        version: 2,
      });
    }
    return json(route, 200, {
      disclosures: [
        {
          id: "d1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          state: "recorded",
          reason: null,
          from_merged_record: false,
          disclosure: {
            what: "the discharge summary",
            to: "the coroner",
            why: "an inquest",
            basis: "court-order",
            compelled: true,
            decided_by: "Dr Caldicott",
            disclosed_at: "2026-11-02T09:00:00Z",
            told: "not-yet",
            not_told_because: "the inquest has not opened",
            review_on: "2027-01-10",
          },
        },
      ],
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Disclosures outside" });
  const item = section.getByRole("listitem");
  await expect(item).toContainText(
    "the coroner · the discharge summary · a court order · compelled by law",
  );
  await expect(item).toContainText(
    "Patient not told yet: the inquest has not opened; look again on 2027-01-10",
  );
  await axe(page);

  // Nothing is sent until each answer is given; not told needs why and a day to look again.
  await section.getByLabel("What was disclosed").fill("a blood result");
  await section.getByLabel("To whom").fill("the health protection team");
  await section.getByLabel("Why", { exact: true }).fill("a notifiable disease");
  await section.getByLabel("On what basis").selectOption("law");
  await section.getByLabel("The law compelled it").check();
  await section.getByLabel("Who decided").fill("Dr B");
  await section.locator("#dc-at-now").check();
  await section.getByLabel("Was the patient told").selectOption("no");
  await section.getByRole("button", { name: "Record the disclosure" }).click();
  await expect(section.getByRole("status")).toContainText(
    "Why they were not told",
  );
  await expect(section.getByRole("status")).toContainText(
    "Day to look at that again",
  );
  expect(sent).toHaveLength(0);
  // Answered in full, the service refuses it: the form says only the treating team decides, and keeps what was typed.
  await section
    .getByLabel("Why they were not told")
    .fill("it would put someone at risk");
  await section.getByLabel("Day to look at that again").fill("2027-03-01");
  await section.getByRole("button", { name: "Record the disclosure" }).click();
  await expect(section.getByRole("status")).toContainText(
    "Only the patient's treating team can decide not to tell them",
  );
  expect(refusedNotTold).toBe(1);
  await expect(section.getByLabel("What was disclosed")).toHaveValue(
    "a blood result",
  );
  await section.getByLabel("Was the patient told").selectOption("yes");
  await section.locator("#dc-told-at-now").check();
  await section.getByRole("button", { name: "Record the disclosure" }).click();
  await expect(section.getByRole("status")).toHaveText("Recorded.");
  await expect.poll(() => sent.length).toBeGreaterThan(0);
  expect(sent[0]).toMatchObject({
    method: "POST",
    body: {
      disclosure: {
        what: "a blood result",
        to: "the health protection team",
        why: "a notifiable disease",
        basis: "law",
        compelled: true,
        decided_by: "Dr B",
        told: "yes",
      },
    },
  });
  const made = (sent[0]?.body as { disclosure: Record<string, unknown> })
    .disclosure;
  expect(made.disclosed_at).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d/);
  expect(made.told_at).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d/);
  expect(made).not.toHaveProperty("not_told_because");

  await section
    .getByRole("button", { name: "Record that they were told" })
    .click();
  await section.locator("#dc-later").fill("2026-12-01T10:30");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBeGreaterThan(1);
  expect(sent[1]?.url).toMatch(/\/disclosures\/d1\/told$/);
  expect(sent[1]?.body).toEqual({
    expected_version: 1,
    told_at: "2026-12-01T10:30:00Z",
  });
  await section.getByRole("button", { name: "Entered in error" }).click();
  await section
    .getByLabel(/^Why it was entered in error/)
    .fill("wrong patient");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBeGreaterThan(2);
  expect(sent[2]?.url).toMatch(/\/disclosures\/d1\/entered-in-error$/);
  expect(sent[2]?.body).toEqual({
    expected_version: 1,
    reason: "wrong patient",
  });
});

test("a print of the record and of the summary names the version that was on the screen (OM-5)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, version: 7 }),
  );
  const sent: unknown[] = [];
  await page.route("**/api/proxy/api/patients/*/printed", (route) => {
    sent.push(route.request().postDataJSON());
    return json(route, 201, {
      page: "record",
      printed_at: "2026-12-18T10:00:00Z",
    });
  });
  for (const path of ["", "/summary"]) {
    await page.goto(`/en-001/patients/${ANN.id}${path}`);
    await expect(page.getByText("Smith").first()).toBeVisible();
    await page.evaluate(() => window.dispatchEvent(new Event("beforeprint")));
    await expect.poll(() => sent.length).toBe(path ? 2 : 1);
  }
  expect(sent).toEqual([
    { page: "record", version: 7 },
    { page: "summary", version: 7 },
  ]);
});

test("results: what waits for a signature comes first, one changed since shows what was signed, and signing takes two presses (OR-4, H-050)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const result = (id: string, version: number, over: object) => ({
    id,
    patient_id: ANN.id,
    version,
    author: "dr",
    recorded_at: "2026-12-01T08:05:00.000000Z",
    reason: null,
    result: {
      test: "Serum potassium",
      value: "4.1",
      unit: "mmol/L",
      reference_range: "3.5-5.3",
      interpretation: "normal",
      status: "final",
      issued: "2026-12-01T08:00:00Z",
      performer: "St Elsewhere laboratory",
      ...over,
    },
  });
  const signed = {
    id: "s1",
    result_id: "r2",
    version: 1,
    signed_by: "sub-dr",
    signed_at: "2026-12-01T09:00:00.000000Z",
  };
  const plain = result("r1", 1, {
    test: "Haemoglobin",
    value: "131",
    unit: "g/L",
    interpretation: null,
  });
  let conflict = true;
  let done = false;
  const sent: { url: string; body: Json }[] = [];
  await page.route("**/api/proxy/api/patients/*/results", (route) =>
    json(route, 200, {
      results: [
        {
          current: plain,
          sign_off: done ? "signed" : "unsigned",
          last_sign_off: done ? { ...signed, result_id: "r1" } : null,
          signed_version: null,
        },
        {
          current: {
            ...result("r2", 2, {
              value: "6.9",
              interpretation: "critical",
              status: "corrected",
            }),
            reason: "sample mix-up",
          },
          sign_off: "changed-since-sign-off",
          last_sign_off: signed,
          signed_version: result("r2", 1, {}),
        },
        {
          current: result("r3", 1, {
            test: "Filed wrongly",
            interpretation: "critical",
            status: "entered-in-error",
          }),
          sign_off: "not-applicable",
          last_sign_off: null,
          signed_version: null,
        },
        {
          current: {
            ...result("r4", 2, {
              test: "Troponin",
              value: "88",
              unit: "ng/L",
              status: "entered-in-error",
              issued: "2026-11-01T08:00:00Z",
            }),
            reason: "another person's sample",
          },
          sign_off: "not-applicable",
          last_sign_off: { ...signed, result_id: "r4" },
          signed_version: result("r4", 1, {
            test: "Troponin",
            value: "88",
            unit: "ng/L",
            interpretation: "critical",
          }),
        },
      ],
    }),
  );
  await page.route(
    "**/api/proxy/api/patients/*/results/*/sign-off",
    (route) => {
      sent.push({
        url: new URL(route.request().url()).pathname.split("/results/")[1]!,
        body: route.request().postDataJSON() as Json,
      });
      if (conflict) {
        conflict = false;
        return json(route, 409, { detail: "version conflict" });
      }
      done = true;
      return json(route, 201, { ...signed, result_id: "r1" });
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Test results" });
  const items = section.getByRole("listitem");
  await expect(items).toHaveCount(4);
  // A mistake says so before anything else, is not stressed, and cannot be signed.
  const wrong = items.filter({ hasText: "Filed wrongly" });
  await expect(wrong).toHaveText(/^\s*entered in error\s*· Filed wrongly/);
  await expect(wrong.locator("strong")).toHaveText(["entered in error"]);
  await expect(wrong.getByRole("button")).toHaveCount(0);
  // One withdrawn after it was signed says so, with what was signed, before the others that need no signature (EC-3).
  const withdrawn = items.nth(2);
  await expect(withdrawn).toHaveText(
    /^\s*WITHDRAWN AFTER IT WAS SIGNED OFF\..*entered in error\s*· Troponin.*When it was signed off it said: 88 ng\/L · CRITICAL.*Why it changed: another person's sample.*Last signed off by\s*sub-dr/s,
  );
  await expect(withdrawn.getByRole("button")).toHaveCount(0);
  await expect(wrong).not.toContainText("WITHDRAWN");
  for (const words of [
    "CHANGED SINCE IT WAS SIGNED OFF",
    "Serum potassium: 6.9 mmol/L",
    "CRITICAL",
    "range 3.5-5.3",
    "When it was signed off it said: 4.1 mmol/L · flagged normal",
    "Why it changed: sample mix-up",
  ])
    await expect(items.first()).toContainText(words);
  await expect(items.nth(1)).toContainText("does not mean normal");
  await axe(page);

  // One press signs nothing. The version that was read is the one that is named.
  const one = items.nth(1);
  await one.getByRole("button", { name: "Sign off", exact: true }).click();
  const confirm = one.getByRole("button", { name: /^I have read this result/ });
  await expect(confirm).toBeVisible();
  expect(sent).toHaveLength(0);
  await confirm.click();
  await expect(section.getByRole("status")).toContainText(
    "Someone changed this meanwhile",
  );
  await expect(confirm).toHaveCount(0);
  await one.getByRole("button", { name: "Sign off", exact: true }).click();
  await confirm.click();
  await expect(section.getByRole("status")).toHaveText("Signed off.");
  await expect(
    section.getByRole("heading", { name: "Signed off, or entered in error" }),
  ).toBeVisible();
  expect(sent).toEqual([
    { url: "r1/sign-off", body: { version: 1 } },
    { url: "r1/sign-off", body: { version: 1 } },
  ]);
});

test("results: none here, a failure and a refusal are three different things, and it reads in Arabic (OR-4)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let answer: [number, unknown] = [200, { results: [] }];
  await page.route("**/api/proxy/api/patients/*/results", (route) =>
    json(route, ...answer),
  );
  const section = page.getByRole("region", { name: "Test results" });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(section).toContainText("This does not mean there are none.");
  answer = [500, {}];
  await page.reload();
  await expect(section).toContainText("Do not take this as none.");
  await expect(section).not.toContainText("No results are filed here");
  answer = [403, { detail: "forbidden" }];
  const read = page.waitForResponse("**/api/proxy/api/patients/*/results");
  await page.reload();
  await read;
  await expect(page.getByRole("region", { name: "Implants" })).toBeVisible();
  await expect(section).toHaveCount(0);

  answer = [200, { results: [] }];
  await page.goto(`/ar-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("heading", { name: AR.resTitle, exact: true }),
  ).toBeVisible();
  await axe(page);
});

test("implants: the record page lists every one, records one with its MRI status as found, a removal, and an entry in error (OM-8)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const sent: { method: string; body: Json }[] = [];
  const pacemaker = {
    device: "dual-chamber pacemaker",
    site: "left chest",
    implanted_on: "2024-03-14",
    mri: "conditional",
    mri_conditions: "1.5 T only",
    source: "implant card",
  };
  await page.route("**/api/proxy/api/patients/*/implants**", (route) => {
    const method = route.request().method();
    if (method !== "GET") {
      sent.push({ method, body: route.request().postDataJSON() as Json });
      return json(route, method === "POST" ? 201 : 200, {
        id: "i9",
        version: 2,
      });
    }
    return json(route, 200, {
      implants: [
        {
          id: "i1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          state: "stands",
          reason: null,
          from_merged_record: false,
          implant: pacemaker,
        },
      ],
      summary: {
        state: "recorded",
        in_place: ["i1"],
        mri_unsafe_in_place: [],
        mri_not_known_in_place: [],
      },
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Implants" });
  await expect(section.getByRole("listitem")).toContainText(
    "dual-chamber pacemaker · left chest · in since 2024-03-14 · MR Conditional: 1.5 T only",
  );
  await axe(page);

  // Nothing is sent until every answer is given; a conditional status needs its conditions.
  await section.getByLabel("Device (kind, maker, model)").fill("aneurysm clip");
  await section.getByLabel("Where it is in the body").fill("brain");
  await section.getByLabel("The day it went in is known").uncheck();
  await section
    .getByLabel("MRI safety, as recorded")
    .selectOption("conditional");
  await section.getByRole("button", { name: "Record the implant" }).click();
  await expect(section.getByRole("status")).toContainText(
    "Why the day it went in is not known",
  );
  await expect(section.getByRole("status")).toContainText(
    "Conditions for a scan",
  );
  expect(sent).toHaveLength(0);
  await section.getByLabel("MRI safety, as recorded").selectOption("not-known");
  await section
    .getByLabel("Why the day it went in is not known")
    .fill("fitted abroad");
  await section.getByLabel("Where this is known from").fill("the patient");
  await section.getByRole("button", { name: "Record the implant" }).click();
  await expect(section.getByRole("status")).toHaveText("Recorded.");
  await expect.poll(() => sent.length).toBeGreaterThan(0);
  expect(sent[0]).toEqual({
    method: "POST",
    body: {
      implant: {
        device: "aneurysm clip",
        site: "brain",
        implanted_on_not_known_because: "fitted abroad",
        mri: "not-known",
        source: "the patient",
      },
    },
  });

  await section.getByRole("button", { name: "Record removal" }).click();
  await section.getByLabel("Day it came out").fill("2026-11-01");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBeGreaterThan(1);
  expect(sent[1]).toEqual({
    method: "PUT",
    body: {
      implant: { ...pacemaker, removed_on: "2026-11-01" },
      expected_version: 1,
    },
  });
  await section.getByRole("button", { name: "Entered in error" }).click();
  await section.getByLabel(/^Why it was entered in error/).fill("duplicate");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBeGreaterThan(2);
  expect(sent[2]).toEqual({
    method: "PUT",
    body: {
      implant: pacemaker,
      expected_version: 1,
      state: "entered-in-error",
      reason: "duplicate",
    },
  });
});

test("who speaks shows a power seen apart from one claimed, says where powers disagree, and records a parent with a view", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const sent: { method: string; body: Json }[] = [];
  const entry = (id: string, speaker: Record<string, unknown>) => ({
    id,
    version: 1,
    state: "stands",
    speaker: { views: [], ...speaker },
    from_merged_record: false,
  });
  await page.route("**/api/proxy/api/patients/*/speakers**", (route) => {
    const method = route.request().method();
    if (method !== "GET") {
      sent.push({ method, body: route.request().postDataJSON() });
      return json(route, method === "POST" ? 201 : 200, {
        id: "s9",
        version: 2,
      });
    }
    return json(route, 200, {
      speakers: [
        entry("s1", {
          role: "parent",
          name: "Mother",
          paper: "original",
          seen_by: "Nurse B",
          views: [{ about: "surgery", says: "agrees" }],
        }),
        entry("s2", {
          role: "parent",
          name: "Father",
          paper: "copy",
          seen_by: "Nurse B",
          views: [{ about: "surgery", says: "refuses" }],
        }),
        entry("s3", { role: "attorney", name: "Mr D", paper: "not-seen" }),
        entry("s4", { role: "relative", name: "Aunt E" }),
      ],
      summary: {
        powers_seen: ["s1", "s2"],
        claimed_not_seen: ["s3"],
        without_power: ["s4"],
        nobody_recorded: false,
        contradicts: false,
        powers_disagree: ["surgery"],
      },
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Who speaks for them" });
  await expect(section).toContainText(
    "Powers that were seen disagree about: surgery",
  );
  const item = (who: string) =>
    section.getByRole("listitem").filter({ hasText: who }).first();
  await expect(item("Mother")).toContainText(
    "power seen (the original) by Nurse B",
  );
  await expect(item("Father")).toContainText("surgery: refuses");
  await expect(item("Mr D")).toContainText(
    "power claimed, not seen: not a power",
  );
  await expect(item("Aunt E")).toContainText(
    "no power: their word is a source",
  );
  await axe(page);

  await section.getByLabel("Who they are").selectOption("parent");
  await section.getByLabel("Their name").fill("Stepfather");
  await section
    .getByRole("button", { name: "Add their view on a decision" })
    .click();
  await section.getByRole("button", { name: "Record who speaks" }).click();
  // A role that can hold a power needs its paper, not-seen being an answer; each view needs both halves.
  await expect(section.getByRole("status")).toContainText(
    "The paper that gives the power",
  );
  await expect(section.getByRole("status")).toContainText("The decision");
  expect(sent).toHaveLength(0);
  await section
    .getByLabel("The paper that gives the power")
    .selectOption("not-seen");
  await section.getByLabel("The decision").fill("surgery");
  await section.getByLabel("What they say").selectOption("undecided");
  await section.getByRole("button", { name: "Record who speaks" }).click();
  await expect(section.getByRole("status")).toHaveText("Recorded.");
  await expect.poll(() => sent.length).toBeGreaterThan(0);
  expect(sent[0]).toEqual({
    method: "POST",
    body: {
      speaker: {
        role: "parent",
        name: "Stepfather",
        paper: "not-seen",
        views: [{ about: "surgery", says: "undecided" }],
      },
    },
  });
  await item("Aunt E")
    .getByRole("button", { name: "Entered in error" })
    .click();
  await section
    .getByLabel(/^Why it was entered in error/)
    .fill("not a relative");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBeGreaterThan(1);
  expect(sent[1]).toEqual({
    method: "PUT",
    body: {
      speaker: { role: "relative", name: "Aunt E", views: [] },
      expected_version: 1,
      state: "entered-in-error",
      reason: "not a relative",
    },
  });
});

test("who speaks, written down after a downtime, carries when it was said and why it is late", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let sent: unknown = undefined;
  const stored = {
    id: "s1",
    version: 1,
    state: "stands",
    from_merged_record: false,
    speaker: {
      role: "relative",
      name: "Aunt E",
      views: [],
      late_entry: {
        occurred_at: "2026-12-13T22:15:00.000000Z",
        source: "downtime",
      },
    },
  };
  let marked: unknown = undefined;
  await page.route("**/api/proxy/api/patients/*/speakers**", (route) => {
    const method = route.request().method();
    if (method === "POST") {
      sent = route.request().postDataJSON();
      return json(route, 201, stored);
    }
    if (method === "PUT") {
      marked = route.request().postDataJSON();
      return json(route, 200, { ...stored, version: 2 });
    }
    return json(route, 200, {
      speakers: sent ? [stored] : [],
      summary: {
        powers_seen: [],
        claimed_not_seen: [],
        without_power: sent ? ["s1"] : [],
        nobody_recorded: false,
        contradicts: false,
        powers_disagree: [],
      },
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Who speaks for them" });
  await section.getByLabel("Who they are").selectOption("relative");
  await section.getByLabel("Their name").fill("Aunt E");
  await section
    .getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    )
    .check();
  // Ticked with no time: nothing is sent.
  await section.getByRole("button", { name: "Record who speaks" }).click();
  await expect(section.getByRole("status")).toContainText("When it happened");
  expect(sent).toBeUndefined();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await section.getByRole("button", { name: "Record who speaks" }).click();
  await expect(section.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  expect(sent).toEqual({
    speaker: {
      role: "relative",
      name: "Aunt E",
      views: [],
      late_entry: { occurred_at: "2026-12-13T22:15:00Z", source: "downtime" },
    },
  });
  // The next entry is not late unless someone says so.
  await expect(
    section.getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    ),
  ).not.toBeChecked();
  // Marking it entered in error keeps when it was said.
  await section.getByRole("button", { name: "Entered in error" }).click();
  await section.getByLabel(/^Why it was entered in error/).fill("wrong person");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect
    .poll(
      () =>
        (marked as { speaker: { late_entry?: unknown } } | undefined)?.speaker
          .late_entry,
    )
    .toEqual(stored.speaker.late_entry);
});

// XP-18: a device in another zone than the site.
test.describe("typed time of a decision-ability judgement", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  test("judgements of whether they can decide show their age, gaps and a dispute, and a new one names what is missing", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
    );
    const posts: Json[] = [];
    const judgement = (by: string, decides: string) => ({
      about: "whether to accept blood",
      at: "2026-11-27T09:00:00Z",
      conscious: "not-known",
      communicates: "other-means",
      decides,
      help_given: [],
      because: "could not retain the information",
      by,
    });
    await page.route(
      "**/api/proxy/api/patients/*/decision-ability**",
      (route) => {
        if (route.request().method() === "POST") {
          posts.push(route.request().postDataJSON());
          return json(route, 201, { id: "j3", version: 1 });
        }
        return json(route, 200, {
          judgements: [
            {
              id: "j1",
              version: 1,
              state: "recorded",
              judgement: judgement("Dr A, registrar", "cannot"),
              age_minutes: 150,
              gaps: [
                "no help is recorded before a judgement that they cannot decide",
                "whether they were conscious is not known",
              ],
              from_merged_record: false,
            },
            {
              id: "j2",
              version: 1,
              state: "recorded",
              judgement: judgement("Nurse B", "can"),
              age_minutes: 20,
              gaps: [],
              from_merged_record: false,
            },
          ],
          disputed: ["whether to accept blood"],
        });
      },
    );
    await page.goto(`/en-001/patients/${ANN.id}`);
    const section = page.getByRole("region", {
      name: "Whether they can make this decision, now",
    });
    await expect(section).toContainText(
      "The latest views of two people differ about: whether to accept blood",
    );
    const first = section
      .getByRole("listitem")
      .filter({ hasText: "Dr A" })
      .first();
    await expect(first).toContainText("2 h old");
    await expect(first).toContainText(
      "No help is recorded before a judgement that they cannot decide.",
    );
    await expect(
      section.getByRole("listitem").filter({ hasText: "Nurse B" }).first(),
    ).toContainText("20 min old");
    await axe(page);

    await section
      .getByLabel("The decision it is about")
      .fill("whether to accept blood");
    await section
      .getByLabel("When it was made (site time, America/New_York)")
      .fill("2026-11-27T11:00");
    await section.getByLabel("Conscious").selectOption("yes");
    await section
      .getByLabel("How they communicated")
      .selectOption("other-means");
    await section
      .getByRole("checkbox", { name: "A communication aid" })
      .check();
    await section.getByRole("checkbox", { name: "Something else" }).check();
    await section.getByLabel("What the judge concluded").selectOption("can");
    await section
      .getByLabel("Why", { exact: true })
      .fill("used a letter board to weigh it");
    await section.getByLabel(/^Who judged/).fill("Dr C, consultant");
    await section.getByRole("button", { name: "Record the judgement" }).click();
    // "Something else" needs the help in words.
    await expect(section.getByRole("status")).toContainText(
      "The help, in words",
    );
    expect(posts).toHaveLength(0);
    await section
      .getByLabel(/^The help, in words/)
      .fill("asked again after a rest");
    await section.getByRole("button", { name: "Record the judgement" }).click();
    await expect(section.getByRole("status")).toHaveText("Recorded.");
    expect(posts[0]).toEqual({
      judgement: {
        about: "whether to accept blood",
        at: "2026-11-27T16:00:00Z",
        conscious: "yes",
        communicates: "other-means",
        decides: "can",
        help_given: ["communication-aid", "other"],
        help_words: "asked again after a rest",
        because: "used a letter board to weigh it",
        by: "Dr C, consultant",
      },
    });
  });
});

// XP-18: a device in another zone than the site.
test.describe("typed time of asking now", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  test("asking now is recorded with every question answered or not known, listed, and marked entered in error with why", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
    );
    const posts: { url: string; body: Json }[] = [];
    let records: Record<string, unknown>[] = [];
    await page.route("**/api/proxy/api/patients/*/asking-now**", (route) => {
      const req = route.request();
      if (req.method() === "POST") {
        posts.push({ url: req.url(), body: req.postDataJSON() });
        if (req.url().endsWith("/entered-in-error")) {
          records = [{ ...records[0], version: 2, state: "entered-in-error" }];
          return json(route, 200, records[0]);
        }
        records = [
          {
            id: "a1",
            version: 1,
            state: "recorded",
            asked: req.postDataJSON().asked,
            from_merged_record: false,
          },
        ];
        return json(route, 201, records[0]);
      }
      return json(route, 200, {
        records: records.map((r) => ({
          ...r,
          pack_gaps: r.state === "recorded" ? ["signed", "in-private"] : null,
        })),
        left_against_advice: records.filter((r) => r.state === "recorded")
          .length,
        pack: {
          id: "england-wales",
          place: "England and Wales",
          law_as_of: "2026-11-25",
          review: "unreviewed",
        },
      });
    });
    await page.goto(`/en-001/patients/${ANN.id}`);
    const section = page.getByRole("region", {
      name: "Asked now, or leaving against advice",
    });
    await expect(section).toContainText("None recorded here.");
    await section
      .getByLabel("What was offered")
      .fill("admission for IV antibiotics");
    await section.getByLabel("Refused", { exact: true }).fill("admission");
    await section.getByLabel("Left, or leaving, against advice").check();
    const when = section.getByLabel("When (site time, America/New_York)");
    const which = section.getByLabel("Which of the two times");
    // The clock went back at 02:00 on 1 November 2026: 01:30 happened twice, and nothing is chosen for the reader.
    await when.fill("2026-11-01T01:30");
    await expect(which).toBeVisible();
    await which.selectOption({ label: "01:30 (UTC-05:00)" });
    await when.fill("2026-11-27T10:30");
    await expect(which).toHaveCount(0);
    await section.getByLabel(/^Who asked/).fill("Dr A, registrar");
    await section.getByRole("button", { name: "Record it" }).click();
    // Nothing is sent with a question unanswered, and the unanswered are named.
    await expect(section.getByRole("status")).toContainText("Risks explained");
    expect(posts).toHaveLength(0);
    await section.getByLabel("Risks explained").selectOption("yes");
    await section.getByRole("button", { name: /^Mark every question/ }).click();
    await section.getByRole("button", { name: "Record it" }).click();
    await expect(section.getByRole("status")).toHaveText("Recorded.");
    expect(posts[0].body).toEqual({
      asked: {
        offered: "admission for IV antibiotics",
        explained: {
          risks: "yes",
          benefits: "not-known",
          alternatives: "not-known",
        },
        refused: "admission",
        told_may_change_mind: "not-known",
        in_private: "not-known",
        leaving_against_advice: true,
        written: "not-known",
        signed: "not-known",
        witnessed: "not-known",
        at: "2026-11-27T15:30:00Z",
        by: "Dr A, registrar",
      },
    });
    await expect(section).toContainText("1 record(s) say the person left");
    await expect(section).toContainText(
      "The place's rules in force: England and Wales, the law as read on 2026-11-25. Nobody has reviewed them.",
    );
    await expect(section.getByRole("listitem")).toContainText(
      "The place's rules ask for, and this record does not show as done: signed, in private",
    );
    await axe(page);
    await section.getByRole("button", { name: "Entered in error" }).click();
    await section
      .getByLabel(/^Why it was entered in error/)
      .fill("wrong patient");
    await section.getByRole("button", { name: "Save the change" }).click();
    await expect(section.getByRole("listitem")).toContainText(
      "entered in error",
    );
    expect(posts[1]).toEqual({
      url: expect.stringContaining("/asking-now/a1/entered-in-error"),
      body: { expected_version: 1, reason: "wrong patient" },
    });
  });
});

// CQ-51: A into B into this record. "Undo A into this record" is not a link and the API refuses it.
test("undo is offered for each merge that exists, naming both records, and sent to the record merged into", async ({
  page,
}) => {
  const B = "22222222-2222-4222-8222-222222222222";
  const A = "33333333-3333-4333-8333-333333333333";
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      replaced_by: null,
      replaces: [B, A],
      merges: [
        { source: B, target: ANN.id },
        { source: A, target: B },
      ],
    }),
  );
  const sent: { url: string; body: unknown }[] = [];
  await page.route("**/api/proxy/api/patients/*/unmerge", (route) => {
    sent.push({
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    return json(route, 200, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Merge records" });
  await expect(section.getByRole("listitem")).toHaveText([
    new RegExp(`${B} merged into ${ANN.id}`),
    new RegExp(`${A} merged into ${B}`),
  ]);
  await axe(page);
  await section.getByRole("textbox", { name: /why/i }).fill("two people");
  await section
    .getByRole("listitem")
    .nth(1)
    .getByRole("button", { name: "Undo this merge" })
    .click();
  await expect.poll(() => sent.length).toBe(1);
  expect(sent[0]!.url).toContain(`/api/patients/${B}/unmerge`);
  expect(sent[0]!.body).toEqual({ source: A, reason: "two people" });
});

test("a merge confirmation cannot survive edits, another action or a removed link", async ({
  page,
}) => {
  const old = "44444444-4444-4444-8444-444444444444";
  let replaces = [old];
  const sent: Json[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces }),
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/{merge,unmerge}`,
    (route) => {
      sent.push(route.request().postDataJSON());
      return json(route, 422, {
        refusal: "refusals_not_seen",
        refusals_unseen: ["private-id"],
      });
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Merge records" });
  const source = section.getByLabel(/^Id of the record/);
  const reason = section.getByLabel(/^Why are these/);
  const merge = section
    .getByRole("button", { name: "Merge into this record" })
    .first();
  const alert = section.getByRole("alert");
  const tick = alert.getByRole("checkbox");
  await source.fill("first");
  await reason.fill("duplicate");
  await merge.click();
  await tick.check();
  await source.fill("second");
  await expect(alert).toHaveCount(0);
  await merge.click();
  await tick.check();
  await reason.fill("new reason");
  await expect(alert).toHaveCount(0);
  await merge.click();
  await tick.check();
  await section.getByRole("button", { name: "Undo this merge" }).click();
  await expect(alert).toContainText(`${old} merged into ${ANN.id}`);
  await expect(tick).not.toBeChecked();
  await expect(alert).not.toContainText("private-id");
  await tick.check();
  replaces = [];
  await lookAgain(page);
  await expect(section.getByRole("listitem")).toHaveCount(0);
  await expect(alert).toHaveCount(0);
  expect(sent).toEqual([
    { source: "first", reason: "duplicate" },
    { source: "second", reason: "duplicate" },
    { source: "second", reason: "new reason" },
    { source: old, reason: "new reason" },
  ]);
});

test("a merge stopped for refusals of treatment says how many, and goes on only once a clinician has looked at each", async ({
  page,
}) => {
  const OLD = "44444444-4444-4444-8444-444444444444";
  const sent: Json[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/merge`, (route) => {
    const body = route.request().postDataJSON();
    sent.push(body);
    if (!body.refusals_seen) {
      return json(route, 422, {
        errors: ["a refusal of treatment has not been looked at"],
        refusal: "refusals_not_seen",
        refusals_unseen: ["r-1", "r-2"],
      });
    }
    // A third refusal arrives during review. The API returns only what was not named.
    if (!body.refusals_seen.includes("r-3")) {
      return json(route, 422, {
        refusal: "refusals_not_seen",
        refusals_unseen: ["r-3"],
      });
    }
    return json(route, 201, { id: "l1", version: 1, status: "active" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/^Id of the record/).fill(OLD);
  await page
    .getByLabel(/^Why are these the same person/)
    .fill("duplicate registration");
  await page
    .getByRole("button", { name: "Merge into this record" })
    .first()
    .click();
  const stop = page
    .getByRole("alert")
    .filter({ hasText: "refusal(s) of treatment" });
  await expect(stop).toContainText("holds 2 refusal(s) of treatment");
  await expect(stop).toContainText("ask a clinician");
  const again = stop.getByRole("button", { name: "Merge into this record" });
  await expect(again).toBeDisabled();
  await axe(page);
  await stop.getByLabel("A clinician has looked at each of them").check();
  await again.click();
  await expect(stop).toContainText("holds 3 refusal(s) of treatment");
  await expect(again).toBeDisabled();
  await stop.getByRole("checkbox").check();
  await again.click();
  await expect(
    page.getByRole("region", { name: "Merge records" }).getByRole("status"),
  ).toHaveText("Merged.");
  expect(sent[1]).toEqual({
    source: OLD,
    reason: "duplicate registration",
    refusals_seen: ["r-1", "r-2"],
  });
  expect(sent[2]).toEqual({
    source: OLD,
    reason: "duplicate registration",
    refusals_seen: ["r-1", "r-2", "r-3"],
  });
});

test("an unmerge stopped for refusals of treatment recorded since says so, and goes on once a clinician has looked", async ({
  page,
}) => {
  const OLD = "44444444-4444-4444-8444-444444444444";
  const sent: Json[] = [];
  let replaces = [OLD];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/unmerge`, (route) => {
    const body = route.request().postDataJSON();
    sent.push(body);
    if (!body.refusals_seen) {
      return json(route, 422, {
        errors: ["a refusal of treatment has not been looked at"],
        refusal: "refusals_not_seen",
        refusals_unseen: ["r-9"],
      });
    }
    replaces = [];
    return json(route, 200, { id: "l1", version: 2, status: "reversed" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page
    .getByLabel(/^Why are these the same person/)
    .fill("two people, registered as one");
  await page.getByRole("button", { name: "Undo this merge" }).click();
  const stop = page
    .getByRole("alert")
    .filter({ hasText: "refusal(s) of treatment" });
  await expect(stop).toContainText(
    "1 refusal(s) of treatment were recorded on this record since the merge",
  );
  const again = stop.getByRole("button", { name: "Undo this merge" });
  await expect(again).toBeDisabled();
  await stop.getByLabel("A clinician has looked at each of them").check();
  await again.click();
  await expect(stop).toHaveCount(0);
  expect(sent).toEqual([
    { source: OLD, reason: "two people, registered as one" },
    {
      source: OLD,
      reason: "two people, registered as one",
      refusals_seen: ["r-9"],
    },
  ]);
});

test("merging and unmerging send the reason, show the server's refusal, and reload", async ({
  page,
}) => {
  const OLD = "44444444-4444-4444-8444-444444444444";
  const sent: { path: string; body: Json }[] = [];
  let replaces: string[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/merge`, (route) => {
    const body = route.request().postDataJSON();
    sent.push({ path: "merge", body });
    if (body.source === "refuse-me") {
      return json(route, 422, {
        errors: ["these do not look like the same person (match score 0.10)"],
      });
    }
    replaces = [OLD];
    return json(route, 201, { id: "l1", version: 1, status: "active" });
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}/unmerge`, (route) => {
    sent.push({ path: "unmerge", body: route.request().postDataJSON() });
    replaces = [];
    return json(route, 200, { id: "l1", version: 2, status: "reversed" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const mergeBtn = page.getByRole("button", { name: "Merge into this record" });
  await expect(mergeBtn).toBeDisabled();
  await page.getByLabel(/^Id of the record/).fill("refuse-me");
  await mergeBtn.click();
  await expect(
    page.getByText(/Why are these the same person/).last(),
  ).toBeVisible();
  expect(sent).toHaveLength(0); // no reason, nothing sent
  await page
    .getByLabel(/^Why are these the same person/)
    .fill("same national health number, duplicate registration");
  await mergeBtn.click();
  await expect(
    page.getByText(/do not look like the same person/),
  ).toBeVisible();
  expect(sent[0].body).toEqual({
    source: "refuse-me",
    reason: "same national health number, duplicate registration",
  });

  await page.getByLabel(/^Id of the record/).fill(OLD);
  await mergeBtn.click();
  await expect(page.getByText("Records merged into this one")).toBeVisible();
  await expect(page.getByText(OLD)).toBeVisible();
  await axe(page);

  await page
    .getByLabel(/^Why are these the same person/)
    .fill("they are two people");
  await page.getByRole("button", { name: "Undo this merge" }).click();
  await expect(page.getByText("Records merged into this one")).toHaveCount(0);
  expect(sent[2]).toEqual({
    path: "unmerge",
    body: { source: OLD, reason: "they are two people" },
  });
});

const REFUSAL = (over: Record<string, unknown> = {}) => ({
  id: "44444444-4444-4444-8444-444444444444",
  received_at: "2026-10-21T09:00:12.000000Z",
  agent: "mllp:adt-feed",
  peer: "10.0.0.5",
  event: "A08",
  control_id: "M-1",
  kind: "conflict",
  reasons: ["the birth date differs from the record"],
  resolution: null,
  ...over,
});

test("an administrator sees the refused messages, reads one, and closes it with a reason", async ({
  page,
}) => {
  let open = [REFUSAL()];
  const sent: { url: string; body: Json }[] = [];
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: open, limit: 50 }),
  );
  await page.route("**/api/proxy/api/feed/refusals/*", (route) =>
    json(route, 200, {
      ...REFUSAL(),
      message: "MSH|^~\\&|REG\rPID|1||M-1^^^LOCAL||Smith^Ann||19800314|F\r",
    }),
  );
  await page.route("**/api/proxy/api/feed/refusals/*/resolve", (route) => {
    sent.push({
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    open = [];
    return json(route, 200, REFUSAL({ resolution: {} }));
  });
  await page.goto("/en-001/admin/feed");
  await expect(page.getByText("1 waiting")).toBeVisible();
  await expect(
    page.getByText("the birth date differs from the record"),
  ).toBeVisible();
  await axe(page);

  await page.getByRole("button", { name: "Show the message" }).click();
  await expect(page.locator("pre")).toContainText("PID|1||M-1^^^LOCAL");
  // The segments are on separate lines.
  expect(await page.locator("pre").innerText()).toContain("\nPID|1");
  await axe(page);

  // No reason, no request.
  await page.getByRole("button", { name: "Close this entry" }).click();
  await expect(
    page.getByText("Give a reason to close an entry."),
  ).toBeVisible();
  expect(sent).toHaveLength(0);

  await page.getByLabel("Outcome").selectOption("dismissed");
  await page.getByLabel("Reason (required)").fill("duplicate of M-0");
  await page.getByRole("button", { name: "Close this entry" }).click();
  await expect(page.getByText("Closed.")).toBeVisible();
  await expect(
    page.getByText("No refused messages are waiting."),
  ).toBeVisible();
  expect(sent[0].url).toContain(
    "/44444444-4444-4444-8444-444444444444/resolve",
  );
  expect(sent[0].body).toEqual({
    outcome: "dismissed",
    reason: "duplicate of M-0",
  });
});

test("a role that may not read the queue is told so, and an entry closed by someone else reloads", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.goto("/en-001/admin/feed");
  await expect(page.getByText("Your role does not allow this.")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Show the message" }),
  ).toHaveCount(0);
  await axe(page);

  await page.unroute("**/api/proxy/api/feed/refusals");
  let open = [REFUSAL()];
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: open, limit: 50 }),
  );
  await page.route("**/api/proxy/api/feed/refusals/*", (route) =>
    json(route, 200, { ...REFUSAL(), message: "MSH|^~\\&|REG\r" }),
  );
  await page.route("**/api/proxy/api/feed/refusals/*/resolve", (route) => {
    open = [];
    return json(route, 409, { detail: "already resolved" });
  });
  await page.reload();
  await page.getByRole("button", { name: "Show the message" }).click();
  await page.getByLabel("Reason (required)").fill("x");
  await page.getByRole("button", { name: "Close this entry" }).click();
  await expect(
    page.getByText("Someone else closed it. The list was reloaded."),
  ).toBeVisible();
  await expect(
    page.getByText("No refused messages are waiting."),
  ).toBeVisible();
});

test("the count of refused messages shows on the admin pages only, and not for a role that may not see it", async ({
  page,
}) => {
  let asked = 0;
  let status = 200;
  await page.route("**/api/proxy/api/feed/refusals/count", (route) => {
    asked += 1;
    return status === 200
      ? json(route, 200, { open: 3 })
      : json(route, 403, { detail: "forbidden" });
  });
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: [REFUSAL()], limit: 50 }),
  );
  // Not asked for on the patient pages.
  await page.goto("/en-001/patients");
  await expect(
    page.getByRole("link", { name: "Refused messages" }),
  ).toBeVisible();
  expect(asked).toBe(0);
  await expect(page.getByText("(3 waiting)")).toHaveCount(0);

  // Asked for, and shown in the navigation, on the admin pages.
  await page.goto("/en-001/admin/feed");
  await expect(
    page.getByRole("navigation", { name: "Main" }).getByText("(3 waiting)"),
  ).toBeVisible();
  await axe(page);

  // A role refused the count sees no number and no error from it.
  status = 403;
  await page.reload();
  await expect(
    page.getByRole("link", { name: /Refused messages/ }).first(),
  ).toBeVisible();
  await expect(
    page.getByRole("navigation", { name: "Main" }).getByText("(3 waiting)"),
  ).toHaveCount(0);
});

test("emergency access is offered only when the API offers it, needs a reason and a tick, and then shows the allergies", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  // Before the end of the access that is opened below, which the page watches (AD-21).
  await page.clock.setFixedTime(new Date("2026-10-21T09:00:00Z"));
  let granted = false;
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    granted
      ? json(route, 200, {
          allergies: [],
          statement: null,
          summary: {
            state: "active",
            items: [{ substance: "Penicillin", criticality: "high" }],
          },
        })
      : json(route, 403, { detail: "forbidden", break_glass_offer: true }),
  );
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/patients/*/break-glass", (route) => {
    sent.push(route.request().postDataJSON());
    granted = true;
    return json(route, 201, {
      id: "g1",
      patient_id: ANN.id,
      expires_at: "2026-10-21T13:00:00.000000Z",
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("heading", { name: "Emergency access" }),
  ).toBeVisible();
  await axe(page);

  // Neither a reason alone nor a tick alone sends anything.
  await page.getByLabel(/^Reason for emergency access/).fill("collapsed");
  await page.getByRole("button", { name: /Open emergency access/ }).click();
  await expect(
    page.getByText(/Give a reason, answer each question/),
  ).toBeVisible();
  expect(sent).toHaveLength(0);

  await page.getByLabel("I understand this is recorded and reviewed").check();
  // A reason and a tick with no answers about the emergency still send nothing (RF-6, PI-10).
  await page.getByRole("button", { name: /Open emergency access/ }).click();
  await expect(page.getByText(/answer each question/)).toBeVisible();
  expect(sent).toHaveLength(0);
  const asked = (legend: RegExp) => page.getByRole("group", { name: legend });
  await asked(/What is at risk/)
    .getByLabel("A life")
    .check();
  await asked(/How soon/)
    .getByLabel("Within minutes")
    .check();
  // "Yes" asks what the patient said, and the form waits for it.
  await asked(/Can the patient be asked/)
    .getByLabel("Yes, and I asked them")
    .check();
  await page.getByRole("button", { name: /Open emergency access/ }).click();
  expect(sent).toHaveLength(0);
  await page.getByLabel(/^What the patient said/).fill("go ahead");
  await axe(page);
  await page.getByRole("button", { name: /Open emergency access/ }).click();
  await expect(
    page.getByText("Emergency access is open until 2026-10-21 13:00 UTC."),
  ).toBeVisible();
  expect(sent).toEqual([
    {
      reason: "collapsed",
      emergency: {
        threat: "life",
        time_to_harm: "minutes",
        can_be_asked: "yes",
        asked_and_said: "go ahead",
      },
    },
  ]);
  // The page read again under the grant, and the banner now shows the allergy.
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toContainText("Penicillin");
});

test("when emergency access ends, the open chart stops showing what it opened and says so no longer (AD-21)", async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-10-21T09:00:00Z") });
  let open = false;
  const refused = (route: Route) =>
    json(route, 403, { detail: "forbidden", break_glass_offer: true });
  // The identity is not clinical content: it stays readable, so no look clears the chart by itself.
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    open
      ? json(route, 200, {
          allergies: [],
          statement: null,
          summary: {
            state: "active",
            items: [{ substance: "Penicillin", criticality: "high" }],
          },
        })
      : refused(route),
  );
  await page.route("**/api/proxy/api/patients/*/problems", (route) =>
    open
      ? json(route, 200, {
          entries: [
            {
              id: "p1",
              patient_id: ANN.id,
              version: 1,
              record: {
                title: "asthma",
                certainty: "confirmed",
                status: "active",
              },
            },
          ],
          completeness: "whole",
          summary: { state: "active" },
        })
      : refused(route),
  );
  await page.route("**/api/proxy/api/patients/*/break-glass", (route) => {
    open = true;
    return json(route, 201, {
      id: "g1",
      patient_id: ANN.id,
      expires_at: "2026-10-21T13:00:00.000000Z",
    });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/^Reason for emergency access/).fill("collapsed");
  await page.getByLabel("I understand this is recorded and reviewed").check();
  const asked = (legend: RegExp) => page.getByRole("group", { name: legend });
  await asked(/What is at risk/)
    .getByLabel("A life")
    .check();
  await asked(/How soon/)
    .getByLabel("Within minutes")
    .check();
  await asked(/Can the patient be asked/)
    .getByLabel("No", { exact: true })
    .check();
  await page.getByRole("button", { name: /Open emergency access/ }).click();
  const notice = page.getByText(/^Emergency access is open until/);
  const banner = page.getByRole("region", { name: "Patient banner" });
  const problems = page.getByRole("region", { name: "Problems and diagnoses" });
  await expect(notice).toBeVisible();
  await expect(banner).toContainText("Penicillin");
  await expect(problems).toContainText("asthma");

  // The access ends; nobody touches the page.
  open = false;
  await page.clock.fastForward("04:00:01");
  await expect(notice).toHaveCount(0);
  await expect(banner).not.toContainText("Penicillin");
  await expect(problems).not.toContainText("asthma");
  // And it can be asked for again.
  await expect(
    page.getByRole("heading", { name: "Emergency access" }),
  ).toBeVisible();
});

test("a refusal that break-the-glass cannot lift shows no emergency form", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await stubAllergies(page, { detail: "forbidden" }, 403);
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByText(/Not shown to you for this patient/).first(),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Emergency access" }),
  ).toHaveCount(0);
});

test("the auditor sees the emergency access nobody has reviewed and records a verdict with a note", async ({
  page,
}) => {
  let grants = [
    {
      id: "g1",
      patient_id: ANN.id,
      subject: "sub-dr",
      reason: "collapsed in corridor",
      granted_at: "2026-10-21T09:00:12.000000Z",
      expires_at: "2026-10-21T13:00:12.000000Z",
    },
  ];
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, { grants, limit: 50 }),
  );
  await page.route("**/api/proxy/api/break-glass/reviews/g1", (route) => {
    sent.push(route.request().postDataJSON());
    grants = [];
    return json(route, 200, { id: "g1" });
  });
  await page.goto("/en-001/admin/break-glass");
  await expect(page.getByText("collapsed in corridor")).toBeVisible();
  await axe(page);
  await page.getByRole("button", { name: "Review", exact: true }).click();
  // Nothing is chosen for the reviewer, and a review with a question left out is not sent (EC-11).
  await expect(page.getByLabel("Verdict")).toHaveValue("");
  await expect(page.getByRole("radio", { checked: true })).toHaveCount(0);
  // The reviewer is told what the verdict does before choosing it: one of the two ends the access.
  await expect(page.getByLabel("Verdict")).toHaveAccessibleDescription(
    /“Not appropriate” ends this emergency access at once/,
  );
  // It is said in the form, beside the button: at the top of a long list nobody would see it.
  const needed = page
    .locator("form")
    .getByText("Choose a verdict and answer each question");
  await page.getByRole("button", { name: "Record the review" }).click();
  await expect(needed).toBeInViewport();
  await page.getByLabel("Verdict").selectOption("inappropriate");
  await page
    .getByRole("group", { name: "Was the access necessary?" })
    .getByLabel("No", { exact: true })
    .check();
  await page.getByRole("button", { name: "Record the review" }).click();
  await expect(needed).toBeVisible();
  for (const [question, answer] of [
    ["Was the access necessary?", "No"],
    ["Was only what was needed read?", "Not known"],
    ["Has the patient been told?", "Yes"],
  ])
    await page
      .getByRole("group", { name: question })
      .getByLabel(answer, { exact: true })
      .check();
  await axe(page);
  await page.getByRole("button", { name: "Record the review" }).click();
  await expect(
    page.locator("form").getByText("Write a note to record the review."),
  ).toBeInViewport();
  expect(sent).toHaveLength(0);
  await page.getByLabel("Note (required)").fill("no emergency found");
  await page.getByRole("button", { name: "Record the review" }).click();
  await expect(page.getByText("Review recorded.")).toBeVisible();
  await expect(
    page.getByText("No emergency access is waiting for review."),
  ).toBeVisible();
  expect(sent).toEqual([
    {
      outcome: "inappropriate",
      note: "no emergency found",
      answers: {
        necessary: "no",
        minimum_data: "not-known",
        patient_told: "yes",
      },
    },
  ]);
});

test("what was entered for one emergency access is not left in the form for the next (EC-11)", async ({
  page,
}) => {
  const grant = (id: string, reason: string) => ({
    id,
    patient_id: ANN.id,
    subject: "sub-dr",
    reason,
    granted_at: "2026-10-21T09:00:12.000000Z",
    expires_at: "2026-10-21T13:00:12.000000Z",
  });
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, {
      grants: [grant("g1", "collapsed"), grant("g2", "a fall")],
      limit: 50,
    }),
  );
  await page.goto("/en-001/admin/break-glass");
  const review = page.getByRole("button", { name: "Review", exact: true });
  await review.first().click();
  await page.getByLabel("Verdict").selectOption("appropriate");
  await page
    .getByRole("group", { name: "Has the patient been told?" })
    .getByLabel("Yes", { exact: true })
    .check();
  await page.getByLabel("Note (required)").fill("about the first");
  await review.nth(1).click();
  await expect(page.getByLabel("Verdict")).toHaveCount(1);
  await expect(page.getByLabel("Verdict")).toHaveValue("");
  await expect(page.getByLabel("Note (required)")).toHaveValue("");
  await expect(page.getByRole("radio", { checked: true })).toHaveCount(0);
});

// CQ-6: moving from one patient to another must never show the first under the second's address.
const BOB = {
  ...ANN,
  id: "22222222-2222-4222-8222-222222222222",
  version: 1,
  replaced_by: null,
  replaces: [],
  patient: {
    ...ANN.patient,
    id: "22222222-2222-4222-8222-222222222222",
    names: [{ family: "Okafor", given: ["Bob"] }],
    identifiers: [],
  },
};
const allergyOf = (substance: string) => ({
  allergies: [],
  statement: null,
  summary: { state: "active", items: [{ substance, criticality: "high" }] },
});
const gate = () => {
  let open!: () => void;
  const opened = new Promise<void>((r) => (open = r));
  return { open, opened };
};

test("moving to another patient clears the first while the second loads", async ({
  page,
}) => {
  const bobArrives = gate();
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    json(
      route,
      200,
      allergyOf(
        route.request().url().includes(ANN.id) ? "Penicillin" : "Latex",
      ),
    ),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: BOB.id, replaces: [] }),
  );
  await page.route(`**/api/proxy/api/patients/${BOB.id}`, async (route) => {
    await bobArrives.opened;
    await json(route, 200, BOB);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(
    banner.getByRole("heading", { name: "SMITH, Ann" }),
  ).toBeVisible();
  await expect(banner).toContainText("Penicillin");

  await page.getByRole("link", { name: "Open the surviving record" }).click();
  await expect(page).toHaveURL(new RegExp(`/patients/${BOB.id}$`));
  // Bob has not arrived: nothing of Ann's may be on screen under Bob's address.
  await expect(page.getByText("Loading…")).toBeVisible();
  await expect(page.getByText("SMITH, Ann")).toHaveCount(0);
  await expect(page.getByText("Penicillin")).toHaveCount(0);

  bobArrives.open();
  await expect(
    banner.getByRole("heading", { name: "OKAFOR, Bob" }),
  ).toBeVisible();
  await expect(banner).toContainText("Latex");
  await expect(page.getByText("Penicillin")).toHaveCount(0);
});

test("a late answer for the previous patient never lands on the current one", async ({
  page,
}) => {
  const annAllergiesArrive = gate();
  await page.route("**/api/proxy/api/patients/*/allergies", async (route) => {
    if (route.request().url().includes(ANN.id)) {
      await annAllergiesArrive.opened;
      await json(route, 200, allergyOf("Penicillin"));
    } else {
      await json(route, 200, allergyOf("Latex"));
    }
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: BOB.id, replaces: [] }),
  );
  await page.route(`**/api/proxy/api/patients/${BOB.id}`, (route) =>
    json(route, 200, BOB),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(
    banner.getByRole("heading", { name: "SMITH, Ann" }),
  ).toBeVisible();

  await page.getByRole("link", { name: "Open the surviving record" }).click();
  await expect(
    banner.getByRole("heading", { name: "OKAFOR, Bob" }),
  ).toBeVisible();
  await expect(banner).toContainText("Latex");
  // Ann's allergy answer arrives after Bob is on screen; it must be dropped.
  annAllergiesArrive.open();
  await page.waitForTimeout(300);
  await expect(banner).toContainText("Latex");
  await expect(page.getByText("Penicillin")).toHaveCount(0);
});

// CQ-36: when more records matched than the server compares, the page says only the closest were.
test("a cut candidate list says that only the closest records were compared", async ({
  page,
}) => {
  let cut = true;
  await page.route("**/api/proxy/api/patients", (route) =>
    json(route, 409, {
      detail: "possible duplicate",
      candidates: [CANDIDATE],
      candidates_cut: cut,
    }),
  );
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByLabel("Birth date").fill("1980-03-14");
  await page.getByRole("button", { name: "Register", exact: true }).click();
  const note = page.getByText(
    "Many records matched; only the closest 200 were compared.",
    { exact: false },
  );
  await expect(note).toBeVisible();
  await axe(page);

  cut = false;
  await page.getByRole("button", { name: "Register", exact: true }).click();
  await expect(
    page.getByRole("heading", {
      name: "This patient may already be registered",
    }),
  ).toBeVisible();
  await expect(note).toHaveCount(0);
});

// CQ-54: access that ends while a page is open. The page clears, and an answer to a look sent earlier does not put
// the record back.
const lookAgain = (page: Page) =>
  page.evaluate(() => {
    Object.defineProperty(document, "hidden", {
      value: false,
      configurable: true,
    });
    document.dispatchEvent(new Event("visibilitychange"));
  });

for (const refusal of [401, 403]) {
  test(`my record is cleared by a look answered ${refusal}, and an older answer does not restore it`, async ({
    page,
  }) => {
    await stubAllergies(page);
    const mine = { records: [{ relationship: "self", patient: ANN }] };
    let held: (() => Promise<void>) | undefined;
    let asked = 0;
    await page.route("**/api/proxy/api/me/patients", (route) => {
      asked++;
      if (asked === 1) return json(route, 200, mine);
      if (asked === 2) {
        held = () => json(route, 200, mine);
        return;
      }
      return json(route, refusal, { detail: "no" });
    });
    await page.goto("/en-001/my-record");
    const name = page.getByRole("heading", { name: "Smith, Ann", exact: true });
    await expect(name).toBeVisible();
    await lookAgain(page);
    await expect.poll(() => asked).toBe(2);
    await lookAgain(page);
    await expect(name).toHaveCount(0);
    const gone = async () => {
      await expect(page.getByRole("alert")).toHaveText(
        refusal === 403 ? "Your role does not allow this." : /sign in/i,
      );
      await expect(name).toHaveCount(0);
      await expect(page.getByRole("main").getByRole("button")).toHaveCount(0);
      await expect(page.getByText(/Record read at/)).toHaveCount(0);
      // Access ending is not the same as there being no record.
      await expect(page.getByText("No record is linked")).toHaveCount(0);
    };
    await gone();
    const late = page.waitForResponse("**/api/proxy/api/me/patients");
    await held!();
    await (await late).finished();
    await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
    await gone();
    await axe(page);
  });
}

test("a patient page look answered 403 removes the record and every action, and an older answer does not restore it", async ({
  page,
}) => {
  await stubAllergies(page);
  let held: (() => Promise<void>) | undefined;
  let reads = 0;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
    if (route.request().method() === "PUT")
      return json(route, 409, { detail: "changed" });
    reads++;
    if (reads === 1) return json(route, 200, ANN);
    if (reads === 2) {
      held = () => json(route, 200, ANN);
      return;
    }
    return json(route, 403, { detail: "forbidden" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const name = page.getByRole("heading", { name: "SMITH, Ann" });
  await expect(name).toBeVisible();
  // A refused save leaves a notice with an action, which must go too.
  await page.getByLabel("Given name").fill("Annie");
  await page
    .getByLabel(/Reason/)
    .first()
    .fill("typo");
  await page.getByRole("button", { name: "Save" }).first().click();
  await expect(page.getByRole("alert").first()).toBeVisible();
  await lookAgain(page);
  await expect.poll(() => reads).toBe(2);
  await lookAgain(page);
  await expect(name).toHaveCount(0);
  const gone = async () => {
    await expect(page.getByRole("alert")).toHaveText(
      "Your role does not allow this.",
    );
    await expect(name).toHaveCount(0);
    await expect(page.getByRole("main").getByRole("button")).toHaveCount(0);
    await expect(page.getByRole("main").getByRole("textbox")).toHaveCount(0);
  };
  await gone();
  const late = page.waitForResponse(`**/api/proxy/api/patients/${ANN.id}`);
  await held!();
  await (await late).finished();
  await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  await gone();
  await axe(page);
});

// CQ-59: what a look may and may not change. `answer` is what the next read gets; `looked` waits for it to be applied.
async function looking(page: Page, first: Record<string, unknown>) {
  const state = { answer: first, reads: 0 };
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
    state.reads++;
    return json(route, 200, state.answer);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByRole("heading", { name: "SMITH, Ann" })).toBeVisible();
  const looked = async () => {
    const answered = page.waitForResponse(
      `**/api/proxy/api/patients/${ANN.id}`,
    );
    await lookAgain(page);
    await (await answered).finished();
    await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  };
  return { state, looked };
}

const smythe = {
  ...ANN.patient,
  names: [{ family: "Smythe", given: ["Ann"] }],
};

test("a look never replaces a newer version with an older one, and keeps what is being typed", async ({
  page,
}) => {
  const { state, looked } = await looking(page, { ...ANN, version: 5 });
  await page.getByLabel("Given name").fill("Annie");
  state.answer = { ...ANN, version: 4, patient: smythe };
  await looked();
  await expect(page.getByRole("heading", { name: "SMITH, Ann" })).toBeVisible();
  await expect(page.getByText("Version: 5")).toBeVisible();
  await expect(page.getByText(/Someone else changed this record/)).toHaveCount(
    0,
  );
  await expect(page.getByLabel("Given name")).toHaveValue("Annie");
});

test("a local merge keeps an identity edit and an earlier background read cannot remove the new link", async ({
  page,
}) => {
  const other = "22222222-2222-4222-8222-222222222222";
  const path = `**/api/proxy/api/patients/${ANN.id}`;
  const held: (() => Promise<void>)[] = [];
  let reads = 0;
  await stubAllergies(page);
  await page.route(path, (route) => {
    reads++;
    if (reads === 1) return json(route, 200, ANN);
    if (reads === 2) {
      held.push(() => json(route, 200, ANN));
      return;
    }
    return json(route, 200, {
      ...ANN,
      replaces: [other],
      merges: [{ source: other, target: ANN.id }],
    });
  });
  await page.route(`${path}/merge`, (route) =>
    json(route, 201, { id: "link" }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const name = page.getByLabel("Given name");
  const reason = page.getByLabel("Reason (kept in the version history)");
  await name.fill("Annie");
  await reason.fill("correct spelling");
  await lookAgain(page);
  await expect.poll(() => held.length).toBe(1);
  const section = page.getByRole("region", { name: "Merge records" });
  await section.getByLabel(/^Id of the record/).fill(other);
  await section.getByLabel(/^Why are these/).fill("duplicate");
  await section.getByRole("button", { name: "Merge into this record" }).click();
  const link = section.getByRole("listitem");
  await expect(link).toContainText(other);
  const late = page.waitForResponse(path);
  await held[0]!();
  await (await late).finished();
  await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  await expect.soft(link).toContainText(other);
  await expect.soft(name).toHaveValue("Annie");
  await expect(reason).toHaveValue("correct spelling");
});

test("a late merge reply cannot reopen a chart cleared by a refusal", async ({
  page,
}) => {
  const path = `**/api/proxy/api/patients/${ANN.id}`;
  let reads = 0;
  let held: (() => Promise<void>) | undefined;
  await stubAllergies(page);
  await page.route(path, (route) => {
    reads++;
    return reads === 2 ? json(route, 403, {}) : json(route, 200, ANN);
  });
  await page.route(`${path}/merge`, (route) => {
    held = () => json(route, 201, { id: "link" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Merge records" });
  await section.getByLabel(/^Id of the record/).fill("other");
  await section.getByLabel(/^Why are these/).fill("duplicate");
  await section.getByRole("button", { name: "Merge into this record" }).click();
  await expect.poll(() => !!held).toBe(true);
  await lookAgain(page);
  await expect(section).toHaveCount(0);
  const late = page.waitForResponse(`${path}/merge`);
  await held!();
  await (await late).finished();
  await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  await expect(section).toHaveCount(0);
  expect(reads).toBe(2);
});

test("a local undo keeps the original edit version while showing a newer identity", async ({
  page,
}) => {
  const other = "22222222-2222-4222-8222-222222222222";
  const { state } = await looking(page, { ...ANN, replaces: [other] });
  await page.route(`**/api/proxy/api/patients/${ANN.id}/unmerge`, (route) => {
    state.answer = { ...ANN, version: 3, patient: smythe, replaces: [] };
    return json(route, 200, { id: "link", status: "reversed" });
  });
  await page.getByLabel("Given name").fill("Annie");
  await page.getByLabel(/^Why are these/).fill("two people");
  await page.getByRole("button", { name: "Undo this merge" }).click();
  await expect(
    page.getByRole("heading", { name: "SMYTHE, Ann" }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Undo this merge" }),
  ).toHaveCount(0);
  await expect(page.getByLabel("Given name")).toHaveValue("Annie");
  await expect(
    page.getByText(/Someone else changed this record/),
  ).toBeVisible();
  await expect(page.getByText("Version: 2")).toBeVisible();
  await page
    .getByRole("button", { name: "Reload and discard my changes" })
    .click();
  await expect(page.getByLabel("Given name")).toHaveValue("Ann");
  await expect(page.getByText("Version: 3")).toBeVisible();
});

test("a merge and a withdrawn photo seen at the same version show, and typing survives them", async ({
  page,
}) => {
  const OTHER = "22222222-2222-4222-8222-222222222222";
  const { state, looked } = await looking(page, {
    ...ANN,
    photo_version: 2,
    photo_record_version: 2,
    replaced_by: null,
    replaces: [],
  });
  const remove = page.getByRole("button", { name: "Remove photo" });
  await expect(remove).toBeVisible();
  await page.getByLabel("Given name").fill("Annie");

  // Withdrawn elsewhere, and another record merged into this one: the identity version is unchanged.
  state.answer = {
    ...ANN,
    photo_version: null,
    photo_record_version: 3,
    replaced_by: null,
    replaces: [OTHER],
    merges: [{ source: OTHER, target: ANN.id }],
  };
  await looked();
  await expect(remove).toHaveCount(0);
  await expect(
    page.getByRole("region", { name: "Merge records" }).getByRole("listitem"),
  ).toContainText(OTHER);
  await expect(page.getByLabel("Given name")).toHaveValue("Annie");

  // Then this record is merged away: it says so, and is read-only.
  state.answer = { ...state.answer, replaced_by: OTHER };
  await looked();
  await expect(page.getByText(/This record was merged into/)).toBeVisible();
  await expect(page.getByLabel("Given name")).toHaveCount(0);
});

test("a record merged away at a newer version while being typed into says so and is read-only (CQ-62)", async ({
  page,
}) => {
  const OTHER = "22222222-2222-4222-8222-222222222222";
  const { state, looked } = await looking(page, {
    ...ANN,
    photo_version: 2,
    photo_record_version: 2,
    replaced_by: null,
    replaces: [],
  });
  await expect(
    page.getByRole("button", { name: "Remove photo" }),
  ).toBeVisible();
  await page.getByLabel("Given name").fill("Annie");
  // Merged into another record elsewhere, and the identity version moved on with it.
  state.answer = {
    ...ANN,
    version: ANN.version + 1,
    photo_version: 2,
    photo_record_version: 2,
    replaced_by: OTHER,
    replaces: [],
  };
  await looked();
  await expect(page.getByText(/This record was merged into/)).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the surviving record" }),
  ).toHaveAttribute("href", new RegExp(OTHER + "$"));
  await expect(page.getByLabel("Given name")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Remove photo" })).toHaveCount(
    0,
  );
  await expect(page.getByRole("button", { name: "Save changes" })).toHaveCount(
    0,
  );
});

test("a vital-sign correction keeps its exact instant when the site's zone changes under the open form (CQ-61)", async ({
  page,
}) => {
  const mine = OBS({
    id: "o-9",
    version: 1,
    effective_at: "2026-10-26T13:30:42Z",
  });
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/patients/*/observations/o-9", (route) => {
    sent.push(route.request().postDataJSON());
    return json(route, 200, mine);
  });
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: [mine] }),
  );
  const zoned = (zone: string) => ({
    ...ANN,
    site_time_zone: zone,
    site_time_zone_set: true,
  });
  const { state, looked } = await looking(page, zoned("UTC"));
  const section = page.getByRole("region", { name: "Vital signs" });
  await section.getByRole("button", { name: "Correct", exact: true }).click();
  await expect(section.getByLabel("Measured at (site time, UTC)")).toHaveValue(
    "2026-10-26T13:30",
  );
  await section.getByLabel("Value (/min)").fill("82");
  await section
    .getByLabel("Reason for this entry (needed for an old reading)")
    .fill("misread");

  state.answer = zoned("America/New_York");
  await looked();
  // Still the correction, and still the same moment, now on New York's clock.
  await expect(
    section.getByLabel("Measured at (site time, America/New_York)"),
  ).toHaveValue("2026-10-26T09:30");
  await expect(section.getByLabel("Value (/min)")).toHaveValue("82");
  // A look that brings something else new about the same patient (a photo changed elsewhere) starts nothing again.
  state.answer = { ...zoned("America/New_York"), photo_record_version: 9 };
  await looked();
  await expect(
    section.getByLabel("Measured at (site time, America/New_York)"),
  ).toHaveValue("2026-10-26T09:30");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect.poll(() => sent.length).toBe(1);
  expect((sent[0] as { observation: Json }).observation).toMatchObject({
    effective_at: "2026-10-26T13:30:42Z",
    value: 82,
  });
});

test("a typed time keeps the moment it meant when the site's zone changes under it (CQ-61)", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients/*/asking-now**", (route) =>
    json(route, 200, { records: [], left_against_advice: 0 }),
  );
  const zoned = (zone: string) => ({
    ...ANN,
    site_time_zone: zone,
    site_time_zone_set: true,
  });
  const { state, looked } = await looking(page, zoned("UTC"));
  const asking = page.getByRole("region", {
    name: "Asked now, or leaving against advice",
  });
  await asking.getByLabel("When (site time, UTC)").fill("2026-11-27T10:30");
  state.answer = zoned("America/New_York");
  await looked();
  // 10:30 UTC is 05:30 in New York: the box does not go on saying 10:30 under New York's name.
  await expect(
    asking.getByLabel("When (site time, America/New_York)"),
  ).toHaveValue("2026-11-27T05:30");
});

test("a look that brings the same patient starts no section's form again and reads no list again (CQ-67)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}/adjustments`, (route) =>
    json(route, 200, { adjustments: [] }),
  );
  const lists: string[] = [];
  page.on("request", (r) => {
    const m = /\/api\/proxy\/api\/patients\/[^/]+\/([a-z-]+)/.exec(r.url());
    if (r.method() === "GET" && m?.[1] && m[1] !== "photo") lists.push(m[1]);
  });
  const { state, looked } = await looking(page, {
    ...ANN,
    photo_version: null,
    photo_record_version: 1,
  });
  const section = page.getByRole("region", {
    name: "Needs and reasonable adjustments",
  });
  await section.getByRole("button", { name: "Record a need" }).click();
  await section.getByLabel("Reason (kept in the history)").fill("she asked");
  await page.waitForLoadState("networkidle");
  const tally = () => {
    const t: Record<string, number> = {};
    // Every look reads again what the banner shows, on purpose: these four are the page's own calls.
    const banner = ["allergies", "adjustments", "death", "treatment-refusals"];
    for (const l of lists) if (!banner.includes(l)) t[l] = (t[l] ?? 0) + 1;
    return t;
  };
  const before = tally();

  // The same patient at the same version; only what a read adds has changed.
  state.answer = { ...ANN, photo_version: null, photo_record_version: 2 };
  await looked();
  await expect(section.getByLabel("Reason (kept in the history)")).toHaveValue(
    "she asked",
  );
  // And at a newer version, with nothing typed into the identity form.
  state.answer = {
    ...ANN,
    version: ANN.version + 1,
    photo_version: null,
    photo_record_version: 2,
  };
  await looked();
  await expect(section.getByLabel("Reason (kept in the history)")).toHaveValue(
    "she asked",
  );
  await page.waitForLoadState("networkidle");
  expect(tally()).toEqual(before);
});

test("my record's minute look starts no form again and reads no list again (CQ-67)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/adjustments`, (route) =>
    json(route, 200, { adjustments: [] }),
  );
  const lists: string[] = [];
  page.on("request", (r) => {
    const m = /\/api\/proxy\/api\/patients\/[^/]+\/([a-z-]+)/.exec(r.url());
    if (r.method() === "GET" && m?.[1]) lists.push(m[1]);
  });
  await page.goto("/en-001/my-record");
  const section = page.getByRole("region", {
    name: "Needs and reasonable adjustments",
  });
  await section.getByRole("button", { name: "Record a need" }).click();
  await section.getByLabel("Reason (kept in the history)").fill("I asked");
  // A patient's own entry is never back-entered from staff paper (CA-9).
  await expect(section.getByLabel(/Recorded after it happened/)).toHaveCount(0);
  await page.waitForLoadState("networkidle");
  const once = (name: string) => lists.filter((l) => l === name).length;
  const before = {
    amendments: once("amendments"),
    disclosures: once("disclosures"),
  };

  const answered = page.waitForResponse("**/api/proxy/api/me/patients");
  await lookAgain(page);
  await (await answered).finished();
  await page.waitForLoadState("networkidle");
  await expect(section.getByLabel("Reason (kept in the history)")).toHaveValue(
    "I asked",
  );
  expect({
    amendments: once("amendments"),
    disclosures: once("disclosures"),
  }).toEqual(before);
});

// A look sent before the photo changed answers with the record as it was before.
test("a look in flight while the photo changes does not bring the old photo state back", async ({
  page,
}) => {
  const old = { ...ANN, photo_version: null, photo_record_version: 0 };
  const held: (() => Promise<void>)[] = [];
  let reads = 0;
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
    reads++;
    if (reads === 1) return json(route, 200, old);
    if (reads === 2) {
      held.push(() => json(route, 200, old));
      return;
    }
    return json(route, 200, {
      ...ANN,
      photo_version: 1,
      photo_record_version: 1,
    });
  });
  await page.route(`**/api/proxy/api/patients/${ANN.id}/photo**`, (route) =>
    json(route, 200, { version: 1 }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByRole("heading", { name: "SMITH, Ann" })).toBeVisible();
  await lookAgain(page);
  await expect.poll(() => held.length).toBe(1);
  await page
    .getByLabel("Photo file (PNG or JPEG, up to 512 KiB)")
    .setInputFiles({
      name: "p.png",
      mimeType: "image/png",
      buffer: PNG_BYTES,
    });
  await page.getByRole("button", { name: "Upload photo" }).click();
  const remove = page.getByRole("button", { name: "Remove photo" });
  await expect(remove).toBeVisible();
  const late = page.waitForResponse(`**/api/proxy/api/patients/${ANN.id}`);
  await held[0]!();
  await (await late).finished();
  await page.evaluate(() => new Promise((r) => setTimeout(r, 100)));
  await expect(remove).toBeVisible();
});

test("a look that gets no answer for the allergies or the refusals keeps them, the form being typed into, and says it may be old (AD-1)", async ({
  page,
}) => {
  const PENICILLIN = {
    allergies: [],
    statement: null,
    summary: {
      state: "active",
      items: [{ substance: "Penicillin", criticality: "high" }],
    },
  };
  let up = true;
  let reads = 0;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/allergies", (route) => {
    reads++;
    return up ? json(route, 200, PENICILLIN) : json(route, 503, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  const old = page.getByRole("alert").filter({ hasText: "may not be current" });
  await expect(banner).toContainText("Penicillin");
  const typed = page.getByLabel("Substance", { exact: false }).first();
  await typed.fill("latex");

  up = false;
  await lookAgain(page);
  await expect.poll(() => reads).toBe(2);
  await expect(old).toBeVisible();
  await expect(banner).toContainText("Penicillin");
  await expect(typed).toHaveValue("latex");
  await axe(page);

  up = true;
  await lookAgain(page);
  await expect(old).toHaveCount(0);
  await expect(typed).toHaveValue("latex");
});

test.describe("the warning before an idle sign-out", () => {
  // The preview server has no sign-in, so the page's own data is changed to say that there is one with a short limit.
  test.use({ bypassCSP: true });
  async function warned(page: Page) {
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, ANN),
    );
    await page.route(`**/en-001/patients/${ANN.id}`, async (route) => {
      const res = await route.fetch();
      const body = await res.text();
      expect(body).toContain("idleSeconds:null");
      await route.fulfill({
        response: res,
        body: body.replace("idleSeconds:null", "idleSeconds:100"),
      });
    });
    await page.goto(`/en-001/patients/${ANN.id}`);
    await page.getByLabel(/^Substance/).fill("latex");
    await expect(page.getByText(/^You will be signed out/)).toBeVisible();
    return page.getByRole("button", { name: "Stay signed in" });
  }

  test("a failed press keeps the page and what was typed, says so, and can be tried again (AD-20)", async ({
    page,
  }) => {
    let answer: (route: Route) => Promise<void> = (route) => route.abort();
    await page.route("**/auth/keepalive", (route) => answer(route));
    const stay = await warned(page);
    const failed = page.getByText(/^That did not work/);
    const typed = page.getByLabel(/^Substance/);
    await stay.click();
    await expect(failed).toBeVisible();
    await expect(typed).toHaveValue("latex");
    await axe(page);
    // The session store is down: also not an answer about the session.
    answer = (route) => route.fulfill({ status: 503 });
    await stay.click();
    await expect(failed).toBeVisible();
    await expect(typed).toHaveValue("latex");
    answer = (route) => route.fulfill({ status: 204 });
    await stay.click();
    await expect(stay).toHaveCount(0);
    await expect(typed).toHaveValue("latex");
  });

  test("a session that is over takes the record off the screen, and it stays off (AD-20)", async ({
    page,
  }) => {
    await page.clock.install();
    await page.route("**/auth/keepalive", (route) =>
      route.fulfill({ status: 401 }),
    );
    const stay = await warned(page);
    await stay.click();
    const name = page.getByRole("heading", { name: "SMITH, Ann" });
    await expect(page.getByText(/^You may have been signed out/)).toBeVisible();
    await expect(name).toHaveCount(0);
    await page.clock.runFor(20_000);
    await expect(name).toHaveCount(0);
    await expect(stay).toHaveCount(0);
  });
});

test("my record keeps an allergy that a look could not read, and says it may be old (AD-1)", async ({
  page,
}) => {
  let up = true;
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    up
      ? json(route, 200, {
          allergies: [],
          statement: null,
          summary: {
            state: "active",
            items: [{ substance: "Penicillin", criticality: "high" }],
          },
        })
      : json(route, 503, {}),
  );
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  const banner = page.getByRole("region", { name: "Patient banner" });
  await page.goto("/en-001/my-record");
  await expect(banner).toContainText("Penicillin");
  up = false;
  await lookAgain(page);
  await expect(
    page.getByRole("alert").filter({ hasText: "may not be current" }),
  ).toBeVisible();
  await expect(banner).toContainText("Penicillin");
});

test("my record shows when it was read and warns when a later look fails", async ({
  page,
}) => {
  let up = true;
  await stubAllergies(page);
  await page.route("**/api/proxy/api/me/patients", (route) =>
    up
      ? json(route, 200, { records: [{ relationship: "self", patient: ANN }] })
      : json(route, 503, { detail: "unavailable" }),
  );
  const show = () =>
    page.evaluate(() => {
      Object.defineProperty(document, "hidden", {
        value: false,
        configurable: true,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    });
  await page.goto("/en-001/my-record");
  await expect(page.getByText(/^Record read at \d{1,2}:\d{2}/)).toBeVisible();
  await expect(page.getByText("may not be current")).toHaveCount(0);

  up = false;
  await show();
  await expect(
    page.getByRole("alert").filter({ hasText: "may not be current" }),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Smith, Ann", exact: true }),
  ).toBeVisible();
  await axe(page);

  up = true;
  await show();
  await expect(page.getByText("may not be current")).toHaveCount(0);
  await expect(page.getByText(/^Record read at/)).toBeVisible();
});

test("recording a proxy sends its basis, scopes and last day, and the list shows them", async ({
  page,
}) => {
  const sent: Json[] = [];
  let rels: unknown[] = [];
  await page.route("**/api/proxy/api/patients/*/relationships", (route) => {
    const req = route.request();
    if (req.method() === "GET")
      return json(route, 200, { relationships: rels });
    sent.push(req.postDataJSON());
    rels = [
      {
        id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        patient_id: ANN.id,
        version: 1,
        author: "admin",
        relationship: sent[0].relationship,
      },
      {
        id: "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
        patient_id: ANN.id,
        version: 1,
        author: "admin",
        relationship: { subject: "old-proxy", kind: "proxy", status: "active" },
      },
    ];
    return json(route, 201, rels[0]);
  });
  await page.route("**/api/proxy/api/patients/*/consents", (route) =>
    json(route, 200, { consents: [] }),
  );
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  await expect(page.getByLabel("Basis for the proxy")).toHaveCount(0);
  await page.getByLabel(/^Person/).fill("sub-mum");
  await page.getByLabel("Relationship", { exact: true }).selectOption("proxy");
  await page
    .getByLabel("Basis for the proxy")
    .selectOption("parental-responsibility");
  await page.getByLabel("Allergies").check();
  await page.getByLabel(/^Last day/).fill("2026-12-31");
  await axe(page);
  // A proxy (or the patient) is not recorded without saying how identity was checked (CQ-68): nothing is sent.
  const why = page.getByLabel(/^Reason \(for the patient or a proxy/);
  await expect(why).toHaveAttribute("required", "");
  await page.getByRole("button", { name: "Record relationship" }).click();
  expect(sent).toHaveLength(0);
  await why.fill("Birth certificate and photo identity seen");
  // The last day is a day somewhere: nothing is sent until the person says where (AD-9).
  await page.getByRole("button", { name: "Record relationship" }).click();
  await expect(
    page.getByText("Choose the time zone of the days you gave."),
  ).toBeVisible();
  expect(sent).toHaveLength(0);
  await page
    .getByLabel(/^Time zone of these days/)
    .first()
    .selectOption("Pacific/Auckland");
  await page.getByRole("button", { name: "Record relationship" }).click();
  await expect(
    page.getByText(
      "Allergies · until the end of 2026-12-31 (Pacific/Auckland)",
    ),
  ).toBeVisible();
  expect(sent).toHaveLength(1);
  expect(sent[0].reason).toBe("Birth certificate and photo identity seen");
  await page
    .getByLabel("Relationship", { exact: true })
    .selectOption("care-team");
  await expect(why).not.toHaveAttribute("required");
  expect(sent[0].relationship.proxy).toEqual({
    basis: "parental-responsibility",
    scopes: ["allergies"],
    // The end of that day in Auckland, 13 hours before the end of it in UTC.
    expires_at: Date.UTC(2026, 11, 31, 11) / 1000,
  });
  expect(sent[0].relationship.period).toEqual({
    time_zone: "Pacific/Auckland",
  });
  await expect(page.getByText(/this proxy sees nothing/)).toBeVisible();
});

test("a double click on save sends one request, and the button is off while it is in flight", async ({
  page,
}) => {
  let puts = 0;
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, async (route) => {
    if (route.request().method() === "PUT") {
      puts++;
      await held;
      return json(route, 200, { ...ANN, version: 3 });
    }
    return json(route, 200, ANN);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const save = page.getByRole("button", { name: "Save changes" });
  await expect(save).toBeEnabled();
  await save.dblclick();
  await expect(save).toBeDisabled();
  release();
  await expect(
    page.getByRole("status").filter({ hasText: "Saved." }),
  ).toBeVisible();
  expect(puts).toBe(1);
  await expect(save).toBeEnabled();
});

test("two clicks at once on record relationship, and on record consent, send one request each", async ({
  page,
}) => {
  const posts = { rel: 0, consent: 0 };
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  const rec = (kind: string) => ({
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    patient_id: ANN.id,
    version: 1,
    author: "admin",
    [kind]: {},
  });
  await page.route(
    "**/api/proxy/api/patients/*/relationships",
    async (route) => {
      if (route.request().method() === "GET")
        return json(route, 200, { relationships: [] });
      posts.rel++;
      await held;
      return json(route, 201, rec("relationship"));
    },
  );
  await page.route("**/api/proxy/api/patients/*/consents", async (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { consents: [] });
    posts.consent++;
    await held;
    return json(route, 201, rec("consent"));
  });
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  await page.getByLabel(/^Person/).fill("sub-1");
  await page.getByLabel("Was the patient told this?").selectOption("yes");
  const addRel = page.getByRole("button", { name: "Record relationship" });
  const addConsent = page.getByRole("button", { name: "Record consent" });
  // Two clicks in one task, before the page can redraw the button as disabled: only the guard in code stops these.
  await addRel.evaluate((b: HTMLButtonElement) => {
    b.click();
    b.click();
  });
  await addConsent.evaluate((b: HTMLButtonElement) => {
    b.click();
    b.click();
  });
  await expect(addRel).toBeDisabled();
  await expect(addConsent).toBeDisabled();
  release();
  await expect(addRel).toBeEnabled();
  await expect(addConsent).toBeEnabled();
  expect(posts).toEqual({ rel: 1, consent: 1 });
});

test("the main pages are right-to-left and pass axe in ar-001", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/relationships", (route) =>
    json(route, 200, { relationships: [] }),
  );
  await page.route("**/api/proxy/api/patients/*/consents", (route) =>
    json(route, 200, { consents: [] }),
  );
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  for (const path of [
    "/ar-001/patients",
    "/ar-001/patients/new",
    `/ar-001/patients/${ANN.id}`,
    `/ar-001/patients/${ANN.id}/access`,
    "/ar-001/my-record",
  ]) {
    await page.goto(path);
    await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await axe(page);
  }
});

// CQ-74: after Arabic letters a browser lays "943 476 5919" out as "5919 476 943" and "1980-03-14" as "14-03-1980", unless
// the app says they read left to right. The text is the same either way, so only where each character sits can tell.
const figures = (page: Page) =>
  page.evaluate(() => {
    const FIGURE =
      /\d(?:[\d .:/+()-]|GMT|BST|UTC|mmHg|min|°C)*(?:\d|\)|UTC|mmHg|\/min|°C)/g;
    const seen: string[] = [];
    const wrong: string[] = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node = walk.nextNode(); node; node = walk.nextNode()) {
      if (node.parentElement?.closest("script, style, select")) continue;
      for (const found of (node.textContent ?? "").matchAll(FIGURE)) {
        const places = [...found[0]].flatMap((c, i) => {
          if (c === " ") return [];
          const range = document.createRange();
          range.setStart(node, found.index + i);
          range.setEnd(node, found.index + i + 1);
          const r = range.getBoundingClientRect();
          return r.width > 0 ? [r] : [];
        });
        if (places.length < 2) continue;
        seen.push(found[0]);
        const back = places.some((r, i) => {
          const next = places[i + 1];
          return !!next && Math.abs(next.top - r.top) < 4 && next.left < r.left;
        });
        if (back) wrong.push(found[0]);
      }
    }
    return { seen, wrong: [...new Set(wrong)] };
  });

for (const locale of ["ar-001", "ur-001"])
  test(`numbers, dates and times read left to right in ${locale}`, async ({
    page,
  }) => {
    const patient = {
      ...ANN.patient,
      identifiers: [
        { system: NATIONAL, value: "9434765919" },
        { system: NATIONAL, value: "4010232137" },
        { system: "urn:mrn", value: "12-34 56" },
      ],
    };
    const stored = { ...ANN, patient, site_time_zone: "Europe/London" };
    const at = "2026-12-01T09:00:00.000000Z";
    const row = { version: 1, author: "dr", patient_id: ANN.id };
    const allergy = {
      ...row,
      id: "a-1",
      recorded_at: at,
      allergy: {
        substance: "Penicillin",
        onset: "2019-06",
        status: "active",
        late_entry: { occurred_at: at, source: "downtime" },
      },
    };
    const answers: Record<string, unknown> = {
      [`/api/patients/${ANN.id}`]: stored,
      "/api/patients": { results: [stored], limit: 50 },
      "/api/me/patients": {
        records: [{ relationship: "self", patient: stored }],
      },
      allergies: {
        allergies: [allergy],
        statement: null,
        summary: {
          state: "active",
          items: [{ substance: "Penicillin", criticality: null }],
        },
      },
      observations: {
        observations: [
          OBS({ code: "8310-5", value: 36.6, unit: "Cel", recorded_at: at }),
          OBS({ value: 130, range: { low: 60, high: 100 }, flag: "high" }),
        ],
      },
      adjustments: {
        adjustments: [
          {
            ...row,
            id: "n-1",
            recorded_at: at,
            category: "information",
            display: "Large print",
            overdue: true,
            adjustment: {
              code: "large-print",
              note: null,
              status: "active",
              review_by: "2026-11-30",
              reason: "asked",
            },
          },
        ],
      },
      implants: {
        implants: [
          {
            ...row,
            id: "i-1",
            state: "stands",
            reason: null,
            from_merged_record: false,
            implant: {
              device: "pacemaker",
              site: "chest",
              implanted_on: "2024-03-14",
              mri: "unsafe",
              source: "card",
            },
          },
        ],
        summary: {
          state: "recorded",
          in_place: ["i-1"],
          mri_unsafe_in_place: ["i-1"],
          mri_not_known_in_place: [],
        },
      },
      "watch-list": {
        entries: [
          {
            ...row,
            id: "w-1",
            owner: "nurse",
            since: at,
            recorded_at: at,
            state: "active",
            reason: "Falls",
            until: "2026-12-31",
            end_reason: null,
          },
        ],
        items: [{ ...row, id: "w-1", since: at, until: "2026-12-31" }],
        lapsed: [{ ...row, id: "w-2", since: at, until: "2026-10-01" }],
        limit: 200,
        more: false,
        lapsed_more: false,
      },
    };
    await page.route("**/api/proxy/**", (route) => {
      const path = new URL(route.request().url()).pathname.replace(
        "/api/proxy",
        "",
      );
      const body = answers[path] ?? answers[path.split("/").pop() ?? ""];
      return body ? json(route, 200, body) : json(route, 403, {});
    });
    const check = async (expected: string[]) => {
      for (const text of expected)
        await expect(page.getByText(text).first()).toBeAttached();
      const { seen, wrong } = await figures(page);
      for (const text of expected)
        expect(seen.some((s) => s.includes(text))).toBe(true);
      expect(wrong, page.url()).toEqual([]);
    };
    await page.goto(`/${locale}/patients/${ANN.id}`);
    await check([
      "943 476 5919",
      "401 023 2137",
      "12-34 56",
      "1980-03-14",
      "2019-06",
      "36.6 °C",
      "130 /min",
      "2026-11-30",
      "2024-03-14",
      "2026-12-01 09:00 GMT",
      "2026-12-31",
    ]);
    await page.goto(`/${locale}/watch-list`);
    await check(["2026-10-01", "2026-12-31"]);
    await page.goto(`/${locale}/my-record`);
    await check(["943 476 5919", "1980-03-14"]);
    await page.goto(`/${locale}/patients`);
    await page.locator("main form input").first().fill("Smith");
    await page.locator("main form button[type=submit]").click();
    await check(["943 476 5919", "1980-03-14"]);
  });

// CQ-75: the parts of a number on two lines read as two numbers.
test("a national number is never broken over two lines, at any width", async ({
  page,
}) => {
  const patient = {
    ...ANN.patient,
    identifiers: [
      { system: NATIONAL, value: "9434765919" },
      { system: NATIONAL, value: "4010232137" },
    ],
  };
  const stored = { ...ANN, patient };
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, stored),
  );
  await page.route("**/api/proxy/api/patients?**", (route) =>
    json(route, 200, { results: [stored], limit: 50 }),
  );
  const check = async (narrow = 2) => {
    await expect(page.getByText("401 023 2137").first()).toBeAttached();
    for (let width = 320; width <= 1100; width += 60) {
      await page.setViewportSize({ width, height: 700 });
      const found = await page.evaluate(() => {
        const out = { seen: 0, broken: [] as string[], sideways: 0 };
        const walk = document.createTreeWalker(
          document.body,
          NodeFilter.SHOW_TEXT,
        );
        for (let node = walk.nextNode(); node; node = walk.nextNode()) {
          if (node.parentElement?.closest("script, select")) continue;
          for (const m of (node.textContent ?? "").matchAll(
            /\d{3}\s\d{3}\s\d{4}/g,
          )) {
            const range = document.createRange();
            range.setStart(node, m.index);
            range.setEnd(node, m.index + m[0].length);
            const tops = [...range.getClientRects()].map((r) => r.top);
            if (tops.length === 0) continue;
            out.seen += 1;
            if (Math.max(...tops) - Math.min(...tops) > 4)
              out.broken.push(m[0]);
          }
        }
        const doc = document.documentElement;
        out.sideways = Math.max(0, doc.scrollWidth - doc.clientWidth - 1);
        return out;
      });
      expect(found.seen).toBeGreaterThanOrEqual(width === 320 ? narrow : 2);
      expect(
        { broken: found.broken, sideways: found.sideways },
        `${page.url()} at ${width} px`,
      ).toEqual({ broken: [], sideways: 0 });
    }
  };
  // Both numbers, in the banner and, on a narrow screen, in the strip.
  await page.goto(`/en-001/patients/${ANN.id}`);
  await check(4);
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smith");
  await page.getByRole("button", { name: "Search" }).click();
  await check();
  await page.goto(`/en-001/patients/${ANN.id}/emergency`);
  await check();
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: stored }] }),
  );
  await page.goto("/en-001/my-record");
  await check();
});

// CQ-73: a new language starts the page again, so anything typed and not saved would go without a word.
test("changing the language asks first when something is typed, and not when nothing is", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const header = page.locator("header.site");
  const family = page.getByLabel("Family name");
  const ask = page.getByRole("alert").filter({ hasText: "did not save" });
  await family.fill("Smythe");
  await header.getByLabel("Language").selectOption("de-001");
  await header.getByRole("button", { name: "Change" }).click();
  await expect(ask).toBeVisible();
  await expect(page).toHaveURL(/\/en-001\//);
  await expect(family).toHaveValue("Smythe");
  await axe(page);

  // Staying keeps the typing, and the list says the language the page is in.
  await ask.getByRole("button", { name: "Stay on this page" }).click();
  await expect(ask).toHaveCount(0);
  await expect(family).toHaveValue("Smythe");
  await expect(header.getByLabel("Language")).toHaveValue("en-001");

  // Saying yes changes it, and the question does not follow to the new page.
  await header.getByLabel("Language").selectOption("de-001");
  await header.getByRole("button", { name: "Change" }).click();
  await ask.getByRole("button", { name: "Change the language" }).click();
  await expect(page).toHaveURL(/\/de-001\//);
  await expect(page.getByLabel(DE.family)).toHaveValue("Smith");
  await expect(page.getByText(DE.languageTyped)).toHaveCount(0);

  // The link back to English is a change of language too, and asks in the page's own language.
  const reason = page.getByLabel(DE.reason);
  await reason.fill("x");
  await page.getByRole("link", { name: "Read this page in English" }).click();
  await expect(page.getByText(DE.languageTyped)).toBeVisible();
  await page.getByRole("button", { name: DE.languageTypedStay }).click();
  await expect(page.getByText(DE.languageTyped)).toHaveCount(0);
  // So is the browser's back button, to the page in English.
  await page.evaluate(() => history.back());
  await expect(page.getByText(DE.languageTyped)).toBeVisible();
  await expect(page).toHaveURL(/\/de-001\//);
  await expect(reason).toHaveValue("x");
  await page.getByRole("button", { name: DE.languageTypedStay }).click();
  // Typing taken back leaves nothing to lose: no question.
  await reason.fill("");
  await page.getByRole("link", { name: "Read this page in English" }).click();
  await expect(page).toHaveURL(/\/en-001\//);
  await expect(ask).toHaveCount(0);
});

test("two clicks at once on record allergy send one request and switch the other allergy buttons off", async ({
  page,
}) => {
  const posts = { add: 0, statement: 0 };
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/allergies", async (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, NOT_RECORDED);
    posts.add++;
    await held;
    return json(route, 201, {});
  });
  await page.route(
    "**/api/proxy/api/patients/*/allergy-statement",
    async (route) => {
      posts.statement++;
      await held;
      return json(route, 200, {});
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel("Substance").fill("Penicillin");
  const click2 = (b: import("@playwright/test").Locator) =>
    b.evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  await click2(page.getByRole("button", { name: "Record allergy" }));
  // While the first write is in flight the other allergy buttons are off too.
  await expect(
    page.getByRole("button", { name: "Record: no known allergies" }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: "Record allergy" }),
  ).toBeEnabled();
  expect(posts).toEqual({ add: 1, statement: 0 });
});

test("two clicks at once on open emergency access, and on record the review, send one request each", async ({
  page,
}) => {
  const click2 = (b: import("@playwright/test").Locator) =>
    b.evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  const posts = { glass: 0, review: 0 };
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await stubAllergies(
    page,
    { detail: "forbidden", break_glass_offer: true },
    403,
  );
  await page.route("**/api/proxy/api/patients/*/break-glass", async (route) => {
    posts.glass++;
    await held;
    return json(route, 500, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/^Reason for emergency access/).fill("collapsed");
  await page.getByLabel("A life").check();
  await page.getByLabel("Within minutes").check();
  await page.getByLabel("No", { exact: true }).check();
  await page.getByLabel("I understand this is recorded and reviewed").check();
  await click2(page.getByRole("button", { name: /Open emergency access/ }));
  await expect(
    page.getByRole("button", { name: /Open emergency access/ }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: /Open emergency access/ }),
  ).toBeEnabled();
  expect(posts.glass).toBe(1);

  let release2: () => void = () => {};
  const held2 = new Promise<void>((r) => (release2 = r));
  await page.route("**/api/proxy/api/break-glass/reviews", (route) =>
    json(route, 200, {
      grants: [
        {
          id: "g1",
          patient_id: ANN.id,
          subject: "sub-dr",
          reason: "collapsed in corridor",
          granted_at: "2026-10-21T09:00:12.000000Z",
          expires_at: "2026-10-21T13:00:12.000000Z",
        },
      ],
      limit: 50,
    }),
  );
  await page.route("**/api/proxy/api/break-glass/reviews/g1", async (route) => {
    posts.review++;
    await held2;
    return json(route, 500, {});
  });
  await page.goto("/en-001/admin/break-glass");
  await page.getByRole("button", { name: "Review", exact: true }).click();
  await page.getByLabel("Verdict").selectOption("inappropriate");
  for (const [question, answer] of [
    ["Was the access necessary?", "No"],
    ["Was only what was needed read?", "Not known"],
    ["Has the patient been told?", "Yes"],
  ])
    await page
      .getByRole("group", { name: question })
      .getByLabel(answer, { exact: true })
      .check();
  await page.getByLabel("Note (required)").fill("no emergency found");
  await click2(page.getByRole("button", { name: "Record the review" }));
  await expect(
    page.getByRole("button", { name: "Record the review" }),
  ).toBeDisabled();
  release2();
  await expect(
    page.getByRole("button", { name: "Record the review" }),
  ).toBeEnabled();
  expect(posts.review).toBe(1);
});

test("two clicks at once on merge and on close this entry send one request each", async ({
  page,
}) => {
  const click2 = (b: import("@playwright/test").Locator) =>
    b.evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  const posts = { merge: 0, close: 0 };
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/merge`,
    async (route) => {
      posts.merge++;
      await held;
      return json(route, 500, {});
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/^Id of the record/).fill("some-id");
  await page.getByLabel(/Why are these the same person/).fill("same person");
  await click2(page.getByRole("button", { name: "Merge into this record" }));
  await expect(page.getByLabel(/^Id of the record/)).toBeDisabled();
  await expect(page.getByLabel(/^Why are these/)).toBeDisabled();
  await expect(
    page.getByRole("button", { name: "Merge into this record" }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: "Merge into this record" }),
  ).toBeEnabled();
  expect(posts.merge).toBe(1);

  let release2: () => void = () => {};
  const held2 = new Promise<void>((r) => (release2 = r));
  await page.route("**/api/proxy/api/feed/refusals", (route) =>
    json(route, 200, { refusals: [REFUSAL()], limit: 50 }),
  );
  await page.route("**/api/proxy/api/feed/refusals/*", (route) =>
    json(route, 200, { ...REFUSAL(), message: "MSH|^~\\&|REG\r" }),
  );
  await page.route(
    "**/api/proxy/api/feed/refusals/*/resolve",
    async (route) => {
      posts.close++;
      await held2;
      return json(route, 500, {});
    },
  );
  await page.goto("/en-001/admin/feed");
  await page.getByRole("button", { name: "Show the message" }).click();
  await page.getByLabel("Reason (required)").fill("duplicate of M-0");
  await click2(page.getByRole("button", { name: "Close this entry" }));
  await expect(
    page.getByRole("button", { name: "Close this entry" }),
  ).toBeDisabled();
  release2();
  await expect(
    page.getByRole("button", { name: "Close this entry" }),
  ).toBeEnabled();
  expect(posts.close).toBe(1);
});

test("two clicks at once on upload photo send one request and switch remove photo off", async ({
  page,
}) => {
  let writes = 0;
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, photo_version: 1 }),
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/photo**`,
    async (route) => {
      if (route.request().method() === "GET")
        return route.fulfill({
          status: 200,
          contentType: "image/png",
          body: PNG_BYTES,
        });
      writes++;
      await held;
      return json(route, 500, {});
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByLabel(/Photo file/).setInputFiles({
    name: "ann.png",
    mimeType: "image/png",
    buffer: PNG_BYTES,
  });
  await page
    .getByRole("button", { name: "Upload photo" })
    .evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  await expect(
    page.getByRole("button", { name: "Remove photo" }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: "Upload photo" }),
  ).toBeEnabled();
  expect(writes).toBe(1);
});

test("two clicks at once on register send one request (a second would make a duplicate patient)", async ({
  page,
}) => {
  let posts = 0;
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await page.route("**/api/proxy/api/patients", async (route) => {
    posts++;
    await held;
    return json(route, 422, { errors: ["held"] });
  });
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  await page
    .getByRole("button", { name: "Register", exact: true })
    .evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  await expect(
    page.getByRole("button", { name: "Register", exact: true }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: "Register", exact: true }),
  ).toBeEnabled();
  expect(posts).toBe(1);
});

test("two clicks at once on remove photo, and on undo this merge, send one request each", async ({
  page,
}) => {
  const OLD = "44444444-4444-4444-8444-444444444444";
  const click2 = (b: import("@playwright/test").Locator) =>
    b.evaluate((el: HTMLButtonElement) => {
      el.click();
      el.click();
    });
  const posts = { withdraw: 0, unmerge: 0 };
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      photo_version: 1,
      replaced_by: null,
      replaces: [OLD],
    }),
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/photo**`,
    async (route) => {
      if (route.request().method() === "GET")
        return route.fulfill({
          status: 200,
          contentType: "image/png",
          body: PNG_BYTES,
        });
      posts.withdraw++;
      await held;
      return json(route, 500, {});
    },
  );
  await page.route(
    `**/api/proxy/api/patients/${ANN.id}/unmerge`,
    async (route) => {
      posts.unmerge++;
      await held;
      return json(route, 500, {});
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await click2(page.getByRole("button", { name: "Remove photo" }));
  await expect(
    page.getByRole("button", { name: "Upload photo" }),
  ).toBeDisabled();
  release();
  await expect(
    page.getByRole("button", { name: "Upload photo" }),
  ).toBeEnabled();
  expect(posts.withdraw).toBe(1);

  await page
    .getByLabel(/Why are these the same person/)
    .fill("merged in error");
  await click2(page.getByRole("button", { name: "Undo this merge" }));
  await expect(
    page.getByRole("button", { name: "Undo this merge" }),
  ).toBeEnabled();
  expect(posts.unmerge).toBe(1);
});

test.describe("in the patient's own time zone", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  test("my record narrows the access log by day, who, outcome and purpose, in the patient's zone, and keeps the filter on older entries", async ({
    page,
  }) => {
    const ID = ANN.id;
    const urls: string[] = [];
    const entry = (id: number) => ({
      id,
      at: "2026-10-21T09:00:12.000000Z",
      by: "staff",
      did: "viewed",
      what: "identity record",
      refused: false,
      purpose: "treatment",
      break_glass: false,
    });
    await page.route("**/api/proxy/api/me/patients", (route) =>
      json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
    );
    await page.route(
      `**/api/proxy/api/me/patients/${ID}/access-log*`,
      (route) => {
        urls.push(route.request().url());
        const older = route.request().url().includes("before=");
        return json(route, 200, {
          entries: [entry(older ? 3 : 9)],
          next: older ? null : 9,
        });
      },
    );
    await page.goto("/en-001/my-record");
    await page
      .getByRole("button", { name: "Show who has accessed this record" })
      .click();
    // The entry's time is shown in the patient's zone, which the form names.
    await expect(page.getByText("2026-10-21 22:00 GMT+13")).toBeVisible();
    await expect(
      page.getByText(
        "Days and times here are in your time zone: Pacific/Auckland.",
      ),
    ).toBeVisible();
    await axe(page);

    // A day that is not real sends nothing.
    const before = urls.length;
    await page.getByLabel("From (day)").fill("2026-10-01");
    await page.getByLabel("Up to and including (day)").fill("2026-10-31");
    await page.getByLabel("Who", { exact: true }).selectOption("staff");
    await page.getByLabel("Outcome").selectOption("true");
    await page
      .getByLabel("Purpose", { exact: true })
      .selectOption("operations");
    await page.getByRole("button", { name: "Apply", exact: true }).click();
    await expect.poll(() => urls.length).toBe(before + 1);
    const q = new URL(urls.at(-1)!).searchParams;
    // Auckland is UTC+13 in October: its 1 October begins at 11:00 UTC on 30 September.
    expect(Object.fromEntries(q)).toEqual({
      from: "2026-09-30T11:00:00Z",
      to: "2026-10-31T11:00:00Z",
      by: "staff",
      refused: "true",
      purpose: "operations",
    });

    // Older entries are asked for under the same filter.
    await page.getByRole("button", { name: "Show older entries" }).click();
    await expect.poll(() => urls.length).toBe(before + 2);
    expect(Object.fromEntries(new URL(urls.at(-1)!).searchParams)).toEqual({
      from: "2026-09-30T11:00:00Z",
      to: "2026-10-31T11:00:00Z",
      by: "staff",
      refused: "true",
      purpose: "operations",
      before: "9",
    });

    // Clear goes back to the whole log.
    await page.getByRole("button", { name: "Clear" }).click();
    await expect.poll(() => urls.length).toBe(before + 3);
    expect(new URL(urls.at(-1)!).search).toBe("");
  });
});

test("the access-log filter form is in the page's language, and still passes axe (machine-written words)", async ({
  page,
}) => {
  const ID = ANN.id;
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  await page.route(`**/api/proxy/api/me/patients/${ID}/access-log*`, (route) =>
    json(route, 200, { entries: [], next: null }),
  );
  for (const [locale, words, from, purpose, dir] of [
    ["de-001", DE, "Von (Tag)", "Zweck", "ltr"],
    ["ar-001", AR, "من (يوم)", "الغرض", "rtl"],
    ["zh-cn", ZH, "从(日期)", "目的", "ltr"],
  ] as const) {
    await page.goto(`/${locale}/my-record`);
    await expect(page.locator("html")).toHaveAttribute("dir", dir);
    await page.getByRole("button", { name: words.accessLogShow }).click();
    await expect(page.getByLabel(from, { exact: true })).toBeVisible();
    await expect(page.getByLabel(purpose, { exact: true })).toBeVisible();
    await axe(page);
  }
});

test("my record downloads the access log as a CSV file under the filter that is showing", async ({
  page,
}) => {
  const ID = ANN.id;
  const urls: string[] = [];
  await page.route("**/api/proxy/api/me/patients", (route) =>
    json(route, 200, { records: [{ relationship: "self", patient: ANN }] }),
  );
  await page.route(
    `**/api/proxy/api/me/patients/${ID}/access-log*`,
    (route) => {
      urls.push(route.request().url());
      if (route.request().url().includes("format=csv"))
        return route.fulfill({
          status: 200,
          contentType: "text/csv; charset=utf-8",
          headers: { "x-next-before": "7" },
          body: "id,at_utc,by,roles,organisations,did,what,refused,purpose,emergency_access\n7,2026-10-21T09:00:12.000000Z,staff,,,viewed,identity record,false,treatment,false\n",
        });
      return json(route, 200, { entries: [], next: null });
    },
  );
  await page.goto("/en-001/my-record");
  await page
    .getByRole("button", { name: "Show who has accessed this record" })
    .click();
  await page.getByLabel("Who", { exact: true }).selectOption("staff");
  await page.getByRole("button", { name: "Apply", exact: true }).click();
  await expect.poll(() => urls.length).toBe(2);
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: /^Download as a CSV file/ }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("access-log.csv");
  const text = await (
    await import("node:fs/promises")
  ).readFile((await file.path())!, "utf8");
  expect(text).toContain("id,at_utc,by,roles");
  expect(Object.fromEntries(new URL(urls.at(-1)!).searchParams)).toEqual({
    by: "staff",
    format: "csv",
  });
  // The file was cut (the API said where the rest starts): the page says so.
  await expect(
    page.getByText(
      "The file holds only the 1000 most recent entries. Narrow the days to get older ones.",
    ),
  ).toBeVisible();
  await axe(page);
});

test("a reviewed merge shows the saved result and each reason in the page's language until an edit", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  let review = true;
  await page.route(`**/api/proxy/api/patients/${ANN.id}/merge`, (route) =>
    json(route, 201, {
      match_score: 1,
      match_decision: review ? "review" : "auto_link",
      conflict_codes: review
        ? [
            { code: "same_national_number_different_birth_dates" },
            { code: "unknown_future_reason", detail: "private detail" },
          ]
        : [],
    }),
  );
  await page.goto("/de-001/patients/" + ANN.id);
  const section = page.getByRole("region", { name: DE.mergeTitle });
  const status = section.getByRole("status");
  await section.getByLabel(DE.mergeSource).fill("other-id");
  await section.getByLabel(DE.mergeWhy).fill("duplicate");
  await section.getByRole("button", { name: DE.mergeDo }).click();
  await expect(status).toContainText(DE.mergeDone);
  await expect(status).toContainText(DE.conflicts);
  await expect(status).toContainText(
    "gleiche nationale Gesundheitsnummer, aber unterschiedliche Geburtsdaten",
  );
  await expect(status).toContainText(DE.notAvailable);
  await expect(status).not.toContainText("private detail");
  await expect(status).not.toContainText("unknown_future_reason");
  await axe(page);

  review = false;
  await section.getByLabel(DE.mergeSource).fill("another-id");
  await expect(status).toHaveCount(0);
  await section.getByLabel(DE.mergeWhy).fill("another duplicate");
  await section.getByRole("button", { name: DE.mergeDo }).click();
  await expect(status).toHaveText(DE.mergeDone);
});

test("a refused merge gives its reasons in the page's language, and the API's own words when it cannot", async ({
  page,
}) => {
  const english =
    "these do not look like the same person (match score 0.10; different verified national health numbers)";
  let known = true;
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/merge`, (route) =>
    json(route, 422, {
      errors: [english],
      conflict_codes: known
        ? [{ code: "different_national_numbers" }]
        : [{ code: "brand_new_reason" }],
    }),
  );
  await page.goto("/de-001/patients/" + ANN.id);
  await page.getByLabel(DE.mergeSource).fill("other-id");
  await page.getByLabel(DE.mergeWhy).fill("same person");
  await page.getByRole("button", { name: DE.mergeDo }).click();
  await expect(
    page.getByText(
      "Das scheinen nicht dieselben Personen zu sein: unterschiedliche geprüfte nationale Gesundheitsnummern",
    ),
  ).toBeVisible();
  known = false;
  await page.getByRole("button", { name: DE.mergeDo }).click();
  await expect(page.getByText(english)).toBeVisible();
});

test("a merge refused for a rule says so in the page's language, naming the other record", async ({
  page,
}) => {
  const english = "the record to merge away was already merged into abc-123";
  let known = true;
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  await page.route(`**/api/proxy/api/patients/${ANN.id}/merge`, (route) =>
    json(route, 422, {
      errors: [english],
      ...(known
        ? { refusal: "source_already_merged", refusal_into: "abc-123" }
        : {}),
    }),
  );
  await page.goto("/de-001/patients/" + ANN.id);
  await page.getByLabel(DE.mergeSource).fill("other-id");
  await page.getByLabel(DE.mergeWhy).fill("same person");
  await page.getByRole("button", { name: DE.mergeDo }).click();
  await expect(
    page.getByText(
      "Der aufzulösende Datensatz wurde bereits mit abc-123 zusammengeführt.",
    ),
  ).toBeVisible();
  known = false;
  await page.getByRole("button", { name: DE.mergeDo }).click();
  await expect(page.getByText(english)).toBeVisible();
});

test("an open chart's banner age moves on at the site's midnight, in years and in months, with no reload (CQ-63)", async ({
  page,
}) => {
  // The site is in Auckland (UTC+13 in March). Its midnight of 14 March is 11:00 UTC on the 13th.
  await page.clock.install({ time: new Date("2026-03-13T10:59:00Z") });
  await stubAllergies(page);
  let birth = "1980-03-14";
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      patient: { ...ANN.patient, birth_date: birth },
      replaced_by: null,
      replaces: [],
      site_time_zone: "Pacific/Auckland",
      site_time_zone_set: true,
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("45 years");
  await page.clock.fastForward("02:00");
  await expect(banner).toContainText("46 years");

  // An infant born 2026-01-14: one month old until the site's 14 March.
  birth = "2026-01-14";
  await page.clock.setSystemTime(new Date("2026-03-13T10:59:00Z"));
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(banner).toContainText("1 months");
  await page.clock.fastForward("02:00");
  await expect(banner).toContainText("2 months");
});

test("the banner's age is counted on the site's calendar day, not the reader's", async ({
  page,
}) => {
  // Born 1980-03-14. At 23:30 UTC on 13 March it is already the 14th in Auckland and still the 13th in New York.
  let zone = "Pacific/Auckland";
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      replaced_by: null,
      replaces: [],
      site_time_zone: zone,
    }),
  );
  await page.clock.setFixedTime(new Date("2026-03-13T23:30:00Z"));
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("46 years");
  zone = "America/New_York";
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(banner).toContainText("45 years");
  // An older API sends no zone: UTC, where it is still the 13th.
  zone = undefined as unknown as string;
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(banner).toContainText("45 years");
});

test("a vital sign is marked entered in error with a reason, sending the whole record and its version, and is kept", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const mine = OBS({
    id: "o-1",
    version: 2,
    range: { low: 60, high: 100 },
    flag: "normal",
  });
  let rows: unknown[] = [mine];
  const sent: Json[] = [];
  let answer = 200;
  await page.route("**/api/proxy/api/patients/*/observations/o-1", (route) => {
    sent.push(route.request().postDataJSON());
    if (answer === 200)
      rows = [{ ...mine, version: 3, status: "entered-in-error" }];
    return json(route, answer, answer === 200 ? rows[0] : { errors: ["x"] });
  });
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: rows }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await section.getByRole("button", { name: "Mark entered in error" }).click();
  await axe(page);
  // A reason is needed, and nothing is sent without it.
  await section
    .getByRole("button", { name: "Confirm entered in error" })
    .click();
  await expect(
    section.getByText("Say why this entry was a mistake."),
  ).toBeVisible();
  expect(sent).toHaveLength(0);

  answer = 409;
  await section
    .getByLabel("Why this entry was a mistake")
    .fill("wrong patient");
  await section
    .getByRole("button", { name: "Confirm entered in error" })
    .click();
  await expect(section.getByText(/changed or was merged/)).toBeVisible();

  answer = 200;
  await section
    .getByRole("button", { name: "Confirm entered in error" })
    .click();
  await expect(
    section.getByText("Marked entered in error. It is kept, not deleted."),
  ).toBeVisible();
  expect(sent[1]).toEqual({
    observation: {
      code: "8867-4",
      value: 72,
      unit: "/min",
      range: { low: 60, high: 100 },
      effective_at: "2026-10-26T13:30:00.000000Z",
      status: "entered-in-error",
    },
    expected_version: 2,
    reason: "wrong patient",
  });
  await expect(section.getByText("Entered in error (1)")).toBeVisible();
  await expect(
    section.getByRole("button", { name: "Mark entered in error" }),
  ).toHaveCount(0);
});

test("correcting a vital loads it into the form, needs a reason, and sends a new version with the version it was made from", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const mine = OBS({
    id: "o-2",
    version: 1,
    value: 172,
    critical: { low: 40, high: 150 },
    // Seconds and a fraction: a correction of the value must not move or round the time (AG-4).
    effective_at: "2026-10-26T13:30:45.123456Z",
  });
  let rows: unknown[] = [mine];
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/patients/*/observations/o-2", (route) => {
    sent.push(route.request().postDataJSON());
    rows = [{ ...mine, version: 2, value: 72 }];
    return json(route, 200, rows[0]);
  });
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: rows }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await section.getByRole("button", { name: "Correct", exact: true }).click();
  await expect(section.getByLabel("Value (/min)")).toHaveValue("172");
  await expect(
    section.getByLabel("Measured at (site time, America/New_York)"),
  ).toHaveValue("2026-10-26T09:30");
  await axe(page);
  await section.getByLabel("Value (/min)").fill("72");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect(
    section.getByText("Say what you are correcting and why."),
  ).toBeVisible();
  expect(sent).toHaveLength(0);
  await section
    .getByLabel("Reason for this entry (needed for an old reading)")
    .fill("keyed 172 for 72");
  await section.getByRole("button", { name: "Save correction" }).click();
  await expect(
    section.getByText("Correction saved as a new version."),
  ).toBeVisible();
  expect(sent[0]).toEqual({
    observation: {
      code: "8867-4",
      value: 72,
      unit: "/min",
      critical: { low: 40, high: 150 },
      effective_at: "2026-10-26T13:30:45.123456Z",
      status: "final",
    },
    expected_version: 1,
    reason: "keyed 172 for 72",
  });
  await expect(section.getByText("version 2")).toBeVisible();
  await expect(
    section.getByRole("button", { name: "Record vital sign" }),
  ).toBeVisible();
});

test("editing a time the clock skips is refused, and one it repeats asks which", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "Europe/London" }),
  );
  const sent: Json[] = [];
  const mine = OBS({
    id: "o-3",
    version: 1,
    value: 72,
    effective_at: "2026-10-25T01:30:45.000000Z",
  });
  await page.route("**/api/proxy/api/patients/*/observations/o-3", (route) => {
    sent.push(route.request().postDataJSON());
    return json(route, 200, mine);
  });
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, { observations: [mine] }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  const save = section.getByRole("button", { name: "Save correction" });
  const at = section.getByLabel("Measured at (site time, Europe/London)");
  const which = section.getByLabel("Which of the two times");
  await section.getByRole("button", { name: "Correct", exact: true }).click();
  await section
    .getByLabel("Reason for this entry (needed for an old reading)")
    .fill("wrong time");
  // Not edited: the second 01:30 is kept, and nothing is asked.
  await expect(at).toHaveValue("2026-10-25T01:30");
  await expect(which).toHaveCount(0);
  await at.fill("2026-03-29T01:30");
  await save.click();
  await expect(section.getByText(/That time did not happen/)).toBeVisible();
  expect(sent).toHaveLength(0);
  await at.fill("2026-10-25T01:45");
  await expect(which).toBeVisible();
  await axe(page);
  await which.selectOption({ label: "01:45 (UTC+01:00)" });
  await save.click();
  await expect(
    section.getByText("Correction saved as a new version."),
  ).toBeVisible();
  expect((sent[0] as { observation: Json }).observation).toMatchObject({
    effective_at: "2026-10-25T00:45:00Z",
  });
});

test("a vital's history lists every version with its reason, keeps a retracted value visible, and says when it cannot be shown", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  let historyStatus = 200;
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        OBS({ id: "o-9", version: 3, value: 72, status: "entered-in-error" }),
        OBS({ id: "o-8", version: 2, value: 88 }),
      ],
    }),
  );
  await page.route(
    "**/api/proxy/api/patients/*/observations/o-9/versions",
    (route) =>
      json(route, 200, {
        versions: [
          OBS({
            id: "o-9",
            version: 1,
            value: 172,
            reason: "on arrival",
            author: "nurse-1",
          }),
          OBS({
            id: "o-9",
            version: 2,
            value: 72,
            reason: "keyed 172 for 72",
            author: "nurse-2",
          }),
          OBS({
            id: "o-9",
            version: 3,
            value: 72,
            status: "entered-in-error",
            reason: null,
            author: "dr-1",
          }),
        ],
      }),
  );
  await page.route(
    "**/api/proxy/api/patients/*/observations/o-8/versions",
    (route) => json(route, historyStatus, { detail: "x" }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });

  // The retracted entry's history still shows the value it replaced.
  await section.getByText("Entered in error (1)").click();
  await section.getByRole("button", { name: "History" }).nth(1).click();
  const list = section.getByRole("list", { name: "History" });
  await expect(list.getByRole("listitem")).toHaveCount(3);
  await expect(list.getByRole("listitem").nth(0)).toContainText("172 /min");
  await expect(list.getByRole("listitem").nth(0)).toContainText(
    "Reason: on arrival",
  );
  await expect(list.getByRole("listitem").nth(2)).toContainText(
    "entered in error",
  );
  await expect(list.getByRole("listitem").nth(2)).toContainText(
    "Reason: no reason given",
  );
  await axe(page);
  await section.getByRole("button", { name: "Hide history" }).click();
  await expect(list).toHaveCount(0);

  // Refused and failed loads say so in words.
  historyStatus = 403;
  await section.getByRole("button", { name: "History" }).first().click();
  await expect(
    section.getByText("The history is not shown to your role."),
  ).toBeVisible();
  await section.getByRole("button", { name: "Hide history" }).click();
  historyStatus = 500;
  await section.getByRole("button", { name: "History" }).first().click();
  await expect(
    section.getByText(
      "The history could not be loaded. The earlier versions still exist.",
    ),
  ).toBeVisible();
});

test("the vital signs trend lists every standing reading per vital, newest first, with a gap shown as its reason", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        OBS({
          id: "h1",
          value: 70,
          effective_at: "2026-10-26T12:00:00.000000Z",
        }),
        OBS({
          id: "h2",
          value: 130,
          range: { low: 60, high: 100 },
          flag: "high",
          effective_at: "2026-10-26T14:00:00.000000Z",
        }),
        OBS({
          id: "h3",
          value: null,
          unit: null,
          absent_reason: "declined",
          effective_at: "2026-10-26T13:00:00.000000Z",
        }),
        OBS({
          id: "h4",
          value: 999,
          status: "entered-in-error",
          effective_at: "2026-10-26T15:00:00.000000Z",
        }),
      ],
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await expect(section.getByRole("table")).toHaveCount(0);
  await section
    .getByRole("button", { name: "Show readings over time" })
    .click();
  const table = section.getByRole("table", { name: "Heart rate" });
  const rows = table.getByRole("row");
  await expect(rows).toHaveCount(4);
  await expect(rows.nth(1)).toContainText("130 /min");
  await expect(rows.nth(1)).toContainText("High");
  await expect(rows.nth(2)).toContainText("No value: declined");
  await expect(rows.nth(3)).toContainText("70 /min");
  await expect(rows.nth(3)).toContainText("Not assessed (no range given)");
  await expect(table).not.toContainText("999");
  await axe(page);
  await section
    .getByRole("button", { name: "Hide readings over time" })
    .click();
  await expect(section.getByRole("table")).toHaveCount(0);
});

test("the summary shows the allergies, the latest reading of each vital with its notice, and says what it does not show", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const problem = (id: string, title: string, certainty: string) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    record: {
      title,
      certainty,
      status: certainty === "refuted" ? "inactive" : "active",
    },
  });
  await page.route("**/api/proxy/api/patients/*/problems", (route) =>
    json(route, 200, {
      entries: [
        problem("p1", "asthma", "confirmed"),
        problem("p2", "angina", "provisional"),
        problem("p3", "gout", "refuted"),
      ],
      completeness: "whole",
      summary: { state: "active" },
    }),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        OBS({
          id: "old",
          value: 60,
          effective_at: "2026-10-25T13:30:00.000000Z",
        }),
        OBS({
          id: "new",
          value: 130,
          range: { low: 60, high: 100 },
          flag: "high",
          effective_at: "2026-10-26T13:30:00.000000Z",
          recorded_at: "2026-10-26T16:30:00.000000Z",
        }),
        OBS({
          id: "oops",
          value: 999,
          status: "entered-in-error",
          effective_at: "2026-10-26T15:00:00.000000Z",
        }),
      ],
      amendment_notices: { new: [{ notice: "pending" }] },
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}/summary`);
  const vitals = page.getByRole("region", { name: "Latest vital signs" });
  await expect(vitals.getByRole("listitem")).toHaveCount(1);
  await expect(vitals).toContainText("130 /min");
  await expect(vitals).toContainText("(13:30 UTC)");
  await expect(vitals).toContainText("late entry: written");
  await expect(vitals).toContainText("(16:30 UTC)");
  await expect(vitals).toContainText("3 hours after the measured time");
  await expect(vitals).toContainText(
    "The patient has asked for this record to be corrected",
  );
  await expect(vitals).not.toContainText("60 /min");
  await expect(vitals).not.toContainText("999");
  await expect(
    page.getByRole("region", { name: "Allergies and intolerances" }),
  ).toBeVisible();
  // What the system can hold and this page does not show is never called absent (AG-5).
  const elsewhere = page.getByRole("region", {
    name: "Not shown on this summary",
  });
  await expect(elsewhere).toContainText("Results and their sign-off");
  await expect(elsewhere).toContainText("Some may be recorded");
  // Conditions in relatives have a screen, so they are not in the list of those that have none (EH-15).
  await expect(
    elsewhere
      .getByRole("listitem")
      .filter({ hasText: "Conditions in relatives" }),
  ).toHaveCount(0);
  await expect(
    elsewhere.getByRole("link", { name: "Conditions in relatives" }),
  ).toHaveAttribute("href", `/en-001/patients/${ANN.id}`);
  // The problem list is on this page, so it is not named as missing from it.
  await expect(elsewhere).not.toContainText("Problems and diagnoses");
  const problems = page.getByRole("region", { name: "Problems and diagnoses" });
  await expect(problems.getByRole("listitem")).toHaveText([
    /^Confirmed: asthma · active/,
    /^Provisional \(a working diagnosis\): angina · active/,
  ]);
  await expect(problems).toContainText("Ruled out: 1");
  const notKept = page.getByRole("region", { name: "Not kept in this system" });
  await expect(notKept).toContainText("Active medications");
  await expect(notKept).not.toContainText("Results");
  await expect(page.getByText(/Nothing is held/)).toHaveCount(0);
  await axe(page);
});

test("the summary shows implants in place with their MRI status, flags those unsafe or not known, and never says none (OM-8)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const implant = (id: string, over: Record<string, unknown>) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    author: "dr",
    state: "stands",
    reason: null,
    from_merged_record: false,
    implant: {
      device: "dual-chamber pacemaker",
      site: "left chest",
      implanted_on: "2024-03-14",
      mri: "conditional",
      mri_conditions: "1.5 T only",
      source: "implant card",
      ...over,
    },
  });
  let answer: unknown = {
    implants: [
      implant("i-1", {}),
      implant("i-2", {
        device: "aneurysm clip",
        site: "brain",
        implanted_on: null,
        implanted_on_not_known_because: "fitted abroad",
        mri: "not-known",
        mri_conditions: null,
      }),
      implant("i-3", { device: "old stimulator", removed_on: "2026-01-01" }),
    ],
    summary: {
      state: "recorded",
      in_place: ["i-1", "i-2"],
      mri_unsafe_in_place: [],
      mri_not_known_in_place: ["i-2"],
    },
  };
  await page.route("**/api/proxy/api/patients/*/implants", (route) =>
    json(route, 200, answer),
  );
  await page.goto(`/en-001/patients/${ANN.id}/summary`);
  const section = page.getByRole("region", { name: "Implants" });
  await expect(section.getByRole("listitem")).toHaveCount(2);
  await expect(section).toContainText("MR Conditional: 1.5 T only");
  await expect(section).toContainText(
    "aneurysm clip · brain · date in not known · MRI safety not known",
  );
  await expect(section.getByRole("note")).toContainText(
    "MRI safety is not known",
  );
  await expect(section).not.toContainText("old stimulator");
  await expect(section).not.toContainText("implant card");
  await axe(page);

  answer = {
    implants: [],
    summary: {
      state: "none-recorded",
      in_place: [],
      mri_unsafe_in_place: [],
      mri_not_known_in_place: [],
    },
  };
  await page.reload();
  await expect(section).toContainText(
    "This does not mean the patient has none",
  );
  await expect(section.getByRole("note")).toHaveCount(0);
});

test("the emergency sheet shows the implants in place with their MRI status, below the refusals, and a failure there hides no refusal (OM-8)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/treatment-refusals", (route) =>
    json(route, 200, {
      summary: { state: "recorded" },
      refusals: [
        {
          id: "r1",
          from_merged_record: false,
          refusal: {
            treatment: "blood products",
            state: "stands",
            identity: "certain",
          },
        },
      ],
    }),
  );
  let status = 200;
  let answer: unknown = {
    implants: [
      {
        id: "i-1",
        patient_id: ANN.id,
        version: 1,
        author: "dr",
        state: "stands",
        reason: null,
        from_merged_record: false,
        implant: {
          device: "aneurysm clip",
          site: "brain",
          implanted_on: null,
          implanted_on_not_known_because: "fitted abroad",
          mri: "not-known",
          mri_conditions: null,
          source: "the patient",
        },
      },
    ],
    summary: {
      state: "recorded",
      in_place: ["i-1"],
      mri_unsafe_in_place: [],
      mri_not_known_in_place: ["i-1"],
    },
  };
  await page.route("**/api/proxy/api/patients/*/implants", (route) =>
    json(route, status, answer),
  );
  await page.goto(`/en-001/patients/${ANN.id}/emergency`);
  await expect(
    page.getByRole("heading", {
      name: "Emergency sheet: refusals of treatment and implants",
    }),
  ).toBeVisible();
  const section = page.getByRole("region", { name: "Implants" });
  await expect(section).toContainText(
    "aneurysm clip · brain · date in not known · MRI safety not known",
  );
  await expect(section.getByRole("note")).toContainText(
    "MRI safety is not known",
  );
  await expect(section.getByRole("note")).toHaveClass(/loud/);
  await expect(section).not.toContainText("the patient");
  await axe(page);

  status = 500;
  answer = {};
  await page.reload();
  await expect(section.getByRole("alert")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "blood products" }),
  ).toBeVisible();

  status = 200;
  answer = {
    implants: [],
    summary: {
      state: "none-recorded",
      in_place: [],
      mri_unsafe_in_place: [],
      mri_not_known_in_place: [],
    },
  };
  await page.reload();
  await expect(section).toContainText(
    "This does not mean the patient has none",
  );
});

test("the summary says so when vital signs are refused or fail, never that there are none", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 403, {}),
  );
  await page.goto(`/en-001/patients/${ANN.id}/summary`);
  const vitals = page.getByRole("region", { name: "Latest vital signs" });
  await expect(vitals).toContainText("not shown for your role or purpose");
  await expect(vitals).not.toContainText("No vital signs recorded");
});

test("a 500 that leaks internals shows the page's own words and none of the API's", async ({
  page,
}) => {
  const leak =
    "SELECT secret FROM patient_versions at /src/store.rs:42 panicked";
  await stubAllergies(page, { error: leak }, 500);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 500, { error: leak }),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 500, { error: leak }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByRole("alert").first()).toBeVisible();
  await expect(page.locator("body")).not.toContainText("SELECT");
  await expect(page.locator("body")).not.toContainText("store.rs");
  await axe(page);
});

test("a clinician sends a referral and takes a step; the service's list of next steps decides the buttons", async ({
  page,
}) => {
  const sent: {
    method: string;
    url: string;
    body: Json;
    key: string | null;
  }[] = [];
  const R = (state: string, version: number, next: unknown[]) => ({
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    version,
    author: "dr",
    recorded_at: "2026-10-21T09:00:00.000000Z",
    patient_id: ANN.id,
    state,
    referral: {
      recipient: "Cardiology <b>outpatients</b>",
      reason: "Chest pain",
      question: "Please assess",
      priority: "urgent",
    },
    next,
  });
  let list: unknown[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) => {
    const req = route.request();
    if (req.method() === "GET") return json(route, 200, { referrals: list });
    sent.push({
      method: "POST",
      url: req.url(),
      body: req.postDataJSON(),
      key: req.headers()["idempotency-key"] ?? null,
    });
    list = [
      R("requested", 1, [
        { event: "accept", by: "recipient", needs_note: false },
        { event: "request-cancel", by: "referrer", needs_note: true },
      ]),
    ];
    return json(route, 201, list[0]);
  });
  await page.route(
    "**/api/proxy/api/patients/*/referrals/*/events",
    (route) => {
      const req = route.request();
      sent.push({
        method: "POST",
        url: req.url(),
        body: req.postDataJSON(),
        key: null,
      });
      list = [R("cancel-requested", 2, [])];
      return json(route, 200, list[0]);
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByText("No referrals are recorded")).toBeVisible();

  await page.getByLabel("Sent to (service or clinician)").fill("Cardiology");
  await page.getByLabel("Reason", { exact: true }).fill("Chest pain");
  await page.getByLabel("Question").fill("Please assess");
  await page.getByLabel("Priority").selectOption("urgent");
  await page.getByRole("button", { name: "Send referral" }).click();
  await expect(page.getByText("Referral sent.")).toBeVisible();
  expect(sent[0]?.body).toEqual({
    referral: {
      recipient: "Cardiology",
      reason: "Chest pain",
      question: "Please assess",
      priority: "urgent",
    },
  });
  expect(sent[0]?.key).toMatch(/^[A-Za-z0-9._:-]{1,128}$/);
  // The referral's words are shown as text; the state is in words; the buttons are the service's list.
  await expect(page.getByText("Cardiology <b>outpatients</b>")).toBeVisible();
  await expect(page.getByText("Requested, not yet answered")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Accept/ })).toBeVisible();
  await axe(page);

  // A step that needs a note opens its field first and sends nothing until it is filled in.
  await page.getByRole("button", { name: /^Ask to cancel/ }).click();
  await expect(page.getByLabel("Note (needed for this step)")).toBeVisible();
  expect(sent).toHaveLength(1);
  await page.getByLabel("Note (needed for this step)").fill("No longer needed");
  await page
    .getByRole("button", { name: "Ask to cancel", exact: true })
    .click();
  await expect(page.getByText("Done.", { exact: true })).toBeVisible();
  expect(sent).toHaveLength(2);
  expect(sent[1]?.body).toEqual({
    event: "request-cancel",
    expected_version: 1,
    note: "No longer needed",
  });
  await expect(
    page.getByText("Cancellation requested, not yet confirmed"),
  ).toBeVisible();
  // An end-state-like list with no next steps offers no buttons.
  await expect(page.getByRole("button", { name: /^Accept/ })).toHaveCount(0);
});

// CQ-76: a merge hides no referral, and the surviving chart says which were made on the other record.
test("a referral from a merged record is marked, and its step is taken on the chart that is open", async ({
  page,
}) => {
  const R = (id: string, patient: string, recipient: string) => ({
    id,
    version: 1,
    author: "dr",
    recorded_at: "2026-10-21T09:00:00.000000Z",
    patient_id: patient,
    state: "requested",
    referral: {
      recipient,
      reason: "Chest pain",
      question: "Please assess",
      priority: "urgent",
    },
    next: [{ event: "accept", by: "recipient", needs_note: false }],
  });
  const theirs = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
  const stepped: string[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
    json(route, 200, {
      referrals: [
        R("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb", ANN.id, "Own clinic"),
        R(theirs, "dddddddd-dddd-4ddd-8ddd-dddddddddddd", "Their clinic"),
      ],
    }),
  );
  await page.route(
    "**/api/proxy/api/patients/*/referrals/*/events",
    (route) => {
      stepped.push(new URL(route.request().url()).pathname);
      return json(route, 200, R(theirs, ANN.id, "Their clinic"));
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const item = (name: string) =>
    page.getByRole("listitem").filter({ hasText: name });
  await expect(item("Their clinic")).toContainText("on a merged record");
  await expect(item("Own clinic")).toBeVisible();
  await expect(item("Own clinic")).not.toContainText("on a merged record");
  await axe(page);
  await item("Their clinic")
    .getByRole("button", { name: /^Accept/ })
    .click();
  await expect(page.getByText("Done.", { exact: true })).toBeVisible();
  expect(stepped).toEqual([
    `/api/proxy/api/patients/${ANN.id}/referrals/${theirs}/events`,
  ]);
});

test("a referral typed after a downtime carries when it was made and why it is late", async ({
  page,
}) => {
  const late_entry = {
    occurred_at: "2026-12-13T22:15:00.000000Z",
    source: "downtime",
  };
  const stored = {
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    version: 1,
    author: "dr",
    recorded_at: "2026-12-14T08:00:00.000000Z",
    patient_id: ANN.id,
    state: "requested",
    referral: {
      recipient: "Cardiology",
      reason: "Chest pain",
      question: "Please assess",
      priority: "urgent",
      late_entry,
    },
    next: [],
  };
  let sent: unknown = undefined;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { referrals: sent ? [stored] : [] });
    sent = route.request().postDataJSON();
    return json(route, 201, stored);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Referrals" });
  const late = section.getByLabel(
    "Recorded after it happened (for example, from paper after a downtime)",
  );
  const send = section.getByRole("button", { name: "Send referral" });
  await section.getByLabel("Sent to (service or clinician)").fill("Cardiology");
  await section.getByLabel("Reason", { exact: true }).fill("Chest pain");
  await section.getByLabel("Question").fill("Please assess");
  await section.getByLabel("Priority").selectOption("urgent");
  await late.check();
  // Ticked with no time: nothing is sent, and the page names the field.
  await send.click();
  await expect(section.getByRole("status")).toContainText("When it happened");
  expect(sent).toBeUndefined();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await send.click();
  await expect(section.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  expect(sent).toEqual({
    referral: {
      recipient: "Cardiology",
      reason: "Chest pain",
      question: "Please assess",
      priority: "urgent",
      late_entry: { occurred_at: "2026-12-13T22:15:00Z", source: "downtime" },
    },
  });
  await expect(late).not.toBeChecked();
});

test("a missed appointment needs a reason from the deployment's list, and says which; an old one says none was recorded", async ({
  page,
}) => {
  const sent: unknown[] = [];
  const R = (id: string, state: string, over: object) => ({
    id,
    version: 3,
    author: "dr",
    recorded_at: "2026-10-21T09:00:00.000000Z",
    patient_id: ANN.id,
    state,
    referral: {
      recipient: id,
      reason: "r",
      question: "q",
      priority: "routine",
    },
    next: [],
    ...over,
  });
  const offered = {
    next: [
      {
        event: "record-no-show",
        by: "recipient",
        needs_note: false,
        reasons: [
          { code: "unknown", words: "Unknown" },
          { code: "no-car", words: "Unable to drive to <b>hospital</b> $&" },
        ],
      },
    ],
  };
  let list = [
    R("Cardiology", "appointment-booked", offered),
    R("Dermatology", "no-show", { last_event: { event: "record-no-show" } }),
  ];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
    json(route, 200, { referrals: list }),
  );
  await page.route(
    "**/api/proxy/api/patients/*/referrals/*/events",
    (route) => {
      sent.push(route.request().postDataJSON());
      list = [
        R("Cardiology", "no-show", {
          last_event: {
            missed: {
              code: "no-car",
              words: "Unable to drive to <b>hospital</b> $&",
            },
          },
        }),
      ];
      return json(route, 200, list[0]);
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Referrals" });
  await expect(
    section.getByText("This does not mean the person chose not to come"),
  ).toBeVisible();
  await expect(section).toContainText("Appointment not attended");

  // Nothing is chosen beforehand, nothing is sent without a choice, and no note is asked for.
  await section.getByRole("button", { name: /^Record missed/ }).click();
  const choice = section.getByLabel("Why it was not attended (needed)");
  await expect(choice).toHaveValue("");
  await expect(section.getByLabel("Note (needed for this step)")).toHaveCount(
    0,
  );
  const record = section.getByRole("button", {
    name: "Record missed appointment",
    exact: true,
  });
  await record.click();
  expect(sent).toHaveLength(0);
  await axe(page);
  await choice.selectOption("no-car");
  await record.click();
  await expect(
    section.getByText("Why: Unable to drive to <b>hospital</b> $&"),
  ).toBeVisible();
  expect(sent).toEqual([
    { event: "record-no-show", expected_version: 3, reason: "no-car" },
  ]);
});

test("a referral shows its suspicion: draft pathway, not told, due days, overdue, open until an outcome", async ({
  page,
}) => {
  const RID = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
    json(route, 200, {
      referrals: [
        {
          id: RID,
          version: 1,
          author: "dr",
          recorded_at: "2026-11-09T09:00:00.000000Z",
          patient_id: ANN.id,
          state: "requested",
          referral: {
            recipient: "Colorectal clinic",
            reason: "Rectal bleeding",
            question: "Please assess",
            priority: "urgent",
          },
          next: [],
        },
      ],
    }),
  );
  await page.route(
    `**/api/proxy/api/patients/*/referrals/${RID}/suspicion`,
    (route) =>
      json(route, 200, {
        current: {
          version: 1,
          suspicion: {
            condition: "Suspected lower GI <i>cancer</i>",
            subtype: { scheme: "wales-primary-cancer-site", code: "03" },
            point_of_suspicion: "2026-11-09T09:30:00Z",
            patient_told: "not-told",
          },
          plan: {
            pathway: "suspected-cancer-wales",
            version: 2,
            title: "Suspected cancer (Wales, Single Cancer Pathway)",
            approved: false,
            latest_version: 2,
            clock_from: "point-of-suspicion",
            clock_start: "2026-11-09T09:30:00Z",
            time_zone: "Europe/London",
            priority: "urgent",
            instruction: null,
            targets: [
              {
                id: "diagnosis",
                text: "Diagnosed and staged",
                days: 28,
                due_on: "2026-12-07",
                overdue: true,
              },
              {
                id: "first-treatment",
                text: "First definitive treatment started",
                days: 62,
                due_on: "2027-01-10",
                overdue: false,
              },
            ],
            no_target_reason: null,
            subtype: {
              scheme: "wales-primary-cancer-site",
              title: "Primary cancer site",
              code: "03",
              name: "Lower GI",
            },
            rule_source: {
              author: "The maintainers",
              evidence: "The source listed as WNOP",
              evidence_on: "not-known",
              population: "People in Wales",
              limits: "A draft",
              predictive: "no",
              approved_by: null,
              approved_on: null,
            },
          },
        },
        versions: [],
        open: true,
        outcome: null,
        outcomes_in_error: [],
      }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  // The record's words are text, not markup.
  await expect(
    page.getByText("Suspected: Suspected lower GI <i>cancer</i>"),
  ).toBeVisible();
  await expect(
    page.getByText(/has NOT been told what is suspected/),
  ).toBeVisible();
  await expect(page.getByText(/This pathway is a draft/)).toBeVisible();
  // OM-1: where the version it was raised under comes from.
  await page.getByText("Where this rule comes from").click();
  await expect(page.getByText("suspected-cancer-wales@2")).toBeVisible();
  await expect(page.getByText("The source listed as WNOP")).toBeVisible();
  await expect(page.getByText("Nobody yet: it is a draft")).toBeVisible();
  await expect(
    page.getByText(
      "Primary cancer site: Lower GI (03, list wales-primary-cancer-site)",
    ),
  ).toBeVisible();
  await expect(
    page.getByText(/Target days \(Europe\/London days/),
  ).toBeVisible();
  await expect(
    page
      .getByRole("listitem")
      .filter({ hasText: "Diagnosed and staged: by 2026-12-07" })
      .last(),
  ).toContainText("overdue");
  await expect(
    page
      .getByRole("listitem")
      .filter({ hasText: "First definitive treatment started: by 2027-01-10" })
      .last(),
  ).not.toContainText("overdue");
  await expect(page.getByText(/^Open: no outcome is recorded/)).toBeVisible();
  await axe(page);
});

// XP-18: a device in another zone than the site.
test.describe("typed point of suspicion", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  // What a referral with no suspicion yet answers, and what is sent to record one.
  async function raising(page: Page, patient: unknown) {
    const RID = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    const sent: Json[] = [];
    let current: unknown = null;
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, patient),
    );
    await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
      json(route, 200, {
        referrals: [
          {
            id: RID,
            version: 1,
            author: "dr",
            recorded_at: "2026-11-09T09:00:00.000000Z",
            patient_id: ANN.id,
            state: "requested",
            referral: {
              recipient: "Colorectal clinic",
              reason: "Rectal bleeding",
              question: "Please assess",
              priority: "urgent",
            },
            next: [],
          },
        ],
      }),
    );
    const plan = {
      pathway: "suspected-cancer-wales",
      version: 2,
      title: "Suspected cancer (Wales, Single Cancer Pathway)",
      approved: false,
      latest_version: 2,
      clock_from: "point-of-suspicion",
      clock_start: "2026-11-09T09:30:00Z",
      time_zone: "UTC",
      priority: "urgent",
      instruction: null,
      targets: [],
      no_target_reason: null,
      subtype: null,
    };
    await page.route(
      `**/api/proxy/api/patients/*/referrals/${RID}/suspicion`,
      (route) => {
        const req = route.request();
        if (req.method() === "POST") {
          sent.push(req.postDataJSON());
          current = {
            version: 1,
            suspicion: (req.postDataJSON() as { suspicion: unknown }).suspicion,
            plan,
          };
          return json(route, 201, current);
        }
        return json(route, 200, {
          current,
          versions: [],
          open: current !== null,
          outcome: null,
          outcomes_in_error: [],
          pathways: [
            {
              id: "suspected-cancer-wales",
              version: 2,
              title: "Suspected cancer (Wales, Single Cancer Pathway)",
              approved_by: "Dr A",
              approved_on: "2026-11-18",
              source: {
                author: "The maintainers",
                evidence: "The source listed as WNOP",
                evidence_on: "not-known",
                population: "People in Wales",
                limits: "A draft",
                predictive: "no",
              },
              priority: "urgent",
              needs_agreement: false,
              band: [],
              factor: [],
              subtypes: {
                scheme: "wales-primary-cancer-site",
                title: "Primary cancer site",
                required: true,
                code: [
                  { code: "02", name: "Upper GI" },
                  { code: "03", name: "Lower GI" },
                ],
              },
            },
            {
              id: "dementia",
              version: 2,
              title: "Suspected dementia",
              approved_by: "",
              priority: "routine",
              needs_agreement: true,
              band: [],
              factor: [],
            },
          ],
        });
      },
    );
    return sent;
  }

  test("a clinician records a suspicion: the pathway's own choices are offered and nothing is defaulted", async ({
    page,
  }) => {
    const sent = await raising(page, {
      ...ANN,
      site_time_zone: "America/New_York",
    });
    await page.goto(`/en-001/patients/${ANN.id}`);
    await page.getByText("Record a suspicion on this referral").click();
    await page.getByLabel("Pathway").selectOption("suspected-cancer-wales");
    await expect(
      page.getByRole("option", { name: /Suspected dementia.*\(draft\)/ }),
    ).toHaveCount(1);
    await expect(
      page.getByRole("option", { name: /Suspected cancer.*\(draft\)/ }),
    ).toHaveCount(0);
    // OM-1: the pathway chosen says where it comes from, before the suspicion is recorded under it.
    const why = page.getByText("Where this rule comes from");
    await why.click();
    await expect(page.getByText("The source listed as WNOP")).toBeVisible();
    await expect(page.getByText("Dr A, 2026-11-18")).toBeVisible();
    // One whose service does not say shows nothing, not the last one's.
    await page.getByLabel("Pathway").selectOption("dementia");
    await expect(why).toHaveCount(0);
    await page.getByLabel("Pathway").selectOption("suspected-cancer-wales");
    await expect(page.getByLabel("Primary cancer site")).toBeVisible();
    await expect(
      page.getByText("Does the person agree to the referral?"),
    ).toHaveCount(0);
    await page
      .getByLabel("Suspected condition, in your words")
      .fill("Suspected lower GI cancer");
    await page
      .getByLabel("Point of suspicion (site time, America/New_York)")
      .fill("2026-11-09T09:30");
    await page.getByLabel("Raised by").selectOption("clinician");
    await page.getByLabel("Who or what, named").fill("Dr Gwen Hughes");
    await page.getByLabel("Grounds", { exact: true }).selectOption("criterion");
    await page.getByLabel("Grounds, in words").fill("NG12");
    await axe(page);
    // Whether the patient was told is never preselected: sending without it names what is missing.
    await page.getByRole("button", { name: "Record suspicion" }).click();
    await expect(
      page.getByText(
        /Not sent\. Still needed: whether the patient was told, the subtype\./,
      ),
    ).toBeVisible();
    expect(sent).toHaveLength(0);
    await page.getByLabel("No, not told").check();
    await page.getByLabel("Primary cancer site").selectOption("03");
    await page.getByRole("button", { name: "Record suspicion" }).click();
    await expect(
      page.getByText("Suspected: Suspected lower GI cancer"),
    ).toBeVisible();
    const body = sent[0] as { suspicion: Record<string, unknown> };
    expect(body.suspicion.pathway_version).toBe(2);
    expect(body.suspicion.patient_told).toBe("not-told");
    expect(body.suspicion.point_of_suspicion).toBe("2026-11-09T14:30:00Z");
    expect(body.suspicion.subtype).toEqual({
      scheme: "wales-primary-cancer-site",
      code: "03",
    });
    await expect(
      page.getByText(/has NOT been told what is suspected/),
    ).toBeVisible();
  });

  // HO-6: "Now" is the minute of sending, whatever the device's zone, and is all that can be chosen when the service
  // has no site zone set: nothing typed is sent, and the note says why.
  for (const [title, patient, zoned] of [
    ["with a site zone", { ...ANN, site_time_zone: "America/New_York" }, true],
    ["with no site zone set", { ...ANN, site_time_zone_set: false }, false],
  ] as const) {
    test(`a suspicion raised at Now carries the minute it was sent, ${title} (HO-6)`, async ({
      page,
    }) => {
      await page.clock.install({ time: new Date("2026-11-10T15:07:20Z") });
      const sent = await raising(page, patient);
      await page.goto(`/en-001/patients/${ANN.id}`);
      await page.getByText("Record a suspicion on this referral").click();
      await page.getByLabel("Pathway").selectOption("suspected-cancer-wales");
      await page
        .getByLabel("Suspected condition, in your words")
        .fill("Suspected lower GI cancer");
      const typed = page.getByLabel(
        "Point of suspicion (site time, America/New_York)",
      );
      if (zoned) await typed.fill("2026-11-09T09:30");
      else {
        await expect(typed).toHaveCount(0);
        await expect(
          page.getByText(/Point of suspicion: No time can be typed/),
        ).toBeVisible();
      }
      await page.getByLabel("Raised by").selectOption("clinician");
      await page.getByLabel("Who or what, named").fill("Dr Gwen Hughes");
      await page
        .getByLabel("Grounds", { exact: true })
        .selectOption("criterion");
      await page.getByLabel("Grounds, in words").fill("NG12");
      await page.getByLabel("No, not told").check();
      await page.getByLabel("Primary cancer site").selectOption("03");
      if (!zoned) {
        // Without Now there is no time at all, and nothing is sent.
        await page.getByRole("button", { name: "Record suspicion" }).click();
        await expect(page.getByText(/Not sent\./)).toBeVisible();
        expect(sent).toHaveLength(0);
      }
      // The one time input on the form: its "Now" box.
      await page
        .locator("form", {
          has: page.getByRole("button", { name: "Record suspicion" }),
        })
        .getByRole("checkbox", { name: /^Now/ })
        .check();
      if (zoned) await expect(typed).toBeDisabled();
      await page.getByRole("button", { name: "Record suspicion" }).click();
      await expect(
        page.getByText("Suspected: Suspected lower GI cancer"),
      ).toBeVisible();
      const body = sent[0] as { suspicion: Record<string, unknown> };
      // The minute of sending, not the time typed before Now was ticked.
      expect(body.suspicion.point_of_suspicion).toBe("2026-11-10T15:07:00Z");
    });
  }
});

test("a clinician records a suspicion's outcome, then marks it entered in error and it is open again", async ({
  page,
}) => {
  const RID = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
  const sent: { url: string; body: Json }[] = [];
  let outcome: unknown = null;
  let inError: unknown[] = [];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
    json(route, 200, {
      referrals: [
        {
          id: RID,
          version: 3,
          author: "dr",
          recorded_at: "2026-11-09T09:00:00.000000Z",
          patient_id: ANN.id,
          state: "declined",
          referral: {
            recipient: "Heart failure clinic",
            reason: "Breathless",
            question: "Assess",
            priority: "urgent",
          },
          next: [],
        },
      ],
    }),
  );
  await page.route(
    `**/api/proxy/api/patients/*/referrals/${RID}/suspicion`,
    (route) =>
      json(route, 200, {
        current: {
          version: 2,
          suspicion: {
            condition: "Suspected heart failure",
            point_of_suspicion: "2026-11-09T09:00:00Z",
            patient_told: "told",
          },
          plan: {
            pathway: "heart-failure",
            version: 1,
            title: "Suspected heart failure",
            approved: false,
            latest_version: 1,
            clock_from: "point-of-suspicion",
            clock_start: "2026-11-09T09:00:00Z",
            time_zone: "UTC",
            priority: "urgent",
            instruction: null,
            targets: [],
            no_target_reason: null,
            subtype: null,
          },
        },
        versions: [],
        open: outcome === null,
        outcome,
        outcomes_in_error: inError,
        pathways: [],
      }),
  );
  await page.route(
    `**/api/proxy/api/patients/*/referrals/${RID}/suspicion/outcome`,
    (route) => {
      const body = route.request().postDataJSON() as { outcome: unknown };
      sent.push({ url: "outcome", body: body as Json });
      outcome = {
        seq: 1,
        suspicion_version: 2,
        author: "dr",
        recorded_at: "2026-11-20T10:00:00.000000Z",
        outcome: body.outcome,
      };
      return json(route, 201, {});
    },
  );
  await page.route(
    `**/api/proxy/api/patients/*/referrals/${RID}/suspicion/outcome/entered-in-error`,
    (route) => {
      sent.push({ url: "error", body: route.request().postDataJSON() });
      inError = [
        {
          outcome,
          marked_by: "dr",
          marked_at: "2026-11-20T11:00:00.000000Z",
          reason: "wrong echo",
        },
      ];
      outcome = null;
      return json(route, 200, {});
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByText(/^Open: no outcome is recorded/)).toBeVisible();
  await page.getByText("Record the outcome").click();
  await page.getByLabel("Outcome", { exact: true }).selectOption("ruled-out");
  await page
    .getByLabel("What it rests on, or why it was withdrawn")
    .fill("Normal echocardiogram");
  await axe(page);
  await page.getByRole("button", { name: "Record outcome" }).click();
  await expect(page.getByText(/Still needed: who ruled it out/)).toBeVisible();
  expect(sent).toHaveLength(0);
  await page.getByLabel("Who ruled it out").fill("Dr Owen");
  await page.getByRole("button", { name: "Record outcome" }).click();
  await expect(page.getByText("Ruled out by Dr Owen")).toBeVisible();
  expect(sent[0]?.body).toEqual({
    outcome: {
      kind: "ruled-out",
      by: "Dr Owen",
      detail: "Normal echocardiogram",
    },
    expected_version: 2,
  });

  await page.getByText("This outcome was entered in error").click();
  await page.getByRole("button", { name: "Mark entered in error" }).click();
  await expect(page.getByText("Not sent. Give the reason.")).toBeVisible();
  await page.getByLabel("Why it was entered in error").fill("wrong echo");
  await page.getByRole("button", { name: "Mark entered in error" }).click();
  await expect(page.getByText(/^Open: no outcome is recorded/)).toBeVisible();
  await expect(
    page.getByText("Earlier outcomes entered in error: 1."),
  ).toBeVisible();
  expect(sent[1]?.body).toEqual({ seq: 1, reason: "wrong echo" });
  await axe(page);
});

// XP-18: a device in another zone than the site.
test.describe("typed point of suspicion, corrected", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  test("a clinician corrects a suspicion: the patient has now been told, with a reason", async ({
    page,
  }) => {
    const RID = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
    const sent: Json[] = [];
    let version = 1;
    let told = "not-told";
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
    );
    await page.route("**/api/proxy/api/patients/*/referrals", (route) =>
      json(route, 200, {
        referrals: [
          {
            id: RID,
            version: 1,
            author: "dr",
            recorded_at: "2026-11-09T09:00:00.000000Z",
            patient_id: ANN.id,
            state: "requested",
            referral: {
              recipient: "Memory service",
              reason: "Forgetting",
              question: "Assess",
              priority: "routine",
            },
            next: [],
          },
        ],
      }),
    );
    await page.route(
      `**/api/proxy/api/patients/*/referrals/${RID}/suspicion`,
      (route) => {
        const req = route.request();
        if (req.method() === "PUT") {
          sent.push(req.postDataJSON());
          version = 2;
          told = "told";
          return json(route, 200, {});
        }
        return json(route, 200, {
          current: {
            version,
            suspicion: {
              condition: "Suspected dementia",
              point_of_suspicion: "2026-11-09T09:00:00Z",
              source: "clinician",
              by: "Dr Rees",
              grounds: { kind: "judgement", detail: "memory" },
              patient_told: told,
              pathway: "dementia",
              pathway_version: 2,
              agreed: true,
            },
            plan: {
              pathway: "dementia",
              version: 2,
              title: "Suspected dementia",
              approved: false,
              latest_version: 2,
              clock_from: "point-of-suspicion",
              clock_start: "2026-11-09T09:00:00Z",
              time_zone: "UTC",
              priority: "routine",
              instruction: null,
              targets: [],
              no_target_reason: "No interval",
              subtype: null,
            },
          },
          versions: [],
          open: true,
          outcome: null,
          outcomes_in_error: [],
          pathways: [],
        });
      },
    );
    await page.goto(`/en-001/patients/${ANN.id}`);
    await expect(
      page.getByText(/has NOT been told what is suspected/),
    ).toBeVisible();
    await page.getByText("Correct this suspicion").click();
    await page.getByRole("button", { name: "Save correction" }).click();
    await expect(
      page.getByText("Not sent. Give the reason. Nothing was changed."),
    ).toBeVisible();
    expect(sent).toHaveLength(0);
    await expect(
      page.getByLabel("Point of suspicion (site time, America/New_York)"),
    ).toHaveValue("2026-11-09T04:00");
    await page.getByLabel("Yes, told").check();
    await page
      .getByLabel("Why it is corrected")
      .fill("Discussed in clinic today");
    await axe(page);
    await page.getByRole("button", { name: "Save correction" }).click();
    await expect(
      page.getByText("The patient has been told what is suspected."),
    ).toBeVisible();
    const body = sent[0] as unknown as {
      suspicion: Record<string, unknown>;
      expected_version: number;
      reason: string;
    };
    expect(body.expected_version).toBe(1);
    expect(body.reason).toBe("Discussed in clinic today");
    expect(body.suspicion.patient_told).toBe("told");
    expect(body.suspicion.agreed).toBe(true);
    expect(body.suspicion.point_of_suspicion).toBe("2026-11-09T09:00:00Z");

    // HO-6: corrected again with Now ticked, the point is the minute of sending.
    await page.clock.setFixedTime(new Date("2026-11-10T15:07:20Z"));
    await page.getByText("Correct this suspicion").click();
    const again = page.locator("form", {
      has: page.getByRole("button", { name: "Save correction" }),
    });
    await again.getByRole("checkbox", { name: /^Now/ }).check();
    await again.getByLabel("Why it is corrected").fill("Suspected only today");
    await again.getByRole("button", { name: "Save correction" }).click();
    await expect.poll(() => sent.length).toBe(2);
    expect(
      (sent[1] as unknown as { suspicion: Record<string, unknown> }).suspicion
        .point_of_suspicion,
    ).toBe("2026-11-10T15:07:00Z");
  });
});

test("a clinician adds a patient to their watch list with a reason; another's entry cannot be ended by them", async ({
  page,
}) => {
  const sent: { method: string; body: Json }[] = [];
  const other = {
    id: "f0f0f0f0-f0f0-4f0f-8f0f-f0f0f0f0f0f0",
    version: 1,
    owner: "nurse-sub",
    patient_id: ANN.id,
    since: "2026-11-01T09:00:00.000000Z",
    recorded_at: "2026-11-01T09:00:00.000000Z",
    state: "active",
    reason: "Falls risk <b>at home</b>",
    until: "2026-12-01",
    end_reason: null,
  };
  let entries: unknown[] = [other];
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/watch-list", (route) => {
    const req = route.request();
    if (req.method() === "GET") return json(route, 200, { entries });
    sent.push({ method: "POST", body: req.postDataJSON() });
    entries = [
      ...entries,
      {
        ...other,
        id: "a1a1a1a1-a1a1-4a1a-8a1a-a1a1a1a1a1a1",
        owner: "me",
        reason: "Raised troponin",
        until: null,
      },
    ];
    return json(route, 201, {});
  });
  await page.route("**/api/proxy/api/patients/*/watch-list/*", (route) => {
    sent.push({ method: "PUT", body: route.request().postDataJSON() });
    return json(route, 404, { error: "not found" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Watch lists" });
  await expect(
    section.getByText("Why: Falls risk <b>at home</b>"),
  ).toBeVisible();
  await expect(section.getByText(/until 2026-12-01/)).toBeVisible();
  await expect(
    section.getByText(/does not send results or messages/),
  ).toBeVisible();
  await section.getByRole("button", { name: "Add to my watch list" }).click();
  await expect(section.getByText("Not sent. Give the reason.")).toBeVisible();
  expect(sent).toHaveLength(0);
  await section.getByLabel("Why (needed)").fill("Raised troponin");
  await section.getByRole("button", { name: "Add to my watch list" }).click();
  await expect(section.getByText("Added to your watch list.")).toBeVisible();
  expect(sent[0]?.body).toEqual({ entry: { reason: "Raised troponin" } });
  await expect(section.getByText("Why: Raised troponin")).toBeVisible();
  await axe(page);

  // Ending another clinician's entry: the service refuses it, and the page says why.
  await section.getByRole("button", { name: "End this entry" }).first().click();
  await section.getByLabel("Why it ends (needed)").fill("No longer needed");
  await section.getByRole("button", { name: "End entry" }).click();
  await expect(
    section.getByText("Only the person who added an entry can end it."),
  ).toBeVisible();
  expect(sent[1]?.body).toEqual({
    expected_version: 1,
    end_reason: "No longer needed",
  });
});

test("a watch list entry added after a downtime carries when it was decided and why it is late", async ({
  page,
}) => {
  const entry = {
    id: "a1a1a1a1-a1a1-4a1a-8a1a-a1a1a1a1a1a1",
    version: 1,
    owner: "me",
    patient_id: ANN.id,
    since: "2026-12-14T08:00:00.000000Z",
    recorded_at: "2026-12-14T08:00:00.000000Z",
    state: "active",
    reason: "Raised troponin",
    until: null,
    end_reason: null,
    late_entry: {
      occurred_at: "2026-12-13T22:15:00.000000Z",
      source: "downtime",
    },
  };
  let sent: unknown = undefined;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/watch-list", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { entries: sent ? [entry] : [] });
    sent = route.request().postDataJSON();
    return json(route, 201, entry);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Watch lists" });
  const late = section.getByLabel(
    "Recorded after it happened (for example, from paper after a downtime)",
  );
  const add = section.getByRole("button", { name: "Add to my watch list" });
  await section.getByLabel("Why (needed)").fill("Raised troponin");
  await late.check();
  // Ticked with no time: nothing is sent, and the page names the field.
  await add.click();
  await expect(section.getByRole("status")).toContainText("When it happened");
  expect(sent).toBeUndefined();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await add.click();
  await expect(section.getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  expect(sent).toEqual({
    entry: {
      reason: "Raised troponin",
      late_entry: { occurred_at: "2026-12-13T22:15:00Z", source: "downtime" },
    },
  });
  await expect(late).not.toBeChecked();
});

const SKIN_FORMS = [1, 2].map((version) => ({
  id: "skin-check",
  version,
  title: "Skin check (example, not a clinical tool)",
  approved_by: "",
  approved_on: "",
  question: [
    { id: "intact", text: "Is the skin intact?", kind: "yes-no" },
    { id: "redness", text: "Is there redness?", kind: "yes-no" },
    ...(version === 2
      ? [
          {
            id: "where",
            text: "Where is the damage?",
            kind: "choice",
            choices: ["none", "heels"],
          },
        ]
      : []),
  ],
}));
const skinCheck = (over: object = {}) => ({
  id: "b1b1b1b1-b1b1-4b1b-8b1b-b1b1b1b1b1b1",
  patient_id: ANN.id,
  version: 1,
  author: "nurse-1",
  recorded_at: "2026-12-18T09:00:00.000000Z",
  form: {
    id: "skin-check",
    version: 2,
    title: "Skin check (example, not a clinical tool)",
    approved: false,
    approved_by: null,
    approved_on: null,
    latest_version: 2,
  },
  answers: [
    {
      question: "intact",
      text: "Is the skin intact?",
      value: false,
      absent_reason: null,
    },
    {
      question: "redness",
      text: "Is there redness?",
      value: null,
      absent_reason: "declined to be examined",
    },
    {
      question: "where",
      text: "Where is the damage?",
      value: "heels",
      absent_reason: null,
    },
  ],
  late_entry: null,
  entered_in_error: null,
  ...over,
});

test("an assessment asks every question with nothing chosen, and one recorded by mistake is marked and kept (WL-3, H-052)", async ({
  page,
}) => {
  const bodies: unknown[] = [];
  const keys: (string | undefined)[] = [];
  let marked: unknown = undefined;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const mistake = {
    author: "dr-2",
    recorded_at: "2026-12-18T10:00:00.000000Z",
    reason: "done on the wrong person",
  };
  await page.route("**/api/proxy/api/patients/*/assessments", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, {
        forms: SKIN_FORMS,
        assessments:
          bodies.length < 2
            ? []
            : [
                skinCheck(
                  marked ? { version: 2, entered_in_error: mistake } : {},
                ),
              ],
      });
    bodies.push(route.request().postDataJSON());
    keys.push(route.request().headers()["idempotency-key"]);
    // The first answer is lost.
    return bodies.length === 1
      ? route.abort("failed")
      : json(route, 201, skinCheck());
  });
  await page.route(
    "**/api/proxy/api/patients/*/assessments/*/entered-in-error",
    (route) => {
      marked = route.request().postDataJSON();
      return json(route, 200, skinCheck({ version: 2 }));
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Assessments" });
  await expect(section).toContainText(
    "That does not mean nobody has assessed them.",
  );
  // The newest version only.
  await expect(
    section.getByLabel("Form", { exact: true }).locator("option"),
  ).toHaveCount(2);
  await section.getByLabel("Form", { exact: true }).selectOption({ index: 1 });
  await expect(section).toContainText("no clinician has approved it");
  const save = section.getByRole("button", { name: "Save the assessment" });
  const asked = (name: string) => section.getByRole("group", { name });
  for (const radio of await section.getByRole("radio").all())
    await expect(radio).not.toBeChecked();
  await save.click();
  await expect(section.getByRole("status")).toContainText(
    "Is the skin intact?",
  );
  await asked("Is the skin intact?").getByLabel("No", { exact: true }).check();
  await asked("Is there redness?").getByLabel("No answer").check();
  await asked("Where is the damage?").getByLabel("heels").check();
  await save.click();
  await expect(section.getByRole("status")).toContainText(
    "Say why there is no answer: Is there redness?",
  );
  expect(bodies).toEqual([]);
  await asked("Is there redness?")
    .getByLabel("Why there is no answer (required)")
    .fill("declined to be examined");
  await axe(page);
  await save.click();
  // What was typed is still there after a lost answer, and the second press is the same request.
  await expect(section.getByRole("status")).not.toBeEmpty();
  await expect(asked("Where is the damage?").getByLabel("heels")).toBeChecked();
  await save.click();
  await expect(section.getByRole("status")).toContainText(
    "The assessment is saved.",
  );
  expect(bodies).toHaveLength(2);
  expect(bodies[1]).toEqual({
    assessment: {
      form: "skin-check",
      form_version: 2,
      answers: [
        { question: "intact", value: false },
        {
          question: "redness",
          value: null,
          absent_reason: "declined to be examined",
        },
        { question: "where", value: "heels" },
      ],
    },
  });
  expect(keys[0]).toBeTruthy();
  expect(keys[1]).toBe(keys[0]);
  await expect(section.getByRole("radio")).toHaveCount(0);

  // It is shown, then marked: kept, loud, and its answers behind a further step.
  const item = section.getByRole("listitem");
  await expect(item.getByTestId("assessment-answer")).toHaveText([
    "No",
    "Not answered: declined to be examined",
    "heels",
  ]);
  await item.getByRole("button", { name: "Entered in error" }).click();
  const mark = item.getByRole("button", { name: "Mark as entered in error" });
  await mark.click();
  expect(marked).toBeUndefined();
  await item
    .getByLabel("Why it was entered in error (required)")
    .fill("done on the wrong person");
  await mark.click();
  await expect(item).toContainText("Entered in error, marked by dr-2");
  expect(marked).toEqual({
    expected_version: 1,
    reason: "done on the wrong person",
  });
  await expect(item).toContainText("Do not use it.");
  await expect(item).toContainText("Why: done on the wrong person");
  await expect(item).toContainText("recorded by nurse-1");
  await expect(item.getByTestId("assessment-answer").first()).toBeHidden();
  await expect(item.getByRole("button")).toHaveCount(0);
  await item.getByText("Show what was recorded").click();
  await expect(item.getByTestId("assessment-answer").first()).toBeVisible();
  await axe(page);
});

test("an assessment is shown with the form version it was made on, and a look that failed is never none (WL-3, H-052)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let status = 200;
  await page.route("**/api/proxy/api/patients/*/assessments", (route) =>
    json(
      route,
      status,
      status === 200
        ? {
            forms: SKIN_FORMS,
            assessments: [
              skinCheck({
                patient_id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                form: {
                  ...skinCheck().form,
                  version: 1,
                  approved: true,
                  approved_by: "Dr Ada",
                  approved_on: "2026-11-09",
                },
                answers: skinCheck().answers.slice(0, 2),
                late_entry: {
                  occurred_at: "2026-12-13T22:15:00.000000Z",
                  source: "downtime",
                },
              }),
            ],
          }
        : {},
    ),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Assessments" });
  const item = section.getByRole("listitem");
  for (const words of [
    "form version 1",
    "The form has a newer version (2).",
    "Form approved by Dr Ada, 2026-11-09.",
    "on a merged record",
    "entered later: Written on paper during a downtime",
  ])
    await expect(item).toContainText(words);
  await expect(item).not.toContainText("Draft");
  await expect(item.getByTestId("assessment-answer")).toHaveCount(2);
  // Right to left, an English question still starts at the same side as its answer, so neither is read with another.
  await page.goto(`/ar-001/patients/${ANN.id}`);
  const arabic = page.locator("section[aria-labelledby=assess-h]");
  const rights = (part: string) =>
    arabic
      .locator(`dl ${part} bdi`)
      .evaluateAll((all) =>
        all.map((e) => Math.round(e.getBoundingClientRect().right)),
      );
  await expect(arabic.locator("dl dd bdi")).toHaveCount(2);
  const [questions, answered] = [await rights("dt"), await rights("dd")];
  expect(new Set([...questions, ...answered]).size).toBe(1);
  await page.goto(`/en-001/patients/${ANN.id}`);
  for (const [code, words] of [
    [403, "Assessments are not shown to you."],
    [500, "Assessments could not be loaded. There may be some."],
  ] as const) {
    status = code;
    await page.reload();
    await expect(section).toContainText(words);
    await expect(section.getByRole("listitem")).toHaveCount(0);
    await expect(section).not.toContainText("No assessment is recorded");
  }
});

test("a pain score is read with its scale, is never called not assessed, and one not given says why (PN-3, H-096)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const at = (hour: string) => `2026-12-18T${hour}:00:00.000000Z`;
  const score = (id: string, hour: string, over: object) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    author: "nurse-1",
    recorded_at: at(hour),
    site_zone: "UTC",
    code: "72514-3",
    effective_at: at(hour),
    status: "final",
    flag: null,
    ...over,
  });
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        score("b1b1b1b1-0000-4000-8000-000000000001", "09", {
          value: 0,
          unit: "{score}",
        }),
        score("b1b1b1b1-0000-4000-8000-000000000002", "10", {
          absent_reason: "unable-to-self-report",
        }),
      ],
      amendment_notices: {},
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  const scored = section.getByRole("listitem").filter({ hasText: "0/10" });
  await expect(scored).toContainText("Pain, 0 to 10, as the patient said");
  await expect(scored).toContainText("A score, with no normal range");
  await expect(scored).not.toContainText("Not assessed");
  await expect(
    section.getByRole("listitem").filter({ hasText: "unable to say" }),
  ).toContainText("No value: the patient was unable to say");
  // It can be read and not yet recorded here.
  await expect(section.getByLabel("Vital sign").locator("option")).toHaveCount(
    8,
  );
  await axe(page);

  // The newest says there is no score: the summary does not show the older one in its place.
  await page.goto(`/en-001/patients/${ANN.id}/summary`);
  const vitals = page.locator("section[aria-labelledby=sum-vitals-h]");
  await expect(vitals).toContainText("the patient was unable to say");
  await expect(vitals).not.toContainText("0/10");
});

test("a score taken after an intervention names the score before it, and the list shows both with the time between (PN-8, H-100)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      site_time_zone: "Europe/London",
      site_time_zone_set: true,
    }),
  );
  const score = (id: string, time: string, value: number, over: object = {}) =>
    OBS({
      id,
      code: "72514-3",
      unit: "{score}",
      value,
      effective_at: `2026-12-17T${time}:00.000000Z`,
      recorded_at: `2026-12-17T${time}:00.000000Z`,
      ...over,
    });
  const observations = [
    score("s2", "10:00", 6),
    score("s1", "08:00", 4),
    score("bad", "07:00", 9, { status: "entered-in-error" }),
    OBS({ id: "hr", effective_at: "2026-12-17T10:00:00.000000Z" }),
  ];
  const sent: { observation: Record<string, unknown> }[] = [];
  await page.route("**/api/proxy/api/patients/*/observations", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { observations, amendment_notices: {} });
    const body = route.request().postDataJSON() as (typeof sent)[number];
    sent.push(body);
    observations.unshift(
      score("s3", "11:15", 3, { reassesses: body.observation.reassesses }),
    );
    return json(route, 201, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const form = page.getByRole("region", { name: "Record a pain score" });
  const vitals = page.getByRole("region", { name: "Vital signs" });
  await form.getByLabel("3", { exact: true }).check();
  await form.getByLabel("Now (the time you send this)").uncheck();
  await form.getByLabel(/^When it happened/).fill("2026-12-17T11:15");
  const before = form.getByLabel("Score before the intervention");
  await expect(before).toHaveCount(0);
  await form.getByLabel("This score was taken after an intervention").check();

  // Only the scores that stand can be chosen, and none is chosen beforehand.
  await expect(before).toHaveValue("");
  await expect(before.locator("option")).toHaveCount(3);
  await expect(before).not.toContainText("9/10");
  await expect(before).not.toContainText("72");
  await axe(page);
  const check = form.getByRole("button", { name: "Check it" });
  await check.click();
  await expect(form.getByRole("status")).toContainText(
    "Choose the score before the intervention.",
  );
  await before.selectOption("s2");
  await check.click();
  await expect(form.getByRole("status")).toContainText(
    /^Time of the intervention: /,
  );
  expect(sent).toEqual([]);

  await form.getByLabel(/^Time of the intervention/).fill("2026-12-17T10:30");
  await check.click();
  const readBack = form.getByText("You are about to record:");
  await expect(readBack).toContainText(
    "Time of the intervention: 2026-12-17 10:30",
  );
  await expect(readBack).toContainText(
    "Time from the intervention to this score: 45 minutes",
  );
  await expect(readBack).toContainText("6/10");
  await axe(page);
  await form.getByRole("button", { name: "Record it" }).click();
  await expect(form.getByRole("status")).toContainText(
    "The pain score is recorded.",
  );
  expect(sent[0]!.observation).toMatchObject({
    value: 3,
    effective_at: "2026-12-17T11:15:00Z",
    reassesses: {
      observation_id: "s2",
      intervention_at: "2026-12-17T10:30:00Z",
    },
  });
  // The next score starts with no link.
  await expect(
    form.getByLabel("This score was taken after an intervention"),
  ).not.toBeChecked();

  // The list and the readings over time say what the new score follows.
  const follows =
    "Time from the intervention to this score: 45 minutes · Score before the intervention:";
  await expect(vitals.getByRole("listitem").first()).toContainText(follows);
  await vitals.getByRole("button", { name: "Show readings over time" }).click();
  const rows = vitals
    .getByRole("table", { name: "Pain, 0 to 10, as the patient said" })
    .getByRole("row");
  await expect(rows.nth(1)).toContainText(follows);
  await expect(rows.nth(2)).not.toContainText("intervention");
  await axe(page);
});

test("pain on two scales is two lists over time and never one, with a score that was not given shown as its reason (PN-7, H-095, H-096)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "Europe/London" }),
  );
  const score = (id: string, hour: number, over: object) =>
    OBS({
      id,
      code: "72514-3",
      unit: "{score}",
      effective_at: `2026-12-18T${hour}:00:00.000000Z`,
      ...over,
    });
  // The two scales take turns, so a list by time alone would run 6, 8, no score, 2, 3.
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        score("n1", 10, { value: 6 }),
        score("f1", 11, { code: "38221-8", value: 8 }),
        score("n2", 12, { value: null, unit: null, absent_reason: "asleep" }),
        score("f2", 13, { code: "38221-8", value: 2 }),
        score("n3", 14, { value: 3 }),
      ],
      amendment_notices: {},
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  await section
    .getByRole("button", { name: "Show readings over time" })
    .click();
  await expect(section.getByRole("table")).toHaveCount(2);
  const values = (name: string) =>
    section
      .getByRole("table", { name })
      .getByRole("row")
      .locator("td:nth-child(3)")
      .allInnerTexts();
  expect(await values("Pain, 0 to 10, as the patient said")).toEqual(
    ["3", "No value: the patient was asleep", "6"].map((t) =>
      expect.stringContaining(t),
    ),
  );
  // The page does not know the faces scale yet (PN-6), so that list is under its code.
  expect(await values("38221-8")).toEqual([
    expect.stringContaining("2"),
    expect.stringContaining("8"),
  ]);
  // Nothing is drawn, so no line can join them.
  await expect(section.locator("svg, canvas")).toHaveCount(0);
  await axe(page);
});

test("a vital sign that was recorded is not said beside the next one being typed, and a doubt stays (CQ-78, H-018)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      site_time_zone: "Europe/London",
      site_time_zone_set: true,
    }),
  );
  let lost = false;
  await page.route("**/api/proxy/api/patients/*/observations", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { observations: [], amendment_notices: {} });
    return lost ? route.abort("failed") : json(route, 201, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Vital signs" });
  const value = section.getByLabel(/^Value/);
  const said = section.getByRole("status");
  await value.fill("72");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  await expect(said).toHaveCount(1);
  // A field of another section does not take it away; one of this section does.
  await page
    .getByRole("region", { name: "Record a pain score" })
    .getByLabel("0: no pain")
    .check();
  await expect(said).toHaveCount(1);
  await value.fill("9");
  await expect(said).toHaveCount(0);

  // Not known whether it was saved: that stays while the next thing is typed.
  lost = true;
  await value.fill("95");
  await section.getByRole("button", { name: "Record vital sign" }).click();
  const doubt = "It is not known whether this was saved.";
  await expect(said).toContainText(doubt);
  await value.fill("96");
  await expect(said).toContainText(doubt);
});

test("a pain score is recorded by keyboard, with nothing chosen beforehand and the choice read back first (PN-4, H-096, H-098)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, {
      ...ANN,
      site_time_zone: "Europe/London",
      site_time_zone_set: true,
    }),
  );
  const sent: { body: unknown; key: string | undefined }[] = [];
  const answers = [0, 422, 201, 201];
  await page.route("**/api/proxy/api/patients/*/observations", (route) => {
    if (route.request().method() === "GET")
      return json(route, 200, { observations: [], amendment_notices: {} });
    sent.push({
      body: route.request().postDataJSON(),
      key: route.request().headers()["idempotency-key"],
    });
    const status = answers[sent.length - 1]!;
    return status === 0
      ? route.abort("failed")
      : json(
          route,
          status,
          status === 422 ? { errors: ["not at this time"] } : {},
        );
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Record a pain score" });
  const asked = section.getByRole("group", {
    name: "What number did the patient give?",
  });
  const radios = asked.getByRole("radio");
  await expect(radios).toHaveCount(15);
  for (const radio of await radios.all()) await expect(radio).not.toBeChecked();
  await axe(page);

  // Nothing chosen: nothing is read back, and nothing is sent.
  await section.getByRole("button", { name: "Check it" }).focus();
  await page.keyboard.press("Enter");
  await expect(section.getByRole("status")).toContainText(
    "Choose a number, or why there is none.",
  );

  await radios.first().focus();
  await page.keyboard.press("Space");
  await expect(asked.getByLabel("0: no pain")).toBeChecked();
  for (let i = 0; i < 6; i++) await page.keyboard.press("ArrowDown");
  await expect(asked.getByLabel("6", { exact: true })).toBeChecked();
  // Enter in the form checks it. A second Enter does not send what was not read.
  await page.keyboard.press("Enter");
  const readBack = section.getByText("You are about to record:");
  await expect(readBack).toContainText("Pain, 0 to 10, as the patient said: 6");
  await expect(readBack).toContainText("Now (the time you send this)");
  // The focus is on the words, so that they are read out and the next Enter presses nothing.
  await expect(
    section.getByRole("group", { name: "You are about to record:" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  expect(sent).toEqual([]);
  await axe(page);

  // The answer is lost: the choice stays, and the second sending is the same request.
  const record = section.getByRole("button", { name: "Record it" });
  await page.keyboard.press("Tab");
  await expect(record).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(section.getByRole("status")).toContainText(
    "It is not known whether this was saved.",
  );
  await expect(readBack).toBeVisible();
  await record.press("Enter");
  // A refusal says why and keeps the choice, which can be changed.
  await expect(section.getByRole("status")).toContainText("not at this time");
  expect(sent[1]).toEqual(sent[0]);
  expect(sent[0]!.key).toBeTruthy();
  expect(sent[0]!.body).toMatchObject({
    observation: {
      code: "72514-3",
      value: 6,
      unit: "{score}",
      status: "final",
    },
  });
  await section.getByRole("button", { name: "Change it" }).press("Enter");
  await expect(asked.getByLabel("6", { exact: true })).toBeChecked();

  await asked.getByLabel("No score: the patient was unable to say").focus();
  await page.keyboard.press("Space");
  await section.getByRole("button", { name: "Check it" }).press("Enter");
  await expect(readBack).toContainText(
    "No score: the patient was unable to say",
  );
  await record.press("Enter");
  await expect(section.getByRole("status")).toContainText(
    "The pain score is recorded.",
  );
  const stored = (sent[2]!.body as { observation: object }).observation;
  expect(stored).toMatchObject({ absent_reason: "unable-to-self-report" });
  expect(stored).not.toHaveProperty("value");
  // The form is empty again, so the last patient's answer is not the next one's.
  for (const radio of await radios.all()) await expect(radio).not.toBeChecked();

  // A time that was typed is read back on the site's clock, and sent as the instant.
  await asked.getByLabel("0: no pain").check();
  // "Recorded" was said of the last score: it does not stay beside the next one.
  await expect(section.getByRole("status")).toHaveCount(0);
  await section.getByLabel("Now (the time you send this)").uncheck();
  await section.getByLabel(/^When it happened/).fill("2026-07-01T09:30");
  await section
    .getByLabel("Reason for this entry (needed for an old reading)")
    .fill("from paper");
  await section.getByRole("button", { name: "Check it" }).click();
  await expect(readBack).toContainText("2026-07-01 09:30");
  await record.click();
  await expect(section.getByRole("status")).toContainText(
    "The pain score is recorded.",
  );
  expect(sent[3]!.body).toEqual({
    observation: {
      code: "72514-3",
      value: 0,
      unit: "{score}",
      effective_at: "2026-07-01T08:30:00Z",
      status: "final",
    },
    reason: "from paper",
  });
  expect(sent[3]!.key).not.toBe(sent[2]!.key);
});

// Each worklist: where it is read from, what one entry says, and the answer that holds it.
const LISTS: [path: string, shown: string | RegExp, answer: () => object][] = [
  [
    "tasks",
    "Triage the referral",
    () => ({
      team: "clinician",
      site_time_zone: "UTC",
      items: [
        {
          id: "33333333-3333-4333-8333-333333333333",
          patient_id: ANN.id,
          version: 1,
          rule: "triage",
          rule_version: 1,
          team: "clinician",
          status: "open",
          title: "Triage the referral",
          due_on: "2999-12-31",
          reminders: [],
          late_reminder: "send-once",
          source: { kind: "referral", id: "ref-1" },
          author: "rule:triage@1",
          recorded_at: "2000-01-01T00:00:00.000000Z",
          close_reason: null,
          cancelled_by: null,
          reminded_on: null,
        },
      ],
    }),
  ],
  [
    "referrals",
    /^Declined/,
    () => ({ items: [WORK()], site_time_zone: "America/New_York" }),
  ],
  [
    "watch-list",
    "Last day 2026-10-01",
    () => ({
      items: [],
      lapsed: [
        {
          id: "b2b2b2b2-b2b2-4b2b-8b2b-b2b2b2b2b2b2",
          version: 1,
          patient_id: ANN.id,
          since: "2026-09-01T09:00:00.000000Z",
          until: "2026-10-01",
        },
      ],
      lapsed_more: false,
    }),
  ],
  [
    "overdue-reviews",
    "Check was due by 2026-10-21",
    () => ({
      accountable_role: "on-duty-clinician",
      items: [
        {
          adjustment_id: "22222222-2222-4222-8222-222222222222",
          patient_id: ANN.id,
          version: 1,
          review_by: "2026-10-21",
          contact_held: false,
        },
      ],
    }),
  ],
  [
    "disclosure-reviews",
    "Due a look on 2026-12-01",
    () => ({
      items: [
        {
          disclosure_id: "33333333-3333-4333-8333-333333333333",
          patient_id: ANN.id,
          version: 1,
          review_on: "2026-12-01",
          told: "not-yet",
        },
      ],
    }),
  ],
  [
    "death-reports",
    "Reported 2026-10-21 09:00 UTC",
    () => ({
      accountable_role: "on-duty-clinician",
      site_time_zone: "UTC",
      items: [
        {
          assertion_id: "11111111-1111-4111-8111-111111111111",
          patient_id: ANN.id,
          version: 1,
          reported_at: "2026-10-21T09:00:00.000000Z",
        },
      ],
    }),
  ],
  [
    "admin/feed",
    "a planted reason",
    () => ({ refusals: [REFUSAL({ reasons: ["a planted reason"] })] }),
  ],
  [
    "admin/referral-queue",
    "a planted reason",
    () => ({
      entries: [
        {
          id: "77777777-7777-4777-8777-777777777777",
          received_at: "2026-10-21T09:00:00.000000Z",
          agent: "partner-1",
          kind: "no-id",
          referral_ref: null,
          event: null,
          reasons: ["a planted reason"],
        },
      ],
    }),
  ],
  [
    "admin/break-glass",
    "a planted reason",
    () => ({
      grants: [
        {
          id: "88888888-8888-4888-8888-888888888888",
          patient_id: ANN.id,
          subject: "dr-1",
          reason: "a planted reason",
          granted_at: "2026-10-21T09:00:00.000000Z",
          expires_at: "2026-10-21T13:00:00.000000Z",
          overdue: false,
        },
      ],
    }),
  ],
];
/** Where a list is read from, when that is not the page's own name. */
const LIST_API: Record<string, string> = {
  referrals: "referrals/worklist",
  "admin/feed": "feed/refusals",
  "admin/referral-queue": "referral-queue",
  "admin/break-glass": "break-glass/reviews",
};
for (const [path, shown, answer] of LISTS)
  test(`the ${path} list says when it was read, and stays when it cannot be read again (EC-12, H-016)`, async ({
    page,
  }) => {
    await page.clock.install();
    let status: number | null = 200;
    let reads = 0;
    const api = LIST_API[path] ?? path;
    await page.route(
      (url) => url.pathname.endsWith(`/api/proxy/api/${api}`),
      (route) => {
        reads++;
        return status === null
          ? route.abort("failed")
          : json(
              route,
              status,
              status === 200 ? { limit: 50, more: false, ...answer() } : {},
            );
      },
    );
    let healthReads = 0;
    await page.route("**/api/proxy/api/feed/health", (route) => {
      healthReads++;
      return json(route, 500, {});
    });
    await page.goto(`/en-001/${path}`);
    const main = page.getByRole("main");
    const entry = main.getByText(shown).first();
    await expect(entry).toBeVisible();
    await expect(main).toContainText("List read at");
    const before = reads;

    // Old: it says so and has not looked by itself.
    await page.clock.runFor(180_000);
    const alert = main.getByRole("alert");
    await expect(alert).toContainText("Read it again before you act on it.");
    expect(reads).toBe(before);
    await axe(page);

    // No answer: an empty page could be read as nothing to do, so the list stays and says it may be old.
    status = null;
    const again = main.getByRole("button", { name: "Read again" });
    await again.click();
    await expect(alert).toContainText("This list may not be current");
    await expect(entry).toBeVisible();

    status = 200;
    await again.click();
    await expect(alert).toHaveCount(0);
    await expect(main).toContainText("List read at");
    // The feed's health is above its list, and is read again with it: once on opening, and twice since.
    if (path === "admin/feed") await expect.poll(() => healthReads).toBe(3);

    if (path === "tasks") {
      // Another team's list that cannot be read is not the first team's under its name.
      status = null;
      await main.getByLabel("Team").selectOption("nurse");
      await expect(main.getByRole("status")).toBeVisible();
      await expect(entry).toHaveCount(0);
      await expect(again).toHaveCount(0);
      return;
    }
    // The reader may no longer see it: nothing of it stays.
    status = 403;
    await again.click();
    await expect(entry).toHaveCount(0);
    await expect(again).toHaveCount(0);
  });

for (const [path, , answer] of LISTS.filter(
  // A refused message is not yet about a patient.
  ([p]) => !["admin/feed", "admin/referral-queue"].includes(p),
))
  test(`the ${path} list says which entry is of a drill record (EC-10, H-033)`, async ({
    page,
  }) => {
    // Beside each entry, first a second one of a drill record, then one from a service that does not say.
    const beside = (rows: Json[]) =>
      rows.flatMap((row) => {
        const id = Object.keys(row)[0]!;
        return [
          { ...row, drill: false },
          { ...row, [id]: "d", drill: true },
          { ...row, [id]: "o" },
        ];
      });
    const given = answer() as {
      items: Json[];
      lapsed?: Json[];
      grants?: Json[];
    };
    const api = LIST_API[path] ?? path;
    await page.route(
      (url) => url.pathname.endsWith(`/api/proxy/api/${api}`),
      (route) =>
        json(route, 200, {
          limit: 50,
          more: false,
          ...given,
          items: beside(given.lapsed ?? given.items ?? []),
          ...(given.grants ? { grants: beside(given.grants) } : {}),
          ...(given.lapsed ? { lapsed: beside(given.lapsed) } : {}),
        }),
    );
    await page.goto(`/en-001/${path}`);
    const lists = page
      .getByRole("main")
      .getByRole("list")
      .filter({ has: page.getByRole("listitem") });
    await expect(lists).toHaveCount(given.lapsed ? 2 : 1);
    for (const list of await lists.all()) {
      const rows = list.getByRole("listitem");
      await expect(rows).toHaveCount(3);
      await expect(rows.nth(0)).not.toContainText("DRILL");
      await expect(rows.nth(1)).toContainText("DRILL — NOT A REAL PATIENT");
      await expect(rows.nth(2)).not.toContainText("DRILL");
    }
    await axe(page);
  });

for (const sheet of ["emergency", "summary"])
  test(`the ${sheet} page says when it was read, says when that is old, and keeps what it shows when it cannot be read again (EC-12)`, async ({
    page,
  }) => {
    await page.clock.install();
    let reads = 0;
    let treatment = "blood products";
    let patient: number | null = 200;
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) => {
      reads++;
      return patient === null
        ? route.abort("failed")
        : json(route, patient, patient === 200 ? ANN : {});
    });
    let refusals: number | null = 200;
    await page.route(
      "**/api/proxy/api/patients/*/treatment-refusals",
      (route) =>
        refusals === null
          ? route.abort("failed")
          : json(route, refusals, {
              summary: { state: "recorded" },
              refusals: [
                {
                  id: "r1",
                  from_merged_record: false,
                  refusal: {
                    kind: "advance",
                    treatment,
                    state: "stands",
                    identity: "certain",
                  },
                },
              ],
            }),
    );
    await page.goto(`/en-001/patients/${ANN.id}/${sheet}`);
    const main = page.getByRole("main");
    const again = main.getByRole("button", { name: "Read again" });
    await expect(main).toContainText("blood products");
    await expect(main).toContainText("Record read at");
    await page.clock.runFor(120_000);
    await expect(main).toContainText("Record read at");

    // Old: it says so, and has not looked by itself, because each look is an audited read.
    await page.clock.runFor(60_000);
    const old = main.getByRole("alert").filter({ hasText: "It was read at" });
    await expect(old).toContainText("Read it again before you act on it.");
    expect(reads).toBe(1);
    await axe(page);

    // No answer to the record, then to the list alone: what is on screen stays, and the page says it may be old.
    const failed = main
      .getByRole("alert")
      .filter({ hasText: "the latest check failed" });
    patient = null;
    await again.click();
    await expect(failed).toBeVisible();
    await expect(main).toContainText("blood products");
    patient = 200;
    await again.click();
    await expect(failed).toHaveCount(0);
    refusals = null;
    await again.click();
    await expect(failed).toBeVisible();
    await expect(main).toContainText("blood products");

    refusals = 200;
    treatment = "dialysis";
    await again.click();
    await expect(main).toContainText("dialysis");
    await expect(main).not.toContainText("blood products");
    await expect(main).toContainText("Record read at");
    await expect(failed).toHaveCount(0);

    // Access has ended: nothing of the record stays.
    patient = 403;
    await again.click();
    await expect(main).not.toContainText("dialysis");
    await expect(main).not.toContainText(ANN.patient.names[0]!.family!);
    await expect(again).toHaveCount(0);
  });

test("a list that is never answered stops loading and says it failed, and a write can be pressed again (CQ-77)", async ({
  page,
}) => {
  await page.clock.install();
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let answers = false;
  await page.route("**/api/proxy/api/patients/*/assessments", (route) =>
    answers
      ? json(route, 200, { forms: SKIN_FORMS.slice(0, 1), assessments: [] })
      : undefined,
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Assessments" });
  await expect(section).toContainText("Loading");
  await page.clock.runFor(46_000);
  await expect(section).toContainText("Assessments could not be loaded.");
  await expect(section).not.toContainText("Loading");

  answers = true;
  await page.reload();
  await section.getByLabel("Form", { exact: true }).selectOption({ index: 1 });
  for (const no of await section.getByLabel("No", { exact: true }).all())
    await no.check();
  answers = false;
  const save = section.getByRole("button", { name: "Save the assessment" });
  await save.click();
  await expect(save).toBeDisabled();
  await page.clock.runFor(46_000);
  // It may have been stored: what was typed stays, and the button can be pressed again with the same key.
  await expect(save).toBeEnabled();
  await expect(section.getByRole("status")).not.toBeEmpty();
  await expect(section.getByLabel("No", { exact: true }).first()).toBeChecked();
});

test("my watch list shows my own entries, with no reason, each linking to the record", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/watch-list", (route) =>
    json(route, 200, {
      items: [
        {
          id: "a1a1a1a1-a1a1-4a1a-8a1a-a1a1a1a1a1a1",
          version: 1,
          patient_id: ANN.id,
          since: "2026-11-01T09:00:00.000000Z",
          until: "2026-12-01",
        },
      ],
      limit: 200,
      more: false,
      lapsed: [
        {
          id: "b2b2b2b2-b2b2-4b2b-8b2b-b2b2b2b2b2b2",
          version: 1,
          patient_id: ANN.id,
          since: "2026-09-01T09:00:00.000000Z",
          until: "2026-10-01",
        },
      ],
      lapsed_more: false,
    }),
  );
  await page.goto("/en-001/watch-list");
  await expect(
    page.getByRole("heading", { name: "Lapsed, not yet closed" }),
  ).toBeVisible();
  await expect(page.getByText("Last day 2026-10-01")).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the record to close it" }),
  ).toHaveAttribute("href", `/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("heading", { name: "My watch list" }),
  ).toBeVisible();
  await expect(page.getByText("1 on your list.")).toBeVisible();
  await expect(page.getByText(/until 2026-12-01/)).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the record to see why" }),
  ).toHaveAttribute("href", `/en-001/patients/${ANN.id}`);
  await axe(page);
});

const QUEUED = (over: Record<string, unknown> = {}) => ({
  id: "55555555-5555-4555-8555-555555555555",
  received_at: "2026-10-21T09:00:12.000000Z",
  agent: "clinic-feed",
  kind: "unknown-id",
  referral_ref: "R-404",
  event: "outcome",
  reasons: ["no referral has the id R-404"],
  cleared: null,
  ...over,
});

test("an administrator reads an unmatched referral reply and clears it, by hand match only with a referral id", async ({
  page,
}) => {
  let open = [QUEUED()];
  const sent: { url: string; body: Json }[] = [];
  await page.route("**/api/proxy/api/referral-queue/count", (route) =>
    json(route, 200, { open: open.length }),
  );
  await page.route("**/api/proxy/api/referral-queue", (route) =>
    json(route, 200, {
      entries: open,
      limit: 50,
      more: false,
      site_time_zone: "America/New_York",
    }),
  );
  await page.route("**/api/proxy/api/referral-queue/*", (route) =>
    json(route, 200, {
      ...QUEUED(),
      note: "Seen, booked for March",
      message: "OBR|1||R-404\rOBX|1|TX|||Seen\r",
    }),
  );
  await page.route("**/api/proxy/api/referral-queue/*/clear", (route) => {
    sent.push({
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    open = [];
    return json(route, 200, QUEUED({ cleared: {} }));
  });
  await page.goto("/en-001/admin/referral-queue");
  await expect(page.getByText("1 waiting").first()).toBeVisible();
  await expect(page.getByText("no referral has the id R-404")).toBeVisible();
  await expect(page.getByText("received 2026-10-21 05:00 EDT")).toBeVisible();
  await expect(page.getByText("More are waiting")).toHaveCount(0);
  await axe(page);

  await page.getByRole("button", { name: "Show the message" }).click();
  await expect(page.getByText("Seen, booked for March")).toBeVisible();
  expect(await page.locator("pre").innerText()).toContain("\nOBX|1");
  await axe(page);

  // No reason, no request. A hand match needs the referral id as well.
  await page.getByRole("button", { name: "Clear this entry" }).click();
  await expect(
    page.getByText("Give a reason, and the referral id"),
  ).toBeVisible();
  await page.getByLabel("How was it dealt with?").selectOption("matched");
  await page.getByLabel("Reason (required)").fill("it is the Cardiology one");
  await page.getByRole("button", { name: "Clear this entry" }).click();
  expect(sent).toHaveLength(0);

  await page
    .getByLabel("Referral id (required for a hand match)")
    .fill("ref-9");
  await page.getByRole("button", { name: "Clear this entry" }).click();
  await expect(page.getByText("Entry cleared.")).toBeVisible();
  await expect(
    page.getByText("No unmatched referral replies are waiting."),
  ).toBeVisible();
  // The refusal was already on the page, so the check straight after the click proves little: this count does.
  expect(sent).toHaveLength(1);
  expect(sent[0].url).toContain("/55555555-5555-4555-8555-555555555555/clear");
  expect(sent[0].body).toEqual({
    how: "matched",
    referral_id: "ref-9",
    reason: "it is the Cardiology one",
  });
});

test("the unmatched referral queue says when it is cut short, and a refused role is told so", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/referral-queue/count", (route) =>
    json(route, 200, { open: 51 }),
  );
  await page.route("**/api/proxy/api/referral-queue", (route) =>
    json(route, 200, { entries: [QUEUED()], limit: 50, more: true }),
  );
  await page.goto("/en-001/admin/referral-queue");
  await expect(
    page.getByText("More are waiting, newer than these"),
  ).toBeVisible();
  // The navigation carries the count on the admin pages.
  await expect(
    page.getByRole("link", { name: /Unmatched referral replies/ }),
  ).toContainText("(51 waiting)");

  await page.unroute("**/api/proxy/api/referral-queue");
  await page.route("**/api/proxy/api/referral-queue", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.reload();
  await expect(page.getByText("Your role does not allow this.")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Show the message" }),
  ).toHaveCount(0);
});

const WORK = (over: Record<string, unknown> = {}) => ({
  referral_id: "66666666-6666-4666-8666-666666666666",
  patient_id: ANN.id,
  version: 3,
  state: "declined",
  why: "reply",
  recorded_at: "2026-10-21T09:00:12.000000Z",
  ...over,
});

test("a referrer sees the replies waiting for them, marks one seen with the version they saw, and a newer reply reloads the list", async ({
  page,
}) => {
  let items = [WORK()];
  const sent: Json[] = [];
  let status = 200;
  await page.route("**/api/proxy/api/referrals/worklist/count", (route) =>
    json(route, 200, { open: items.length }),
  );
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 200, {
      items,
      limit: 50,
      more: false,
      site_time_zone: "America/New_York",
    }),
  );
  await page.route("**/api/proxy/api/referrals/*/acknowledge", (route) => {
    sent.push(route.request().postDataJSON());
    if (status === 200) items = [];
    else items = [WORK({ version: 5, state: "completed" })];
    return json(route, status, { acknowledged: true });
  });
  await page.goto("/en-001/referrals");
  await expect(page.getByText("Declined · 2026-10-21 05:00 EDT")).toBeVisible();
  await expect(
    page.getByRole("link", { name: /Referral replies/ }),
  ).toContainText("(1 waiting)");
  await expect(
    page.getByRole("link", { name: "Open the patient" }),
  ).toHaveAttribute("href", new RegExp(`/patients/${ANN.id}$`));
  await axe(page);

  // A newer reply arrived meanwhile: 409, the list reloads and shows it.
  status = 409;
  await page.getByRole("button", { name: "Mark as seen" }).click();
  await expect(page.getByText("A newer reply arrived")).toBeVisible();
  await expect(page.getByText(/Completed, outcome received/)).toBeVisible();
  expect(sent[0]).toEqual({ version: 3 });

  status = 200;
  await page.getByRole("button", { name: "Mark as seen" }).click();
  await expect(page.getByText("Marked as seen.")).toBeVisible();
  await expect(page.getByText("No replies are waiting for you.")).toBeVisible();
  expect(sent[1]).toEqual({ version: 5 });
});

test("a referral that has gone quiet is listed without a Mark as seen button, and priorities with no waiting period are named", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/referrals/worklist/count", (route) =>
    json(route, 200, { open: 1 }),
  );
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 200, {
      items: [WORK({ state: "requested", why: "no-response", version: 1 })],
      limit: 50,
      more: false,
      untimed: { no_response: ["urgent"], no_outcome: ["routine", "urgent"] },
    }),
  );
  await page.goto("/en-001/referrals");
  await expect(page.getByText("No answer yet ·")).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark as seen" })).toHaveCount(
    0,
  );
  await expect(
    page.getByText("No waiting period is set for: Routine, Urgent."),
  ).toBeVisible();
});

// PC-4, hazard H-106: asking to cancel does not cancel, so the sender is told that nobody has confirmed it.
test("a cancellation nobody has confirmed is listed in those words and cannot be marked as seen", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/referrals/worklist/count", (route) =>
    json(route, 200, { open: 1 }),
  );
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 200, {
      items: [
        WORK({ state: "cancel-requested", why: "no-response", version: 2 }),
      ],
      limit: 50,
      more: false,
      untimed: { no_response: [], no_outcome: [] },
    }),
  );
  await page.goto("/en-001/referrals");
  await expect(
    page.getByText("Cancellation requested, not yet confirmed ·"),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark as seen" })).toHaveCount(
    0,
  );
});

test("a referral that ended with its suspicion open says so, and cannot be marked as seen (RS-3)", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/referrals/worklist/count", (route) =>
    json(route, 200, { open: 1 }),
  );
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 200, {
      items: [WORK({ state: "cancelled", why: "open-suspicion" })],
      limit: 50,
      more: false,
    }),
  );
  await page.goto("/en-001/referrals");
  await expect(
    page.getByText("Referral ended, suspicion still open ·"),
  ).toBeVisible();
  await expect(page.getByText("undefined")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Mark as seen" })).toHaveCount(
    0,
  );
  await axe(page);
});

test("the reply list says when it was cut short, and a role without one is told so", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/referrals/worklist/count", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 200, { items: [WORK()], limit: 50, more: true }),
  );
  await page.goto("/en-001/referrals");
  await expect(
    page.getByText("More are waiting, newer than these"),
  ).toBeVisible();
  await page.unroute("**/api/proxy/api/referrals/worklist");
  await page.route("**/api/proxy/api/referrals/worklist", (route) =>
    json(route, 403, { detail: "forbidden" }),
  );
  await page.reload();
  await expect(page.getByText("Your role does not allow this.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark as seen" })).toHaveCount(
    0,
  );
});

test("overdue checks list oldest first, name the owner, warn of a report of death and say when they are cut", async ({
  page,
}) => {
  const item = {
    adjustment_id: "22222222-2222-4222-8222-222222222222",
    patient_id: ANN.id,
    version: 1,
    review_by: "2026-10-21",
    contact_held: true,
  };
  await page.route("**/api/proxy/api/overdue-reviews", (route) =>
    json(route, 200, {
      items: [item],
      limit: 50,
      more: true,
      accountable_role: "on-duty-clinician",
    }),
  );
  await page.goto("/en-001/overdue-reviews");
  await expect(page.getByText("Check was due by 2026-10-21")).toBeVisible();
  await expect(
    page.getByText("The on-duty clinician owns this list"),
  ).toBeVisible();
  await expect(page.getByText("Showing the oldest 50")).toBeVisible();
  await expect(page.getByText("A report of this person's death")).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the patient" }),
  ).toHaveAttribute("href", new RegExp(`/patients/${ANN.id}#adjustments-h$`));
  await axe(page);
});

test("a role refused the overdue checks is told so, and it does not read as none overdue", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/overdue-reviews", (route) =>
    json(route, 403, {}),
  );
  await page.goto("/en-001/overdue-reviews");
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByText("No checks are overdue.")).toHaveCount(0);
});

test("disclosures due a look are listed with their day and link to the record, with no words (OM-4)", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/disclosure-reviews", (route) =>
    json(route, 200, {
      items: [
        {
          disclosure_id: "33333333-3333-4333-8333-333333333333",
          patient_id: ANN.id,
          version: 1,
          review_on: "2026-12-01",
          told: "not-yet",
        },
      ],
      limit: 50,
      more: true,
    }),
  );
  await page.goto("/en-001/disclosure-reviews");
  await expect(page.getByText("Due a look on 2026-12-01")).toBeVisible();
  await expect(page.getByRole("listitem")).toContainText("not told yet");
  await expect(page.getByText("Showing the oldest 50")).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the patient" }),
  ).toHaveAttribute("href", new RegExp(`/patients/${ANN.id}#disclosures-h$`));
  await axe(page);
});

test("anonymous aggregates show rounded counts, a suppressed one as not shown, and declare the reporting purpose (AR-1)", async ({
  page,
}) => {
  let purpose: string | null = null;
  await page.route("**/api/proxy/api/aggregates", (route) => {
    purpose = route.request().headers()["x-purpose-of-use"] ?? null;
    return json(route, 200, {
      measures: [
        { name: "patients-on-record", value: 12345 },
        {
          name: "break-glass-grants-last-12-months",
          value: null,
          reason: "suppressed: a small number could identify a person",
        },
        { name: "refused-requests-last-30-days", value: 0 },
      ],
      suppressed_below: 11,
      rounded_to: 5,
    });
  });
  await page.goto("/en-001/aggregates");
  const rows = page.getByRole("row");
  await expect(rows.filter({ hasText: "Patients on record" })).toContainText(
    "12,345",
  );
  await expect(
    rows.filter({ hasText: "Emergency access grants in the last 12 months" }),
  ).toContainText("Not shown (a small number)");
  await expect(
    rows.filter({ hasText: "Requests refused in the last 30 days" }),
  ).toContainText("0");
  await expect(
    page.getByText("Counts from 1 to 10 are not shown"),
  ).toBeVisible();
  expect(purpose).toBe("reporting");
  // The page declares its own purpose, so the staff purpose choice is not offered here.
  await expect(page.getByLabel("Purpose of use")).toHaveCount(0);
  await axe(page);
});

test("a role refused the aggregates is told so, and nothing reads as a count", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/aggregates", (route) =>
    json(route, 403, {}),
  );
  await page.goto("/en-001/aggregates");
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByRole("table")).toHaveCount(0);
});

test("a role refused the disclosures due a look is told so, and it does not read as none due", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/disclosure-reviews", (route) =>
    json(route, 403, {}),
  );
  await page.goto("/en-001/disclosure-reviews");
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByText("None are due a look.")).toHaveCount(0);
});

test("a team's tasks show what is due, overdue and reminded, link to the record, and close with a reason", async ({
  page,
}) => {
  const task = (id: string, over: Record<string, unknown> = {}) => ({
    id,
    version: 1,
    patient_id: ANN.id,
    rule: "abnormal-result-review",
    rule_version: 1,
    team: "clinician",
    status: "open",
    title: "An abnormal result needs a clinician's review",
    due_on: "2000-01-04",
    reminders: ["2000-01-03"],
    late_reminder: "send-once",
    source: { kind: "result", id: "r-1" },
    author: "rule:abnormal-result-review@1",
    recorded_at: "2000-01-01T00:00:00.000000Z",
    close_reason: null,
    cancelled_by: null,
    reminded_on: "2000-01-03",
    ...over,
  });
  let items = [
    task("33333333-3333-4333-8333-333333333333"),
    task("44444444-4444-4444-8444-444444444444", {
      due_on: "2999-12-31",
      reminded_on: null,
      title: "Triage the referral",
      source: { kind: "referral", id: "ref-1" },
    }),
  ];
  let closed: unknown = null;
  await page.route("**/api/proxy/api/tasks?team=clinician", (route) =>
    json(route, 200, {
      team: "clinician",
      items,
      limit: 200,
      more: false,
      site_time_zone: "UTC",
    }),
  );
  await page.route("**/api/proxy/api/tasks/*/close", async (route) => {
    closed = route.request().postDataJSON();
    items = items.slice(1);
    await json(route, 200, { ...items[0], status: "done", version: 2 });
  });
  await page.goto("/en-001/tasks");
  await expect(page.getByText("Overdue: it was due 2000-01-04")).toBeVisible();
  await expect(page.getByText("Reminded 2000-01-03")).toBeVisible();
  await expect(page.getByText("Due 2999-12-31")).toBeVisible();
  await expect(page.getByText("From a referral")).toBeVisible();
  const links = page.getByRole("link", { name: "Open the patient" });
  await expect(links.nth(0)).toHaveAttribute(
    "href",
    new RegExp(`/patients/${ANN.id}$`),
  );
  await expect(links.nth(1)).toHaveAttribute(
    "href",
    new RegExp(`/patients/${ANN.id}#referrals-h$`),
  );
  await axe(page);

  // A close needs a reason, then sends the version read.
  await page.getByRole("button", { name: "Close this task" }).first().click();
  await page.getByRole("button", { name: "Close the task" }).click();
  await expect(page.getByText("Say why the task is closed.")).toBeVisible();
  expect(closed).toBeNull();
  await page.getByLabel("Not needed: cancel it").check();
  await page.getByLabel("Why (required)").fill("seen in clinic");
  await page.getByRole("button", { name: "Close the task" }).click();
  await expect(page.getByRole("status")).toHaveText("Task closed.");
  expect(closed).toEqual({
    expected_version: 1,
    status: "cancelled",
    reason: "seen in clinic",
  });
  await expect(page.getByText("Overdue: it was due 2000-01-04")).toHaveCount(0);
  await axe(page);
});

test("a task says where its rule comes from, and what is not known about it (OM-1)", async ({
  page,
}) => {
  const task = (id: string, over: Record<string, unknown>) => ({
    id,
    version: 1,
    patient_id: ANN.id,
    rule: "abnormal-result-review",
    rule_version: 2,
    team: "clinician",
    status: "open",
    title: "Review",
    due_on: "2999-12-31",
    reminders: [],
    late_reminder: "send-once",
    source: { kind: "result", id: "r-1" },
    author: "rule:abnormal-result-review@2",
    recorded_at: "2000-01-01T00:00:00.000000Z",
    close_reason: null,
    cancelled_by: null,
    reminded_on: null,
    ...over,
  });
  const rule_source = {
    author: "The laboratory group",
    evidence: "not-known",
    evidence_on: "not-known",
    population: "Adults on a ward",
    limits: "Does not see a result with no flag",
    predictive: "no",
    approved_by: "Dr A",
    approved_on: "2026-11-18",
  };
  await page.route("**/api/proxy/api/tasks?team=clinician", (route) =>
    json(route, 200, {
      team: "clinician",
      items: [
        task("33333333-3333-4333-8333-333333333333", { rule_source }),
        task("44444444-4444-4444-8444-444444444444", {
          rule_source: {
            ...rule_source,
            approved_by: null,
            approved_on: null,
            predictive: "not-known",
          },
        }),
        task("55555555-5555-4555-8555-555555555555", { rule_source: null }),
        // An older service's answer: nothing is said about the rule.
        task("66666666-6666-4666-8666-666666666666", {}),
      ],
      limit: 200,
      more: false,
      site_time_zone: "UTC",
    }),
  );
  await page.goto("/en-001/tasks");
  const why = page.getByText("Where this rule comes from");
  await expect(why).toHaveCount(3);
  await expect(page.getByText("The laboratory group").first()).toBeHidden();
  for (const i of [0, 1, 2]) await why.nth(i).click();
  const items = page.getByRole("main").getByRole("listitem");
  const said = (i: number) =>
    items
      .nth(i)
      .locator("dl")
      .evaluate((dl) =>
        Array.from(dl.children, (c) => (c.textContent ?? "").trim()),
      );
  await expect(items.nth(0)).toContainText("abnormal-result-review@2");
  expect(await said(0)).toEqual([
    "Written by",
    "The laboratory group",
    "Evidence",
    "Not known",
    "Day of the evidence",
    "Not known",
    "Meant for",
    "Adults on a ward",
    "Known limits",
    "Does not see a result with no flag",
    "Predicts a risk",
    "No",
    "Approved by",
    "Dr A, 2026-11-18",
  ]);
  expect((await said(1)).slice(-4)).toEqual([
    "Predicts a risk",
    "Not known",
    "Approved by",
    "Nobody yet: it is a draft",
  ]);
  await expect(items.nth(2)).toContainText(
    "The service does not run this version of the rule now",
  );
  await expect(items.nth(2).locator("dl")).toHaveCount(0);
  await axe(page);
});

test("a team whose role the reader does not hold is told so, and it does not read as no tasks", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/tasks?team=*", (route) =>
    json(route, 403, {}),
  );
  await page.goto("/en-001/tasks");
  await expect(page.getByRole("status")).toHaveText(
    "This list is for staff who hold the clinician role. Choose a team whose role you hold.",
  );
  await expect(page.getByText("No open tasks for this team.")).toHaveCount(0);
});

test("reports of a death list oldest first, name who is accountable and say when they are cut", async ({
  page,
}) => {
  const item = {
    assertion_id: "11111111-1111-4111-8111-111111111111",
    patient_id: ANN.id,
    version: 1,
    reported_at: "2026-10-21T09:00:00.000000Z",
  };
  await page.route("**/api/proxy/api/death-reports/count", (route) =>
    json(route, 200, { open: 51 }),
  );
  await page.route("**/api/proxy/api/death-reports", (route) =>
    json(route, 200, {
      items: [item],
      limit: 50,
      more: true,
      accountable_role: "on-duty-clinician",
      site_time_zone: "UTC",
    }),
  );
  await page.goto("/en-001/death-reports");
  await expect(page.getByText("Reported 2026-10-21 09:00 UTC")).toBeVisible();
  await expect(
    page.getByRole("link", { name: /Reports of death/ }),
  ).toContainText("(51 waiting)");
  await expect(
    page.getByText("The on-duty clinician is accountable"),
  ).toBeVisible();
  await expect(page.getByText("Showing the oldest 50")).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Open the patient" }),
  ).toHaveAttribute("href", new RegExp(`/patients/${ANN.id}$`));
  await axe(page);
});

test("a role refused the list of reports is told so, and it does not read as none waiting", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/death-reports/count", (route) =>
    json(route, 403, {}),
  );
  await page.route("**/api/proxy/api/death-reports", (route) =>
    json(route, 403, {}),
  );
  await page.goto("/en-001/death-reports");
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByText("No reports of death are waiting.")).toHaveCount(
    0,
  );
});

// TH-1 point 7: the user's own zoom and text spacing are never overridden. At 320 CSS px wide (400 % zoom of a
// 1280 px window, WCAG 1.4.10) no page scrolls sideways; with WCAG 1.4.12's text spacing the banner, the allergy line,
// the warning and the theme control lose nothing.
const SPACING = `* { line-height: 1.5 !important; letter-spacing: 0.12em !important; word-spacing: 0.16em !important; }
p { margin-block-end: 2em !important; }`;

test.describe("zoom and text spacing", () => {
  test.use({ bypassCSP: true });

  // RV-44: one long German heading pushed the whole record sideways, with the fonts of some machines only. Wider text
  // spacing (WCAG 1.4.12) makes it do so on every machine.
  test("at 320 px wide a long heading wraps and the German record does not scroll sideways (RV-44)", async ({
    page,
  }) => {
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, ANN),
    );
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto(`/de-001/patients/${ANN.id}`);
    await expect(
      page.getByRole("heading", { name: DE.resTitle, exact: true }),
    ).toBeVisible();
    await page.addStyleTag({ content: SPACING });
    const out = await page.evaluate(() => {
      const width = document.documentElement.clientWidth;
      return {
        headings: [...document.querySelectorAll("h1, h2, h3")]
          .filter((e) => {
            const range = document.createRange();
            range.selectNodeContents(e);
            return range.getBoundingClientRect().right > width + 1;
          })
          .map((e) => e.textContent?.trim()),
        sideways: Math.max(0, document.documentElement.scrollWidth - width - 1),
      };
    });
    expect(out).toEqual({ headings: [], sideways: 0 });
  });

  test("at 320 px wide no page scrolls sideways, and with WCAG text spacing nothing is cut off", async ({
    page,
  }) => {
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, ANN),
    );
    await stubAllergies(page, {
      allergies: [],
      statement: null,
      summary: {
        state: "active",
        items: [
          { substance: "Penicillin", criticality: "high" },
          { substance: "Latex", criticality: null },
        ],
      },
    });
    await page.setViewportSize({ width: 320, height: 640 });
    for (const path of [
      "/en-001",
      `/en-001/patients/${ANN.id}`,
      "/en-001/privacy",
      "/en-001/path-to-production",
    ]) {
      await page.goto(path);
      const [scroll, client] = await page.evaluate(() => [
        document.documentElement.scrollWidth,
        document.documentElement.clientWidth,
      ]);
      expect(scroll, `${path} scrolls sideways at 320 px`).toBeLessThanOrEqual(
        client + 1,
      );
    }

    await page.goto(`/en-001/patients/${ANN.id}`);
    await page.addStyleTag({ content: SPACING });
    const banner = page.getByRole("region", { name: "Patient banner" });
    await expect(banner.locator("p.allergies")).toHaveText(
      "Allergies: Penicillin (high risk), Latex",
    );
    const cut = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          "[aria-label='Patient banner'] p, p.notice, label.theme, header.site",
        ),
      ]
        .filter(
          (e) =>
            e.scrollWidth > e.clientWidth + 1 ||
            (getComputedStyle(e).overflowY !== "visible" &&
              e.scrollHeight > e.clientHeight + 1),
        )
        .map((e) => e.outerHTML.slice(0, 80)),
    );
    // Say which child sticks out, so a failure on another machine's fonts explains itself.
    const sticking = await page.evaluate(() => {
      const header = document.querySelector("header.site");
      if (!header) return [];
      const right = header.getBoundingClientRect().right;
      return [...header.querySelectorAll("*")]
        .filter((e) => e.getBoundingClientRect().right > right + 1)
        .map(
          (e) =>
            `${e.tagName} ${Math.round(e.getBoundingClientRect().right - right)}px: ${(e.textContent ?? "").trim().slice(0, 30)}`,
        );
    });
    expect(
      cut,
      `text cut off with WCAG text spacing; past the header: ${sticking.join(" | ")}`,
    ).toEqual([]);
    const [scroll, client] = await page.evaluate(() => [
      document.documentElement.scrollWidth,
      document.documentElement.clientWidth,
    ]);
    expect(scroll).toBeLessThanOrEqual(client + 1);
  });
});

// XP-3, H-070: on a small or zoomed screen the banner scrolls with the page, so that it does not cover it, and a strip
// with the identity and the allergies stays. On a large screen the banner itself stays and there is no strip.
const CROWDED = {
  ...ANN,
  drill: true,
  patient: {
    ...ANN.patient,
    names: [
      {
        family: "Featherstonehaugh-Cholmondeley-Wriothesley",
        given: ["Wilhelmina", "Alexandrina", "Ermintrude"],
      },
    ],
    temporary_identity: true,
  },
};
const MANY = [
  "Penicillin",
  "Latex",
  "Trimethoprim",
  "Peanut",
  "Adhesive dressings",
  "Chlorhexidine",
  "Ibuprofen",
  "Iodinated contrast",
].map((substance, i) => ({
  substance,
  // Two high, one whose risk was not stated (named as the high ones are), and the rest low.
  criticality: i < 2 ? "high" : i === 2 ? null : "low",
}));
// The longest strip: no risk was stated for any, so every one is named.
const UNSTATED = MANY.map(({ substance }) => ({
  substance,
  criticality: substance === "Penicillin" ? "high" : null,
}));

for (const [what, record, items, most] of [
  ["an ordinary record", ANN, MANY.slice(0, 2), 25],
  // Fonts differ between machines by a line or two, so the limit leaves room: what it holds is half of the screen.
  ["a crowded record", CROWDED, MANY, 50],
  ["a crowded record with no risk stated", CROWDED, UNSTATED, 60],
] as const) {
  test(`a small screen keeps identity and allergies in sight and the page usable: ${what}`, async ({
    page,
  }) => {
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, record),
    );
    await page.route("**/api/proxy/api/patients/*/death", (route) =>
      json(
        route,
        200,
        items.length > 2
          ? {
              answer: "asserted",
              status: "reported",
              confirmed: false,
              occurred: "2026-10-12",
              dates_differ: false,
              holds_contact: true,
            }
          : { answer: "not-asserted", reason: "no assertion stands" },
      ),
    );
    await stubAllergies(page, {
      allergies: [],
      statement: null,
      summary: { state: "active", items },
    });
    // As the API answers for a record with none: the line says so in the banner and stays out of the strip.
    await page.route(
      "**/api/proxy/api/patients/*/treatment-refusals",
      (route) =>
        json(route, 200, { refusals: [], summary: { state: "none-recorded" } }),
    );
    const banner = page.getByRole("region", { name: "Patient banner" });
    const strip = page.locator(".banner-strip");
    // A phone, an iPhone SE, a phone on its side; the share of the height the strip may take.
    for (const [width, height, share] of [
      [320, 640, most],
      [320, 568, most],
      [640, 320, most],
    ] as const) {
      await page.setViewportSize({ width, height });
      await page.goto(`/en-001/patients/${ANN.id}`);
      await expect(strip).toContainText("Allergies: Penicillin (high risk)");
      await page.evaluate(() =>
        window.scrollTo(0, document.documentElement.scrollHeight),
      );
      const size = `${width} by ${height}`;
      await expect(banner, size).not.toBeInViewport();
      const box = await strip.boundingBox();
      expect(box?.y, `${size}: the strip is in sight`).toBe(0);
      expect(
        Math.round((100 * (box?.height ?? Infinity)) / height),
        `${size}: percent of the height`,
      ).toBeLessThanOrEqual(share);
      // Whole: every letter of the name, the birth date and the number, and nothing cut.
      const name = record.patient.names[0];
      for (const words of [
        `${name?.family.toUpperCase()}, ${name?.given.join(" ")}`,
        "1980-03-14",
        "943 476 5919",
        ...(items.length > 2
          ? ["DRILL", "REPORTED as having died", "TEMPORARY IDENTITY"]
          : []),
        ...(items === MANY ? ["+5"] : items.map((i) => i.substance)),
      ]) {
        await expect(strip, size).toContainText(words);
      }
      expect(
        await strip.evaluate((e) =>
          [e, ...e.querySelectorAll("*")].some(
            (x) =>
              x.scrollWidth > x.clientWidth + 1 &&
              getComputedStyle(x).display !== "inline",
          ),
        ),
        `${size}: cut off`,
      ).toBe(false);
      // The last control and the form's button can be pressed, and a focused field is not under the strip.
      await page.getByRole("button", { name: "Save changes" }).click({
        trial: true,
      });
      const field = page.getByLabel("Family name").first();
      await field.focus();
      // Polled: WebKit scrolls to what has the focus a moment later.
      await expect
        .poll(
          () =>
            field.evaluate((e) => {
              const s = document.querySelector(".banner-strip");
              const at = e.getBoundingClientRect();
              return (
                at.top >= (s?.getBoundingClientRect().bottom ?? 0) - 1 &&
                at.top < window.innerHeight
              );
            }),
          { message: `${size}: the focused field is in sight`, timeout: 3000 },
        )
        .toBe(true);
      // A heading that is jumped to (a link to the needs section does) is not under the strip either.
      const clear = await page.evaluate(() => {
        const heading = document.getElementById("adjustments-h");
        heading?.scrollIntoView({ block: "start" });
        const strip = document.querySelector(".banner-strip");
        return (
          (heading?.getBoundingClientRect().top ?? -1) -
          (strip?.getBoundingClientRect().bottom ?? 0)
        );
      });
      expect(
        clear,
        `${size}: px between the strip and a heading`,
      ).toBeGreaterThanOrEqual(0);
    }
    await axe(page);

    await page.setViewportSize({ width: 1280, height: 720 });
    await expect(strip).toBeHidden();
    await page.evaluate(() =>
      window.scrollTo(0, document.documentElement.scrollHeight),
    );
    await expect(banner).toBeInViewport();
  });
}

test("on a narrow window a search result is a card that says what each value is, in the same order", async ({
  page,
}) => {
  await page.route("**/api/proxy/api/patients?**", (route) =>
    json(route, 200, { results: [ANN], limit: 50 }),
  );
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smi");
  await page.getByRole("button", { name: "Search" }).click();
  const row = page.getByRole("row").nth(1);
  const cells = row.getByRole("cell");
  // Still a table, and a cell's name is its value alone: the column's head is there for a screen reader.
  await expect(page.getByRole("columnheader")).toHaveCount(4);
  await expect(cells).toHaveCount(4);
  await expect(cells.nth(1)).toHaveAccessibleName("1980-03-14");
  const seen = await cells.evaluateAll((all) =>
    all.map((e) => ({
      label: getComputedStyle(e, "::before").content,
      top: Math.round(e.getBoundingClientRect().top),
    })),
  );
  expect(seen[0]?.label).toContain("Family name");
  expect(seen[1]?.label).toContain("Birth date");
  expect(seen[2]?.label).toContain("National health number");
  expect(seen.map((s) => s.top)).toEqual(
    [...seen.map((s) => s.top)].sort((a, b) => a - b),
  );
  expect(new Set(seen.map((s) => s.top)).size).toBe(4);
  await page.setViewportSize({ width: 1280, height: 720 });
  expect(
    await cells.nth(1).evaluate((e) => getComputedStyle(e, "::before").content),
  ).toBe("none");
});

// CQ-48: the service sends "UTC" when nobody set a zone. Nothing typed may then be read as UTC.
test.describe("with no site time zone set, no time can be typed", () => {
  test.use({ timezoneId: "Pacific/Auckland" });
  const NO_ZONE = { ...ANN, site_time_zone_set: false };
  const note = /no site time zone set/;

  test("vital signs: a new entry takes only Now, and a correction keeps the instant it has", async ({
    page,
  }) => {
    await page.clock.install({ time: new Date("2026-12-05T10:00:20Z") });
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, NO_ZONE),
    );
    const mine = OBS({ id: "o-3", version: 1 });
    const sent: Json[] = [];
    await page.route(
      "**/api/proxy/api/patients/*/observations/o-3",
      (route) => {
        sent.push(route.request().postDataJSON());
        return json(route, 200, mine);
      },
    );
    await page.route("**/api/proxy/api/patients/*/observations", (route) => {
      if (route.request().method() === "POST") {
        sent.push(route.request().postDataJSON());
        return json(route, 201, mine);
      }
      return json(route, 200, { observations: [mine] });
    });
    await page.goto(`/en-001/patients/${ANN.id}`);
    const section = page.getByRole("region", { name: "Vital signs" });
    await expect(section.getByText(note)).toBeVisible();
    await expect(section.getByLabel(/^Measured at/)).toHaveCount(0);
    await section.getByLabel("Value (/min)").fill("80");
    // Nothing is chosen for the reader.
    await section.getByRole("button", { name: "Record vital sign" }).click();
    await expect(section.getByRole("status")).toContainText(note);
    expect(sent).toHaveLength(0);
    await section.getByRole("checkbox", { name: /^Now/ }).check();
    // The form has been open a while: "now" is when it is sent.
    await page.clock.fastForward("07:00");
    await section.getByRole("button", { name: "Record vital sign" }).click();
    await expect.poll(() => sent.length).toBe(1);
    expect((sent[0] as { observation: Json }).observation).toMatchObject({
      effective_at: "2026-12-05T10:07:00Z",
      value: 80,
    });
    await section.getByRole("button", { name: "Correct", exact: true }).click();
    await expect(section.getByText(note)).toBeVisible();
    await section.getByLabel("Value (/min)").fill("82");
    await section
      .getByLabel("Reason for this entry (needed for an old reading)")
      .fill("misread");
    await section.getByRole("button", { name: "Save correction" }).click();
    await expect(
      section.getByText("Correction saved as a new version."),
    ).toBeVisible();
    expect((sent[1] as { observation: Json }).observation).toMatchObject({
      effective_at: "2026-10-26T13:30:00.000000Z",
      value: 82,
    });
  });

  test("asking now, decision ability and a withdrawal heard take only Now, sent in UTC", async ({
    page,
  }) => {
    await page.clock.install({ time: new Date("2026-12-05T10:00:20Z") });
    await stubAllergies(page);
    await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
      json(route, 200, NO_ZONE),
    );
    const sent: Json[] = [];
    const stub = (pattern: string, body: unknown) =>
      page.route(pattern, (route) => {
        if (route.request().method() !== "GET")
          sent.push(route.request().postDataJSON());
        return json(route, 200, body);
      });
    await stub("**/api/proxy/api/patients/*/asking-now**", {
      records: [],
      left_against_advice: 0,
    });
    await stub("**/api/proxy/api/patients/*/decision-ability**", {
      judgements: [],
      disputed: [],
    });
    await stub("**/api/proxy/api/patients/*/treatment-refusals**", {
      summary: { state: "recorded" },
      refusals: [
        {
          id: "r1",
          version: 1,
          from_merged_record: false,
          refusal: {
            kind: "spoken-now",
            treatment: "blood products",
            if_life_at_risk: "not-stated",
            form: {
              written: "no",
              signed: "no",
              witnessed: "no",
              seen: "not-seen",
            },
            said_by: "patient",
            identity: "certain",
            state: "stands",
          },
        },
      ],
    });
    await page.goto(`/en-001/patients/${ANN.id}`);

    const asking = page.getByRole("region", {
      name: "Asked now, or leaving against advice",
    });
    await expect(asking.locator("#an-at")).toContainText(note);
    await asking.getByLabel("What was offered").fill("admission");
    await asking.getByLabel("Risks explained").selectOption("yes");
    await asking.getByRole("button", { name: /^Mark every question/ }).click();
    await asking.getByLabel(/^Who asked/).fill("Dr A");
    await asking.getByRole("button", { name: "Record it" }).click();
    await expect(asking.getByRole("status")).toContainText("When");
    expect(sent).toHaveLength(0);
    await asking.getByRole("checkbox", { name: /^Now/ }).check();
    await asking.getByRole("button", { name: "Record it" }).click();
    await expect.poll(() => sent.length).toBe(1);
    expect((sent[0] as { asked: Json }).asked).toMatchObject({
      at: "2026-12-05T10:00:00Z",
    });

    await expect(page.locator("#da-at")).toContainText(note);

    const refusals = page.getByRole("region", {
      name: "Record a refusal of treatment",
    });
    const item = refusals
      .getByRole("listitem")
      .filter({ hasText: "blood products" });
    await item.getByRole("button", { name: "A withdrawal was heard" }).click();
    await expect(item.locator("#rf-at")).toContainText(note);
    await item.getByLabel(/^Who heard, read or saw it/).fill("the night nurse");
    await item.getByLabel(/^Why/).fill("heard overnight");
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect(refusals.getByRole("status")).toHaveText(
      "Say who heard it and when.",
    );
    expect(sent).toHaveLength(1);
    await item.getByRole("checkbox", { name: /^Now/ }).check();
    await item.getByRole("button", { name: "Save the change" }).click();
    await expect.poll(() => sent.length).toBe(2);
    expect(
      (sent[1] as { refusal: { withdrawal: Json } }).refusal.withdrawal,
    ).toMatchObject({ at: "2026-12-05T10:00:00Z" });
    await axe(page);
  });
});

test('a "Now" sent again after a lost answer carries the first moment, under the same key (HO-6)', async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-12-05T10:00:20Z") });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const sent: { at: string; key: string | undefined }[] = [];
  await page.route("**/api/proxy/api/patients/*/asking-now**", (route) => {
    const req = route.request();
    if (req.method() === "POST") {
      sent.push({
        at: (req.postDataJSON() as { asked: { at: string } }).asked.at,
        key: req.headers()["idempotency-key"],
      });
      // The first answer never arrives: the service may have stored the record.
      return sent.length === 1
        ? route.abort("connectionreset")
        : json(route, 201, { id: "a1", version: 1 });
    }
    return json(route, 200, { records: [], left_against_advice: 0 });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const asking = page.getByRole("region", {
    name: "Asked now, or leaving against advice",
  });
  await asking.getByRole("checkbox", { name: /^Now/ }).check();
  await asking.getByLabel("What was offered").fill("admission");
  await asking.getByLabel("Risks explained").selectOption("yes");
  await asking.getByRole("button", { name: /^Mark every question/ }).click();
  await asking.getByLabel(/^Who asked/).fill("Dr A");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => sent.length).toBe(1);
  await expect(asking.getByRole("status")).toBeVisible();
  // Two minutes later the same form is sent again.
  await page.clock.fastForward("02:00");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).toEqual(sent[0]);
  expect(sent[0]?.at).toBe("2026-12-05T10:00:00Z");
  expect(sent[0]?.key).toBeTruthy();
});

test("a form changed after a lost answer and refused for its reused key says the first may be saved, and to reload (HO-6)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  let posts = 0;
  await page.route("**/api/proxy/api/patients/*/asking-now**", (route) => {
    if (route.request().method() === "POST") {
      posts += 1;
      return posts === 1
        ? route.abort("connectionreset")
        : json(route, 422, {
            type: "about:blank",
            title: "Unprocessable Entity",
            status: 422,
            code: "idempotency_key_reused",
          });
    }
    return json(route, 200, { records: [], left_against_advice: 0 });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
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
  await expect.poll(() => posts).toBe(1);
  await asking.getByLabel(/^Who asked/).fill("Dr B, registrar");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => posts).toBe(2);
  await expect(asking.getByRole("status")).toHaveText(
    "This form was sent before with different details, and that first sending may have been saved. Reload the page to see what was recorded before you send it again.",
  );
  await expect(asking.getByText("Recorded.")).toHaveCount(0);
});

test('a decision-ability judgement made "Now" is sent as the moment of sending, and again as that moment after a lost answer (HO-6)', async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-12-05T10:00:20Z") });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const sent: { at: string; key: string | undefined }[] = [];
  await page.route(
    "**/api/proxy/api/patients/*/decision-ability**",
    (route) => {
      const req = route.request();
      if (req.method() === "POST") {
        sent.push({
          at: (req.postDataJSON() as { judgement: { at: string } }).judgement
            .at,
          key: req.headers()["idempotency-key"],
        });
        return sent.length === 1
          ? route.abort("connectionreset")
          : json(route, 201, { id: "j1", version: 1 });
      }
      return json(route, 200, { judgements: [], disputed: [] });
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", {
    name: "Whether they can make this decision, now",
  });
  await section.getByLabel("The decision it is about").fill("blood");
  const when = section.getByLabel(
    "When it was made (site time, America/New_York)",
  );
  await when.fill("2026-11-27T11:00");
  await section.getByRole("checkbox", { name: /^Now/ }).check();
  await expect(when).toBeDisabled();
  await section.getByLabel("Conscious").selectOption("yes");
  await section.getByLabel("How they communicated").selectOption("speaks");
  await section.getByLabel("What the judge concluded").selectOption("can");
  await section.getByLabel("Why", { exact: true }).fill("weighed it aloud");
  await section.getByLabel(/^Who judged/).fill("Dr C, consultant");
  await section.getByRole("button", { name: "Record the judgement" }).click();
  await expect.poll(() => sent.length).toBe(1);
  // What was typed before "Now" was ticked is not what is sent.
  expect(sent[0]?.at).toBe("2026-12-05T10:00:00Z");
  await page.clock.fastForward("03:00");
  await section.getByRole("button", { name: "Record the judgement" }).click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).toEqual(sent[0]);
  await expect(section.getByRole("status")).toHaveText("Recorded.");

  // A new judgement after that is a new sending: its "Now" is the present minute, under a new key.
  await section.getByLabel("The decision it is about").fill("surgery");
  await section.getByRole("checkbox", { name: /^Now/ }).check();
  await section.getByLabel("Conscious").selectOption("yes");
  await section.getByLabel("How they communicated").selectOption("speaks");
  await section.getByLabel("What the judge concluded").selectOption("can");
  await section.getByLabel("Why", { exact: true }).fill("weighed it aloud");
  await section.getByLabel(/^Who judged/).fill("Dr C, consultant");
  await section.getByRole("button", { name: "Record the judgement" }).click();
  await expect.poll(() => sent.length).toBe(3);
  expect(sent[2]?.at).toBe("2026-12-05T10:03:00Z");
  expect(sent[2]?.key).not.toBe(sent[0]?.key);
});

test('with a site zone, ticking "Now" sends the moment of sending, not what was typed', async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-12-05T10:00:20Z") });
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, site_time_zone: "America/New_York" }),
  );
  const sent: Json[] = [];
  await page.route("**/api/proxy/api/patients/*/asking-now**", (route) => {
    if (route.request().method() === "POST") {
      sent.push(route.request().postDataJSON());
      return json(route, 201, { id: "a1", version: 1 });
    }
    return json(route, 200, { records: [], left_against_advice: 0 });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const asking = page.getByRole("region", {
    name: "Asked now, or leaving against advice",
  });
  const when = asking.getByLabel("When (site time, America/New_York)");
  await when.fill("2026-11-27T10:30");
  await asking.getByRole("checkbox", { name: /^Now/ }).check();
  await expect(when).toBeDisabled();
  await asking.getByLabel("What was offered").fill("admission");
  await asking.getByLabel("Risks explained").selectOption("yes");
  await asking.getByRole("button", { name: /^Mark every question/ }).click();
  await asking.getByLabel(/^Who asked/).fill("Dr A");
  await asking.getByRole("button", { name: "Record it" }).click();
  await expect.poll(() => sent.length).toBe(1);
  expect((sent[0] as { asked: Json }).asked).toMatchObject({
    at: "2026-12-05T10:00:00Z",
  });
});

// NA-18, EN 301 549 clause 11.7 (user preferences): the chart follows what the browser is set to. Text size: nothing
// fixes the page's size in pixels, and with the root size doubled every text on the chart doubles, the banner is not
// cut and the page does not scroll sideways. Forced colours (Windows contrast themes) and a preference for more
// contrast: every banner text still differs from what is behind it, and axe passes. The root size is set on the
// element, which stands in for the browser's own setting; a real browser setting is not driven here.
test("the chart follows the browser's text size, forced colours and contrast preference (NA-18)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("SMITH, Ann");

  const fixed = await page.evaluate(() => {
    const out: string[] = [];
    for (const sheet of document.styleSheets) {
      let rules: CSSRuleList;
      try {
        rules = sheet.cssRules;
      } catch {
        continue;
      }
      for (const rule of rules) {
        if (
          rule instanceof CSSStyleRule &&
          rule.selectorText
            .split(",")
            .some((s) => /^(html|:root|body)$/.test(s.trim())) &&
          /px$/.test(rule.style.fontSize)
        )
          out.push(
            `${rule.selectorText} { font-size: ${rule.style.fontSize} }`,
          );
      }
    }
    return out;
  });
  expect(fixed, "a root text size in pixels").toEqual([]);

  // One step in the page, so that nothing loads between the two measurements.
  const sizes = await page.evaluate(() => {
    const texts = [...document.querySelectorAll("header *, main *")].filter(
      (e) => {
        const r = e.getBoundingClientRect();
        return (
          r.width > 0 &&
          r.height > 0 &&
          !e.closest(".sr-only") &&
          [...e.childNodes].some(
            (n) =>
              n.nodeType === Node.TEXT_NODE &&
              (n.textContent ?? "").trim() !== "",
          )
        );
      },
    );
    const size = (e: Element) => parseFloat(getComputedStyle(e).fontSize);
    const before = texts.map(size);
    document.documentElement.style.fontSize = "200%";
    return {
      count: texts.length,
      same: texts
        .filter((e, i) => Math.abs(size(e) / before[i] - 2) > 0.01)
        .map((e) => `${e.outerHTML.slice(0, 60)} is ${size(e)} px`),
    };
  });
  expect(sizes.count).toBeGreaterThan(10);
  expect(sizes.same, "text that did not double").toEqual([]);
  const whole = await page.evaluate(() => {
    const doc = document.documentElement;
    const region = document.querySelector("[aria-label='Patient banner']");
    return {
      sideways: Math.max(0, doc.scrollWidth - doc.clientWidth - 1),
      cut: region
        ? [region, ...region.querySelectorAll("*")]
            .filter(
              (e) =>
                e.scrollWidth > e.clientWidth + 1 &&
                getComputedStyle(e).overflowX !== "visible" &&
                !e.closest(".sr-only"),
            )
            .map((e) => e.outerHTML.slice(0, 60))
        : ["no banner"],
    };
  });
  expect(whole, "at twice the text size").toEqual({ sideways: 0, cut: [] });
  await page.evaluate(() => {
    document.documentElement.style.fontSize = "";
  });

  const unreadable = () =>
    page.evaluate(() => {
      const behind = (e: Element | null): string => {
        for (; e; e = e.parentElement) {
          const c = getComputedStyle(e).backgroundColor;
          if (c !== "rgba(0, 0, 0, 0)" && c !== "transparent") return c;
        }
        return getComputedStyle(document.documentElement).backgroundColor;
      };
      const region = document.querySelector("[aria-label='Patient banner']");
      return region
        ? [...region.querySelectorAll("*")]
            .filter(
              (e) =>
                !e.closest(".sr-only") &&
                e.getBoundingClientRect().width > 0 &&
                [...e.childNodes].some(
                  (n) =>
                    n.nodeType === Node.TEXT_NODE &&
                    (n.textContent ?? "").trim() !== "",
                ) &&
                getComputedStyle(e).color === behind(e),
            )
            .map((e) => e.outerHTML.slice(0, 60))
        : ["no banner"];
    });
  await page.emulateMedia({ forcedColors: "active" });
  await expect(banner).toContainText("SMITH, Ann");
  expect(await unreadable(), "in forced colours").toEqual([]);
  await axe(page);
  await page.emulateMedia({ forcedColors: "none", contrast: "more" });
  expect(await unreadable(), "with more contrast asked for").toEqual([]);
  await axe(page);
});

test("conditions in relatives are read only when asked for, start with the relative, and one told earlier says when (EH-15, CA-9, H-067)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const stored = (id: string, record: Record<string, unknown>) => ({
    id,
    patient_id: ANN.id,
    version: 1,
    author: "dr",
    record: {
      environment: "childhood",
      presence: "present",
      source: "patient",
      status: "recorded",
      ...record,
    },
  });
  const lateEntry = {
    occurred_at: "2026-12-13T22:15:00.000000Z",
    source: "downtime",
  };
  const entries = [
    stored("r1", {
      genetic: "full-sibling",
      member: 1,
      condition: "Huntington disease",
      presence: "absent",
      late_entry: lateEntry,
    }),
    stored("r2", { genetic: "none", condition: "asthma" }),
  ];
  let reads = 0;
  const sent: { method: string; body: Json }[] = [];
  await page.route(
    "**/api/proxy/api/patients/*/relative-history**",
    (route) => {
      const method = route.request().method();
      if (method === "GET") {
        reads++;
        return json(route, 200, {
          entries,
          completeness: "partial",
          withheld: 1,
          summary: {},
        });
      }
      sent.push({ method, body: route.request().postDataJSON() });
      return json(route, method === "POST" ? 201 : 200, entries[0]);
    },
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Conditions in relatives" });
  const open = section.getByRole("button", { name: "Open the entries" });
  await expect(open).toHaveAttribute("aria-expanded", "false");
  await page.waitForLoadState("networkidle");
  expect(reads).toBe(0);

  await open.press("Enter");
  await expect(open).toHaveAttribute("aria-expanded", "true");
  await expect(section).toContainText(
    "1 more withheld from you: this is not the whole list.",
  );
  const items = section.getByRole("listitem");
  await expect(items).toHaveCount(2);
  await expect(items.first()).toContainText(
    /^\s*Full sibling 1 · Huntington disease: did not have it/,
  );
  await expect(items.first().getByTestId("late-entry")).toContainText(
    "entered later: Written on paper during a downtime",
  );
  await expect(items.nth(1)).toContainText("not an inherited risk");

  // Nothing is guessed: each unanswered question is named, and nothing is sent.
  const save = section.getByRole("button", {
    name: "Record a condition in a relative",
  });
  await section.getByLabel("Genetic link").selectOption("genetic-parent");
  await section
    .getByLabel("Through which genetic parent")
    .selectOption("maternal");
  await save.click();
  const status = section.getByRole("status");
  await expect(status).toContainText("The pregnancy the patient was born from");
  await expect(status).toContainText("When they lived with the patient");
  await expect(status).toContainText("Whether they had it");
  expect(sent).toHaveLength(0);
  await section
    .getByLabel("The pregnancy the patient was born from")
    .selectOption("no");
  await section
    .getByLabel("When they lived with the patient")
    .selectOption("never");
  await section
    .getByLabel("The condition (never a name)")
    .fill("breast cancer");
  await section.getByLabel("Whether they had it").selectOption("present");
  await section
    .getByLabel("Age when it started, in years (optional)")
    .fill("41");
  await section.getByLabel("Who said so").selectOption("genetics-service");
  await section
    .getByLabel(
      "Recorded after it happened (for example, from paper after a downtime)",
    )
    .check();
  await section.getByLabel("When it happened").fill("2026-12-13T22:15");
  await axe(page);
  await save.click();
  await expect(status).toHaveText("Recorded.");
  expect(sent[0]).toEqual({
    method: "POST",
    body: {
      record: {
        genetic: "genetic-parent",
        line: "maternal",
        gestational: "no",
        environment: "never",
        condition: "breast cancer",
        presence: "present",
        onset_age: 41,
        source: "genetics-service",
        status: "recorded",
        late_entry: { occurred_at: "2026-12-13T22:15:00Z", source: "downtime" },
      },
    },
  });

  // A change starts from what was recorded, needs a reason, and keeps when it was told, which the form does not show.
  const first = items.first();
  await first.getByRole("button", { name: "Change", exact: true }).click();
  await expect(save).toHaveCount(0);
  await expect(first.getByLabel("Genetic link")).toHaveValue("full-sibling");
  await expect(first.getByLabel("The condition (never a name)")).toHaveValue(
    "Huntington disease",
  );
  await first.getByLabel("Whether they had it").selectOption("present");
  await first.getByLabel("Age when it started, in years (optional)").fill("52");
  const saveChange = first.getByRole("button", { name: "Save the change" });
  await saveChange.click();
  await expect(status).toContainText("Say why");
  expect(sent).toHaveLength(1);
  await axe(page);
  await first.getByLabel(/^Why it is changed/).fill("the letter came");
  await saveChange.click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).toEqual({
    method: "PUT",
    body: {
      record: { ...entries[0]!.record, presence: "present", onset_age: 52 },
      expected_version: 1,
      reason: "the letter came",
    },
  });
  await expect(save).toBeVisible();

  // Entered in error keeps what was recorded, when it was told included.
  await items.first().getByRole("button", { name: "Entered in error" }).click();
  await section.getByLabel(/^Why it was entered in error/).fill("wrong record");
  await section.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBe(3);
  expect(sent[2]).toEqual({
    method: "PUT",
    body: {
      record: { ...entries[0]!.record, status: "entered-in-error" },
      expected_version: 1,
      reason: "wrong record",
    },
  });

  // Closed again: nothing about a relative is left on the page.
  await open.click();
  await expect(section).not.toContainText("Huntington");
});

test("a reader who may not see conditions in relatives is told so, not that there are none (EH-15)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let status = 403;
  await page.route("**/api/proxy/api/patients/*/relative-history**", (route) =>
    json(route, status, {}),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Conditions in relatives" });
  const open = section.getByRole("button", { name: "Open the entries" });
  await open.click();
  await expect(section.getByRole("status")).not.toBeEmpty();
  await expect(section).not.toContainText("None recorded here");
  await expect(section.getByRole("combobox")).toHaveCount(0);
  await open.click();
  status = 404;
  await open.click();
  await expect(section).toContainText("This does not mean there are none.");
});

test("an answer that is not what the page takes it for is said to have failed, never shown as nothing recorded (CQ-32)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  // Each is a 200 whose list is there and empty, or nearly right.
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    json(route, 200, { allergies: [], summary: {} }),
  );
  await page.route("**/api/proxy/api/patients/*/treatment-refusals", (route) =>
    json(route, 200, {
      refusals: [
        {
          id: "r1",
          from_merged_record: false,
          refusal: {
            treatment: "blood products",
            state: "suspended",
            identity: "certain",
          },
        },
      ],
      summary: { state: "recorded" },
    }),
  );
  await page.route("**/api/proxy/api/patients/*/implants", (route) =>
    json(route, 200, { implants: [] }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  const banner = page.getByRole("region", { name: "Patient banner" });
  await expect(banner).toContainText("Allergies: Could not be loaded.");
  await expect(banner).toContainText(
    "could not be read. Treat refusals as not known, not as none.",
  );
  const implants = page.getByRole("region", { name: /^Implants/ });
  await expect(implants).toBeVisible();
  await expect(implants.getByRole("listitem")).toHaveCount(0);
  await expect(implants.getByRole("button")).toHaveCount(0);
  await axe(page);
});

test("a garbled patient, search or vital sign is said to have failed, never shown with blanks (CQ-32)", async ({
  page,
}) => {
  // A patient with no list of names used to break the page, or show a person with none.
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, patient: { ...ANN.patient, names: undefined } }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(page.getByText("The request failed.").first()).toBeVisible();
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toHaveCount(0);

  await page.route("**/api/proxy/api/patients?*", (route) =>
    json(route, 200, { limit: 50 }),
  );
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Nobody");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(page.getByText("The search did not work.")).toBeVisible();

  await page.unroute(`**/api/proxy/api/patients/${ANN.id}`);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  await page.route("**/api/proxy/api/patients/*/observations", (route) =>
    json(route, 200, {
      observations: [
        {
          id: "o1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          recorded_at: "2026-12-18T09:00:00Z",
          site_zone: "UTC",
          code: "8867-4",
          value: 190,
          unit: "/min",
          effective_at: "2026-12-18T09:00:00Z",
          status: "final",
          flag: "a flag from a newer service",
        },
      ],
      amendment_notices: {},
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(
    page.getByRole("region", { name: "Patient banner" }),
  ).toBeVisible();
  const vitals = page.getByRole("region", { name: /^Vital signs/ });
  await expect(vitals).toContainText(/could not be|failed/i);
  await expect(vitals).not.toContainText("undefined");
  await expect(vitals.getByText("190")).toHaveCount(0);
  await axe(page);
});

test("each list on a record that arrives garbled says that it failed, and none says none (CQ-32)", async ({
  page,
}) => {
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const garbled: Record<string, unknown> = {
    speakers: { speakers: [] },
    "decision-ability": { judgements: [] },
    "asking-now": { records: [{}], left_against_advice: 0 },
    disclosures: { disclosures: {} },
    "watch-list": { entries: [{ id: "w1", state: "a new state" }] },
    referrals: {},
    amendments: { amendments: [{ id: "a1", request: {} }] },
    assessments: { forms: [] },
  };
  for (const [path, body] of Object.entries(garbled))
    await page.route(`**/api/proxy/api/patients/*/${path}`, (route) =>
      json(route, 200, body),
    );
  await page.goto(`/en-001/patients/${ANN.id}`);
  for (const words of [
    "These entries could not be read. This does not mean there are none.",
    "These judgements could not be read. This does not mean there are none.",
    "These records could not be read. This does not mean there are none.",
    "Disclosures could not be loaded. That is not the same as none.",
  ])
    await expect(page.getByText(words).first()).toBeVisible();
  for (const name of [
    /^Watch list/,
    /^Referrals/,
    /^Requests to (amend|correct)/,
    /^Assessments/,
  ]) {
    const section = page.getByRole("region", { name });
    await expect(section).toContainText(/could not be|request failed/i);
    await expect(section.getByRole("listitem")).toHaveCount(0);
  }
  await axe(page);
});

test("each list of work, and the patient's own page, says when what arrived is garbled, and none says none (CQ-32)", async ({
  page,
}) => {
  // Every list is missing from a 200, as if a proxy or a fault had answered.
  const pages: [path: string, api: string, none: string][] = [
    ["tasks", "tasks?*", "No open tasks for this team."],
    ["referrals", "referrals/worklist", "No replies are waiting for you."],
    ["death-reports", "death-reports", "No reports of death are waiting."],
    ["overdue-reviews", "overdue-reviews", "No checks are overdue."],
    ["disclosure-reviews", "disclosure-reviews", "None are due a look."],
    ["watch-list", "watch-list", "Your watch list is empty."],
    ["admin/feed", "feed/refusals", "No refused messages are waiting."],
    [
      "admin/referral-queue",
      "referral-queue",
      "No unmatched referral replies are waiting.",
    ],
    ["admin/break-glass", "break-glass/reviews", "undefined"],
    ["aggregates", "aggregates", "undefined"],
    ["my-record", "me/patients", "undefined"],
  ];
  for (const [path, api, none] of pages) {
    await page.route(`**/api/proxy/api/${api}`, (route) =>
      json(route, 200, { limit: 50, more: false }),
    );
    await page.goto(`/en-001/${path}`);
    await expect(
      page.getByText("The request failed.").first(),
      path,
    ).toBeVisible();
    await expect(page.getByText(none), path).toHaveCount(0);
  }

  // Who may see a record: no relationship and no consent are statements, and neither is made.
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  for (const list of ["relationships", "consents"])
    await page.route(`**/api/proxy/api/patients/*/${list}`, (route) =>
      json(route, 200, { [list]: [{ id: "x1" }] }),
    );
  await page.goto(`/en-001/patients/${ANN.id}/access`);
  await expect(page.getByText("The request failed.")).toHaveCount(2);
  await expect(page.getByText("No relationships recorded.")).toHaveCount(0);
  await expect(page.getByText("No consent recorded")).toHaveCount(0);
  await axe(page);
});

test("a write whose answer is garbled is never called done, and a refusal that names nothing never reads as none (CQ-32)", async ({
  page,
}) => {
  const failed = page.getByText("The request failed.");
  const unknown = page.getByText("It is not known whether this was saved.");

  // A registration: first a refusal whose possible duplicates cannot be read, then an answer with no patient in it.
  const answers: [number, unknown][] = [
    [409, { candidates: [{ existing: { id: "x" } }] }],
    [201, { version: 1 }],
  ];
  await page.route("**/api/proxy/api/patients", (route) =>
    json(route, ...answers.shift()!),
  );
  await page.goto("/en-001/patients/new");
  await page.getByLabel("Family name").fill("Smith");
  for (let i = 0; i < 2; i++) {
    await page.getByRole("button", { name: "Register", exact: true }).click();
    await expect.poll(() => answers.length).toBe(1 - i);
    // Refused, then answered as done with nothing to show for it.
    await expect(i === 0 ? failed : unknown).toBeVisible();
    await expect(page).toHaveURL(/\/patients\/new$/);
    await expect(
      page.getByRole("heading", {
        name: "This patient may already be registered",
      }),
    ).toHaveCount(0);
  }

  // A comparison with a decision the page has no words for.
  await page.route("**/api/proxy/api/patients/compare", (route) =>
    json(route, 200, { score: 1, decision: "certain" }),
  );
  await page.goto("/en-001/patients/compare");
  await page.getByRole("button", { name: "Compare" }).click();
  await expect(page.getByRole("alert")).toHaveText("The comparison failed.");
  await expect(page.getByText("undefined")).toHaveCount(0);

  // A merge stopped for refusals of treatment that the answer does not name, and an opening with no end time.
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, { ...ANN, replaced_by: null, replaces: [] }),
  );
  await page.route("**/api/proxy/api/patients/*/allergies", (route) =>
    json(route, 403, { detail: "forbidden", break_glass_offer: true }),
  );
  let merges = 0;
  await page.route("**/api/proxy/api/patients/*/merge", (route) => {
    merges += 1;
    return json(route, 422, { refusal: "refusals_not_seen" });
  });
  let opened = 0;
  await page.route("**/api/proxy/api/patients/*/break-glass", (route) => {
    opened += 1;
    return json(route, 201, { id: "g1" });
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const merge = page.getByRole("region", { name: /merge/i });
  await merge.getByLabel(/^Id of the record/).fill("other");
  await merge.getByLabel(/^Why are these the same person/).fill("duplicate");
  await merge.getByRole("button", { name: "Merge into this record" }).click();
  await expect.poll(() => merges).toBe(1);
  await expect(merge.getByText("The request failed.")).toBeVisible();
  await expect(merge.getByText("refusal(s) of treatment")).toHaveCount(0);

  const glass = page.getByRole("region", { name: "Emergency access" });
  await glass.getByLabel(/^Reason for emergency access/).fill("collapsed");
  for (const group of await glass.getByRole("group").all())
    await group.getByRole("radio").last().check();
  await glass.getByLabel("I understand this is recorded and reviewed").check();
  await glass.getByRole("button", { name: /Open emergency access/ }).click();
  await expect.poll(() => opened).toBe(1);
  await expect(glass.getByText("The request failed.")).toBeVisible();
  // What was typed is kept, so it can be sent again at once.
  await expect(glass.getByLabel(/^Reason for emergency access/)).toHaveValue(
    "collapsed",
  );
});

test("a search that failed never reads as nobody found, and a save with no answer is not called failed (CQ-44)", async ({
  page,
}) => {
  const words = page.getByText(
    "This does not mean that the person has no record here.",
  );
  let how: "fault" | "nothing" | "garbled" | "empty" = "fault";
  await page.route("**/api/proxy/api/patients?*", (route) => {
    if (how === "nothing") return route.abort();
    if (how === "fault") return json(route, 503, {});
    return json(route, 200, how === "empty" ? { results: [] } : {});
  });
  await page.goto("/en-001/patients");
  await page.getByLabel("Family name").fill("Smith");
  const search = page.getByRole("button", { name: "Search", exact: true });
  for (how of ["fault", "nothing", "garbled"] as const) {
    await search.click();
    await expect(words, how).toBeVisible();
    await expect(page.getByText("No patient matches"), how).toHaveCount(0);
  }
  await axe(page);
  // A search that worked and found nobody says that, and not that it failed.
  how = "empty";
  await search.click();
  await expect(page.getByText("No patient matches")).toBeVisible();
  await expect(words).toHaveCount(0);

  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    route.request().method() === "PUT" ? route.abort() : json(route, 200, ANN),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page
    .getByLabel(/^Postal code|^Postcode/)
    .first()
    .fill("AB1 2CD");
  await page.getByRole("button", { name: /^Save/ }).first().click();
  await expect(
    page.getByText("It is not known whether this was saved."),
  ).toBeVisible();
  await expect(page.getByText("The request failed.")).toHaveCount(0);
});

test("the record at a past time says on every list that it is past, and does not print (EH-15, H-068)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const facts = {
    basis: "reconstruction-of-stored-versions",
    left_out: ["amendment-notices"],
    as_at: "2026-12-01T10:00:00.000000Z",
    read_at: "2026-12-18T10:00:00.000000Z",
  };
  await page.route("**/allergies/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      allergies: [
        {
          id: "a1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          allergy: { substance: "penicillin", status: "active" },
          changed_since: true,
        },
      ],
      statement: null,
      summary: { state: "active", items: [{ substance: "penicillin" }] },
    }),
  );
  await page.route("**/observations/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      observations: [
        {
          id: "o1",
          patient_id: ANN.id,
          version: 1,
          author: "nurse",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          site_zone: "UTC",
          code: "8867-4",
          value: 71,
          unit: "/min",
          effective_at: "2026-11-01T09:50:00Z",
          status: "final",
          flag: null,
          from_merged_record: false,
          changed_since: true,
        },
      ],
    }),
  );
  await page.route("**/referrals/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      referrals: [
        {
          id: "f1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          state: "requested",
          referral: {
            recipient: "Cardiology outpatients",
            reason: "Chest pain",
            question: "Please assess",
            priority: "urgent",
          },
          last_event: { event: "request" },
          from_merged_record: false,
          changed_since: true,
        },
      ],
    }),
  );
  await page.route("**/adjustments/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      adjustments: [
        {
          id: "n1",
          patient_id: ANN.id,
          version: 1,
          author: "reception",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          adjustment: {
            code: "interpreter-spoken",
            note: "Polish",
            status: "active",
            review_by: null,
            reason: "their daughter said",
          },
          category: "interpreting",
          display: "Spoken language interpreter",
          overdue: false,
          from_merged_record: false,
          changed_since: true,
        },
      ],
    }),
  );
  await page.route("**/implants/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      implants: [
        {
          id: "i1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          state: "stands",
          reason: null,
          from_merged_record: false,
          changed_since: true,
          implant: {
            device: "nerve stimulator",
            site: "lower back",
            implanted_on: "2010-01-01",
            mri: "unsafe",
            source: "operation note",
          },
        },
      ],
      summary: {
        state: "recorded",
        in_place: ["i1"],
        mri_unsafe_in_place: ["i1"],
        mri_not_known_in_place: [],
      },
    }),
  );
  await page.route("**/treatment-refusals/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      refusals: [
        {
          id: "r1",
          patient_id: ANN.id,
          version: 1,
          author: "dr",
          recorded_at: "2026-11-01T10:00:00.000000Z",
          from_merged_record: false,
          changed_since: true,
          refusal: {
            treatment: "blood products",
            state: "stands",
            identity: "certain",
            if_life_at_risk: "yes",
          },
        },
      ],
      summary: { state: "recorded" },
    }),
  );
  await page.route("**/problems/as-at?**", (route) =>
    json(route, 200, {
      ...facts,
      entries: [],
      completeness: "whole",
      summary: { state: "not-recorded" },
    }),
  );
  await page.goto(`/en-001/patients/${ANN.id}`);
  await page.getByRole("link", { name: "The record at a past time" }).click();
  await expect(page).toHaveURL(/\/as-at$/);
  // And by its own address.
  await page.goto(`/en-001/patients/${ANN.id}/as-at`);
  const warning = page.getByText("This is not the record as it is now.");
  await expect(warning).toBeVisible();
  await page.getByLabel(/^The past time/).fill("2026-12-01T10:00");
  await page
    .getByRole("button", { name: "Show what was stored" })
    .press("Enter");
  const past = page.getByRole("region", {
    name: /^Allergies and intolerances, as stored at 2026-12-01/,
  });
  await expect(past.getByRole("listitem")).toContainText(
    "changed since: the record no longer says this",
  );
  // What was refused then is under its own heading, with the time, and says that it has changed.
  const refused = page.getByRole("region", {
    name: /^Refusals of treatment, as stored at 2026-12-01/,
  });
  await expect(refused.getByRole("listitem")).toContainText(
    "Stands: blood products",
  );
  await expect(refused.getByRole("listitem")).toContainText("changed since");
  await expect(
    page
      .getByRole("region", { name: /^Implants, as stored at 2026-12-01/ })
      .getByRole("listitem"),
  ).toContainText("nerve stimulator");
  await expect(
    page
      .getByRole("region", {
        name: /^Needs and reasonable adjustments, as stored at 2026-12-01/,
      })
      .getByRole("listitem"),
  ).toContainText("Spoken language interpreter (Polish)");
  await expect(
    page
      .getByRole("region", { name: /^Vital signs, as stored at 2026-12-01/ })
      .getByRole("listitem"),
  ).toContainText("71");
  await expect(
    page
      .getByRole("region", { name: /^Referrals, as stored at 2026-12-01/ })
      .getByRole("listitem"),
  ).toContainText("Cardiology outpatients");
  await expect(warning).toBeVisible();
  await axe(page);
  // On paper: the warning, and nothing of the past.
  await page.emulateMedia({ media: "print" });
  await expect(warning).toBeVisible();
  await expect(past).toBeHidden();
  await expect(page.getByText("The past record is not printed.")).toBeVisible();
});

test("the past-time page says when it was read, and keeps what it shows when it cannot be read again (EC-12, H-016, H-068)", async ({
  page,
}) => {
  await page.clock.install({ time: new Date("2026-12-18T10:00:00Z") });
  let patient = 200;
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, patient, patient === 200 ? ANN : {}),
  );
  // Today's, in the banner.
  let refusals: number | null = 200;
  let reads = 0;
  await page.route(
    "**/api/proxy/api/patients/*/treatment-refusals",
    (route) => {
      reads++;
      return refusals === null
        ? route.abort("failed")
        : json(route, refusals, {
            summary: { state: "recorded" },
            refusals: [
              {
                id: "r2",
                from_merged_record: false,
                refusal: {
                  kind: "advance",
                  treatment: "dialysis",
                  state: "stands",
                  identity: "certain",
                },
              },
            ],
          });
    },
  );
  let changed = false;
  let pastStatus: number | null = 200;
  const asked: string[] = [];
  await page.route("**/treatment-refusals/as-at?**", (route) => {
    asked.push(new URL(route.request().url()).search);
    return pastStatus === null
      ? route.abort("failed")
      : json(route, pastStatus, {
          basis: "reconstruction-of-stored-versions",
          left_out: [],
          as_at: "2026-12-01T10:00:00.000000Z",
          read_at: "2026-12-18T10:00:00.000000Z",
          refusals: [
            {
              id: "r1",
              patient_id: ANN.id,
              version: 1,
              author: "dr",
              recorded_at: "2026-11-01T10:00:00.000000Z",
              from_merged_record: false,
              changed_since: changed,
              refusal: {
                treatment: "blood products",
                state: "stands",
                identity: "certain",
                if_life_at_risk: "yes",
              },
            },
          ],
          summary: { state: "recorded" },
        });
  });
  let relatives = 0;
  await page.route("**/relative-history/as-at?**", (route) => {
    relatives++;
    return json(route, 403, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}/as-at`);
  const main = page.getByRole("main");
  const again = main.getByRole("button", { name: "Read again" });
  await expect(main).toContainText("Record read at");
  await expect(main).toContainText("dialysis");
  await page.getByLabel(/^The past time/).fill("2026-12-01T10:00");
  await page.getByRole("button", { name: "Show what was stored" }).click();
  const past = page
    .getByRole("region", { name: /^Refusals of treatment, as stored at/ })
    .getByRole("listitem");
  await expect(past).toContainText("blood products");
  await expect(past).not.toContainText("changed since");

  // Old: it says so and has not looked by itself.
  const before = reads;
  await page.clock.runFor(180_000);
  const old = main.getByRole("alert").filter({ hasText: "It was read at" });
  await expect(old).toContainText("Read it again before you act on it.");
  expect(reads).toBe(before);
  await axe(page);

  // The entry has changed meanwhile: the same time is asked for, and relatives, not opened, are not read.
  changed = true;
  await again.click();
  await expect(past).toContainText("changed since");
  await expect(old).toHaveCount(0);
  expect(asked).toHaveLength(2);
  expect(asked[1]).toBe(asked[0]);
  expect(relatives).toBe(0);

  // No answer for a past list, then for one of today's: both stay, and the page says it may be old.
  const failed = main
    .getByRole("alert")
    .filter({ hasText: "the latest check failed" });
  pastStatus = null;
  await again.click();
  await expect(failed).toBeVisible();
  await expect(past).toContainText("blood products");
  pastStatus = 200;
  await again.click();
  await expect(failed).toHaveCount(0);
  refusals = null;
  await again.click();
  await expect(failed).toBeVisible();
  await expect(main).toContainText("dialysis");
  refusals = 200;

  // Opened, relatives are read again with the rest.
  await main
    .getByRole("paragraph")
    .filter({ hasText: "Conditions in relatives:" })
    .getByRole("button")
    .click();
  await expect.poll(() => relatives).toBe(1);
  await again.click();
  await expect(failed).toHaveCount(0);
  expect(relatives).toBe(2);

  // Access has ended: nothing of the record stays, then or now.
  patient = 403;
  await again.click();
  await expect(past).toHaveCount(0);
  await expect(main).not.toContainText("dialysis");
  await expect(again).toHaveCount(0);
});

test("the problem list says how sure before it names a problem, keeps the unconfirmed apart, and records and changes one (EH-15, H-066)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  const stored = (id: string, record: Record<string, unknown>) => ({
    id,
    patient_id: ANN.id,
    version: 2,
    author: "dr",
    recorded_at: "2026-12-18T09:00:00.000000Z",
    reason: null,
    labels: [],
    record,
  });
  const coded = {
    title: "asthma",
    coding: { system: "http://snomed.info/sct", code: "195967001" },
    certainty: "confirmed",
    status: "active",
    severity: "moderate",
    onset: "2019",
  };
  const entries = [
    stored("p1", coded),
    stored("p2", {
      title: "lung cancer",
      certainty: "differential",
      status: "active",
    }),
    stored("p3", {
      title: "angina",
      certainty: "refuted",
      status: "inactive",
    }),
    stored("p4", {
      title: "chest pain",
      certainty: "confirmed",
      status: "resolved",
      abated: "2020-05",
      due_to: "p3",
    }),
    stored("p5", {
      title: "gout",
      certainty: "confirmed",
      status: "entered-in-error",
    }),
  ];
  const sent: { method: string; url: string; body: Json }[] = [];
  await page.route("**/api/proxy/api/patients/*/problems**", (route) => {
    const method = route.request().method();
    if (route.request().url().endsWith("/p1/labels") && method === "GET")
      return json(route, 200, { acts: [] });
    if (route.request().url().endsWith("/p1/versions"))
      return json(route, 200, {
        versions: [
          {
            ...entries[0],
            version: 1,
            author: "nurse",
            record: {
              title: "asthma",
              certainty: "provisional",
              status: "active",
            },
          },
          { ...entries[0], reason: "spirometry" },
        ],
      });
    if (method === "GET")
      return json(route, 200, {
        entries,
        completeness: "partial",
        withheld: 1,
        summary: { state: "active", partial: true },
      });
    sent.push({
      method,
      url: route.request().url(),
      body: route.request().postDataJSON(),
    });
    return json(route, method === "POST" ? 201 : 200, entries[0]);
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  const section = page.getByRole("region", { name: "Problems and diagnoses" });
  await expect(section).toContainText("1 more withheld from you");
  const group = (name: string) =>
    section.getByRole("list", { name, exact: true }).getByRole("listitem");
  await expect(group("Current, confirmed")).toHaveText([
    /^Confirmed: asthma · active · since 2019 · moderate/,
  ]);
  await expect(group("Current, not confirmed")).toHaveText([
    /^Differential \(one of several possible\): lung cancer · active/,
  ]);
  await expect(group("Ruled out")).toHaveText([/^Ruled out: angina/]);
  await expect(group("Entered in error")).toHaveText([
    /^Entered in error: gout · How sure: Confirmed/,
  ]);
  await expect(group("No longer current")).toHaveText([
    /caused by: angina \(the cause recorded for it was ruled out\)/,
  ]);
  await axe(page);

  // Who changed it, when and why, read only when asked for.
  const history = group("Current, confirmed")
    .first()
    .getByRole("button", { name: "History", exact: true });
  await history.press("Enter");
  await expect(
    section.getByRole("list", { name: "History" }).getByRole("listitem"),
  ).toHaveText([
    "version 1 · Provisional (a working diagnosis): asthma · active · this version written 2026-12-18 09:00 UTC · recorded by nurse · Reason: no reason given",
    "version 2 · Confirmed: asthma · active · since 2019 · moderate · this version written 2026-12-18 09:00 UTC · recorded by dr · Reason: spirometry",
  ]);
  await axe(page);
  await section.getByRole("button", { name: "Hide history" }).click();

  // Who may see it (EH-8): the warning comes before the button, and nothing is sent until both questions are answered.
  const asthmaEntry = group("Current, confirmed").first();
  await asthmaEntry
    .getByRole("button", { name: "Who may see this" })
    .press("Enter");
  await expect(asthmaEntry).toContainText(
    "you may not be able to see the entry yourself",
  );
  await asthmaEntry.getByRole("button", { name: "Add the label" }).click();
  await expect(section.getByRole("status")).toContainText("Which label");
  expect(sent).toHaveLength(0);
  await axe(page);
  await asthmaEntry.getByRole("button", { name: "Who may see this" }).click();

  // Nothing is assumed: an unanswered question stops it, and one that was ruled out cannot be called active.
  const save = section.getByRole("button", { name: "Record a problem" });
  const status = section.getByRole("status");
  await section.getByLabel("The problem, in words").fill("eczema");
  await save.click();
  await expect(status).toContainText("How sure, Whether it is current");
  expect(sent).toHaveLength(0);
  const sure = section.getByLabel("How sure");
  const current = section.getByLabel("Whether it is current");
  await sure.selectOption("refuted");
  await expect(current.locator("option")).toHaveText([
    "Choose",
    "not current, not known to be resolved",
    "resolved",
  ]);
  await sure.selectOption("provisional");
  await current.selectOption("active");
  await section.getByLabel(/^When it started/).fill("2026-11");
  await section.getByLabel(/^How severe/).selectOption("mild");
  await section.getByLabel(/^Where in the body/).fill("left elbow");
  await section.getByLabel(/^Caused by/).selectOption("p1");
  await save.click();
  await expect(status).toHaveText("Recorded.");
  expect(sent[0]).toMatchObject({
    method: "POST",
    body: {
      record: {
        title: "eczema",
        certainty: "provisional",
        status: "active",
        onset: "2026-11",
        severity: "mild",
        body_site: "left elbow",
        due_to: "p1",
      },
    },
  });

  // A change needs a reason, names the version that was read, and keeps what the form does not show.
  const asthma = group("Current, confirmed").first();
  await asthma.getByRole("button", { name: "Change", exact: true }).click();
  await expect(asthma.getByLabel("The problem, in words")).not.toBeEditable();
  await asthma.getByLabel("Whether it is current").selectOption("resolved");
  await asthma.getByLabel(/^When it ended/).fill("2026-12");
  const change = asthma.getByRole("button", { name: "Save the change" });
  await change.click();
  await expect(status).toContainText("Say why");
  expect(sent).toHaveLength(1);
  await axe(page);
  await asthma.getByLabel(/^Why it is changed/).fill("no symptoms for years");
  await change.click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]!.method).toBe("PUT");
  expect(sent[1]!.url).toMatch(/\/problems\/p1$/);
  expect(sent[1]!.body).toEqual({
    record: { ...coded, status: "resolved", abated: "2026-12" },
    expected_version: 2,
    reason: "no symptoms for years",
  });

  // Entered in error sends the record as it stood.
  const cancer = group("Current, not confirmed").first();
  await cancer.getByRole("button", { name: "Entered in error" }).click();
  await cancer.getByLabel(/^Why it was entered in error/).fill("wrong person");
  await cancer.getByRole("button", { name: "Save the change" }).click();
  await expect.poll(() => sent.length).toBe(3);
  expect(sent[2]!.body).toEqual({
    record: { ...entries[1]!.record, status: "entered-in-error" },
    expected_version: 2,
    reason: "wrong person",
  });
});

test("a problem list that is empty, refused or unreadable never says that there are no problems (EH-15, H-066)", async ({
  page,
}) => {
  await stubAllergies(page);
  await page.route(`**/api/proxy/api/patients/${ANN.id}`, (route) =>
    json(route, 200, ANN),
  );
  let reply: [number, unknown] = [
    200,
    { entries: [], completeness: "whole", summary: { state: "not-recorded" } },
  ];
  await page.route("**/api/proxy/api/patients/*/problems", (route) =>
    json(route, ...reply),
  );
  const section = page.getByRole("region", { name: "Problems and diagnoses" });
  await page.goto(`/en-001/patients/${ANN.id}`);
  await expect(section).toContainText("None recorded here.");
  await expect(section).toContainText(
    "An empty list does not mean that there are no problems.",
  );
  for (const [next, words] of [
    [
      [403, {}],
      "This list is not shown to you for this patient. That does not mean there is nothing in it.",
    ],
    [
      [403, { break_glass_offer: true }],
      "Emergency access, offered on this page, can show it.",
    ],
    [[500, {}], "This does not mean there are none."],
    // A certainty that the page does not know is not guessed at.
    [
      [
        200,
        {
          entries: [
            {
              id: "p1",
              patient_id: ANN.id,
              version: 1,
              record: {
                title: "asthma",
                certainty: "likely",
                status: "active",
              },
            },
          ],
          completeness: "whole",
          summary: { state: "active" },
        },
      ],
      "This does not mean there are none.",
    ],
  ] as [[number, unknown], string][]) {
    reply = next;
    await page.reload();
    await expect(section).toContainText(words);
    // It was there when the page opened: a live region is for what an action did (AD-3).
    await expect(section.getByRole("status")).toHaveCount(0);
    await expect(section.getByRole("alert")).toHaveCount(0);
    await expect(section).not.toContainText("None recorded here.");
    await expect(section).not.toContainText("asthma");
    await expect(section.getByRole("combobox")).toHaveCount(0);
  }
});

// DR-20, H-107, H-108: no search finds a patient who refuses that they are shown, and staff may still write.
test("an entry is added for a patient whom no search finds, and nothing of the record is shown", async ({
  page,
}) => {
  const sent: { url: string; body: unknown }[] = [];
  let result: unknown = { result: "no_match" };
  await page.route("**/api/proxy/api/**", (route) => {
    const request = route.request();
    if (request.method() === "GET")
      return json(route, 403, { error: "forbidden", may_write: true });
    const url = new URL(request.url()).pathname;
    sent.push({ url, body: request.postDataJSON() });
    return url.endsWith("/confirm")
      ? json(route, 200, result)
      : json(route, 201, {
          id: "a1",
          version: 1,
          withheld: "refusal-of-disclosure",
        });
  });
  await page.goto("/en-001/patients");
  await page
    .getByRole("link", {
      name: "The patient is with you and no search finds them",
    })
    .click();
  await page.goto("/en-001/patients/add");
  await axe(page);
  await page.getByLabel("Family name").fill("Smith");
  await page.getByLabel("Given name").fill("Ann");
  await page.getByLabel("Birth date").fill("1980-03-14");
  await page.getByLabel("National health number").fill("943 476 5919");
  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.getByRole("alert")).toContainText("No match.");
  await expect(page.locator("main form")).toHaveCount(1);

  result = {
    result: "match",
    id: ANN.id,
    site_time_zone: "UTC",
    site_time_zone_set: true,
  };
  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.getByRole("status").first()).toContainText(
    "Nothing of that record is shown here.",
  );
  await page.getByLabel("Substance").fill("penicillin");
  await page.getByRole("button", { name: "Record allergy" }).click();
  await expect
    .poll(() => sent.at(-1)?.url)
    .toBe(`/api/proxy/api/patients/${ANN.id}/allergies`);
  expect(page.url()).not.toContain(ANN.id);
  await axe(page);
  await page.getByRole("button", { name: "Another patient" }).click();
  await expect(page.getByLabel("Family name")).toHaveValue("");
  await expect(page.locator("main form")).toHaveCount(1);
});

test("chart request trace matches the load harness", async ({ page }) => {
  const chart: { initial: string[]; afterIdentity: string[] } = JSON.parse(
    readFileSync(resolve("../scripts/load/chart.json"), "utf8"),
  );
  const prefix = `/api/proxy/api/patients/${ANN.id}`;
  const seen: string[] = [];
  const identity = Promise.withResolvers<void>();
  await page.route(`**${prefix}**`, async (route) => {
    const part = new URL(route.request().url()).pathname.slice(prefix.length);
    seen.push(part);
    if (part === "") {
      await identity.promise;
      return json(route, 200, ANN);
    }
    if (part === "/allergies") return json(route, 200, NOT_RECORDED);
    return json(route, 200, {});
  });
  await page.goto(`/en-001/patients/${ANN.id}`);
  try {
    await expect
      .poll(() => [...seen].sort())
      .toEqual([...chart.initial].sort());
  } finally {
    identity.resolve();
  }
  await expect
    .poll(() => [...seen].sort())
    .toEqual([...chart.initial, ...chart.afterIdentity].sort());
  await page.waitForLoadState("networkidle");
  expect([...seen].sort()).toEqual(
    [...chart.initial, ...chart.afterIdentity].sort(),
  );
});

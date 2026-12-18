import { render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import PatientBanner from "../../src/lib/PatientBanner.svelte";
import {
  currentLocale,
  ENGLISH,
  firstSentence,
  ltr,
  REGION_WORDS,
  REVIEW,
  setLocaleSource,
  strings,
  TABLES,
  TEXT,
} from "../../src/lib/i18n";
import { baseLocale, LOCALES, type Locale } from "../../src/lib/locales";
import type { Stored } from "../../src/lib/patient";
import { STRINGS } from "../../src/lib/strings";
import { CY } from "../../src/lib/strings.cy";
import { logFormStrings } from "../../src/lib/translations";

vi.mock("../../src/lib/api.js", async (real) => ({
  ...(await real<typeof import("../../src/lib/api")>()),
  fetchBlob: vi.fn(async () => ({ status: 500, body: null })),
}));

// WL-8. The Welsh table is machine-written and unreviewed: these tests check its shape (every key,
// no empty word, every placeholder kept) and that nothing calls it reviewed, never its quality.

/** Every leaf of a table as [dotted key, value]. */
function leaves(t: object, at = ""): [string, unknown][] {
  return Object.entries(t).flatMap(([k, v]) =>
    v !== null && typeof v === "object"
      ? leaves(v as object, `${at}${k}.`)
      : [[`${at}${k}`, v] as [string, unknown]],
  );
}

/** The `{placeholder}` slots of a string, sorted, repeats kept. */
const slots = (s: string) => (s.match(/\{[^}]*\}/g) ?? []).sort();

const english = new Map(leaves(STRINGS) as [string, string][]);

// Words kept the same in every language: the ASTM F2503 MRI labels, as printed on a device and its card
// (OM-8). A reader must match the words on the card, so they are not translated.
const SAME_IN_EVERY_LANGUAGE = new Set([
  "elWords.HIV", // the virus is written so in most of these languages
  "implantMri.safe",
  "implantMri.conditional",
  "implantMri.unsafe",
]);

// Words that are the same in a language as in English (a loanword or a name). Anything else equal
// to English is untranslated.
const SAME_IN_LANGUAGE: Record<string, Set<string>> = {
  "cy-001": new Set(["adjustmentCodes.braille"]),
  "da-001": new Set([
    "tkTeam",
    "privacyPlaces.cookie",
    "patientA",
    "patientB",
    "score",
    "amendConfirm",
    "vitalVersion",
    "glassFor",
    "feedHealthWindows.weekend",
    "rqReference",
    "consentFor",
    "emForm",
    "roleNames.receptionist",
    "roleNames.patient",
    "roleNames.integrator",
    "version",
  ]),
  "id-001": new Set(["endDiagnosis", "adjustmentCodes.braille"]),
  "it-001": new Set([
    "navHome",
    "tkTeam",
    "navPrivacy",
    "privacyTitle",
    "privacyPlaces.cookie",
    "glassAsks.no",
    "adjustmentCodes.braille",
    "anKnown.no",
    "emKnown.no",
    "roleNames.receptionist",
  ]),
  "es-001": new Set([
    "privacyPlaces.cookie",
    "glassAsks.no",
    "adjustmentCodes.braille",
    "anKnown.no",
    "emKnown.no",
    "roleNames.auditor",
  ]),
  "fr-001": new Set([
    "summaryImplants",
    "navPatients",
    "privacyPlaces.cookie",
    "patientA",
    "patientB",
    "score",
    "referralQuestion",
    "askAllergyGroup",
    "vitalVersion",
    "vitalGapMinutes",
    "allergySubstance",
    "allergyStatusLabels.active",
    "glassFor",
    "glassOutcome",
    "feedControl",
    "proxyScopes.allergies",
    "proxyScopes.photo",
    "adjustmentCategories.communication",
    "adjustmentCodes.braille",
    "photoTitle",
    "bannerAllergies",
    "roleNames.patient",
    "version",
  ]),
  "de-001": new Set(["privacyPlaces.cookie", "tkTeam", "version"]),
  "pt-001": new Set(["privacyPlaces.cookie"]),
  "vi-001": new Set(["privacyPlaces.cookie"]),
  "nl-001": new Set([
    "tkTeam",
    "tkCount",
    "navPrivacy",
    "privacyTitle",
    "privacyPlaces.cookie",
    "score",
    "open",
    "postalCode",
    "referralPriorities.routine",
    "referralPriorities.urgent",
    "raiseBand",
    "adjustmentCodes.braille",
    "roleNames.receptionist",
    "roleNames.auditor",
    "roleNames.integrator",
  ]),
  "sv-001": new Set([
    "tkTeam",
    "privacyPlaces.cookie",
    "patientA",
    "patientB",
    "vitalVersion",
    "allergyCriticality",
    "glassFor",
    "emForm",
    "roleNames.receptionist",
    "roleNames.patient",
    "version",
  ]),
  "zh-001": new Set(["privacyPlaces.cookie"]),
  "zh-tw": new Set(["privacyPlaces.cookie"]),
};

afterEach(() => setLocaleSource(() => undefined));

describe.each(Object.entries(TABLES))(
  "%s table (machine-written, not reviewed)",
  (locale, table) => {
    const own = new Map(leaves(table));

    it("has exactly the keys of STRINGS, nested ones included", () => {
      expect([...own.keys()].sort()).toEqual([...english.keys()].sort());
    });

    it("gives every key a non-empty string", () => {
      for (const [key, value] of own) {
        expect(typeof value, `${locale}.${key}`).toBe("string");
        expect((value as string).trim(), `${locale}.${key}`).not.toBe("");
      }
    });

    it("keeps every {placeholder}, key by key", () => {
      for (const [key, en] of english) {
        expect(slots(own.get(key) as string), `${locale}.${key}`).toEqual(
          slots(en),
        );
      }
    });

    it("is not English passed off as a translation", () => {
      const same = [...english]
        .filter(
          ([key, en]) =>
            own.get(key) === en &&
            !SAME_IN_EVERY_LANGUAGE.has(key) &&
            !SAME_IN_LANGUAGE[locale]?.has(key),
        )
        .map(([key]) => key);
      expect(same).toEqual([]);
    });

    it("has a review record", () => {
      expect(REVIEW[locale as keyof typeof REVIEW]).toBeDefined();
    });
  },
);

describe("review record", () => {
  it("names a reviewer and a date for anything called reviewed", () => {
    for (const [locale, r] of Object.entries(REVIEW)) {
      if (r.reviewed) {
        expect(r.reviewer?.trim(), `${locale} reviewer`).toBeTruthy();
        expect(r.date, `${locale} date`).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      } else {
        expect(
          r.reviewer,
          `${locale}: unreviewed names no reviewer`,
        ).toBeNull();
        expect(r.date, `${locale}: unreviewed has no date`).toBeNull();
      }
    }
  });

  it("records Welsh as machine-written and not reviewed", () => {
    expect(REVIEW["cy-001"]).toEqual({
      written: "machine",
      reviewed: false,
      reviewer: null,
      date: null,
    });
  });
});

describe("choosing a table", () => {
  it("gives a locale its own table, else its language's -001 table, else English", () => {
    for (const locale of LOCALES) {
      const own = (TABLES as Record<string, unknown>)[locale];
      const base = (TABLES as Record<string, unknown>)[baseLocale(locale)];
      if (own) expect(strings(locale)).toBe(own);
      else if (base && !REGION_WORDS[locale])
        expect(strings(locale)).toBe(base);
      else if (!base && !REGION_WORDS[locale])
        expect(strings(locale)).toBe(ENGLISH);
    }
    expect(strings("cy-gb")).toBe(CY);
    expect(strings("en-us").postalCode).toBe("ZIP code");
    expect(strings("en-gb").postalCode).toBe("Postcode");
    expect(strings(null)).toBe(ENGLISH);
  });

  it("answers TEXT in the current locale, English until one is set", () => {
    expect(TEXT.navHome).toBe(STRINGS.navHome);
    let locale: Locale = "cy-001";
    setLocaleSource(() => locale);
    expect(currentLocale()).toBe("cy-001");
    expect(TEXT.navHome).toBe(CY.navHome);
    expect(TEXT.accessLogPurposes.treatment).toBe(
      CY.accessLogPurposes.treatment,
    );
    locale = "de-001";
    expect(TEXT.navHome).toBe(strings("de-001").navHome);
    expect(Object.keys(TEXT).sort()).toEqual(Object.keys(STRINGS).sort());
  });

  it("gives the /my-record filter form the same Welsh words as the full table", () => {
    const form = logFormStrings("cy-001");
    expect(form.filterTitle).toBe(CY.accessLogFilterTitle);
    expect(form.purposes).toBe(CY.accessLogPurposes);
  });
});

describe("a component in each locale", () => {
  const stored = {
    id: "p1",
    version: 1,
    author: "a",
    site_time_zone: "UTC",
    patient: {
      names: [{ family: "Rivers", given: ["Morgan"] }],
      identifiers: [],
    },
  } as unknown as Stored;

  it("renders Welsh at cy-001", () => {
    setLocaleSource(() => "cy-001");
    const { container } = render(PatientBanner, {
      stored,
      today: new Date("2026-11-05T12:00:00Z"),
    });
    expect(screen.getByRole("region", { name: CY.bannerLabel })).toBeTruthy();
    expect(container.textContent).toContain(CY.bannerNoBirthDate);
    expect(container.textContent).not.toContain(STRINGS.bannerNoBirthDate);
  });

  it("renders English at en-001", () => {
    setLocaleSource(() => "en-001");
    const { container } = render(PatientBanner, {
      stored,
      today: new Date("2026-11-05T12:00:00Z"),
    });
    expect(
      screen.getByRole("region", { name: STRINGS.bannerLabel }),
    ).toBeTruthy();
    expect(container.textContent).toContain(STRINGS.bannerNoBirthDate);
  });
});

// RF-2: a screen says which refusal it means. "Refusal of consent" could be a refusal of treatment or of disclosure.
describe("which refusal", () => {
  it("no English word says a refusal of consent, and no Welsh one says gwrthodiad caniatâd", () => {
    const ambiguous =
      /refusal of consent|consent refusal|refused consent|refuses consent/i;
    for (const [key, value] of leaves(ENGLISH))
      expect(String(value), key).not.toMatch(ambiguous);
    for (const [key, value] of leaves(CY))
      expect(String(value), key).not.toMatch(/gwrthodiad caniatâd/i);
  });
});

// CQ-74: a number or date after Arabic letters is laid out in reversed groups unless it is isolated. What a reader sees is
// checked in a browser (`patients.spec.ts`); this checks what the helper gives.
describe("ltr", () => {
  it("every date written into a right-to-left table is isolated, so an example is not shown backwards", () => {
    let dates = 0;
    for (const [locale, table] of Object.entries(TABLES).filter(([l]) =>
      /^(ar|ur)-/.test(l),
    ))
      for (const [key, value] of leaves(table)) {
        const bare = String(value).replace(
          /\u{2066}\d{4}-\d{2}(-\d{2})?\u{2069}/gu,
          () => (dates++, ""),
        );
        expect(bare, `${locale} ${key}`).not.toMatch(/\d{4}-\d{2}/);
      }
    expect(dates).toBeGreaterThan(0);
  });

  it("isolates a figure in a right-to-left locale, and leaves it alone in every other", () => {
    for (const locale of LOCALES) {
      setLocaleSource(() => locale);
      expect(ltr("943 476 5919"), locale).toBe(
        /^(ar|ur)-/.test(locale)
          ? "\u{2066}943 476 5919\u{2069}"
          : "943 476 5919",
      );
      expect(ltr(""), locale).toBe("");
    }
  });
});

describe("the first sentence, where there is no room for the rest (EC-10, H-033)", () => {
  const all = Object.entries({ en: STRINGS, ...TABLES });
  it("is cut at the full stop of every language", () => {
    expect(all).toHaveLength(22);
    for (const [locale, table] of all)
      for (const key of [
        "bannerDrill",
        "bannerTemporaryIdentity",
        "bannerMerged",
      ] as const) {
        const short = firstSentence(table[key]);
        expect(short.length, `${locale} ${key}`).toBeGreaterThan(5);
        expect(short, `${locale} ${key}`).not.toMatch(/[.。।۔]/);
        expect(table[key].startsWith(short)).toBe(true);
      }
  });

  it("is all of a text that has only one", () => {
    expect(firstSentence("Only one")).toBe("Only one");
  });
});

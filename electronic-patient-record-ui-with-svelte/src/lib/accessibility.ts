// The accessibility page (`/accessibility`, NA-19; EN 301 549 clause 12.1.1): what the app offers people who use it in
// different ways, and how to use each. A feature is listed only with the browser tests that hold it:
// `tests/unit/accessibility.test.ts` fails when a cited test is renamed or removed. The words are `TEXT.a11y`.

/** A feature, by its key in `TEXT.a11y.features`. */
export type Feature =
  | "theme"
  | "contrast"
  | "textSize"
  | "language"
  | "rightToLeft"
  | "keyboard"
  | "announced";

/** One feature and the tests that hold it: a file under `tests/e2e` and a test's exact title. */
export interface Held {
  feature: Feature;
  tests: readonly { file: string; title: string }[];
}

const SMOKE = "tests/e2e/smoke.spec.ts";
const PATIENTS = "tests/e2e/patients.spec.ts";

export const FEATURES: readonly Held[] = [
  {
    feature: "theme",
    tests: [
      {
        file: SMOKE,
        title: "the theme follows the device's light or dark setting",
      },
      {
        file: SMOKE,
        title:
          "the theme control overrides the device, keeps the choice, and can follow the device again",
      },
    ],
  },
  {
    feature: "contrast",
    tests: [
      {
        file: PATIENTS,
        title:
          "forced colours: the banner, a high-risk allergy, the warning and the theme control stay, in words and edges",
      },
      {
        file: PATIENTS,
        title:
          "the chart follows the browser's text size, forced colours and contrast preference (NA-18)",
      },
    ],
  },
  {
    feature: "textSize",
    tests: [
      {
        file: PATIENTS,
        title:
          "at 320 px wide no page scrolls sideways, and with WCAG text spacing nothing is cut off",
      },
      {
        file: PATIENTS,
        title:
          "the chart follows the browser's text size, forced colours and contrast preference (NA-18)",
      },
    ],
  },
  {
    feature: "language",
    tests: [
      { file: SMOKE, title: "a bare URL gains the locale prefix" },
      {
        file: SMOKE,
        title:
          "the language list in the header changes the language and keeps the page and query",
      },
      {
        file: SMOKE,
        title:
          "cy-001 is rendered in Welsh, on the server and after navigating",
      },
    ],
  },
  {
    feature: "rightToLeft",
    tests: [
      {
        file: PATIENTS,
        title: "the main pages are right-to-left and pass axe in ar-001",
      },
    ],
  },
  {
    feature: "keyboard",
    tests: [
      {
        file: SMOKE,
        title:
          "the first Tab reaches Skip to main content, which moves past the menu",
      },
    ],
  },
  {
    feature: "announced",
    tests: [
      { file: SMOKE, title: "a failed comparison is announced" },
      {
        file: PATIENTS,
        title: "a search with no match says so; a refusal is announced",
      },
    ],
  },
];

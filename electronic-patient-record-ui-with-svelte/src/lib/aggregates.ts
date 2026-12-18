// Anonymous aggregates (AR-1): counts across the whole service for the aggregate-reporter role, for audits,
// statutory and government returns and legal requirements. The API suppresses small counts and rounds the rest
// (`electronic-patient-record-domain/src/aggregates.rs`); this module only reads what it sends. A suppressed count is
// `null` and is never shown as zero. No runes and no `$app/*` imports, so unit tests can use it.
import { object, list, text, count, maybe, type Shape } from "./shape.js";
import { read } from "./api.js";

/** The purpose the page declares: the only one the role may use. */
export const REPORTING = "reporting";

/** The measures this UI has words for, in the API's order. */
export const MEASURES = [
  "patients-on-record",
  "patients-registered-last-12-months",
  "audited-requests-last-30-days",
  "refused-requests-last-30-days",
  "break-glass-grants-last-12-months",
  "disclosures-outside-last-12-months",
] as const;
export type MeasureName = (typeof MEASURES)[number];

export interface Measure {
  name: string;
  value: number | null;
  reason?: string;
}

export interface AggregateReport {
  measures: Measure[];
  suppressed_below: number;
  rounded_to: number;
}

export function isKnownMeasure(name: string): name is MeasureName {
  return (MEASURES as readonly string[]).includes(name);
}

/** The count as the reader's locale writes it, or null when the API suppressed it (never "0" for that). */
export function shownCount(m: Measure, locale: string): string | null {
  if (m.value === null || typeof m.value !== "number") return null;
  try {
    return new Intl.NumberFormat(locale).format(m.value);
  } catch {
    return String(m.value);
  }
}

/** The largest count the API hides, for the page's sentence about the rule. */
export function largestHidden(
  report: Pick<AggregateReport, "suppressed_below">,
): number {
  return Math.max(0, report.suppressed_below - 1);
}

const REPORT = object<AggregateReport>({
  measures: list(
    object<Measure>({
      name: text,
      value: maybe(count) as Shape<number | null>,
      reason: maybe(text),
    }),
  ),
  suppressed_below: count,
  rounded_to: count,
});
export const loadAggregates = () =>
  read("/api/aggregates", REPORT, { purpose: REPORTING });

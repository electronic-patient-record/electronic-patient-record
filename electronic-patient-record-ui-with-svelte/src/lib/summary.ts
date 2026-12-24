// The patient summary (RC-8, first slice): what is already held, read-only, with the latest reading
// of each vital. It adds no rule of its own: values, flags and notices are the service's words.
import { trends, type StoredObservation } from "./vitals.js";

/**
 * The newest standing reading of each vital, in the order of `trends`. An entry in error is never
 * the latest. A newest reading with no value stays as it is (with its reason): an older reading is
 * not put in its place, because that would show a stale value as current. Two or more taken at one time
 * are all the newest, and all are given: nothing says which is the better one (RV-19).
 */
export function latestReadings(
  observations: StoredObservation[],
): StoredObservation[] {
  const takenAt = (o: StoredObservation) => Date.parse(o.effective_at);
  return trends(observations).flatMap(({ rows: [newest, ...older] }) =>
    newest
      ? [newest, ...older.filter((o) => takenAt(o) === takenAt(newest))]
      : [],
  );
}

/**
 * The summary page's sections (OM-2, `spec/care-settings.md` §3). A care-setting or specialty layout may
 * reorder and hide the movable ones; it never reaches a pinned one. The banner (with refusals, adjustments
 * and death), the allergies and the implants (OM-8: what must be known before a scan) stay first, and the two lists of what the page does not show stay last,
 * because hiding them would make an absence look like "none". `tests/unit/summary.test.ts` holds this list
 * to the sections the page renders.
 */
export const PINNED_FIRST = ["banner", "allergies", "implants"] as const;
export const MOVABLE = ["problems", "vitals"] as const;
export const PINNED_LAST = ["elsewhere", "not-kept"] as const;

export type Movable = (typeof MOVABLE)[number];
export type SummarySection =
  (typeof PINNED_FIRST)[number] | Movable | (typeof PINNED_LAST)[number];

/** A layout: the movable sections to show, in order. A movable section left out is hidden. */
export type SummaryLayout = { show: string[] };

export type LayoutResult =
  { ok: true; sections: SummarySection[] } | { ok: false; problems: string[] };

const PINNED: readonly string[] = [...PINNED_FIRST, ...PINNED_LAST];

/**
 * The sections to render under `layout`, or why the layout is refused. A layout that names a pinned
 * section (even to keep it), an unknown section, or one twice is refused whole: nothing of it is used,
 * and the caller shows the default. With no layout, every section shows in the default order.
 */
export function applyLayout(layout: SummaryLayout | null): LayoutResult {
  const show = layout ? layout.show : [...MOVABLE];
  const problems: string[] = [];
  const seen = new Set<string>();
  for (const name of show) {
    if (PINNED.includes(name)) {
      problems.push(`${name} is pinned: a layout may not move or hide it`);
    } else if (!(MOVABLE as readonly string[]).includes(name)) {
      problems.push(`${name} is not a summary section`);
    } else if (seen.has(name)) {
      problems.push(`${name} is named twice`);
    }
    seen.add(name);
  }
  if (problems.length > 0) return { ok: false, problems };
  return {
    ok: true,
    sections: [...PINNED_FIRST, ...(show as Movable[]), ...PINNED_LAST],
  };
}

/** Every section, in the default order: what shows with no layout. */
export const DEFAULT_SECTIONS: SummarySection[] = [
  ...PINNED_FIRST,
  ...MOVABLE,
  ...PINNED_LAST,
];

/** The sections to render: the layout's, or the default when there is none or it is refused. */
export function sectionsFor(layout: SummaryLayout | null): SummarySection[] {
  const r = applyLayout(layout);
  return r.ok ? r.sections : DEFAULT_SECTIONS;
}

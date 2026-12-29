// How old the record on screen is (EC-12). A clinician must be able to tell a record read a moment ago
// from one that could not be refreshed. Pure, so a unit test can use it: the page passes the times.

/** The page looks again once a minute while visible; two missed looks and more make the record doubtful. */
export const STALE_AFTER_MS = 150_000;

export interface DataAge {
  /** The time of the last successful read, as shown. */
  readAt: string;
  /** True when the record may not be current: the last look failed, or too long since a read. */
  stale: boolean;
}

/** `HH:MM` in the reader's locale and time zone, with the zone named: a bare "09:40" means nothing across sites. */
export function clock(at: Date, locale?: string): string {
  return at.toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
    timeZoneName: "short",
  });
}

/** An answer that says nothing about the record: none came, the service failed, or it would not be asked now. */
export const noAnswer = (status: number): boolean =>
  status === 0 || status === 429 || status >= 500;

/**
 * Whether a page read again would lose something it shows: a part that was answered before and is not now. Then the
 * page keeps the permitted parts of its previous snapshot and says it may be old.
 * A part that had no answer before either does not hold the others back.
 */
export const wouldLose = (
  before: readonly ({ status: number } | null)[],
  after: { status: number }[],
): boolean =>
  after.some((a, i) => {
    const was = before[i];
    return noAnswer(a.status) && !!was && !noAnswer(was.status);
  });

/**
 * A partial refresh cannot describe a new snapshot. Keep the previous lists, except
 * where the new answer explicitly denies access or says the list is gone (H-005).
 * The two tuples have the same list type at each index. An initial read may still
 * be in flight, in which case there is no earlier answer for that slot.
 */
export function staleLists<T extends { status: number }[]>(
  before: { readonly [K in keyof T]: T[K] | null },
  after: [...T],
): T {
  return after.map((answer, i) =>
    answer.status === 200 || noAnswer(answer.status)
      ? (before[i] ?? answer)
      : answer,
  ) as T;
}

/** The age notice for a record last read at `lastRead`, or null when nothing was read yet. */
export function dataAge(
  lastRead: Date | null,
  now: Date,
  lastLookFailed: boolean,
  locale?: string,
): DataAge | null {
  if (!lastRead) return null;
  const old = now.getTime() - lastRead.getTime() > STALE_AFTER_MS;
  return { readAt: clock(lastRead, locale), stale: lastLookFailed || old };
}

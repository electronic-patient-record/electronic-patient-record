// Watch lists (WL-6), as a clinician sees them on a patient's page. The service decides the state
// (`active`, `ended`, `lapsed` once its end day has passed) and who may end an entry (its owner only);
// this file holds no copy of either. An entry always has a reason.
import { LATE_ENTRY, type LateEntry } from "./allergies.js";
import { call, mayWrite, read } from "./api.js";
import {
  count,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
  flag,
} from "./shape.js";

export type WatchState = "active" | "ended" | "lapsed";

export interface WatchEntry {
  id: string;
  version: number;
  owner: string;
  patient_id: string;
  since: string;
  recorded_at: string;
  state: WatchState;
  reason: string;
  until: string | null;
  end_reason: string | null;
  /** When the owner decided on it, if it was added later (CA-9); `since` is when it was added. */
  late_entry?: LateEntry | null;
}

const orNull = maybe(text) as Shape<string | null>;
const ENTRIES = object<{ entries: WatchEntry[] }>({
  entries: list(
    object<WatchEntry>({
      id: text,
      version: count,
      owner: text,
      patient_id: text,
      since: text,
      recorded_at: text,
      state: word<WatchState>("active", "ended", "lapsed"),
      reason: text,
      until: orNull,
      end_reason: orNull,
      late_entry: maybe(LATE_ENTRY),
    }),
  ),
});

export interface WatchLoad {
  status: number;
  entries: WatchEntry[] | null;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

export async function loadWatchList(patientId: string): Promise<WatchLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/watch-list`,
    undefined,
    undefined,
    { shape: ENTRIES },
  );
  return {
    status: res.status,
    entries: res.status === 200 ? res.body.entries : null,
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

/** The body for adding to one's own list, or what is missing; an end day is optional. */
export function buildWatchEntry(
  reason: string,
  until: string,
  late?: LateEntry,
): { body: unknown; problem: "reason" | null } {
  if (!reason.trim()) return { body: null, problem: "reason" };
  return {
    body: {
      entry: {
        reason: reason.trim(),
        ...(until ? { until } : {}),
        ...(late ? { late_entry: late } : {}),
      },
    },
    problem: null,
  };
}

/** One entry on the reader's own list: a pointer, with no reason in it. */
export interface Pointer {
  id: string;
  version: number;
  patient_id: string;
  since: string;
  until: string | null;
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean;
}
export interface OwnWatchList {
  items: Pointer[];
  limit: number;
  more: boolean;
  /** Entries whose end day has passed. Required: without it the page would not say that any had lapsed (H-055). */
  lapsed: Pointer[];
  lapsed_more: boolean;
}
const POINTERS = list(
  object<Pointer>({
    id: text,
    version: count,
    patient_id: text,
    since: text,
    until: orNull,
    drill: maybe(flag),
  }),
);
const OWN = object<OwnWatchList>({
  items: POINTERS,
  limit: count,
  more: flag,
  lapsed: POINTERS,
  lapsed_more: flag,
});
export const loadOwnWatchList = () => read("/api/watch-list", OWN);

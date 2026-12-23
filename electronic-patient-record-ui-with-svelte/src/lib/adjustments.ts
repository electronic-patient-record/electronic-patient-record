// Reasonable adjustments and communication needs (PA-6, H-048), as staff see and act on them. Pure, apart
// from the loader. The service holds the rules; this offers the catalogue in the reader's words and sends
// nothing without what the service requires. Who is acting is the token: nothing here names a person.
// A need informs staff. Nothing here changes what a person is offered.
import { siteWhenText } from "./access-log.js";
import {
  lateEntryFromForm,
  LATE_ENTRY,
  type LateEntry,
  type LateSource,
} from "./allergies.js";
import { call, mayWrite, read } from "./api.js";
import {
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import { ltr, TEXT } from "./i18n.js";

/** One need whose check is overdue (`GET /api/overdue-reviews`): a pointer, with no code, note or reason. */
export interface OverdueReview {
  adjustment_id: string;
  patient_id: string;
  version: number;
  review_by: string;
  contact_held: boolean;
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean;
}

/** The catalogue, by category. `tests/unit/adjustments.test.ts` fails if it differs from the service's. */
export const CATALOGUE = {
  interpreting: [
    "interpreter-spoken",
    "interpreter-bsl",
    "interpreter-deafblind",
  ],
  communication: [
    "easy-read",
    "large-print",
    "braille",
    "audio",
    "hearing-loop",
    "pictorial-pain-scale",
    "text-not-calls",
  ],
  "physical-access": [
    "step-free",
    "wheelchair-space",
    "hoist",
    "accessible-toilet",
    "assistance-dog",
  ],
  environment: ["quiet-space", "low-lighting", "no-waiting-room"],
  understanding: ["extra-time", "carer-present"],
  appointments: ["longer-appointment", "first-or-last-slot", "same-clinician"],
} as const;

export type Category = keyof typeof CATALOGUE;
export type Code = (typeof CATALOGUE)[Category][number];
export const CATEGORIES = Object.keys(CATALOGUE) as Category[];

export interface StoredAdjustment {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  recorded_at: string;
  adjustment: {
    code: string;
    note: string | null;
    status: "active" | "ended";
    review_by: string | null;
    reason: string;
    late_entry?: LateEntry | null;
  };
  category: string;
  /** The service's English words, for a code this page does not know. */
  display: string;
  overdue: boolean;
}

const orNull = maybe(text) as Shape<string | null>;
export interface AdjustmentList {
  adjustments: StoredAdjustment[];
}
export const ADJUSTMENTS = object<AdjustmentList>({
  adjustments: list(
    object<StoredAdjustment>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      recorded_at: text,
      adjustment: object<StoredAdjustment["adjustment"]>({
        code: text,
        note: orNull,
        status: word<"active" | "ended">("active", "ended"),
        review_by: orNull,
        reason: text,
        late_entry: maybe(LATE_ENTRY),
      }),
      category: text,
      display: text,
      overdue: flag,
    }),
  ),
});

export interface AdjustmentLoad {
  status: number;
  adjustments: StoredAdjustment[] | null;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

/** Every adjustment. Any status but 200 is a look that failed, never "none recorded". */
export async function loadAdjustments(
  patientId: string,
  options: { background?: boolean; purpose?: string } = {},
): Promise<AdjustmentLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/adjustments`,
    undefined,
    options.purpose,
    { background: options.background, shape: ADJUSTMENTS },
  );
  return {
    status: res.status,
    adjustments: res.status === 200 ? res.body.adjustments : null,
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

/** The need in the reader's words, with its note. A code this page does not know keeps the service's words. */
export function adjustmentName(a: StoredAdjustment): string {
  const words =
    (TEXT.adjustmentCodes as Record<string, string>)[a.adjustment.code] ??
    a.display;
  return a.adjustment.note ? `${words} (${a.adjustment.note})` : words;
}

export const active = (rows: StoredAdjustment[]) =>
  rows.filter((a) => a.adjustment.status === "active");

export type BannerAdjustments =
  | { kind: "none" }
  | { kind: "status"; text: string }
  | { kind: "needs"; text: string; overdue: string | null };

/**
 * The banner's line. Nothing while loading, or when the page did not ask (a patient's own view). A failed
 * look says so, and an empty list says "none recorded": silence on either would read as "no needs".
 */
export function bannerAdjustments(
  load: AdjustmentLoad | null,
): BannerAdjustments {
  if (!load) return { kind: "none" };
  if (load.status === 403)
    return { kind: "status", text: TEXT.bannerNeedsNotShown };
  if (!load.adjustments)
    return { kind: "status", text: TEXT.bannerNeedsFailed };
  const standing = active(load.adjustments);
  if (standing.length === 0)
    return { kind: "status", text: TEXT.bannerNeedsNone };
  const late = standing.filter((a) => a.overdue).length;
  return {
    kind: "needs",
    text: TEXT.bannerNeeds.replace(
      "{needs}",
      standing.map(adjustmentName).join("; "),
    ),
    overdue:
      late === 0 ? null : TEXT.bannerNeedsOverdue.replace("{n}", String(late)),
  };
}

export interface AdjustmentForm {
  code: Code | "";
  note: string;
  reviewBy: string;
  reason: string;
  /** Written down after it was said (CA-9): when, in the site's zone, and why. */
  late: boolean;
  lateWhen: string;
  /** The one chosen of a time the clocks repeated. */
  lateInstant: string;
  lateSource: LateSource;
}

export const emptyAdjustment = (): AdjustmentForm => ({
  code: "",
  note: "",
  reviewBy: "",
  reason: "",
  late: false,
  lateWhen: "",
  lateInstant: "",
  lateSource: "downtime",
});

type Built =
  { ok: true; body: Record<string, unknown> } | { ok: false; problem: string };

/** The body of a new adjustment, or the sentence saying what to fix. `zone` is the site's, for a time typed late. */
export function recordBody(f: AdjustmentForm, zone?: string): Built {
  if (!f.code) return { ok: false, problem: TEXT.adjustmentCodeNeeded };
  const note = f.note.trim();
  if (f.code === "interpreter-spoken" && !note)
    return { ok: false, problem: TEXT.adjustmentLanguageNeeded };
  const reason = f.reason.trim();
  if (!reason) return { ok: false, problem: TEXT.adjustmentReasonNeeded };
  const late = f.late
    ? lateEntryFromForm(f.lateWhen, zone, f.lateInstant, f.lateSource)
    : null;
  if (late && "problem" in late) return { ok: false, problem: late.problem };
  return {
    ok: true,
    body: {
      code: f.code,
      note: note || null,
      review_by: f.reviewBy.trim() || null,
      reason,
      ...(late ? { late_entry: late.entry } : {}),
    },
  };
}

/** The body of a review or an ending, or the sentence saying what to fix. */
export function changeBody(
  action: "review" | "end",
  expectedVersion: number,
  reviewBy: string,
  reason: string,
): Built {
  const why = reason.trim();
  if (!why) return { ok: false, problem: TEXT.adjustmentReasonNeeded };
  return {
    ok: true,
    body: {
      expected_version: expectedVersion,
      action,
      review_by: action === "review" ? reviewBy.trim() || null : null,
      reason: why,
    },
  };
}

/** One adjustment's detail: when it was written, and its review date or that it has none. */
export function adjustmentDetail(a: StoredAdjustment, zone?: string): string {
  const when = siteWhenText(a.recorded_at, zone);
  if (a.adjustment.status === "ended")
    return TEXT.adjustmentEndedOn.replace("{when}", when);
  const review = a.adjustment.review_by
    ? (a.overdue
        ? TEXT.adjustmentReviewOverdue
        : TEXT.adjustmentReviewBy
      ).replace("{date}", ltr(a.adjustment.review_by))
    : TEXT.adjustmentNoReview;
  return `${TEXT.adjustmentRecorded.replace("{when}", when)} ${review}`;
}

export interface OverdueList {
  items: OverdueReview[];
  limit: number;
  more: boolean;
}
const OVERDUE = object<OverdueList>({
  items: list(
    object<OverdueReview>({
      adjustment_id: text,
      patient_id: text,
      version: count,
      review_by: text,
      contact_held: flag,
      drill: maybe(flag),
    }),
  ),
  limit: count,
  more: flag,
});
export const loadOverdueReviews = () => read("/api/overdue-reviews", OVERDUE);

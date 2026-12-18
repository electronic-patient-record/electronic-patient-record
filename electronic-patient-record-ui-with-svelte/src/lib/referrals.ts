// Referrals (CA-3), as a clinician sees them. The service owns the state table and sends, with each
// referral, the events that may follow (`next`), who sends each and whether it needs a note; this file
// copies none of that. Nothing here names a person: who is acting is the token.
import { LATE_ENTRY, type LateEntry } from "./allergies.js";
import { call } from "./api.js";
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

export type ReferralState =
  | "requested"
  | "accepted"
  | "declined"
  | "appointment-booked"
  | "no-show"
  | "interim-report"
  | "completed"
  | "cancel-requested"
  | "cancelled"
  | "information-requested"
  | "deferred"
  | "redirected";

export type Priority = "routine" | "urgent" | "asap" | "stat";
export const PRIORITIES: Priority[] = ["routine", "urgent", "asap", "stat"];
export const PRIORITY: Shape<Priority> = word(...PRIORITIES);

export interface NextEvent {
  event: string;
  by: "referrer" | "recipient";
  needs_note: boolean;
  /** For a missed appointment: the deployment's reasons, one of which must be given (XP-15). */
  reasons?: { code: string; words: string }[];
}

export interface StoredReferral {
  id: string;
  version: number;
  author: string;
  recorded_at: string;
  patient_id: string;
  state: ReferralState;
  referral: {
    recipient: string;
    reason: string;
    question: string;
    priority: Priority;
    /** When it was made, if it was typed later (CA-9). */
    late_entry?: LateEntry | null;
  };
  /** What happened last. `missed` is why an appointment was missed; absent on one recorded before it was asked for. */
  last_event?: { missed?: { code: string; words: string } | null };
  next: NextEvent[];
}

/** States whose words come from one unreviewed source (spec/interoperability/closed-loop-referral.md). */
export const PROVISIONAL: ReferralState[] = [
  "information-requested",
  "deferred",
  "redirected",
];

const CODED = object<{ code: string; words: string }>({
  code: text,
  words: text,
});
/** What may happen next is the service's own list; an event the page has no words for is shown by its name. */
const REFERRALS = object<{ referrals: StoredReferral[] }>({
  referrals: list(
    object<StoredReferral>({
      id: text,
      version: count,
      author: text,
      recorded_at: text,
      patient_id: text,
      state: word<ReferralState>(
        "requested",
        "accepted",
        "declined",
        "appointment-booked",
        "no-show",
        "interim-report",
        "completed",
        "cancel-requested",
        "cancelled",
        "information-requested",
        "deferred",
        "redirected",
      ),
      referral: object<StoredReferral["referral"]>({
        recipient: text,
        reason: text,
        question: text,
        priority: PRIORITY,
        late_entry: maybe(LATE_ENTRY),
      }),
      last_event: maybe(
        object<NonNullable<StoredReferral["last_event"]>>({
          missed: maybe(CODED),
        }),
      ),
      next: list(
        object<NextEvent>({
          event: text,
          by: word<NextEvent["by"]>("referrer", "recipient"),
          needs_note: flag,
          reasons: maybe(list(CODED)),
        }),
      ),
    }),
  ),
});

export interface ReferralsLoad {
  status: number;
  referrals: StoredReferral[] | null;
}

export async function loadReferrals(
  patientId: string,
  options: { background?: boolean; purpose?: string } = {},
): Promise<ReferralsLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/referrals`,
    undefined,
    options.purpose,
    { background: options.background, shape: REFERRALS },
  );
  return {
    status: res.status,
    referrals: res.status === 200 ? res.body.referrals : null,
  };
}

// Referrals (CA-3), as a clinician sees them. The service owns the state table and sends, with each
// referral, the events that may follow (`next`), who sends each and whether it needs a note; this file
// copies none of that. Nothing here names a person: who is acting is the token.
import { siteWhenText } from "./access-log.js";
import { LATE_ENTRY, lateEntryText, type LateEntry } from "./allergies.js";
import { call, mayWrite } from "./api.js";
import { TEXT } from "./i18n.js";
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
  reasons?: { code: string; words: string }[] | null;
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
  last_event?: { missed?: { code: string; words: string } | null } | null;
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
/** A referral as any read gives it: what it asks for, and where it is. */
const FIELDS = {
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
};
/** What may happen next is the service's own list; an event the page has no words for is shown by its name. */
const REFERRALS = object<{ referrals: StoredReferral[] }>({
  referrals: list(
    object<StoredReferral>({
      ...FIELDS,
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

/** A referral with no word on what may follow, as one at a past time is (EH-15): nothing can be done to the past. */
export type ReferralFacts = Omit<StoredReferral, "next">;
export const REFERRAL_FACTS = object<{ referrals: ReferralFacts[] }>({
  referrals: list(object<ReferralFacts>(FIELDS)),
});

/** Why an appointment was missed, or that it was not recorded; nothing for any other state. */
export const missedText = (r: ReferralFacts): string | null =>
  r.state !== "no-show"
    ? null
    : r.last_event?.missed
      ? TEXT.referralMissedReason.replace(
          "{reason}",
          () => r.last_event?.missed?.words ?? "",
        )
      : TEXT.referralMissedNotRecorded;

/** All of a referral on one line: to whom, how urgent, where it was and since when, and what was asked. */
export const referralFullLine = (r: ReferralFacts, siteZone?: string): string =>
  [
    TEXT.referralTo.replace("{recipient}", () => r.referral.recipient),
    TEXT.referralPriorities[r.referral.priority],
    TEXT.referralStates[r.state],
    siteWhenText(r.recorded_at, siteZone),
    missedText(r),
    r.referral.late_entry && lateEntryText(r.referral.late_entry, siteZone),
    `${TEXT.referralReason}: ${r.referral.reason}`,
    `${TEXT.referralQuestion}: ${r.referral.question}`,
  ]
    .filter(Boolean)
    .join(" · ");

export interface ReferralsLoad {
  status: number;
  referrals: StoredReferral[] | null;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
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
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

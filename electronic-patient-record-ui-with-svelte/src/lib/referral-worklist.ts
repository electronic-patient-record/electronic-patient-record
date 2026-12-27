// The referrer's worklist (service `referral_worklist.rs`, hazard H-044): the referrals this person sent that
// have an answer they have not yet seen. The list carries ids and a state, never the referral's text.
import { object, list, text, count, flag, word, maybe } from "./shape.js";
import { read } from "./api.js";
import { siteWhenText } from "./access-log.js";
import { TEXT } from "./i18n.js";

export type WorklistState =
  | "requested"
  | "cancel-requested"
  | "accepted"
  | "appointment-booked"
  | "declined"
  | "redirected"
  | "no-show"
  | "deferred"
  | "information-requested"
  | "interim-report"
  | "completed"
  | "cancelled";

export type WorkItem = {
  referral_id: string;
  patient_id: string;
  version: number;
  state: WorklistState;
  /**
   * reply: acknowledge it. No other can be acknowledged: two are timeouts (PC-3), and open-suspicion is a referral that
   * ended while its suspicion has no outcome (RS-3), which leaves the list when one is recorded.
   */
  why: "reply" | "no-response" | "no-outcome" | "open-suspicion";
  recorded_at: string;
  /** When the wait counts from: when it was made, for a request typed later (CA-9). */
  waiting_since?: string | null;
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean | null;
};

/** "Declined · 2026-10-21 09:00 UTC": what came back and when, or what has not and since when. */
export function itemHeadline(i: WorkItem, siteZone?: string): string {
  // A request to cancel that nobody has confirmed says so: "no answer yet" would read as the referral's own (PC-4).
  const what =
    i.why === "reply" || i.state === "cancel-requested"
      ? TEXT.referralStates[i.state]
      : TEXT.wlWhy[i.why];
  const when =
    i.why === "reply" ? i.recorded_at : (i.waiting_since ?? i.recorded_at);
  return `${what} · ${siteWhenText(when, siteZone)}`;
}

export type Untimed = { no_response: string[]; no_outcome: string[] };

/** The warning for priorities with no timeout, or null when every priority has both. */
export function untimedWarning(u: Untimed | undefined): string | null {
  if (!u) return null;
  // In the order of urgency, not the order the service listed them.
  const order = ["routine", "urgent", "asap", "stat"];
  const words = order.filter(
    (w) => u.no_response.includes(w) || u.no_outcome.includes(w),
  );
  if (words.length === 0) return null;
  const names = words
    .map(
      (w) =>
        TEXT.referralPriorities[w as keyof typeof TEXT.referralPriorities] ?? w,
    )
    .join(", ");
  return TEXT.wlUntimed.replace("{list}", names);
}

/** The body of an acknowledge request: the version the person saw, so a newer answer is never swallowed. */
export function acknowledgeBody(i: WorkItem): { version: number } {
  return { version: i.version };
}

export type Worklist = {
  items: WorkItem[];
  limit: number;
  more?: boolean | null;
  untimed?: Untimed | null;
  site_time_zone?: string | null;
};
const WORKLIST = object<Worklist>({
  items: list(
    object<WorkItem>({
      referral_id: text,
      patient_id: text,
      version: count,
      state: word<WorklistState>(
        "requested",
        "cancel-requested",
        "accepted",
        "appointment-booked",
        "declined",
        "redirected",
        "no-show",
        "deferred",
        "information-requested",
        "interim-report",
        "completed",
        "cancelled",
      ),
      why: word<WorkItem["why"]>(
        "reply",
        "no-response",
        "no-outcome",
        "open-suspicion",
      ),
      recorded_at: text,
      waiting_since: maybe(text),
      drill: maybe(flag),
    }),
  ),
  limit: count,
  more: maybe(flag),
  untimed: maybe(
    object<Untimed>({ no_response: list(text), no_outcome: list(text) }),
  ),
  site_time_zone: maybe(text),
});
export const loadWorklist = () => read("/api/referrals/worklist", WORKLIST);

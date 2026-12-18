// Death assertions (BV-1, H-046), as staff see and act on them. Pure, apart from the two loaders. The
// service decides what is allowed and who may do it; this offers only the steps that fit where an
// assertion stands, and sends nothing without the words the service requires. Who is acting is the
// token: nothing here names a person. "Not known to have died" never means alive, so no text here says so.
import { siteWhenText } from "./access-log.js";
import { call, read } from "./api.js";
import {
  anyWord,
  count,
  either,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import { ltr, TEXT } from "./i18n.js";

export type Status =
  "reported" | "verified" | "certified" | "registered" | "withdrawn-in-error";
export type Source =
  | "registrar"
  | "national-demographics"
  | "hospital"
  | "general-practice"
  | "care-home"
  | "coroner"
  | "family-member"
  | "other-system";
export const SOURCES: Source[] = [
  "family-member",
  "hospital",
  "general-practice",
  "care-home",
  "coroner",
  "registrar",
  "national-demographics",
  "other-system",
];

export type Occurred =
  { kind: "known"; at: string } | { kind: "not-known"; reason: string };

export interface StoredAssertion {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  recorded_at: string;
  assertion: {
    source: Source;
    reported_by: { kind: "person" | "feed"; id: string };
    occurred: Occurred;
    status: Status;
    reason: string;
  };
}

export type Answer =
  | { answer: "not-known-to-have-died"; holds_contact: false }
  | {
      answer: "asserted";
      status: Exclude<Status, "withdrawn-in-error">;
      confirmed: boolean;
      occurred: string | null;
      dates_differ: boolean;
      holds_contact: true;
    };

type Asserted = Extract<Answer, { answer: "asserted" }>;
const ANSWER = either(
  object<Extract<Answer, { answer: "not-known-to-have-died" }>>({
    answer: word("not-known-to-have-died"),
    holds_contact: word(false),
  }),
  object<Asserted>({
    answer: word("asserted"),
    status: word<Asserted["status"]>(
      "reported",
      "verified",
      "certified",
      "registered",
    ),
    confirmed: flag,
    occurred: maybe(text) as Shape<string | null>,
    dates_differ: flag,
    holds_contact: word(true),
  }),
);
const ASSERTIONS = object<{ assertions: StoredAssertion[] }>({
  assertions: list(
    object<StoredAssertion>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      recorded_at: text,
      assertion: object<StoredAssertion["assertion"]>({
        source: anyWord<Source>(),
        reported_by: object<{ kind: "person" | "feed"; id: string }>({
          kind: anyWord<"person" | "feed">(),
          id: text,
        }),
        occurred: either(
          object<Extract<Occurred, { kind: "known" }>>({
            kind: word("known"),
            at: text,
          }),
          object<Extract<Occurred, { kind: "not-known" }>>({
            kind: word("not-known"),
            reason: text,
          }),
        ),
        status: word<Status>(
          "reported",
          "verified",
          "certified",
          "registered",
          "withdrawn-in-error",
        ),
        reason: text,
      }),
    }),
  ),
});

/** One report that waits for a person (`GET /api/death-reports`): a pointer, with no reason. */
export interface WaitingReport {
  assertion_id: string;
  patient_id: string;
  version: number;
  reported_at: string;
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean;
}

export interface DeathLoad {
  status: number;
  answer: Answer | null;
}

/** The one answer for a patient. Any status but 200 is a look that failed, never "nothing reported". */
export async function loadDeath(
  patientId: string,
  options: { background?: boolean; purpose?: string } = {},
): Promise<DeathLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/death`,
    undefined,
    options.purpose,
    { background: options.background, shape: ANSWER },
  );
  return {
    status: res.status,
    answer: res.status === 200 ? res.body : null,
  };
}

export async function loadAssertions(patientId: string): Promise<{
  status: number;
  assertions: StoredAssertion[];
}> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/death/assertions`,
    undefined,
    undefined,
    { shape: ASSERTIONS },
  );
  return {
    status: res.status,
    assertions: res.status === 200 ? res.body.assertions : [],
  };
}

export type BannerDeath =
  | { kind: "none" }
  | { kind: "unknown"; text: string }
  // `head` is the statement alone, for the strip of a small screen.
  | { kind: "asserted"; head: string; text: string };

/**
 * The banner's line. Nothing while loading, or when the page did not ask (a patient's own view);
 * nothing when no assertion stands, because silence there is not a statement that the person is
 * living; a failed look says so, because silence there would read as "nothing reported".
 */
export function bannerDeath(load: DeathLoad | null): BannerDeath {
  if (!load) return { kind: "none" };
  const a = load.answer;
  if (!a) return { kind: "unknown", text: TEXT.bannerDeathUnknown };
  if (a.answer !== "asserted") return { kind: "none" };
  const head = a.confirmed
    ? TEXT.bannerDeathConfirmed.replace("{status}", statusText(a.status))
    : TEXT.bannerDeathReported;
  const date = a.occurred
    ? TEXT.bannerDeathDate.replace("{date}", ltr(a.occurred))
    : TEXT.bannerDeathNoDate;
  const differ = a.dates_differ ? ` ${TEXT.bannerDeathDatesDiffer}` : "";
  return {
    kind: "asserted",
    head,
    text: `${head} ${date}${differ} ${TEXT.bannerDeathHeld}`,
  };
}

export function statusText(s: Status): string {
  return TEXT.deathStatuses[s];
}

/** The steps offered for an assertion (the service still decides, and keeps withdrawal to a clinician). */
export function stepsFor(status: Status): Status[] {
  const order: Status[] = ["verified", "certified", "registered"];
  if (status === "withdrawn-in-error") return [];
  const from = order.indexOf(status);
  return [...order.slice(from + 1), "withdrawn-in-error"];
}

export interface ReportForm {
  source: Source | "";
  date: string;
  noDateReason: string;
  reason: string;
}

export const emptyReport = (): ReportForm => ({
  source: "",
  date: "",
  noDateReason: "",
  reason: "",
});

/** The body of a report, or the sentence saying what to fix. A date, or why there is none, is required. */
export function reportBody(
  f: ReportForm,
):
  { ok: true; body: Record<string, unknown> } | { ok: false; problem: string } {
  if (!f.source) return { ok: false, problem: TEXT.deathSourceNeeded };
  const date = f.date.trim();
  const noDate = f.noDateReason.trim();
  if (!date && !noDate) return { ok: false, problem: TEXT.deathDateNeeded };
  const reason = f.reason.trim();
  if (!reason) return { ok: false, problem: TEXT.deathReasonNeeded };
  return {
    ok: true,
    body: {
      source: f.source,
      occurred: date
        ? { kind: "known", at: date }
        : { kind: "not-known", reason: noDate },
      reason,
    },
  };
}

/** The body of a step, or the sentence saying what to fix. */
export function stepBody(
  to: Status,
  expectedVersion: number,
  reason: string,
):
  { ok: true; body: Record<string, unknown> } | { ok: false; problem: string } {
  const why = reason.trim();
  if (!why) return { ok: false, problem: TEXT.deathReasonNeeded };
  return {
    ok: true,
    body: { expected_version: expectedVersion, to, reason: why },
  };
}

/** One assertion in a line: what, from where, and when it was written. */
export function assertionLine(a: StoredAssertion, zone?: string): string {
  const o = a.assertion.occurred;
  const date =
    o.kind === "known"
      ? TEXT.bannerDeathDate.replace("{date}", ltr(o.at))
      : TEXT.deathNoDateBecause.replace("{reason}", o.reason);
  return TEXT.deathLine
    .replace("{status}", statusText(a.assertion.status))
    .replace("{source}", TEXT.deathSources[a.assertion.source])
    .replace("{date}", date)
    .replace("{when}", siteWhenText(a.recorded_at, zone));
}

export interface WaitingList {
  items: WaitingReport[];
  limit: number;
  more: boolean;
  site_time_zone?: string;
}
const WAITING = object<WaitingList>({
  items: list(
    object<WaitingReport>({
      assertion_id: text,
      patient_id: text,
      version: count,
      reported_at: text,
      drill: maybe(flag),
    }),
  ),
  limit: count,
  more: flag,
  site_time_zone: maybe(text),
});
export const loadWaitingReports = () => read("/api/death-reports", WAITING);

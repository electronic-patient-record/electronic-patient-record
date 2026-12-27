// Refusals of treatment on the banner (RF-7, first slice): what the record says is refused, in its own words, found in
// seconds. "None recorded" is what this record knows and never "none", and a list that could not be read is louder than
// an empty one: treat it as not known. A role that may not read refusals (403) is shown no line at all.
// The wording is the author's and is UNREVIEWED: no clinician has timed or read it (RF-7, RF-1).
import { LATE_ENTRY, type LateEntry } from "./allergies.js";
import { call, mayWrite, offersBreakGlass } from "./api.js";
import {
  anyWord,
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
} from "./shape.js";
import { TEXT } from "./i18n.js";

/** One refusal as the API lists it: only what the banner needs. */
export interface ListedRefusal {
  id: string;
  /** The version on screen, for a change (a 409 when another came first). */
  version?: number | null;
  from_merged_record: boolean;
  refusal: {
    treatment: string;
    state: "stands" | "doubted" | "withdrawn" | "entered-in-error";
    identity: "certain" | "uncertain";
    // What the emergency sheet shows; the banner needs none of it.
    kind?: Kind | null;
    accepts?: string | null;
    circumstances?: string | null;
    if_life_at_risk?: "yes" | "no" | "not-stated" | null;
    form?: {
      written: Known;
      signed: Known;
      witnessed: Known;
      witnesses?: number | null;
      seen: "original" | "copy" | "not-seen";
      kept?: string | null;
    } | null;
    made_on?: string | null;
    confirmed_on?: string | null;
    said_by?: SaidBy | null;
    power_seen?: Known | null;
    doubt?: string | null;
    withdrawal?: {
      how: "spoken" | "written" | "conduct";
      noticed_by: string;
      at: string;
    } | null;
    late_entry?: LateEntry | null;
  };
}

export type Known = "yes" | "no" | "not-known";
export type Kind =
  | "spoken-now"
  | "advance"
  | "order"
  | "representative"
  | "parent"
  | "carried"
  | "reported";
export type SaidBy =
  | "patient"
  | "attorney"
  | "guardian"
  | "parent"
  | "relative"
  | "clinician"
  | "other";

export interface RefusalData {
  refusals: ListedRefusal[];
  summary: { state: "recorded" | "all-withdrawn" | "none-recorded" };
}

type Refused = ListedRefusal["refusal"];
const known = word<Known>("yes", "no", "not-known");
// The state and who it is about decide whether a refusal is shown, and how loudly: one with a state this page does not
// know must not be left out in silence, so the whole list is then unreadable. The rest is shown as text.
export const REFUSALS = object<RefusalData>({
  refusals: list(
    object<ListedRefusal>({
      id: text,
      version: maybe(count),
      from_merged_record: flag,
      refusal: object<Refused>({
        treatment: text,
        state: word<Refused["state"]>(
          "stands",
          "doubted",
          "withdrawn",
          "entered-in-error",
        ),
        identity: word<Refused["identity"]>("certain", "uncertain"),
        kind: maybe(anyWord<Kind>()),
        accepts: maybe(text),
        circumstances: maybe(text),
        if_life_at_risk: maybe(
          word<"yes" | "no" | "not-stated">("yes", "no", "not-stated"),
        ),
        form: maybe(
          object<NonNullable<Refused["form"]>>({
            written: known,
            signed: known,
            witnessed: known,
            witnesses: maybe(count),
            seen: word<"original" | "copy" | "not-seen">(
              "original",
              "copy",
              "not-seen",
            ),
            kept: maybe(text),
          }),
        ),
        made_on: maybe(text),
        confirmed_on: maybe(text),
        said_by: maybe(anyWord<SaidBy>()),
        power_seen: maybe(known),
        doubt: maybe(text),
        withdrawal: maybe(
          object<NonNullable<Refused["withdrawal"]>>({
            how: word<"spoken" | "written" | "conduct">(
              "spoken",
              "written",
              "conduct",
            ),
            noticed_by: text,
            at: text,
          }),
        ),
        late_entry: maybe(LATE_ENTRY),
      }),
    }),
  ),
  summary: object<RefusalData["summary"]>({
    state: word<RefusalData["summary"]["state"]>(
      "recorded",
      "all-withdrawn",
      "none-recorded",
    ),
  }),
});

export interface RefusalLoad {
  status: number;
  data: RefusalData | null;
  /** On a 403: the API says break-the-glass could lift the refusal. */
  offer?: boolean;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

export async function loadRefusals(
  patientId: string,
  purpose?: string,
  options: { background?: boolean } = {},
): Promise<RefusalLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/treatment-refusals`,
    undefined,
    purpose,
    { ...options, shape: REFUSALS },
  );
  const offer = res.status === 403 && offersBreakGlass(res.body);
  return {
    status: res.status,
    data: res.status === 200 ? res.body : null,
    offer,
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

/** One refusal in a line, whatever its state: what is refused, in the record's own words, and what would change its meaning. */
export function refusalText(r: Refused): string {
  return [
    `${TEXT.emStates[r.state]}: ${r.treatment}`,
    r.circumstances ? `${TEXT.emCircumstances}: ${r.circumstances}` : null,
    r.if_life_at_risk
      ? `${TEXT.emLifeAtRisk}: ${TEXT.emLifeWords[r.if_life_at_risk]}`
      : null,
    r.doubt ? `${TEXT.emDoubt}: ${r.doubt}` : null,
    r.identity === "uncertain" ? TEXT.refusalIdentityUncertain : null,
  ]
    .filter((part): part is string => part !== null)
    .join(" · ");
}

/** The banner's line: `show` false for a role that may not read refusals; `loud` for one recorded, break-the-glass-gated, or unreadable. */
export function bannerRefusals(load: RefusalLoad | null): {
  show: boolean;
  text: string;
  loud: boolean;
} {
  if (load === null)
    return { show: true, text: TEXT.refusalChecking, loud: false };
  if (load.status === 403) {
    if (load.offer) {
      return { show: true, text: TEXT.refusalLoadFailed, loud: true };
    }
    return { show: false, text: "", loud: false };
  }
  if (load.status !== 200 || !load.data) {
    return { show: true, text: TEXT.refusalLoadFailed, loud: true };
  }
  const { summary, refusals } = load.data;
  if (summary.state === "none-recorded") {
    return { show: true, text: TEXT.refusalNoneRecorded, loud: false };
  }
  if (summary.state === "all-withdrawn") {
    return { show: true, text: TEXT.refusalAllWithdrawn, loud: false };
  }
  // Those that stand first, then those in doubt; each in the record's own words, with what is uncertain about it.
  const order = { stands: 0, doubted: 1 } as const;
  const shown = refusals
    .filter(
      (r) => r.refusal.state === "stands" || r.refusal.state === "doubted",
    )
    .sort(
      (a, b) =>
        order[a.refusal.state as "stands" | "doubted"] -
        order[b.refusal.state as "stands" | "doubted"],
    )
    .map((r) => {
      const marks = [
        r.refusal.state === "doubted" ? TEXT.refusalDoubted : null,
        r.refusal.identity === "uncertain"
          ? TEXT.refusalIdentityUncertain
          : null,
        r.from_merged_record ? TEXT.refusalFromMerged : null,
      ].filter((m): m is string => m !== null);
      return marks.length > 0
        ? `${r.refusal.treatment} (${marks.join(", ")})`
        : r.refusal.treatment;
    });
  return { show: true, text: shown.join("; "), loud: true };
}

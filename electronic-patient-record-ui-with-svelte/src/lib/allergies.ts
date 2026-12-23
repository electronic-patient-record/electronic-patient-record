// Allergies (RC-5, in part) as the pages see them, and the one line the patient banner shows.
//
// The line must never read as "none" unless a clinician said so: every state where the system does
// not KNOW says so in words ("not recorded", "not shown to your role", "could not be loaded"), and
// each of them adds that this does not mean there are none.
import { readerZone, siteWhenText } from "./access-log.js";
import { call, mayWrite, offersBreakGlass } from "./api.js";
import {
  anyWord,
  byKey,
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
import { TEXT } from "./i18n.js";
import { NOTICE, typedInstant, type Notice } from "./vitals.js";

export type Criticality = "low" | "high" | "unable-to-assess";
export type AllergyStatus = "active" | "inactive" | "entered-in-error";
export type Category = "food" | "medication" | "environment" | "biologic";

/** Why an entry is recorded after the care happened (CA-9). */
export type LateSource = "downtime" | "retrospective";

/** When it happened, for an entry written later; `recorded_at` stays the time of writing (CA-9). */
export interface LateEntry {
  occurred_at: string;
  source: LateSource;
}

/**
 * A late entry from the form, or the sentence saying what to fix. The time typed is read in the **site's** zone, as every
 * typed time is (AC-7, H-103): never on this device's clock, which may be in another zone. One the clocks skipped is
 * refused, and one they repeated needs `instant`, the one of the two that was chosen.
 */
export function lateEntryFromForm(
  wall: string,
  zone: string | undefined,
  instant: string | undefined,
  source: LateSource,
): { entry: LateEntry } | { problem: string } {
  if (!zone) return { problem: TEXT.siteTimeNoZonePast };
  if (!wall.trim()) return { problem: TEXT.allergyLateWhen };
  const when = typedInstant(wall, zone, instant);
  return "at" in when
    ? { entry: { occurred_at: when.at, source } }
    : { problem: when.problem };
}

/** "Happened 2026-12-13 22:15 CET (21:15 UTC); entered later: Written on paper during a downtime". */
export function lateEntryText(late: LateEntry, zone = readerZone()): string {
  return TEXT.allergyLateShown
    .replace("{when}", siteWhenText(late.occurred_at, zone))
    .replace("{source}", TEXT.lateSources[late.source]);
}

export interface AllergyRecord {
  substance: string;
  coding?: { system: string; code: string } | null;
  category?: Category | null;
  criticality?: Criticality | null;
  reaction?: string | null;
  onset?: string | null;
  status: AllergyStatus;
  late_entry?: LateEntry | null;
}

export interface StoredAllergy {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  recorded_at: string;
  allergy: AllergyRecord;
}

export type AllergySummary =
  | {
      state: "active";
      items: { substance: string; criticality?: Criticality | null }[];
    }
  | { state: "no-known"; asserted_at: string; asserted_by: string }
  | { state: "none-active"; inactive: number }
  | { state: "not-recorded" };

export interface AllergyData {
  allergies: StoredAllergy[];
  statement: {
    version: number;
    author: string;
    recorded_at: string;
    no_known_allergies: boolean;
  } | null;
  summary: AllergySummary;
  /** What a reader must be told about each allergy with an amendment request (RC-4), by id. */
  amendment_notices?: Record<string, Notice[]>;
}

/** A late entry's two facts; both are there or the entry is not one. */
export const LATE_ENTRY = object<LateEntry>({
  occurred_at: text,
  source: word<LateSource>("downtime", "retrospective"),
});

// A risk or kind the page does not know is shown as one not known, never as low (`stripAllergies`), so any text is let
// through there; a status or a state of the list it does not know makes the whole answer unreadable.
export const ALLERGIES = object<AllergyData>({
  allergies: list(
    object<StoredAllergy>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      recorded_at: text,
      allergy: object<AllergyRecord>({
        substance: text,
        coding: maybe(
          object<{ system: string; code: string }>({
            system: text,
            code: text,
          }),
        ),
        category: maybe(anyWord<Category>()),
        criticality: maybe(anyWord<Criticality>()),
        reaction: maybe(text),
        onset: maybe(text),
        status: word<AllergyStatus>("active", "inactive", "entered-in-error"),
        late_entry: maybe(LATE_ENTRY),
      }),
    }),
  ),
  statement: maybe(
    object<NonNullable<AllergyData["statement"]>>({
      version: count,
      author: text,
      recorded_at: text,
      no_known_allergies: flag,
    }),
  ) as Shape<AllergyData["statement"]>,
  summary: either(
    either(
      object<Extract<AllergySummary, { state: "active" }>>({
        state: word("active"),
        items: list(
          object<{ substance: string; criticality?: Criticality | null }>({
            substance: text,
            criticality: maybe(anyWord<Criticality>()),
          }),
        ),
      }),
      object<Extract<AllergySummary, { state: "no-known" }>>({
        state: word("no-known"),
        asserted_at: text,
        asserted_by: text,
      }),
    ),
    either(
      object<Extract<AllergySummary, { state: "none-active" }>>({
        state: word("none-active"),
        inactive: count,
      }),
      object<Extract<AllergySummary, { state: "not-recorded" }>>({
        state: word("not-recorded"),
      }),
    ),
  ),
  amendment_notices: maybe(byKey(list(NOTICE))),
});

/** One allergy in a line: the substance, its risk in words, and its status. */
export function allergyLine(a: StoredAllergy): string {
  return [
    a.allergy.substance,
    a.allergy.criticality
      ? `(${TEXT.allergyCriticalities[a.allergy.criticality]})`
      : "",
    `· ${TEXT.allergyStatusLabels[a.allergy.status]}`,
  ]
    .filter(Boolean)
    .join(" ");
}

/** What the API said: the status, and the data when it was 200. */
export interface AllergyLoad {
  status: number;
  data: AllergyData | null;
  /** On a 403: the API says break-the-glass could lift the refusal. */
  offer?: boolean;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

export async function loadAllergies(
  patientId: string,
  purpose?: string,
  options: { background?: boolean } = {},
): Promise<AllergyLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/allergies`,
    undefined,
    purpose,
    { ...options, shape: ALLERGIES },
  );
  const offer = res.status === 403 && offersBreakGlass(res.body);
  return {
    status: res.status,
    data: res.status === 200 ? res.body : null,
    ...(offer ? { offer: true } : {}),
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

// Read at each call, not at module load, so the words follow the reader's locale (`i18n.ts`).
const riskWords = (): Record<string, string> => ({
  high: TEXT.allergyRiskHigh,
  low: TEXT.allergyRiskLow,
  "unable-to-assess": TEXT.allergyRiskUnassessed,
});

/** One active allergy in words, with its risk when one was stated. */
function itemWords(i: {
  substance: string;
  criticality?: string | null;
}): string {
  const risk = i.criticality ? riskWords()[i.criticality] : undefined;
  return risk ? `${i.substance} (${risk})` : i.substance;
}

/** How long a list of allergies on the strip of a small screen may be before low-risk ones are counted. */
export const STRIP_ALLERGIES = 60;

/**
 * The allergy line for the strip that stays in sight on a small screen (XP-3). What may be life-critical stays (the
 * maintainer's answers to OQ-XP2): **every allergy is named that is marked high risk, or whose risk was not stated or not
 * assessed, however many there are**, because an unknown risk is not a low one. Only those recorded as low risk may be
 * counted: of them it gives what fits, and how many more there are as `+n`; never fewer without the number. The words for
 * "not recorded", "not shown to you" and a failed look are the banner's own and are never shortened.
 *
 * The text of a reaction ("anaphylaxis") is not read: one recorded as low risk may be counted whatever it says.
 */
export function stripAllergies(
  load: AllergyLoad | null,
  siteZone?: string,
): { text: string; high: boolean } {
  const line = bannerAllergies(load, siteZone);
  const summary = load?.status === 200 ? load.data?.summary : undefined;
  if (summary?.state !== "active" || line.text.length <= STRIP_ALLERGIES) {
    return line;
  }
  const high = summary.items.filter((i) => i.criticality === "high");
  const low = summary.items.filter((i) => i.criticality === "low");
  // Whatever else it says, or does not say, is an unknown risk.
  const unknown = summary.items.filter(
    (i) => i.criticality !== "high" && i.criticality !== "low",
  );
  const shown = [...high, ...unknown].map((i) => itemWords(i));
  for (const item of low) {
    const words = itemWords(item);
    // One that is too long by itself is still given: a number alone names nothing.
    if (
      shown.length > 0 &&
      [...shown, words].join(", ").length > STRIP_ALLERGIES
    ) {
      break;
    }
    shown.push(words);
  }
  const more = summary.items.length - shown.length;
  const text = shown.join(", ");
  return { text: more > 0 ? `${text}, +${more}` : text, high: line.high };
}

/** The banner's allergy line, and whether it carries a high-risk allergy (shown more strongly). */
export function bannerAllergies(
  load: AllergyLoad | null,
  siteZone?: string,
): {
  text: string;
  high: boolean;
} {
  if (load === null) return { text: TEXT.allergyChecking, high: false };
  if (load.status === 403) {
    return { text: TEXT.allergyNotShown, high: false };
  }
  if (load.status !== 200 || !load.data) {
    return { text: TEXT.allergyLoadFailed, high: false };
  }
  const s = load.data.summary;
  switch (s.state) {
    case "active":
      return {
        text: s.items.map((i) => itemWords(i)).join(", "),
        high: s.items.some((i) => i.criticality === "high"),
      };
    case "no-known":
      return {
        text: TEXT.allergyNoKnown.replace(
          "{when}",
          siteWhenText(s.asserted_at, siteZone),
        ),
        high: false,
      };
    case "none-active":
      return {
        text: TEXT.allergyNoneActive.replace("{n}", String(s.inactive)),
        high: false,
      };
    default:
      return { text: TEXT.bannerAllergiesUnknown, high: false };
  }
}

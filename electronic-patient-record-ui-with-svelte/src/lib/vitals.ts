// Vital signs (RC-6) as the page sees them. Pure, apart from `loadObservations`.
//
// Three rules the words and the form keep (hazard H-034):
//  - a missing value says why, and is never shown as 0 or as a dash;
//  - no range means "not assessed", never "normal": a flag is only ever words the API computed;
//  - an empty or unreadable number is not a number: it can never be sent as 0.
import { siteWhenText } from "./access-log.js";
import { call, mayWrite } from "./api.js";
import {
  anyWord,
  byKey,
  count,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import { ltr, TEXT } from "./i18n.js";

export type Flag = "critical-low" | "low" | "normal" | "high" | "critical-high";
export type AbsentReason = "not-done" | "declined" | "failed" | "unknown";
/** Why a patient gave no pain score: for a pain score only (PN-3, H-096). */
export type ScoreAbsentReason =
  "not-asked" | "unable-to-self-report" | "asleep";
export type ObservationStatus = "final" | "entered-in-error";

export interface Range {
  low?: number | null;
  high?: number | null;
}

/** What the API sends for one observation (the record is flat). */
/** The score before an intervention, and when the intervention was (PN-8, H-100). */
export interface Reassessment {
  observation_id: string;
  intervention_at: string;
}

export interface StoredObservation {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  recorded_at: string;
  site_zone: string;
  code: string;
  value?: number | null;
  unit?: string | null;
  absent_reason?: AbsentReason | ScoreAbsentReason | null;
  range?: Range | null;
  critical?: Range | null;
  reassesses?: Reassessment | null;
  effective_at: string;
  status: ObservationStatus;
  flag: Flag | null;
}

/** What a reader of a record must be told about a request to amend it (RC-4, H-035). */
export type Notice =
  | { notice: "pending" }
  | { notice: "amended"; version: number }
  | { notice: "refused"; ground: string; disagreement?: string | null };

/** A notice as it must arrive. Its kind may be one this page does not know: `noticeText` still tells it. */
export const NOTICE = object<Pick<Notice, "notice">>({
  notice: anyWord<Notice["notice"]>(),
}) as Shape<Notice>;

/**
 * The notice in words. A notice this page does not know is still told, in general words: a dispute
 * is never left out because the page is older than the service.
 */
export function noticeText(n: Notice): string {
  switch (n.notice) {
    case "pending":
      return TEXT.noticePending;
    case "amended":
      return TEXT.noticeAmended.replace("{n}", String(n.version));
    case "refused": {
      const ground =
        (TEXT.noticeGrounds as Record<string, string>)[n.ground] ??
        TEXT.noticeGroundUnknown;
      const said = n.disagreement?.trim()
        ? ` ${TEXT.noticeStatement} ${n.disagreement.trim()}`
        : ` ${TEXT.noticeNoStatement}`;
      return `${TEXT.noticeRefused} ${ground}${said}`;
    }
    default:
      return TEXT.noticeUnknown;
  }
}

/** The vital signs the service accepts: one unit each, no conversion. */
export const VITALS = [
  { loinc: "8480-6", key: "systolic", unit: "mm[Hg]" },
  { loinc: "8462-4", key: "diastolic", unit: "mm[Hg]" },
  { loinc: "8867-4", key: "heartRate", unit: "/min" },
  { loinc: "9279-1", key: "respiratoryRate", unit: "/min" },
  { loinc: "8310-5", key: "temperature", unit: "Cel" },
  { loinc: "59408-5", key: "oxygenSaturation", unit: "%" },
  { loinc: "29463-7", key: "weight", unit: "kg" },
  { loinc: "8302-2", key: "height", unit: "cm" },
] as const;

export type VitalKey = (typeof VITALS)[number]["key"];

/**
 * Pain scores that are read here (PN-3); they are recorded in `PainEntry.svelte` (PN-4). The code is the instrument, so two
 * instruments are two lists and never one (H-095). A score is out of something, and has no normal range.
 */
const SCORES = [{ loinc: "72514-3", of: 10 }] as const;
const scoreOf = (code: string) => SCORES.find((s) => s.loinc === code);

const UNIT_LABEL: Record<string, string> = {
  "mm[Hg]": "mmHg",
  "/min": "/min",
  Cel: "°C",
  "%": "%",
  kg: "kg",
  cm: "cm",
};

/** The unit as a person writes it. An unknown unit is shown as it came, never guessed. */
export const unitLabel = (unit: string): string => UNIT_LABEL[unit] ?? unit;

/** The vital's name, or the code itself for one this does not know. */
export function vitalName(code: string): string {
  if (scoreOf(code)) return TEXT.painNumeric;
  const v = VITALS.find((x) => x.loinc === code);
  return v ? TEXT.vitalNames[v.key] : code;
}

/** The number text as a number, or null for anything that is not plainly one (empty is never 0). */
export function parseNumber(text: string): number | null {
  const t = text.trim();
  if (!/^-?\d+([.,]\d+)?$/.test(t)) return null;
  const n = Number(t.replace(",", "."));
  return Number.isFinite(n) ? n : null;
}

/** "72 /min", or why there is no value. Never "0" or a dash for a value that is not there. */
export function valueText(o: StoredObservation): string {
  if (o.value === null || o.value === undefined) {
    const why = o.absent_reason
      ? { ...TEXT.vitalAbsent, ...TEXT.painAbsent }[o.absent_reason]
      : TEXT.vitalAbsentUnstated;
    return `${TEXT.vitalNoValue} ${why}`;
  }
  const score = scoreOf(o.code);
  if (score) return ltr(`${o.value}/${score.of}`);
  const unit = o.unit ? ` ${unitLabel(o.unit)}` : "";
  return ltr(
    `${new Intl.NumberFormat("en", { maximumFractionDigits: 6 }).format(o.value)}${unit}`,
  );
}

/**
 * Where the value sits, in words. A value with no flag says it was not assessed and why; nothing here
 * ever says "normal" except the API's own `normal`, which means "within the range the sender gave".
 */
export function assessmentText(o: StoredObservation): string {
  if (o.value === null || o.value === undefined)
    return TEXT.vitalNotAssessedNoValue;
  // "Not assessed" beside a pain score would be read as pain that nobody assessed.
  if (scoreOf(o.code)) return TEXT.painNoRange;
  if (o.flag === null || o.flag === undefined)
    return TEXT.vitalNotAssessedNoRange;
  return TEXT.vitalFlags[o.flag];
}

/** The reference range as text ("60 to 100"), or null when none was given. */
export function rangeText(r: Range | null | undefined): string | null {
  if (!r) return null;
  const low = r.low ?? null;
  const high = r.high ?? null;
  if (low === null && high === null) return null;
  if (low !== null && high !== null)
    return `${ltr(String(low))} ${TEXT.vitalRangeTo} ${ltr(String(high))}`;
  return low !== null
    ? `${TEXT.vitalRangeFrom} ${ltr(String(low))}`
    : `${TEXT.vitalRangeUpTo} ${ltr(String(high))}`;
}

/** A first entry written more than this long after the measurement says so (SW-2). A guess, for review. */
export const LATE_AFTER_MINUTES = 60;

/** How long after the measurement a first entry was written, in minutes, or null when it is not late. */
export function lateByMinutes(o: StoredObservation): number | null {
  if (o.version !== 1) return null;
  const gap = (Date.parse(o.recorded_at) - Date.parse(o.effective_at)) / 60_000;
  return gap > LATE_AFTER_MINUTES ? gap : null;
}

export function gapText(minutes: number): string {
  const whole = Math.floor(minutes);
  if (whole < 120) return TEXT.vitalGapMinutes.replace("{n}", String(whole));
  const hours = Math.floor(whole / 60);
  if (hours < 48) return TEXT.vitalGapHours.replace("{n}", String(hours));
  return TEXT.vitalGapDays.replace("{n}", String(Math.floor(hours / 24)));
}

/**
 * When this version was written, by the database's clock, beside the measured time the writer gave.
 * A correction is written later by its nature, so it says which version and is not called late. Late
 * says only when it was written: it cannot show whether what was written is true.
 */
export function writtenText(o: StoredObservation, siteZone?: string): string {
  const when = siteWhenText(o.recorded_at, siteZone);
  if (o.version !== 1) return TEXT.vitalVersionWritten.replace("{when}", when);
  const late = lateByMinutes(o);
  if (late === null) return TEXT.vitalWritten.replace("{when}", when);
  return TEXT.vitalWrittenLate
    .replace("{when}", when)
    .replace("{gap}", gapText(late));
}

/** One line: name, value, the words on where it sits, when it was measured on the site's clock, and when it was written. */
export function vitalLine(o: StoredObservation, siteZone?: string): string {
  return [
    vitalName(o.code),
    valueText(o),
    assessmentText(o),
    siteWhenText(o.effective_at, siteZone),
    writtenText(o, siteZone),
  ].join(" · ");
}

/** One vital's readings over time. */
/** {@link vitalLine}, and whether it was entered in error: for a list that shows every one. */
export const vitalFullLine = (
  o: StoredObservation,
  siteZone?: string,
): string =>
  o.status === "entered-in-error"
    ? `${vitalLine(o, siteZone)} · ${TEXT.anEnteredInError}`
    : vitalLine(o, siteZone);

export interface Trend {
  code: string;
  name: string;
  /** Newest first. */
  rows: StoredObservation[];
}

/**
 * The standing readings grouped by vital, in the order of `VITALS` (a code this page does not know
 * comes last, under its code), each newest first. An entry in error is left out. A reading with no
 * value stays as a row, with its reason: a gap is not a zero and not a missing row. Nothing is
 * averaged, smoothed or interpolated, and no flag is computed here.
 */
export function trends(observations: StoredObservation[]): Trend[] {
  const standing = observations.filter((o) => o.status !== "entered-in-error");
  const known: string[] = [...VITALS, ...SCORES].map((v) => v.loinc);
  const codes = [
    ...known.filter((c) => standing.some((o) => o.code === c)),
    ...[...new Set(standing.map((o) => o.code))]
      .filter((c) => !known.includes(c))
      .sort(),
  ];
  return codes.map((code) => ({
    code,
    name: vitalName(code),
    rows: standing
      .filter((o) => o.code === code)
      .sort((a, b) => Date.parse(b.effective_at) - Date.parse(a.effective_at)),
  }));
}

/** One stored version, with the reason it was written. */
export type ObservationVersion = StoredObservation & { reason?: string | null };

export interface HistoryLoad {
  status: number;
  versions: ObservationVersion[] | null;
}

const RANGE = maybe(object<Range>({ low: maybe(count), high: maybe(count) }));
// Each word here decides what a line says (a flag, why there is no value, whether it stands), so one the page does not
// know is not shown as a gap. A code or a unit it does not know is shown as it came.
const OBSERVED: {
  [K in keyof StoredObservation]-?: Shape<StoredObservation[K]>;
} = {
  id: text,
  patient_id: text,
  version: count,
  author: text,
  recorded_at: text,
  site_zone: text,
  code: text,
  value: maybe(count),
  unit: maybe(text),
  absent_reason: maybe(
    word<AbsentReason | ScoreAbsentReason>(
      "not-done",
      "declined",
      "failed",
      "unknown",
      "not-asked",
      "unable-to-self-report",
      "asleep",
    ),
  ),
  range: RANGE,
  critical: RANGE,
  reassesses: maybe(
    object<Reassessment>({ observation_id: text, intervention_at: text }),
  ),
  effective_at: text,
  status: word<ObservationStatus>("final", "entered-in-error"),
  flag: word<Flag | null>(
    "critical-low",
    "low",
    "normal",
    "high",
    "critical-high",
    null,
  ),
};
export interface ObservationList {
  observations: StoredObservation[];
  amendment_notices?: Record<string, Notice[]> | null;
}
export const OBSERVATIONS = object<ObservationList>({
  observations: list(object<StoredObservation>(OBSERVED)),
  amendment_notices: maybe(byKey(list(NOTICE))),
});
const VERSIONS = object<{ versions: ObservationVersion[] }>({
  versions: list(
    object<ObservationVersion>({ ...OBSERVED, reason: maybe(text) }),
  ),
});

/** Every version of one observation, oldest first. */
export async function loadHistory(
  patientId: string,
  observationId: string,
): Promise<HistoryLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/observations/${observationId}/versions`,
    undefined,
    undefined,
    { shape: VERSIONS },
  );
  return {
    status: res.status,
    versions: res.status === 200 ? res.body.versions : null,
  };
}

export interface VitalsLoad {
  status: number;
  observations: StoredObservation[] | null;
  /** By observation id; an observation with no request has no key. */
  notices: Record<string, Notice[]>;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

export async function loadObservations(
  patientId: string,
  options: { background?: boolean; purpose?: string } = {},
): Promise<VitalsLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/observations`,
    undefined,
    options.purpose,
    { background: options.background, shape: OBSERVATIONS },
  );
  return {
    status: res.status,
    observations: res.status === 200 ? res.body.observations : null,
    notices: res.status === 200 ? (res.body.amendment_notices ?? {}) : {},
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

// ---- Time: a wall-clock time typed in the form is the site's, and is sent as the UTC instant ----

function zoneOffsetMs(zone: string, atUtcMs: number): number {
  const p = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    hourCycle: "h23",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).formatToParts(new Date(atUtcMs));
  const g = (k: string) => Number(p.find((x) => x.type === k)?.value ?? "0");
  const asUtc = Date.UTC(
    g("year"),
    g("month") - 1,
    g("day"),
    g("hour"),
    g("minute"),
    g("second"),
  );
  return asUtc - Math.floor(atUtcMs / 1000) * 1000;
}

/** What a wall-clock time in a zone is: nothing, one instant, none (the clock skipped it), or two (it repeated it). */
export type WallTimes =
  | { kind: "invalid" }
  | { kind: "skipped" }
  | { kind: "one"; at: string }
  | { kind: "repeated"; choices: { at: string; offset: string }[] };

function offsetText(ms: number): string {
  const minutes = Math.abs(Math.round(ms / 60_000));
  const two = (n: number) => String(n).padStart(2, "0");
  return `UTC${ms < 0 ? "-" : "+"}${two(Math.floor(minutes / 60))}:${two(minutes % 60)}`;
}

/**
 * The instants a wall-clock time ("2026-10-26T09:30", as a datetime-local box gives it) names in `zone`, as RFC 3339 in
 * UTC. Nothing is chosen for the reader (AG-4): a time the zone skips (the hour a clock goes forward) names none, and one
 * it repeats (the hour a clock goes back) names two, earlier first, each with its offset.
 */
export function wallTimes(wall: string, zone: string): WallTimes {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec(wall.trim());
  if (!m) return { kind: "invalid" };
  const [y, mo, d, h, mi] = m.slice(1).map(Number) as [
    number,
    number,
    number,
    number,
    number,
  ];
  const probe = new Date(Date.UTC(y, mo - 1, d, h, mi));
  if (
    probe.getUTCFullYear() !== y ||
    probe.getUTCMonth() !== mo - 1 ||
    probe.getUTCDate() !== d ||
    probe.getUTCHours() !== h ||
    probe.getUTCMinutes() !== mi
  ) {
    return { kind: "invalid" };
  }
  try {
    const asUtc = probe.getTime();
    const day = 86_400_000;
    // Every offset the zone has within a day of it: an instant is real if its own offset gives this wall time back.
    const offsets = new Set(
      [-day, 0, day].map((by) => zoneOffsetMs(zone, asUtc + by)),
    );
    const choices = [...offsets]
      .map((offset) => ({ utc: asUtc - offset, offset }))
      .filter((c) => zoneOffsetMs(zone, c.utc) === c.offset)
      .sort((a, b) => a.utc - b.utc)
      .map((c) => ({
        at: new Date(c.utc).toISOString().replace(/\.\d{3}Z$/, "Z"),
        offset: offsetText(c.offset),
      }));
    const [first] = choices;
    if (!first) return { kind: "skipped" };
    return choices.length === 1
      ? { kind: "one", at: first.at }
      : { kind: "repeated", choices };
  } catch {
    return { kind: "invalid" };
  }
}

/**
 * The instant a typed wall time names in the site's zone, or the sentence saying what to fix. Every form with a typed
 * time reads it this way (XP-18). `instant` is the one chosen for a time the clock repeats.
 */
export function typedInstant(
  wall: string,
  zone: string | undefined,
  instant?: string,
  now = false,
): { at: string } | { problem: string } {
  // "Now" is chosen: the moment of sending, in UTC, which needs no zone (CQ-48).
  if (now) return { at: thisMinute() };
  // No site zone is set: nothing typed is read, and UTC is not assumed (CQ-48).
  if (!zone) return { problem: TEXT.siteTimeNoZone };
  const times = wallTimes(wall, zone);
  switch (times.kind) {
    case "invalid":
      return { problem: TEXT.vitalTimeInvalid };
    case "skipped":
      return { problem: TEXT.vitalTimeSkipped };
    case "one":
      return { at: times.at };
    case "repeated": {
      const chosen = times.choices.find((c) => c.at === instant);
      return chosen ? { at: chosen.at } : { problem: TEXT.vitalTimeRepeated };
    }
  }
}

/** Now as a UTC instant, to the minute: a new entry claims no seconds. */
export function thisMinute(): string {
  return new Date(Math.floor(Date.now() / 60_000) * 60_000)
    .toISOString()
    .replace(/\.\d{3}Z$/, "Z");
}

/** The wall time in the site's zone to show for a stored instant, or "" for something that is not one. */
export function siteInput(at: string, zone: string | undefined): string {
  return !zone || Number.isNaN(Date.parse(at))
    ? ""
    : nowInZone(new Date(at), zone);
}

/** An instant and the wall time the form shows for it. */
export interface KeptInstant {
  at: string;
  measuredAt: string;
}

/** The instant a form starts from. While its wall time is not edited, the instant is sent back exactly (AG-4). */
export function keepInstant(at: string, zone: string | undefined): KeptInstant {
  return { at, measuredAt: siteInput(at, zone) };
}

/** A typed time after the site's zone changed under it. */
export interface Rezoned {
  /** The wall time to show in the new zone, or "" when the old one named no single instant. */
  value: string;
  /** The instant to choose when the new wall time is one the clock repeats. */
  instant: string;
  /** The instant that was meant, exactly as it was held; null when there was none to keep. */
  at: string | null;
}

/**
 * A form's time when the zone it is read in changes while the form is open (CQ-61, H-034, H-087). The instant that was
 * meant is kept and shown again as the new zone's wall time; the old wall time is never read again in the new zone.
 * `kept` is what the form started from: while its wall time is unchanged the instant is kept exactly, seconds included.
 * A typed time that named no single instant in the old zone (not a time, skipped, or repeated with none chosen) is
 * cleared, so the form asks for it again under the new zone's name. `keptWall` is for a form that holds only the wall
 * time it started from, already in the new zone: it settles a repeated time that was never edited.
 */
export function rezoneTimeInput(
  f: {
    value: string;
    instant?: string;
    kept?: KeptInstant | null;
    keptWall?: string | null;
  },
  from: string | undefined,
  to: string | undefined,
): Rezoned {
  let at: string | null = null;
  if (f.kept && f.kept.measuredAt === f.value) at = f.kept.at;
  else if (from && f.value) {
    const times = wallTimes(f.value, from);
    if (times.kind === "one") at = times.at;
    else if (times.kind === "repeated") {
      const chosen =
        times.choices.find((c) => c.at === f.instant) ??
        (f.keptWall && to
          ? times.choices.find((c) => siteInput(c.at, to) === f.keptWall)
          : undefined);
      at = chosen?.at ?? null;
    }
  }
  if (at === null || !to) return { value: "", instant: "", at };
  const value = siteInput(at, to);
  const again = wallTimes(value, to);
  const instant =
    again.kind === "repeated"
      ? (again.choices.find((c) => Date.parse(c.at) === minuteOf(at))?.at ?? "")
      : "";
  return { value, instant, at };
}

const minuteOf = (at: string): number =>
  Math.floor(Date.parse(at) / 60_000) * 60_000;

/** Now as the site's wall-clock "YYYY-MM-DDTHH:mm", for the form's default. */
export function nowInZone(now: Date, zone: string): string {
  try {
    const p = new Intl.DateTimeFormat("en-US", {
      timeZone: zone,
      hourCycle: "h23",
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    }).formatToParts(now);
    const g = (k: string) => p.find((x) => x.type === k)?.value ?? "00";
    return `${g("year")}-${g("month")}-${g("day")}T${g("hour")}:${g("minute")}`;
  } catch {
    return now.toISOString().slice(0, 16);
  }
}

// ---- The form's fields as a request ----

export interface VitalForm {
  vital: VitalKey;
  value: string;
  /** No value: a reason is required, and the value box is ignored. */
  noValue: boolean;
  absentReason: AbsentReason | "";
  low: string;
  high: string;
  /** Wall time in the site's zone. */
  measuredAt: string;
  /** Absent when no site zone is set: only a kept instant can then be sent. */
  siteZone: string | undefined;
  /** What the form started from: sent as it is while `measuredAt` is not edited. */
  kept?: KeptInstant | null;
  /** The instant chosen for a wall time the clock repeats. */
  instant?: string;
  /** "Now" is chosen: the typed time is ignored. */
  now?: boolean;
}

/** The measured instant the form names, or the sentence saying what to fix. */
function measuredInstant(f: VitalForm): { at: string } | { problem: string } {
  if (f.now) return typedInstant("", f.siteZone, undefined, true);
  if (f.kept && f.kept.measuredAt === f.measuredAt) return { at: f.kept.at };
  return typedInstant(f.measuredAt, f.siteZone, f.instant);
}

/** The request body for the form, or the sentence saying what to fix. Nothing is sent as 0 by default. */
export function formToRequest(
  f: VitalForm,
):
  | { ok: true; record: Record<string, unknown> }
  | { ok: false; problem: string } {
  const vital = VITALS.find((v) => v.key === f.vital);
  if (!vital) return { ok: false, problem: TEXT.vitalPickOne };
  const measured = measuredInstant(f);
  if ("problem" in measured) return { ok: false, problem: measured.problem };
  const record: Record<string, unknown> = {
    code: vital.loinc,
    effective_at: measured.at,
    status: "final",
  };
  if (f.noValue) {
    if (!f.absentReason) return { ok: false, problem: TEXT.vitalReasonNeeded };
    record.absent_reason = f.absentReason;
  } else {
    const value = parseNumber(f.value);
    if (value === null) return { ok: false, problem: TEXT.vitalValueInvalid };
    record.value = value;
    record.unit = vital.unit;
  }
  const lowText = f.low.trim();
  const highText = f.high.trim();
  if (lowText || highText) {
    const low = lowText ? parseNumber(lowText) : null;
    const high = highText ? parseNumber(highText) : null;
    if ((lowText && low === null) || (highText && high === null)) {
      return { ok: false, problem: TEXT.vitalRangeInvalid };
    }
    record.range = {
      ...(low !== null ? { low } : {}),
      ...(high !== null ? { high } : {}),
    };
  }
  return { ok: true, record };
}

/**
 * The whole record for "entered in error" (the service's PUT takes the whole record): the stored
 * fields unchanged, with only the status changed. Nothing is recomputed, so no value is altered.
 */
export function enteredInErrorRecord(
  o: StoredObservation,
): Record<string, unknown> {
  const record: Record<string, unknown> = {
    code: o.code,
    effective_at: o.effective_at,
    status: "entered-in-error",
  };
  if (o.value !== null && o.value !== undefined) record.value = o.value;
  if (o.unit) record.unit = o.unit;
  if (o.absent_reason) record.absent_reason = o.absent_reason;
  if (o.range) record.range = o.range;
  if (o.critical) record.critical = o.critical;
  if (o.reassesses) record.reassesses = o.reassesses;
  return record;
}

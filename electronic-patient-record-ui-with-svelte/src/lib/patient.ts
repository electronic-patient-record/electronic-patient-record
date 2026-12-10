// The patient identity record as the API sends it, and the pure functions that turn it into form
// fields and back. No runes and no `$app/*` imports, so unit tests can use them.
//
// The edit form shows only some fields. `formToPatient` therefore starts from the record being
// edited and changes only what the form owns: a PUT replaces the whole record, so anything the
// form dropped would be deleted from the next version.
import type { ConflictCode } from "./conflicts.js";

/** The FHIR identifier system real records carry for the national health number, kept as it is so they are recognised. */
export const NATIONAL_NUMBER_SYSTEM = "https://fhir.nhs.uk/Id/nhs-number";

export type Sex = "male" | "female" | "other" | "unknown";
export const SEXES: readonly Sex[] = ["male", "female", "other", "unknown"];

export interface PatientRecord {
  id?: string | null;
  names: { family?: string | null; given: string[] }[];
  birth_date?: string | null;
  sex?: Sex | null;
  identifiers: { system: string; value: string }[];
  addresses: { postal_code?: string | null }[];
  telecom: { system: string; value: string }[];
  /** Set by a person for someone not yet identified (TT-1). Absent means false. */
  temporary_identity?: boolean;
}

/** A stored version, which is all a write answers with. */
export interface Saved {
  id: string;
  version: number;
  author: string;
  patient: PatientRecord;
  /** A drill or test record (EC-10): not a real patient. Absent from an older API means not a drill. */
  drill?: boolean;
}

/** A read of one patient: the stored version and what only a read says about it. */
export interface Stored extends Saved {
  /** The photo version to fetch, or null/absent when there is no photo. */
  photo_version?: number | null;
  /** The latest photo record's version, a withdrawal included: what a photo write expects (CQ-53). */
  photo_record_version?: number | null;
  /** The site's time zone, whose calendar day the age is counted on (`EPR_SITE_TIME_ZONE`); absent from an older API. */
  site_time_zone?: string;
  /** False when the operator set no zone and `site_time_zone` is only the default; absent from an older API. */
  site_time_zone_set?: boolean;
  /** Set when this record was merged away: the surviving record's id. */
  replaced_by?: string | null;
  /** The records merged into this one and still merged. */
  replaces?: string[];
  /** The merges behind `replaces`, link by link (CQ-51); absent from an older API. */
  merges?: { source: string; target: string }[];
}

export interface MatchResult {
  score: number;
  decision: "auto_link" | "review" | "non_match";
  fields: {
    field: string;
    similarity: number | null;
    weight: number;
    note: string;
  }[];
  deterministic: string | null;
  conflicts: string[];
  /** The same reasons as codes, in the same order (matcher 0.3.0); absent from an older API. */
  conflict_codes?: ConflictCode[];
}

/** An existing patient the new record may duplicate, with the matcher's explanation. */
export type FullCandidate = MatchResult & { existing: Stored };

/**
 * A candidate, or a stand-in for one the patient's consent keeps from this reader: it is still a
 * possible duplicate, but carries no record, score or breakdown.
 */
export type Candidate = FullCandidate | { restricted: true };

export const isRestricted = (c: Candidate): c is { restricted: true } =>
  "restricted" in c;

export interface PatientForm {
  family: string;
  given: string;
  birthDate: string;
  sex: "" | Sex;
  nationalNumber: string;
  postalCode: string;
  temporaryIdentity: boolean;
  /** Which of several national numbers the field corrects; unset means the first. */
  correcting?: string;
}

export const emptyForm = (): PatientForm => ({
  family: "",
  given: "",
  birthDate: "",
  sex: "",
  nationalNumber: "",
  postalCode: "",
  temporaryIdentity: false,
});

const blankToNull = (s: string): string | null => s.trim() || null;

/** An national health number is written "943 476 5919"; the API stores and checks the digits. */
export const nationalNumberDigits = (s: string): string =>
  s.replace(/[\s-]/g, "");

/** An national health number as people read it: "9434765919" is "943 476 5919". Anything else is shown as given. */
export const nationalNumberDisplay = (digits: string): string =>
  /^\d{10}$/.test(digits)
    ? `${digits.slice(0, 3)} ${digits.slice(3, 6)} ${digits.slice(6)}`
    : digits;

/**
 * Age on `today` from a stored birth date, which may be partial ("1980-03" or "1980"). A full date
 * gives whole years, or whole months under two years. A partial date gives only the year and is
 * marked approximate; nothing recorded, or nothing readable (a month 13 with or without a day), or
 * a date or month in the future gives `null`.
 * Never a guess: a banner that shows a wrong age is a wrong-patient hazard.
 */
export function ageOn(
  birthDate: string | null | undefined,
  now: Date,
  zone = "UTC",
): { years?: number; months?: number; approximate: boolean } | null {
  const { year: ty, month: tm, day: td } = calendarDay(now, zone);
  const m = /^(\d{4})(?:-(\d{2})(?:-(\d{2}))?)?$/.exec(birthDate ?? "");
  if (!m) return null;
  const year = Number(m[1]);
  if (year > ty) return null;
  if (m[2] === undefined) return { years: ty - year, approximate: true };
  const month = Number(m[2]);
  if (month < 1 || month > 12) return null;
  if (m[3] === undefined) {
    // A year and month: the month must be a real one and not still to come (CQ-64).
    if ((ty - year) * 12 + (tm - month) < 0) return null;
    return { years: ty - year, approximate: true };
  }
  const day = Number(m[3]);
  const probe = new Date(Date.UTC(year, month - 1, day));
  if (probe.getUTCMonth() !== month - 1 || probe.getUTCDate() !== day)
    return null;
  const months = (ty - year) * 12 + (tm - month) - (td < day ? 1 : 0);
  if (months < 0) return null;
  return months < 24
    ? { months, approximate: false }
    : { years: Math.floor(months / 12), approximate: false };
}

/**
 * The calendar day it is at `now` in `zone` (an IANA name): the site's own day, so a patient's age
 * changes at the site's midnight for everyone. An unknown zone name falls back to UTC rather than
 * failing the banner.
 */
export function calendarDay(
  now: Date,
  zone: string,
): { year: number; month: number; day: number } {
  const parts = (tz: string) =>
    new Intl.DateTimeFormat("en-US", {
      timeZone: tz,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
    }).formatToParts(now);
  let p;
  try {
    p = parts(zone);
  } catch {
    p = parts("UTC");
  }
  const n = (k: string) => Number(p.find((x) => x.type === k)?.value);
  return { year: n("year"), month: n("month"), day: n("day") };
}

/** Every different national number a record holds, as digits, in the record's order. */
export const nationalNumbers = (p?: PatientRecord): string[] => [
  ...new Set(
    (p?.identifiers ?? [])
      .filter((i) => i.system === NATIONAL_NUMBER_SYSTEM)
      .map((i) => nationalNumberDigits(i.value)),
  ),
];

/** What a reader is shown: every different national number, never only the first (CQ-47); "" for none. */
export const nationalNumbersText = (p?: PatientRecord): string =>
  nationalNumbers(p).map(nationalNumberDisplay).join(", ");

/** The form's view of a record: the first name, the national health number, the first postcode. */
export function patientToForm(p: PatientRecord): PatientForm {
  const name = p.names[0];
  return {
    family: name?.family ?? "",
    given: (name?.given ?? []).join(" "),
    birthDate: p.birth_date ?? "",
    sex: p.sex ?? "",
    nationalNumber:
      p.identifiers.find((i) => i.system === NATIONAL_NUMBER_SYSTEM)?.value ??
      "",
    postalCode: p.addresses[0]?.postal_code ?? "",
    temporaryIdentity: p.temporary_identity === true,
  };
}

/**
 * The record to send. `base` is the record being edited; names after the first, identifiers in
 * other systems, other addresses and every phone number or email survive untouched. The `id` is
 * never sent: the server assigns it.
 */
export function formToPatient(
  form: PatientForm,
  base?: PatientRecord,
): PatientRecord {
  const first = {
    family: blankToNull(form.family),
    given: form.given.split(/\s+/).filter(Boolean),
  };
  const national = nationalNumberDigits(form.nationalNumber);
  // CQ-47: identifiers stay as they were unless this field changed, and then only the number it was
  // showing changes, where it already sits.
  const original = form.correcting ?? nationalNumbers(base)[0] ?? "";
  let identifiers = [...(base?.identifiers ?? [])];
  if (national !== original) {
    const value = { system: NATIONAL_NUMBER_SYSTEM, value: national };
    if (!original) identifiers.unshift(value);
    else
      identifiers = identifiers.flatMap((i) =>
        i.system !== NATIONAL_NUMBER_SYSTEM ||
        nationalNumberDigits(i.value) !== original
          ? [i]
          : national
            ? [value]
            : [],
      );
  }
  const postal = blankToNull(form.postalCode);
  const addresses = [...(base?.addresses ?? [])];
  if (addresses[0] || postal) {
    addresses[0] = { ...addresses[0], postal_code: postal };
  }
  return {
    names: [first, ...(base?.names ?? []).slice(1)],
    birth_date: blankToNull(form.birthDate),
    sex: form.sex || null,
    identifiers,
    addresses,
    telecom: base?.telecom ?? [],
    ...(form.temporaryIdentity ? { temporary_identity: true } : {}),
  };
}

/**
 * The query string for a search, or "" when nothing was entered (the API refuses an empty
 * search, so the UI does not send one).
 */
export function searchQuery(form: PatientForm): string {
  const q = new URLSearchParams();
  if (form.family.trim()) q.set("family", form.family.trim());
  if (form.birthDate.trim()) q.set("birth_date", form.birthDate.trim());
  const national = nationalNumberDigits(form.nationalNumber);
  if (national) q.set("identifier", `${NATIONAL_NUMBER_SYSTEM}|${national}`);
  return q.toString();
}

/** One displayed line per compared field, so two records can sit side by side. */
export const COMPARED_FIELDS = [
  "family",
  "given",
  "birthDate",
  "sex",
  "nationalNumber",
  "postalCode",
] as const satisfies readonly (keyof PatientForm)[];

export function comparisonRows(
  entered: PatientForm,
  existing: PatientRecord,
): {
  field: (typeof COMPARED_FIELDS)[number];
  entered: string;
  existing: string;
  same: boolean;
}[] {
  const other = patientToForm(existing);
  const norm = (f: (typeof COMPARED_FIELDS)[number], v: string) =>
    (f === "nationalNumber" ? nationalNumberDigits(v) : v).trim().toLowerCase();
  return COMPARED_FIELDS.map((field) => ({
    field,
    entered: entered[field],
    existing: other[field],
    same:
      norm(field, entered[field]) === norm(field, other[field]) &&
      norm(field, entered[field]) !== "",
  }));
}

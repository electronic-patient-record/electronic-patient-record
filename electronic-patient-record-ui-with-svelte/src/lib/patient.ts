// The patient identity record as the API sends it, and the pure functions that turn it into form
// fields and back. No runes and no `$app/*` imports, so unit tests can use them.
//
// The edit form shows only some fields. An edit therefore starts from the record as it was read and
// changes only the fields the person changed (`patchToPatient`): a PUT replaces the whole record, so
// anything dropped would be deleted from the next version.
import { call, commonProblem, read, type ApiResult } from "./api.js";
import { CONFLICT_CODES, type ConflictCode } from "./conflicts.js";
import { ltr } from "./i18n.js";
import {
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  either,
  type Shape,
} from "./shape.js";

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
  temporary_identity?: boolean | null;
}

/** A stored version, which is all a write answers with. */
export interface Saved {
  id: string;
  version: number;
  author: string;
  patient: PatientRecord;
  /** A drill or test record (EC-10): not a real patient. Absent from an older API means not a drill. */
  drill?: boolean | null;
}

/** A read of one patient: the stored version and what only a read says about it. */
export interface Stored extends Saved {
  /** The photo version to fetch, or null/absent when there is no photo. */
  photo_version?: number | null;
  /** The latest photo record's version, a withdrawal included: what a photo write expects (CQ-53). */
  photo_record_version?: number | null;
  /** The site's time zone, whose calendar day the age is counted on (`EPR_SITE_TIME_ZONE`); absent from an older API. */
  site_time_zone?: string | null;
  /** False when the operator set no zone and `site_time_zone` is only the default; absent from an older API. */
  site_time_zone_set?: boolean | null;
  /** Set when this record was merged away: the surviving record's id. */
  replaced_by?: string | null;
  /** The records merged into this one and still merged. */
  replaces?: string[] | null;
  /** The merges behind `replaces`, link by link (CQ-51); absent from an older API. */
  merges?: { source: string; target: string }[] | null;
}

/**
 * What a read of a patient must be (CQ-32). The service sends every list, empty or not, so one that is missing is a
 * garbled answer and not a person with no name; and a sex the page does not know is not shown as a blank.
 */
const PATIENT = object<Stored>({
  id: text,
  version: count,
  author: text,
  patient: object<PatientRecord>({
    id: maybe(text),
    names: list(
      object<PatientRecord["names"][number]>({
        family: maybe(text),
        given: list(text),
      }),
    ),
    birth_date: maybe(text),
    sex: maybe(word<Sex>(...SEXES)),
    identifiers: list(
      object<{ system: string; value: string }>({ system: text, value: text }),
    ),
    addresses: list(
      object<{ postal_code?: string | null }>({ postal_code: maybe(text) }),
    ),
    telecom: list(
      object<{ system: string; value: string }>({ system: text, value: text }),
    ),
    temporary_identity: maybe(flag),
  }),
  drill: maybe(flag),
  photo_version: maybe(count),
  photo_record_version: maybe(count),
  site_time_zone: maybe(text),
  site_time_zone_set: maybe(flag),
  replaced_by: maybe(text),
  replaces: maybe(list(text)),
  merges: maybe(
    list(
      object<{ source: string; target: string }>({
        source: text,
        target: text,
      }),
    ),
  ),
});

/** The message for an unsuccessful patient read on a sheet or the past-time page. */
export function patientReadProblem(status: number, body: unknown) {
  return commonProblem(status, body) ?? (status === 404 ? "notFound" : "error");
}

/** One patient, as every page reads it. */
export const readPatient = (
  id: string,
  options: { background?: boolean } = {},
) =>
  call("GET", `/api/patients/${id}`, undefined, undefined, {
    ...options,
    shape: PATIENT,
  });

/** One page of a search: `path` is the first, or the next that the one before named. */
export const searchPatients = (path: string) =>
  call("GET", path, undefined, undefined, {
    shape: object<{ results: Stored[] }>({ results: list(PATIENT) }),
  });

/** Whether what a patient says of themselves is one record that the caller treats (DR-20). */
export type Confirmed =
  | {
      result: "match";
      id: string;
      site_time_zone: string;
      site_time_zone_set: boolean;
    }
  | { result: "no_match" };

// Asked as treatment whatever the picker says: the service answers it for no other purpose (RV-1).
export const confirmPatient = (form: PatientForm) =>
  call(
    "POST",
    "/api/patients/confirm",
    {
      family: form.family.trim(),
      given: form.given.trim(),
      birth_date: visible(form.birthDate).trim(),
      identifier: `${NATIONAL_NUMBER_SYSTEM}|${nationalNumberDigits(visible(form.nationalNumber))}`,
    },
    "treatment",
    {
      shape: either(
        object<Extract<Confirmed, { result: "match" }>>({
          result: word("match"),
          id: text,
          site_time_zone: text,
          site_time_zone_set: flag,
        }),
        object<Extract<Confirmed, { result: "no_match" }>>({
          result: word("no_match"),
        }),
      ),
    },
  );

export interface MatchResult {
  score: number;
  decision: "auto_link" | "review" | "non_match";
  fields: {
    field: string;
    similarity?: number | null;
    weight: number;
    note: string;
  }[];
  deterministic?: string | null;
  conflicts: string[];
  /** The same reasons as codes, in the same order (matcher 0.3.0); absent from an older API. */
  conflict_codes?: ConflictCode[] | null;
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

/** A typed or pasted date or number without the invisible direction marks a copy may carry (`ltr`). */
const visible = (s: string): string => s.replace(/\p{Cf}/gu, "");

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
  nationalNumbers(p)
    .map((n) => ltr(nationalNumberDisplay(n)))
    .join(", ");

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

const givenNames = (s: string): string[] => s.split(/\s+/).filter(Boolean);

/**
 * The identifiers with the national number `original` replaced by `national` where it sits, added when there was
 * none, or taken out when `national` is empty. Every other identifier stays (CQ-47).
 */
function correctNationalNumber(
  identifiers: PatientRecord["identifiers"],
  original: string,
  national: string,
): PatientRecord["identifiers"] {
  if (national === original) return identifiers;
  const value = { system: NATIONAL_NUMBER_SYSTEM, value: national };
  if (!original) return [value, ...identifiers];
  return identifiers.flatMap((i) =>
    i.system !== NATIONAL_NUMBER_SYSTEM ||
    nationalNumberDigits(i.value) !== original
      ? [i]
      : national
        ? [value]
        : [],
  );
}

/**
 * The record to send for an edit: `base`, the record as it was read, with only the fields in `patch` changed (CQ-70).
 * Everything else goes back as it came, a field this form does not know included: a PUT replaces the whole record.
 * The `id` is never sent: the server assigns it. With `correcting`, `nationalNumber` must be there too.
 */
export function patchToPatient(
  patch: Partial<PatientForm>,
  base: PatientRecord,
): PatientRecord {
  const out: PatientRecord = { ...base };
  delete out.id;
  if (patch.family !== undefined || patch.given !== undefined) {
    const first = base.names[0];
    out.names = [
      {
        ...first,
        family:
          patch.family === undefined
            ? (first?.family ?? null)
            : blankToNull(patch.family),
        given:
          patch.given === undefined
            ? (first?.given ?? [])
            : givenNames(patch.given),
      },
      ...base.names.slice(1),
    ];
  }
  if (patch.birthDate !== undefined)
    out.birth_date = blankToNull(visible(patch.birthDate));
  if (patch.sex !== undefined) out.sex = patch.sex || null;
  if (patch.nationalNumber !== undefined)
    out.identifiers = correctNationalNumber(
      base.identifiers,
      patch.correcting ?? nationalNumbers(base)[0] ?? "",
      nationalNumberDigits(visible(patch.nationalNumber)),
    );
  if (patch.postalCode !== undefined) {
    const postal = blankToNull(patch.postalCode);
    if (base.addresses[0] || postal)
      out.addresses = [
        { ...base.addresses[0], postal_code: postal },
        ...base.addresses.slice(1),
      ];
  }
  if (patch.temporaryIdentity === true) out.temporary_identity = true;
  else if (patch.temporaryIdentity === false) delete out.temporary_identity;
  return out;
}

/**
 * The record to send. Without `base`, a new record. With it, an edit: only the fields that differ from what the form
 * opened with are changed (`patchToPatient`).
 */
export function formToPatient(
  form: PatientForm,
  base?: PatientRecord,
): PatientRecord {
  if (base) {
    const opened = patientToForm(base);
    const patch = Object.fromEntries(
      Object.entries(form).filter(
        ([key, value]) =>
          value !== opened[key as keyof PatientForm] ||
          // Which number is being corrected says nothing without the number typed.
          (key === "nationalNumber" && form.correcting !== undefined),
      ),
    ) as Partial<PatientForm>;
    return patchToPatient(patch, base);
  }
  const national = nationalNumberDigits(visible(form.nationalNumber));
  const postal = blankToNull(form.postalCode);
  return {
    names: [
      { family: blankToNull(form.family), given: givenNames(form.given) },
    ],
    birth_date: blankToNull(visible(form.birthDate)),
    sex: form.sex || null,
    identifiers: correctNationalNumber([], "", national),
    addresses: postal ? [{ postal_code: postal }] : [],
    telecom: [],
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
  const born = visible(form.birthDate).trim();
  if (born) q.set("birth_date", born);
  const national = nationalNumberDigits(visible(form.nationalNumber));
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

/** A record the signed-in person may read as the patient, or for them. */
export interface OwnRecord {
  relationship: "self" | "proxy";
  patient: Stored;
  photo_version?: number | null;
}
const OWN_RECORDS = object<{ records: OwnRecord[] }>({
  records: list(
    object<OwnRecord>({
      relationship: word<OwnRecord["relationship"]>("self", "proxy"),
      patient: PATIENT,
      photo_version: maybe(count),
    }),
  ),
});
export const loadOwnRecords = (background: boolean) =>
  read("/api/me/patients", OWN_RECORDS, {
    purpose: "patient-access",
    background,
  });

const MATCH = {
  score: count,
  decision: word<MatchResult["decision"]>("auto_link", "review", "non_match"),
  fields: list(
    object<MatchResult["fields"][number]>({
      field: text,
      similarity: maybe(count),
      weight: count,
      note: text,
    }),
  ),
  deterministic: maybe(text),
  conflicts: list(text),
  conflict_codes: maybe(CONFLICT_CODES),
};
/** The possible duplicates of a refused registration. One that does not fit and none of them is shown as if it did. */
export const CANDIDATES: Shape<Candidate[]> = list(
  either(
    object<{ restricted: true }>({ restricted: word<true>(true) }),
    object<FullCandidate>({ ...MATCH, existing: PATIENT }),
  ),
);

/** Compare two identities that the caller gives. */
export const comparePatients = (a: unknown, b: unknown) =>
  call("POST", "/api/patients/compare", { a, b }, undefined, {
    shape: object<MatchResult>(MATCH),
  });

// A write whose 2xx answer does not fit may have been carried out: the status is kept and the body is null, so a page
// looks at the body before it says that anything was stored.
export const registerPatient = (
  body: {
    patient: unknown;
    reason: string | undefined;
    override_reason: string | undefined;
  },
  idempotencyKey: string,
): Promise<ApiResult<Saved | null>> =>
  call("POST", "/api/patients", body, undefined, {
    idempotencyKey,
    shape: PATIENT,
  });

export const savePatient = (
  id: string,
  body: {
    patient: unknown;
    expected_version: number;
    reason: string | undefined;
  },
): Promise<ApiResult<Saved | null>> =>
  call("PUT", `/api/patients/${id}`, body, undefined, { shape: PATIENT });

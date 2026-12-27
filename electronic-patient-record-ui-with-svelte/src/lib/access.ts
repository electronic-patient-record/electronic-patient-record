// Who may see a patient's record: care relationships (who is the patient, a proxy, on the care team)
// and the patient's consent. The pages in `/patients/[id]/access` use these types and helpers; the
// server decides everything, this only builds and shows requests.
import {
  object,
  list as listOf,
  text,
  count,
  flag,
  word,
  maybe,
} from "./shape.js";
import { read } from "./api.js";
import { TEXT } from "./i18n.js";

export type RelationshipKind =
  "care-team" | "active-encounter" | "self" | "proxy";
export const RELATIONSHIP_KINDS: readonly RelationshipKind[] = [
  "care-team",
  "active-encounter",
  "self",
  "proxy",
];

/** First and last day, both optional and inclusive. */
export interface Period {
  start?: string | null;
  end?: string | null;
  /** The zone whose days they are, as the person recording them chose it. None with dates: recorded before it was asked, in UTC. */
  time_zone?: string | null;
}

/** The zone a period's days are in. */
const zoneOf = (p: Period | null | undefined) => p?.time_zone ?? "UTC";

/**
 * The time zones to choose from, the site's first. None is chosen for the person: whose day it is decides when a refusal
 * or someone's access starts and ends (AD-9).
 */
export function timeZones(site?: string | null): string[] {
  const all = new Set([...Intl.supportedValuesOf("timeZone"), "UTC"]);
  const first = site && all.delete(site) ? [site] : [];
  return [...first, ...[...all].sort()];
}

export type ProxyScope =
  "identity" | "allergies" | "photo" | "access-log" | "adjustments";
export const PROXY_SCOPES: readonly ProxyScope[] = [
  "identity",
  "allergies",
  "photo",
  "access-log",
  "adjustments",
];
export type ProxyBasis =
  | "parental-responsibility"
  | "power-of-attorney"
  | "deputyship"
  | "patient-request";
export const PROXY_BASES: readonly ProxyBasis[] = [
  "parental-responsibility",
  "power-of-attorney",
  "deputyship",
  "patient-request",
];

/** What a proxy may use and until when (PA-5). `expires_at` is Unix seconds. */
export interface ProxyTerms {
  basis: ProxyBasis;
  scopes: ProxyScope[];
  expires_at: number;
}

export interface RelationshipRecord {
  subject: string;
  kind: RelationshipKind;
  status: "active" | "ended";
  period?: Period | null;
  proxy?: ProxyTerms | null;
}

export interface StoredRelationship {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  relationship: RelationshipRecord;
}

export type Effect = "permit" | "deny";

export interface Provision {
  effect: Effect;
  actors: string[];
  purposes: string[];
  resources: string[];
  labels: string[];
  period?: Period | null;
}

export interface ConsentRecord {
  kind: "general" | "national-data-opt-out";
  status: "active" | "inactive" | "entered-in-error";
  provisions: Provision[];
  period?: Period | null;
  /** For a refusal: whether the patient was told that staff who treat them can still write (DR-13). Absent: not said. */
  writing_explained?: "yes" | "no" | "not-said" | null;
}

export interface StoredConsent {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  /** Whether it is on another record of the same person, joined to this one by a merge. */
  from_merged_record: boolean;
  consent: ConsentRecord;
}

/** The roles, purposes, record kinds and labels the server knows. An empty choice means "any". */
export const ROLES = [
  "clinician",
  "nurse",
  "pharmacist",
  "allied-health",
  "receptionist",
  "clinical-admin",
  "patient",
  "proxy",
  "auditor",
  "integrator",
  "on-duty-clinician",
] as const;
export const PURPOSES = [
  "treatment",
  "emergency",
  "operations",
  "payment",
  "research",
  "patient-access",
  "audit",
] as const;
export const RESOURCES = [
  "PatientIdentity",
  "Encounter",
  "Condition",
  "Observation",
  "MedicationRequest",
  "AllergyIntolerance",
  "Document",
] as const;
export const LABELS = ["R", "V", "PSY", "HIV", "SUD", "ETH"] as const;

export interface ConsentForm {
  nationalOptOut: boolean;
  effect: Effect;
  actors: string[];
  purposes: string[];
  resources: string[];
  labels: string[];
  start: string;
  end: string;
  zone: string;
  /** Whether the patient was told what a refusal does not stop (DR-13). Nothing is chosen beforehand. */
  told: "" | "yes" | "no";
}

export const emptyConsentForm = (): ConsentForm => ({
  nationalOptOut: false,
  effect: "deny",
  actors: [],
  purposes: [],
  resources: [],
  labels: [],
  start: "",
  end: "",
  zone: "",
  told: "",
});

const period = (start: string, end: string, zone: string): Period | null =>
  start.trim() || end.trim()
    ? {
        ...(start.trim() ? { start: start.trim() } : {}),
        ...(end.trim() ? { end: end.trim() } : {}),
        ...(zone ? { time_zone: zone } : {}),
      }
    : null;

/** Whether a day was typed and the zone it is in was not chosen: the form says so, and sends nothing. */
export const zoneMissing = (zone: string, ...days: string[]): boolean =>
  !zone && days.some((d) => d.trim() !== "");

/** The consent record a form describes: one provision, or the opt-out with none of its own. */
export function formToConsent(form: ConsentForm): ConsentRecord {
  if (form.nationalOptOut) {
    return { kind: "national-data-opt-out", status: "active", provisions: [] };
  }
  return {
    kind: "general",
    status: "active",
    provisions: [
      {
        effect: form.effect,
        actors: form.actors,
        purposes: form.purposes,
        resources: form.resources,
        labels: form.labels,
        period: period(form.start, form.end, form.zone),
      },
    ],
    ...(form.effect === "deny" && form.told
      ? { writing_explained: form.told }
      : {}),
  };
}

/**
 * The relationship record for a new link. Dates are optional. A proxy's last day is kept as a moment, in the terms, so
 * the zone it was given in is kept beside it for whoever reads the day again.
 */
export function relationshipRecord(
  subject: string,
  kind: RelationshipKind,
  start: string,
  end: string,
  zone: string,
  proxy?: ProxyTerms | null,
): RelationshipRecord {
  const terms = kind === "proxy" && proxy ? proxy : null;
  return {
    subject: subject.trim(),
    kind,
    status: "active",
    period:
      period(start, end, zone) ?? (terms && zone ? { time_zone: zone } : null),
    ...(terms ? { proxy: terms } : {}),
  };
}

/** The day a moment (Unix seconds) falls on in `zone`, as that day's midnight in UTC, so that days compare as numbers. */
function dayIn(zone: string, at: number): number {
  const parts = new Intl.DateTimeFormat("en-u-ca-gregory-nu-latn", {
    timeZone: zone,
    year: "numeric",
    month: "numeric",
    day: "numeric",
  }).formatToParts(at * 1000);
  const n = (t: string) => Number(parts.find((p) => p.type === t)?.value);
  return Date.UTC(n("year"), n("month") - 1, n("day"));
}

/**
 * The first second of a day in `zone`, found by halving: no zone is more than 14 hours from UTC, and a day may start at
 * 01:00 where the clocks skip midnight.
 */
function dayStart(day: number, zone: string): number {
  let before = day / 1000 - 15 * 3600;
  let from = day / 1000 + 15 * 3600;
  while (from - before > 1) {
    const middle = Math.floor((before + from) / 2);
    if (dayIn(zone, middle) >= day) from = middle;
    else before = middle;
  }
  return from;
}

/**
 * A proxy's terms from the form. The last day is inclusive, so the authority ends at the start of the day
 * after it, in the zone the person chose. Null when the date is not a real `YYYY-MM-DD` day or no zone is chosen: the
 * form then sends no terms and the server refuses the proxy, rather than the page guessing an expiry.
 */
export function proxyTerms(
  basis: ProxyBasis,
  scopes: ProxyScope[],
  lastDay: string,
  zone: string,
): ProxyTerms | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(lastDay.trim());
  if (!m || !zone) return null;
  const [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])];
  const start = Date.UTC(y, mo - 1, d);
  const real = new Date(start);
  if (
    real.getUTCFullYear() !== y ||
    real.getUTCMonth() !== mo - 1 ||
    real.getUTCDate() !== d
  )
    return null;
  return { basis, scopes, expires_at: dayStart(start + 86_400_000, zone) };
}

/** One line for the list: what the proxy may use, and its last day, in the zone kept with the relationship. */
export function describeProxy(
  t: ProxyTerms | null | undefined,
  p?: Period | null,
): string {
  if (!t) return TEXT.proxyNoTerms;
  // The authority ends at the start of the day after its last day.
  let zone = zoneOf(p);
  let last: number;
  try {
    last = dayIn(zone, t.expires_at - 1);
  } catch {
    // A zone that the service knows and this browser does not.
    zone = "UTC";
    last = dayIn(zone, t.expires_at - 1);
  }
  const end = new Date(last).toISOString().slice(0, 10);
  return `${t.scopes.map((s) => TEXT.proxyScopes[s]).join(", ")} · ${TEXT.proxyUntil} ${end} (${zone})`;
}

/** Where a moment lies in a period or a record: not begun, in force, or past its last day. */
export type Standing = "before" | "in" | "over";

const DAY = /^\d{4}-\d{2}-\d{2}$/;

/**
 * Where `now` (Unix seconds) lies in a period, by the day it is in the period's own zone, as the service decides it. One
 * whose days or zone this browser cannot read counts as in force: the page must not say that a refusal is over when it
 * does not know.
 */
export function standing(
  p: Period | null | undefined,
  now: number = Date.now() / 1000,
): Standing {
  if (!p?.start && !p?.end) return "in";
  let today: string;
  try {
    today = new Date(dayIn(zoneOf(p), now)).toISOString().slice(0, 10);
  } catch {
    return "in";
  }
  if (p.end && DAY.test(p.end) && today > p.end) return "over";
  return p.start && DAY.test(p.start) && today < p.start ? "before" : "in";
}

/** Where an active relationship stands: by its period, and for a proxy by the end of its terms too. */
export const relationshipStanding = (
  r: RelationshipRecord,
  now: number = Date.now() / 1000,
): Standing =>
  r.kind === "proxy" && r.proxy && r.proxy.expires_at <= now
    ? "over"
    : standing(r.period, now);

/** Where an active consent stands: by its own period, and by those of its provisions when they all agree. */
export function consentStanding(
  c: ConsentRecord,
  now: number = Date.now() / 1000,
): Standing {
  const own = standing(c.period, now);
  if (own !== "in" || c.provisions.length === 0) return own;
  const each = c.provisions.map((p) => standing(p.period, now));
  if (each.includes("in")) return "in";
  return each.includes("before") ? "before" : "over";
}

/** The zone after a period's days, for the list: a day is not shown without saying whose day it is. */
export const periodZone = (p: Period): string => `(${zoneOf(p)})`;

const list = (xs: string[], any: string) => (xs.length ? xs.join(", ") : any);

/** A period's days for the end of a line, or nothing for one with none. */
const days = (p: Period | null | undefined): string =>
  p?.start || p?.end
    ? ` · ${p.start ?? "…"} – ${p.end ?? "…"} ${periodZone(p)}`
    : "";

/** One provision in words, e.g. "Deny: clinician, nurse · for any purpose · any record · any label". */
export function describeProvision(p: Provision): string {
  return (
    `${p.effect === "permit" ? TEXT.consentPermit : TEXT.consentDeny}: ` +
    `${list(p.actors, TEXT.anyRole)} · ${TEXT.consentFor} ` +
    `${list(p.purposes, TEXT.anyPurpose)} · ` +
    `${list(p.resources, TEXT.anyRecord)} · ` +
    `${p.labels.length ? p.labels.join(", ") : TEXT.anyLabel}${days(p.period)}`
  );
}

/** Whether a consent stops people from looking, now: a refusal of disclosure, in force or still to start. */
export const refusesDisclosure = (
  c: ConsentRecord,
  now: number = Date.now() / 1000,
): boolean =>
  c.kind === "general" &&
  c.status === "active" &&
  standing(c.period, now) !== "over" &&
  c.provisions.some(
    (p) => p.effect === "deny" && standing(p.period, now) !== "over",
  );

export function describeConsent(c: ConsentRecord): string {
  const what =
    c.kind === "national-data-opt-out"
      ? TEXT.consentOptOut
      : c.provisions.map(describeProvision).join(" | ") ||
        TEXT.consentNoProvisions;
  return what + days(c.period);
}

const PERIOD = maybe(
  object<Period>({
    start: maybe(text),
    end: maybe(text),
    time_zone: maybe(text),
  }),
);
const RELATIONSHIPS = object<{ relationships: StoredRelationship[] }>({
  relationships: listOf(
    object<StoredRelationship>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      relationship: object<RelationshipRecord>({
        subject: text,
        kind: word(...RELATIONSHIP_KINDS),
        status: word<RelationshipRecord["status"]>("active", "ended"),
        period: PERIOD,
        proxy: maybe(
          object<ProxyTerms>({
            basis: word(...PROXY_BASES),
            scopes: listOf(word(...PROXY_SCOPES)),
            expires_at: count,
          }),
        ),
      }),
    }),
  ),
});
export const loadRelationships = (patientId: string) =>
  read(`/api/patients/${patientId}/relationships`, RELATIONSHIPS);

// A role, a purpose, a kind of record or a label that the page does not know is shown as it came; whether it is a permit
// or a refusal, and whether it stands, must be words it knows.
const CONSENTS = object<{ consents: StoredConsent[] }>({
  consents: listOf(
    object<StoredConsent>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      from_merged_record: flag,
      consent: object<ConsentRecord>({
        kind: word<ConsentRecord["kind"]>("general", "national-data-opt-out"),
        status: word<ConsentRecord["status"]>(
          "active",
          "inactive",
          "entered-in-error",
        ),
        provisions: listOf(
          object<Provision>({
            effect: word<Effect>("permit", "deny"),
            actors: listOf(text),
            purposes: listOf(text),
            resources: listOf(text),
            labels: listOf(text),
            period: PERIOD,
          }),
        ),
        period: PERIOD,
        writing_explained: maybe(
          word<"yes" | "no" | "not-said">("yes", "no", "not-said"),
        ),
      }),
    }),
  ),
});
export const loadConsents = (patientId: string) =>
  read(`/api/patients/${patientId}/consents`, CONSENTS);

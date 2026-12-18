// A suspicion on a referral (RS-1 to RS-7), as a clinician reads it. The service owns the pathway, the
// plan (priority and due days, counted in the site's days) and the outcome; this file only shapes the
// answer for the screen, and builds the bodies for raising one and recording its outcome. Amending is
// not on a screen yet.
import {
  RULE_ATTRIBUTES,
  RULE_SOURCE,
  type RuleAttributes,
  type RuleSource,
} from "./rule-source.js";
import { call } from "./api.js";
import {
  anything,
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import { PRIORITY, type Priority } from "./referrals.js";
import { siteInput, typedInstant } from "./vitals.js";

export type OutcomeKind = "confirmed" | "ruled-out" | "withdrawn";

export interface Due {
  id: string;
  text: string;
  days: number;
  due_on: string;
  overdue: boolean;
}

export interface Plan {
  pathway: string;
  version: number;
  title: string;
  approved: boolean;
  latest_version: number;
  clock_from: "point-of-suspicion" | "referral-sent";
  clock_start: string;
  time_zone: string;
  priority: Priority;
  instruction: string | null;
  targets: Due[];
  no_target_reason: string | null;
  subtype: { scheme: string; title: string; code: string; name: string } | null;
  /** Absent from an older API. */
  rule_source?: RuleSource;
}

export interface Suspicion {
  condition: string;
  subtype?: { scheme: string; code: string };
  point_of_suspicion: string;
  patient_told: "told" | "not-told";
  instruction?: string;
}

export interface StoredSuspicion {
  version: number;
  suspicion: Suspicion;
  plan: Plan;
}

export interface Outcome {
  kind: OutcomeKind;
  diagnosis?: string;
  by?: string;
  detail: string;
}

export interface SuspicionHistory {
  current: StoredSuspicion | null;
  open: boolean;
  outcome: { seq: number; outcome: Outcome } | null;
  outcomes_in_error: unknown[];
}

const orNull = maybe(text) as Shape<string | null>;
const PLAN = object<Plan>({
  pathway: text,
  version: count,
  title: text,
  approved: flag,
  latest_version: count,
  clock_from: word<Plan["clock_from"]>("point-of-suspicion", "referral-sent"),
  clock_start: text,
  time_zone: text,
  priority: PRIORITY,
  instruction: orNull,
  targets: list(
    object<Due>({ id: text, text, days: count, due_on: text, overdue: flag }),
  ),
  no_target_reason: orNull,
  subtype: maybe(
    object<NonNullable<Plan["subtype"]>>({
      scheme: text,
      title: text,
      code: text,
      name: text,
    }),
  ) as Shape<Plan["subtype"]>,
  rule_source: maybe(RULE_SOURCE),
});
const HISTORY = object<SuspicionHistory & { pathways?: Pathway[] }>({
  current: maybe(
    object<StoredSuspicion>({
      version: count,
      suspicion: object<Suspicion>({
        condition: text,
        subtype: maybe(
          object<{ scheme: string; code: string }>({
            scheme: text,
            code: text,
          }),
        ),
        point_of_suspicion: text,
        patient_told: word<Suspicion["patient_told"]>("told", "not-told"),
        instruction: maybe(text),
      }),
      plan: PLAN,
    }),
  ) as Shape<StoredSuspicion | null>,
  open: flag,
  outcome: maybe(
    object<NonNullable<SuspicionHistory["outcome"]>>({
      seq: count,
      outcome: object<Outcome>({
        kind: word<OutcomeKind>("confirmed", "ruled-out", "withdrawn"),
        diagnosis: maybe(text),
        by: maybe(text),
        detail: text,
      }),
    }),
  ) as Shape<SuspicionHistory["outcome"]>,
  outcomes_in_error: list(anything),
  pathways: maybe(
    list(
      object<Pathway>({
        id: text,
        version: count,
        title: text,
        approved_by: text,
        approved_on: maybe(text),
        source: maybe(RULE_ATTRIBUTES),
        priority: maybe(PRIORITY),
        needs_agreement: flag,
        instruction: maybe(text),
        band: list(
          object<Pathway["band"][number]>({
            id: text,
            text,
            needs_result: flag,
          }),
        ),
        factor: list(object<Pathway["factor"][number]>({ id: text, text })),
        subtypes: maybe(
          object<NonNullable<Pathway["subtypes"]>>({
            scheme: text,
            title: text,
            required: flag,
            code: list(
              object<{ code: string; name: string }>({
                code: text,
                name: text,
              }),
            ),
          }),
        ),
      }),
    ),
  ),
});

export interface SuspicionLoad {
  status: number;
  history: SuspicionHistory | null;
  pathways: Pathway[];
}

export async function loadSuspicion(
  patientId: string,
  referralId: string,
): Promise<SuspicionLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/referrals/${referralId}/suspicion`,
    undefined,
    undefined,
    { shape: HISTORY },
  );
  return {
    status: res.status,
    history: res.status === 200 ? res.body : null,
    pathways: res.status === 200 ? (res.body.pathways ?? []) : [],
  };
}

/** How a target reads: overdue while open; once ended, whether its day had passed at the outcome. */
export type TargetMark = "due" | "overdue" | "passed-at-outcome";

export function targetMark(t: Due, ended: boolean): TargetMark {
  if (!t.overdue) return "due";
  return ended ? "passed-at-outcome" : "overdue";
}

/** The outcome's words, from its kind; a field the kind needs but lacks reads as empty, never invented. */
export function outcomeText(
  o: Outcome,
  words: Record<OutcomeKind, string>,
): string {
  return words[o.kind]
    .replace("{diagnosis}", o.diagnosis ?? "")
    .replace("{by}", o.by ?? "")
    .replace("{detail}", o.detail);
}

/** One pathway version as the service sends it (the newest of each), for raising a suspicion. */
export interface Pathway {
  id: string;
  version: number;
  title: string;
  approved_by: string;
  approved_on?: string;
  /** Where it comes from (OM-1). Absent from an older API. */
  source?: RuleAttributes;
  priority?: Priority;
  needs_agreement: boolean;
  instruction?: string;
  band: { id: string; text: string; needs_result: boolean }[];
  factor: { id: string; text: string }[];
  subtypes?: {
    scheme: string;
    title: string;
    required: boolean;
    code: { code: string; name: string }[];
  };
}

/** What the raise form holds; an empty string is "not chosen". */
export interface RaiseForm {
  pathway: string;
  condition: string;
  point: string; // a datetime-local value, in the site's zone
  /** The instant chosen for a time the clock repeats. */
  pointInstant?: string;
  /** "Now" is chosen: the typed point is ignored. */
  pointNow?: boolean;
  source: "" | "clinician" | "screening-programme" | "result";
  by: string;
  groundsKind: "" | "criterion" | "result" | "judgement";
  groundsDetail: string;
  resultId: string;
  told: "" | "told" | "not-told";
  band: string;
  factors: string[];
  subtype: string;
  agreed: "" | "yes" | "no";
  instruction: string;
}

export const EMPTY_FORM: RaiseForm = {
  pathway: "",
  condition: "",
  point: "",
  source: "",
  by: "",
  groundsKind: "",
  groundsDetail: "",
  resultId: "",
  told: "",
  band: "",
  factors: [],
  subtype: "",
  agreed: "",
  instruction: "",
};

/** The problem keys the form can name before sending; the service checks everything again. */
export type RaiseProblem =
  | "pathway"
  | "condition"
  | "point"
  | "source"
  | "by"
  | "grounds"
  | "result"
  | "told"
  | "band"
  | "subtype"
  | "agreed";

/**
 * The body of `POST …/suspicion`, or what is missing. Nothing is defaulted that a clinician must decide:
 * whether the patient was told, the band, a required subtype, and the person's agreement are chosen or
 * the form says so. The point of suspicion is read in the site's zone (XP-18) and sent as UTC.
 */
export function buildSuspicion(
  f: RaiseForm,
  pathways: Pathway[],
  zone: string | undefined,
): { body: unknown; problems: RaiseProblem[]; time?: string } {
  const problems: RaiseProblem[] = [];
  const p = pathways.find((x) => x.id === f.pathway);
  if (!p) problems.push("pathway");
  if (!f.condition.trim()) problems.push("condition");
  const at = typedInstant(f.point, zone, f.pointInstant, f.pointNow);
  if ("problem" in at) problems.push("point");
  // Why a time that was typed names no instant.
  const time = (!zone || f.point) && "problem" in at ? at.problem : undefined;
  if (!f.source) problems.push("source");
  if (!f.by.trim()) problems.push("by");
  if (!f.groundsKind || !f.groundsDetail.trim()) problems.push("grounds");
  if (f.groundsKind === "result" && !f.resultId.trim()) problems.push("result");
  if (!f.told) problems.push("told");
  if (p && p.band.length > 0 && !p.band.some((b) => b.id === f.band))
    problems.push("band");
  if (p?.subtypes?.required && !f.subtype) problems.push("subtype");
  if (p?.needs_agreement && !f.agreed) problems.push("agreed");
  if (problems.length > 0 || !p || "problem" in at)
    return { body: null, problems, time };
  const suspicion: Record<string, unknown> = {
    condition: f.condition.trim(),
    point_of_suspicion: at.at,
    source: f.source,
    by: f.by.trim(),
    grounds: {
      kind: f.groundsKind,
      detail: f.groundsDetail.trim(),
      ...(f.groundsKind === "result" ? { result_id: f.resultId.trim() } : {}),
    },
    patient_told: f.told,
    pathway: p.id,
    pathway_version: p.version,
  };
  if (f.instruction.trim()) suspicion.instruction = f.instruction.trim();
  if (p.band.length > 0) suspicion.band = f.band;
  const factors = f.factors.filter((x) => p.factor.some((y) => y.id === x));
  if (factors.length > 0) suspicion.factors = factors;
  if (p.subtypes && f.subtype)
    suspicion.subtype = { scheme: p.subtypes.scheme, code: f.subtype };
  if (p.needs_agreement) suspicion.agreed = f.agreed === "yes";
  return { body: { suspicion }, problems };
}

/** What the outcome form holds; an empty string is "not chosen". */
export interface OutcomeForm {
  kind: "" | OutcomeKind;
  diagnosis: string;
  by: string;
  detail: string;
}

export const EMPTY_OUTCOME: OutcomeForm = {
  kind: "",
  diagnosis: "",
  by: "",
  detail: "",
};

export type OutcomeProblem = "kind" | "diagnosis" | "by" | "detail";

/**
 * The body of `POST …/suspicion/outcome` against the version the reader saw, or what is missing:
 * confirmed needs the diagnosis, ruled out needs who ruled it out, and every outcome needs what it rests
 * on. Only the fields its kind carries are sent.
 */
export function buildOutcome(
  f: OutcomeForm,
  version: number,
): { body: unknown; problems: OutcomeProblem[] } {
  const problems: OutcomeProblem[] = [];
  if (!f.kind) problems.push("kind");
  if (f.kind === "confirmed" && !f.diagnosis.trim()) problems.push("diagnosis");
  if (f.kind === "ruled-out" && !f.by.trim()) problems.push("by");
  if (!f.detail.trim()) problems.push("detail");
  if (problems.length > 0) return { body: null, problems };
  const outcome: Record<string, unknown> = {
    kind: f.kind,
    detail: f.detail.trim(),
  };
  if (f.kind === "confirmed") outcome.diagnosis = f.diagnosis.trim();
  if (f.kind === "ruled-out") outcome.by = f.by.trim();
  return { body: { outcome, expected_version: version }, problems };
}

/** What the amend form holds: the fields a clinician most often corrects, and the reason. */
export interface AmendForm {
  told: "told" | "not-told";
  point: string; // a datetime-local value, in the site's zone
  /** The instant chosen for a time the clock repeats. */
  pointInstant?: string;
  /** "Now" is chosen: the typed point is ignored. */
  pointNow?: boolean;
  instruction: string;
  reason: string;
}

export type AmendProblem = "reason" | "point" | "unchanged";

/**
 * The body of `PUT …/suspicion`: the whole current suspicion with the changed fields, the version seen
 * and the reason. Every other field (pathway, band, factors, subtype, grounds) is sent as it is, so the
 * amendment stays under the same pathway version. A point of suspicion left as shown is not moved.
 */
export function buildAmendment(
  current: Record<string, unknown>,
  version: number,
  f: AmendForm,
  zone: string | undefined,
): { body: unknown; problems: AmendProblem[]; time?: string } {
  const problems: AmendProblem[] = [];
  if (!f.reason.trim()) problems.push("reason");
  const next: Record<string, unknown> = { ...current, patient_told: f.told };
  const wasPoint = String(current.point_of_suspicion ?? "");
  let time: string | undefined;
  if (f.pointNow || f.point !== siteInput(wasPoint, zone)) {
    const at = typedInstant(f.point, zone, f.pointInstant, f.pointNow);
    if ("problem" in at) {
      problems.push("point");
      if (f.point) time = at.problem;
    } else next.point_of_suspicion = at.at;
  }
  const instruction = f.instruction.trim();
  if (instruction) next.instruction = instruction;
  else delete next.instruction;
  const same =
    next.patient_told === current.patient_told &&
    next.point_of_suspicion === current.point_of_suspicion &&
    (next.instruction ?? null) === (current.instruction ?? null);
  if (same && !problems.includes("point")) problems.push("unchanged");
  if (problems.length > 0) return { body: null, problems, time };
  return {
    body: {
      suspicion: next,
      expected_version: version,
      reason: f.reason.trim(),
    },
    problems,
  };
}

/** Where a pathway on offer comes from, with its approval; undefined when the service does not say. */
export function pathwaySource(p: Pathway): RuleSource | undefined {
  return (
    p.source && {
      ...p.source,
      approved_by: p.approved_by.trim() || null,
      approved_on: p.approved_on?.trim() || null,
    }
  );
}

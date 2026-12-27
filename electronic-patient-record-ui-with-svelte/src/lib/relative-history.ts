// Relative history (EH-3): a finding about a relative, kept in the patient's record. The genetic link, the pregnancy and
// the shared home are asked apart and none is guessed from another; the rules are the service's (`relative_history.rs`)
// and it decides. Every line starts with the relative, so that a condition is never read as the patient's (H-067).
import { LATE_ENTRY, lateEntryText, type LateEntry } from "./allergies.js";
import { TEXT } from "./i18n.js";
import { count, list, maybe, object, text, word } from "./shape.js";

export const GENETIC = [
  "genetic-parent",
  "full-sibling",
  "half-sibling",
  "identical-twin",
  "fraternal-twin",
  "genetic-child",
  "grandparent",
  "aunt-uncle",
  "cousin",
  "none",
  "unknown",
] as const;
export const LINES = ["maternal", "paternal", "unknown"] as const;
export const GESTATIONAL = ["yes", "no", "unknown"] as const;
export const ENVIRONMENTS = [
  "childhood",
  "adulthood",
  "both",
  "never",
  "unknown",
] as const;
export const PRESENCES = ["present", "absent", "unknown"] as const;
export const SOURCES = [
  "patient",
  "acting-for-patient",
  "genetics-service",
  "professional",
] as const;

export type Genetic = (typeof GENETIC)[number];
export type Line = (typeof LINES)[number];
export type Gestational = (typeof GESTATIONAL)[number];

export interface RelativeRecord {
  genetic: Genetic;
  line?: Line | null;
  gestational?: Gestational | null;
  environment: (typeof ENVIRONMENTS)[number];
  sex?: "female" | "male" | null;
  member?: number | null;
  condition: string;
  coding?: { system: string; code: string } | null;
  presence: (typeof PRESENCES)[number];
  onset_age?: number | null;
  source: (typeof SOURCES)[number];
  status: "recorded" | "entered-in-error";
  late_entry?: LateEntry | null;
}

export interface StoredRelative {
  id: string;
  patient_id: string;
  version: number;
  /** Security labels, as codes (EH-8). */
  labels?: string[] | null;
  record: RelativeRecord;
}

export interface RelativeList {
  entries: StoredRelative[];
  completeness: "whole" | "partial" | "unstated";
  withheld?: number | null;
}

/** What a record must be. */
export const RELATIVE_RECORD = object<RelativeRecord>({
  genetic: word(...GENETIC),
  line: maybe(word(...LINES)),
  gestational: maybe(word(...GESTATIONAL)),
  environment: word(...ENVIRONMENTS),
  sex: maybe(word<"female" | "male">("female", "male")),
  member: maybe(count),
  condition: text,
  coding: maybe(
    object<{ system: string; code: string }>({
      system: text,
      code: text,
    }),
  ),
  presence: word(...PRESENCES),
  onset_age: maybe(count),
  source: word(...SOURCES),
  status: word<RelativeRecord["status"]>("recorded", "entered-in-error"),
  late_entry: maybe(LATE_ENTRY),
});

/** What the list must be (CQ-32). Every word decides what the line says, so one that is not known is not guessed at. */
export const RELATIVES = object<RelativeList>({
  entries: list(
    object<StoredRelative>({
      id: text,
      patient_id: text,
      version: count,
      labels: maybe(list(text)),
      record: RELATIVE_RECORD,
    }),
  ),
  completeness: word<RelativeList["completeness"]>(
    "whole",
    "partial",
    "unstated",
  ),
  withheld: maybe(count),
});

/** Whether the link has a side, so that it must be asked. */
export function hasLine(genetic: Genetic | ""): boolean {
  return (
    genetic === "genetic-parent" ||
    genetic === "half-sibling" ||
    genetic === "grandparent" ||
    genetic === "aunt-uncle" ||
    genetic === "cousin"
  );
}

/** Whether to ask who carried the pregnancy: it must be answered, may be, or makes no sense for this relative. */
export function askGestational(
  genetic: Genetic | "",
  line: Line | "",
): "required" | "optional" | "no" {
  if (
    genetic === "" ||
    genetic === "identical-twin" ||
    genetic === "fraternal-twin" ||
    genetic === "genetic-child"
  )
    return "no";
  if (genetic !== "genetic-parent") return "optional";
  return line === "paternal" || line === "" ? "no" : "required";
}

/** Who the entry is about: "Full sibling 1", "Half-sibling, maternal (egg), Female". Never a name. */
export function relativeText(r: RelativeRecord): string {
  return [
    TEXT.rhGeneticWords[r.genetic] + (r.member ? ` ${r.member}` : ""),
    r.line ? TEXT.rhLineWords[r.line] : "",
    r.sex ? TEXT.sexes[r.sex] : "",
  ]
    .filter(Boolean)
    .join(", ");
}

/** The rest of the line: the condition, whether they had it, and what decides which risk it bears on. */
export function findingText(r: RelativeRecord): string {
  const had =
    TEXT.rhPresenceWords[r.presence] +
    (r.onset_age === null || r.onset_age === undefined
      ? ""
      : `, ${TEXT.rhOnsetShown.replace("{n}", String(r.onset_age))}`);
  return [
    `${r.condition}: ${had}`,
    r.genetic === "none" ? TEXT.rhNotInherited : "",
    r.gestational ? TEXT.rhGestationalWords[r.gestational] : "",
    TEXT.rhEnvironmentWords[r.environment],
    `${TEXT.rhSource}: ${TEXT.rhSourceWords[r.source]}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** What the reader is told about entries they may not see; null when the list is whole. */
export function withheldText(
  list: Pick<RelativeList, "completeness" | "withheld">,
): string | null {
  if (list.completeness === "whole") return null;
  return list.completeness === "partial"
    ? TEXT.rhWithheld.replace("{n}", String(list.withheld ?? "?"))
    : TEXT.rhUnstated;
}

/** One version of an entry, said as the list says it: the relative first. */
export const relativeLine = (r: RelativeRecord): string =>
  [
    relativeText(r),
    findingText(r),
    r.late_entry ? lateEntryText(r.late_entry) : "",
    r.status === "entered-in-error" ? TEXT.anEnteredInError : "",
  ]
    .filter(Boolean)
    .join(" · ");

export interface RelativeForm {
  genetic: Genetic | "";
  line: Line | "";
  gestational: Gestational | "";
  environment: RelativeRecord["environment"] | "";
  sex: "" | "female" | "male";
  member: number | null;
  condition: string;
  presence: RelativeRecord["presence"] | "";
  onsetAge: number | null;
  source: RelativeRecord["source"] | "";
}

export const emptyRelative = (): RelativeForm => ({
  genetic: "",
  line: "",
  gestational: "",
  environment: "",
  sex: "",
  member: null,
  condition: "",
  presence: "",
  onsetAge: null,
  source: "",
});

export const relativeFormOf = (r: RelativeRecord): RelativeForm => ({
  genetic: r.genetic,
  line: r.line ?? "",
  gestational: r.gestational ?? "",
  environment: r.environment,
  sex: r.sex ?? "",
  member: r.member ?? null,
  condition: r.condition,
  presence: r.presence,
  onsetAge: r.onset_age ?? null,
  source: r.source,
});

/**
 * The record to send, or which questions have no answer. A question that does not arise for this relative is not sent,
 * whatever was chosen before. `was` is the version being changed: what the form does not show (a code, when it was told)
 * is sent back as it was, because the service takes the record whole.
 */
export function buildRelative(
  f: RelativeForm,
  was?: RelativeRecord,
): { record: RelativeRecord } | { problem: string } {
  const pregnancy = askGestational(f.genetic, f.line);
  const condition = f.condition.trim();
  const unanswered = [
    [f.genetic, TEXT.rhGenetic],
    [hasLine(f.genetic) ? f.line : "set", TEXT.rhLine],
    [pregnancy === "required" ? f.gestational : "set", TEXT.rhGestational],
    [f.environment, TEXT.rhEnvironment],
    [condition, TEXT.rhCondition],
    [f.presence, TEXT.rhPresence],
    [f.source, TEXT.rhSource],
  ]
    .filter(([answer]) => answer === "")
    .map(([, label]) => label);
  if (unanswered.length > 0)
    return {
      problem: TEXT.rfUnanswered.replace("{fields}", unanswered.join(", ")),
    };
  return {
    record: {
      genetic: f.genetic as Genetic,
      ...(hasLine(f.genetic) ? { line: f.line as Line } : {}),
      ...(pregnancy !== "no" && f.gestational
        ? { gestational: f.gestational }
        : {}),
      environment: f.environment as RelativeRecord["environment"],
      ...(f.sex ? { sex: f.sex } : {}),
      ...(f.member === null ? {} : { member: f.member }),
      condition,
      ...(was?.coding ? { coding: was.coding } : {}),
      presence: f.presence as RelativeRecord["presence"],
      ...(f.presence === "present" && f.onsetAge !== null
        ? { onset_age: f.onsetAge }
        : {}),
      source: f.source as RelativeRecord["source"],
      status: "recorded",
      ...(was?.late_entry ? { late_entry: was.late_entry } : {}),
    },
  };
}

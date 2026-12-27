// The problem list (EH-1, EH-15): what clinicians recorded on the patient's running list. The rules are the service's
// (`problem.rs`) and it decides. How sure the author was comes first on every line, so that a suspected diagnosis is never
// read as a confirmed one, and an empty list is never "none" (H-066).
import { read } from "./api.js";
import { ltr, TEXT } from "./i18n.js";
import { count, list, maybe, object, text, word } from "./shape.js";

export const CERTAINTIES = [
  "unconfirmed",
  "provisional",
  "differential",
  "confirmed",
  "refuted",
] as const;
/** The states a person chooses from; `entered-in-error` has its own button. */
export const STATUSES = [
  "active",
  "remission",
  "inactive",
  "resolved",
] as const;
export const SEVERITIES = ["mild", "moderate", "severe"] as const;

export type Certainty = (typeof CERTAINTIES)[number];
export type Status = (typeof STATUSES)[number];
export type Severity = (typeof SEVERITIES)[number];

export interface ProblemRecord {
  title: string;
  coding?: { system: string; code: string } | null;
  certainty: Certainty;
  status: Status | "entered-in-error";
  severity?: (typeof SEVERITIES)[number] | null;
  body_site?: string | null;
  onset?: string | null;
  abated?: string | null;
  /** The id of the problem that causes this one. */
  due_to?: string | null;
}

export interface StoredProblem {
  id: string;
  patient_id: string;
  version: number;
  /** Security labels, as codes (EH-8). */
  labels?: string[] | null;
  record: ProblemRecord;
}

interface Causes {
  groups: { cause: string; effects: string[] }[];
  cause_not_on_list: string[];
  cause_refuted: string[];
}

export interface ProblemList {
  entries: StoredProblem[];
  completeness: "whole" | "partial" | "unstated";
  withheld?: number | null;
  summary: { state: string; causes?: Causes | null };
}

/** What a record must be. */
export const PROBLEM_RECORD = object<ProblemRecord>({
  title: text,
  coding: maybe(
    object<{ system: string; code: string }>({
      system: text,
      code: text,
    }),
  ),
  certainty: word(...CERTAINTIES),
  status: word<ProblemRecord["status"]>(...STATUSES, "entered-in-error"),
  severity: maybe(word(...SEVERITIES)),
  body_site: maybe(text),
  onset: maybe(text),
  abated: maybe(text),
  due_to: maybe(text),
});

/** What the list must be (CQ-32). A certainty or a status that is not known is not guessed at. */
export const PROBLEMS = object<ProblemList>({
  entries: list(
    object<StoredProblem>({
      id: text,
      patient_id: text,
      version: count,
      labels: maybe(list(text)),
      record: PROBLEM_RECORD,
    }),
  ),
  completeness: word<ProblemList["completeness"]>(
    "whole",
    "partial",
    "unstated",
  ),
  withheld: maybe(count),
  summary: object<ProblemList["summary"]>({
    state: text,
    causes: maybe(
      object<Causes>({
        groups: list(
          object<Causes["groups"][number]>({
            cause: text,
            effects: list(text),
          }),
        ),
        cause_not_on_list: list(text),
        cause_refuted: list(text),
      }),
    ),
  }),
});

export const loadProblems = (patientId: string) =>
  read(`/api/patients/${patientId}/problems`, PROBLEMS);
export type ProblemLoad = Awaited<ReturnType<typeof loadProblems>>;

/**
 * Why there is no list to show, which is never "none": the reader is not signed in, may not see it for this patient (a
 * role, no care relationship or the patient's refusal: the service does not say which), or it could not be read.
 */
export const listProblem = (status: number): string =>
  status === 401
    ? TEXT.signInRequired
    : status === 403
      ? TEXT.notShownToYou
      : TEXT.wsUnreadable;

export const GROUPS = [
  "current",
  "unsure",
  "past",
  "refuted",
  "error",
] as const;
export type Group = (typeof GROUPS)[number];

/** Where on the list it goes. One that is current and not confirmed is kept apart from those that are. */
export function groupOf(r: ProblemRecord): Group {
  if (r.status === "entered-in-error") return "error";
  if (r.certainty === "refuted") return "refuted";
  if (r.status === "inactive" || r.status === "resolved") return "past";
  return r.certainty === "confirmed" ? "current" : "unsure";
}

export const groupName = (g: Group): string =>
  ({
    current: TEXT.plCurrent,
    unsure: TEXT.plUnsure,
    past: TEXT.plPast,
    refuted: TEXT.plCertaintyWords.refuted,
    error: TEXT.rfError,
  })[g];

/**
 * How sure, then the problem: "Provisional (a working diagnosis): asthma". One recorded by mistake says that first, so
 * that it never opens with "Confirmed"; how sure its author was follows in `detailText`.
 */
export const problemText = (r: ProblemRecord): string =>
  `${r.status === "entered-in-error" ? TEXT.rfError : TEXT.plCertaintyWords[r.certainty]}: ${r.title}`;

const sameId = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** What is said of the recorded cause; null when none is recorded, which is not the same as no cause. */
export function causeText(r: ProblemRecord, all: ProblemList): string | null {
  const named = r.due_to;
  if (!named) return null;
  const cause = all.entries.find(
    (e) => sameId(e.id, named) && e.record.status !== "entered-in-error",
  );
  // After an unmerge it can be on the other record, and it can be withheld from this reader.
  if (!cause) return TEXT.plCauseMissing;
  const says = TEXT.plCausedBy.replace("{title}", () => cause.record.title);
  return cause.record.certainty === "refuted"
    ? `${says} (${TEXT.plCauseRefuted})`
    : says;
}

/** The rest of the line: whether it is current, since when, how severe, where, and its cause. */
export function detailText(r: ProblemRecord, all: ProblemList): string {
  return [
    r.status === "entered-in-error"
      ? `${TEXT.plCertainty}: ${TEXT.plCertaintyWords[r.certainty]}`
      : TEXT.plStatusWords[r.status],
    r.onset ? TEXT.plSince.replace("{day}", () => ltr(r.onset!)) : "",
    r.abated ? TEXT.plUntil.replace("{day}", () => ltr(r.abated!)) : "",
    r.severity ? TEXT.plSeverityWords[r.severity] : "",
    r.body_site ?? "",
    causeText(r, all) ?? "",
  ]
    .filter(Boolean)
    .join(" · ");
}

export interface ProblemForm {
  title: string;
  certainty: Certainty | "";
  status: Status | "";
  onset: string;
  abated: string;
  severity: Severity | "";
  bodySite: string;
  dueTo: string;
}

export const emptyProblem = (): ProblemForm => ({
  title: "",
  certainty: "",
  status: "",
  onset: "",
  abated: "",
  severity: "",
  bodySite: "",
  dueTo: "",
});

export const formOf = (r: ProblemRecord): ProblemForm => ({
  title: r.title,
  certainty: r.certainty,
  status: r.status === "entered-in-error" ? "" : r.status,
  onset: r.onset ?? "",
  abated: r.abated ?? "",
  severity: r.severity ?? "",
  bodySite: r.body_site ?? "",
  dueTo: r.due_to ?? "",
});

/** One that was ruled out cannot be current: the service refuses it, so it is not offered. */
export const statusesFor = (c: Certainty | ""): readonly Status[] =>
  c === "refuted" ? ["inactive", "resolved"] : STATUSES;

const DAY = /^\d{4}(-\d{2}(-\d{2})?)?$/;

/**
 * The record to send, or what is missing. `was` is the version being changed: what the form does not show (a code)
 * is sent back as it was, because the service takes the record whole.
 */
export function buildProblem(
  f: ProblemForm,
  was?: ProblemRecord,
): { record: ProblemRecord } | { problem: string } {
  const unanswered = [
    [f.title.trim(), TEXT.plTitleField],
    [f.certainty, TEXT.plCertainty],
    [statusesFor(f.certainty).includes(f.status as Status), TEXT.plStatus],
  ]
    .filter(([answer]) => !answer)
    .map(([, label]) => label);
  if (unanswered.length > 0)
    return {
      problem: TEXT.rfUnanswered.replace("{fields}", unanswered.join(", ")),
    };
  // An active problem has no end.
  const days = {
    onset: f.onset.trim(),
    abated: f.status === "active" ? "" : f.abated.trim(),
  };
  if (Object.values(days).some((d) => d && !DAY.test(d)))
    return { problem: TEXT.plDate };
  const kept: Partial<ProblemRecord> = {};
  if (was?.coding) kept.coding = was.coding;
  const site = f.bodySite.trim();
  return {
    record: {
      ...kept,
      title: f.title.trim(),
      certainty: f.certainty as Certainty,
      status: f.status as Status,
      ...(days.onset ? { onset: days.onset } : {}),
      ...(days.abated ? { abated: days.abated } : {}),
      ...(f.severity ? { severity: f.severity } : {}),
      ...(site ? { body_site: site } : {}),
      ...(f.dueTo ? { due_to: f.dueTo } : {}),
    },
  };
}

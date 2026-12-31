// What a page does with the answer to a write (CQ-32). The same chain of statuses was written out in every section, so one
// that forgot a step (a limit, a key used before) said the wrong thing. A page gives only what is its own: what to say
// and do when the write was done, and when someone else had changed the record first.
import {
  alreadyWritten,
  commonProblem,
  errorsIn,
  readable,
  stillRuns,
} from "./api.js";
import { TEXT } from "./i18n.js";

export interface Outcome {
  say: string;
  /** Runs after the words are shown, such as a reload. */
  then?: () => unknown;
}

/**
 * The words for a write that the page has no better words for (CQ-44). No answer, a fault, or an answer that cannot be
 * read leaves open whether it was carried out, and a person who is told only that it failed sends it again. Any other
 * answer is a refusal: it was not done.
 */
export const writeFailed = (status: number): string =>
  status === 0 || status >= 500 || (status >= 200 && status < 300)
    ? TEXT.saveUnknown
    : TEXT.error;

/** `commonProblem` in words, for a write. */
export function writeProblem(status: number, body?: unknown): string | null {
  // Not a change by somebody else: what was sent may yet be stored, so the form and its key stay (RV-6).
  if (stillRuns(status, body)) return TEXT.saveUnknown;
  const problem = commonProblem(status, body);
  if (!problem) return null;
  return problem === "error" ? writeFailed(status) : TEXT[problem];
}

/** Only a confirmed success expires on edit. Plain text includes local validation and refusals. */
export type WriteMessage = string | { kind: "saved"; text: string };

/** The service can confirm a create even when it can no longer show the stored response. */
export const created = (status: number, body: unknown): boolean =>
  (status === 201 && readable(body)) || alreadyWritten(status, body);

/** Whether a write was done: a 200 or 201 that can be read, or the service's word that it was (CQ-44, RV-72). */
export const written = (status: number, body: unknown): boolean =>
  (status === 200 && readable(body)) || created(status, body);

/**
 * What to say when a reload takes away a form that was open, because somebody else changed the entry it was on (RV-62).
 * Beside the word that a write was done, or that it is not known whether it was, and never instead of it: losing
 * either would have it sent again.
 */
export function closedBecause(
  now: WriteMessage | null,
  changed: string,
): string {
  if (now && typeof now !== "string") return `${now.text} ${changed}`;
  if (now === TEXT.saveUnknown || now === TEXT.keyReused)
    return `${now} ${changed}`;
  return changed;
}

/**
 * Say what came of a write, and run what follows from it. True when the write was done.
 *
 * A conflict (409) is said only when the page has words for it. The service's own reasons are shown for a 422 and for
 * nothing else (CQ-11), unless the page has its own (`invalid`); what is left is a failed request, never a success.
 */
export async function handle(
  res: { status: number; body?: unknown },
  say: (message: WriteMessage) => void,
  {
    ok,
    conflict,
    invalid,
  }: { ok: Outcome; conflict?: Outcome; invalid?: Outcome },
): Promise<boolean> {
  const done = written(res.status, res.body);
  const common = done ? null : writeProblem(res.status, res.body);
  const reasons = errorsIn(res.body);
  const outcome = done
    ? ok
    : res.status === 409
      ? conflict
      : res.status === 422
        ? invalid
        : undefined;
  if (common) say(common);
  else if (outcome) {
    say(done ? { kind: "saved", text: outcome.say } : outcome.say);
    await outcome.then?.();
  } else if (res.status === 422 && reasons) say(reasons);
  else say(writeFailed(res.status));
  return done;
}

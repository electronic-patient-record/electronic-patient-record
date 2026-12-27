// What a page does with the answer to a write (CQ-32). The same chain of statuses was written out in every section, so one
// that forgot a step (a limit, a key used before) said the wrong thing. A page gives only what is its own: what to say
// and do when the write was done, and when someone else had changed the record first.
import { alreadyWritten, commonProblem, errorsIn, stillRuns } from "./api.js";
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

// The words said of a write that was done. They are about that write and stop being true of the page once the next one is
// being filled in, so `Said.svelte` takes them away then (CQ-78). A refusal or a doubt is never among them.
const doneWords = new Set<string>();

/** Say these words of a write that was done. */
export function done(words: string): string {
  doneWords.add(words);
  return words;
}

/** Whether these words were said of a write that was done. */
export const saidDone = (words: string): boolean => doneWords.has(words);

/** The service can confirm a create even when it can no longer show the stored response. */
export const created = (status: number, body: unknown): boolean =>
  status === 201 || alreadyWritten(status, body);

/**
 * Say what came of a write, and run what follows from it. True when the write was done.
 *
 * A conflict (409) is said only when the page has words for it. The service's own reasons are shown for a 422 and for
 * nothing else (CQ-11), unless the page has its own (`invalid`); what is left is a failed request, never a success.
 */
export async function handle(
  res: { status: number; body?: unknown },
  say: (message: string) => void,
  {
    ok,
    conflict,
    invalid,
  }: { ok: Outcome; conflict?: Outcome; invalid?: Outcome },
): Promise<boolean> {
  const written = res.status === 200 || created(res.status, res.body);
  const common = written ? null : writeProblem(res.status, res.body);
  const reasons = errorsIn(res.body);
  const outcome = written
    ? ok
    : res.status === 409
      ? conflict
      : res.status === 422
        ? invalid
        : undefined;
  if (common) say(common);
  else if (outcome) {
    say(written ? done(outcome.say) : outcome.say);
    await outcome.then?.();
  } else if (res.status === 422 && reasons) say(reasons);
  else say(writeFailed(res.status));
  return written;
}

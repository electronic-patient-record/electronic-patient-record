// What a page does with the answer to a write (CQ-32). The same chain of statuses was written out in every section, so one
// that forgot a step (a limit, a key used before) said the wrong thing. A page gives only what is its own: what to say
// and do when the write was done, and when someone else had changed the record first.
import { commonProblem, errorsIn } from "./api.js";
import { TEXT } from "./i18n.js";

export interface Outcome {
  say: string;
  /** Runs after the words are shown, such as a reload. */
  then?: () => unknown;
}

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
  const common = commonProblem(res.status, res.body);
  const reasons = errorsIn(res.body);
  const done = res.status === 200 || res.status === 201;
  const outcome = done
    ? ok
    : res.status === 409
      ? conflict
      : res.status === 422
        ? invalid
        : undefined;
  if (common) say(TEXT[common]);
  else if (outcome) {
    say(outcome.say);
    await outcome.then?.();
  } else if (res.status === 422 && reasons) say(reasons);
  else say(TEXT.error);
  return done;
}

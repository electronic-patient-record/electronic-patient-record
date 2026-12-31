// A key for one create (OF-1). The API runs a create sent with the same key and the same body once, so a
// double click or a retry after a timeout cannot store a record twice. A form makes a key when it opens and
// a new one after each success; a refused request releases its key, so a corrected form can reuse it.
import { alreadyWritten, commonProblem, readable, stillRuns } from "./api.js";
import { thisMinute } from "./vitals.js";

export function newIdempotencyKey(): string {
  return crypto.randomUUID();
}

/** After this answer it is not known what is stored under the key. */
const leavesUnknown = (status: number, body: unknown): boolean =>
  status === 0 ||
  status >= 500 ||
  (status >= 200 && status < 300 && !readable(body)) ||
  stillRuns(status, body) ||
  commonProblem(status, body) === "keyReused";

/**
 * Whether this answer says what became of an earlier sending under the key: it was carried out, or the service looked
 * the key up, found nothing and refused. A sign-in, a permission or a request limit is answered before that (AD-60).
 */
const settlesKey = (status: number, body: unknown): boolean =>
  (status >= 200 && status < 300) ||
  alreadyWritten(status, body) ||
  [400, 409, 422].includes(status);

/**
 * "Now" for a keyed create (HO-6, H-087). "Now" is the moment of sending, and a form sent again after its answer was
 * lost is the same sending: it must carry the same instant, or the API sees a different body under the same key and
 * refuses it, while the first may already be stored. So each "Now" field keeps the minute it was first sent at, for as
 * long as the outcome is not known. An answer that settles the key ends that: the key is then used up or released.
 */
export class SentNow {
  #held = new Map<string, string>();
  #unknown = false;

  /** The instant to send for the field `name`: the one first sent, or this minute. */
  at(name: string): string {
    const held = this.#held.get(name);
    if (held) return held;
    const now = thisMinute();
    this.#held.set(name, now);
    return now;
  }

  /**
   * Called with every answer. A lost answer (0), a failure (5xx) or a success that cannot be read (RV-72), after which
   * the record may or may not be stored, keeps the instants. So does, after one of those, any answer that does not
   * settle the key (AD-60). A success or a refusal lets them go.
   */
  answered(status: number, body: unknown): void {
    if (leavesUnknown(status, body)) this.#unknown = true;
    else if (!this.#unknown || settlesKey(status, body)) this.#forget();
  }

  /** The field is no longer "Now" (it was unticked, or its form has gone): the next "Now" is a new sending. */
  drop(name: string): void {
    this.#held.delete(name);
    if (!this.#held.size) this.#unknown = false;
  }

  #forget(): void {
    this.#held.clear();
    this.#unknown = false;
  }
}

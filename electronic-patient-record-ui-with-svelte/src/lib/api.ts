import { noteActivity } from "./idle.js";
import { nextPath } from "./next-link.js";
import { list, text, type Shape } from "./shape.js";

// One place the pages call the API through the backend-for-frontend proxy. A network failure is
// status 0, so a page handles "could not reach the server" the same way as any other refusal.

export interface ApiResult<T = unknown> {
  status: number;
  body: T;
  /** The next page of a list, as a path to call again (`Link: rel="next"`), when more may follow. */
  next?: string;
}

// The purpose of use sent when a call names none: the staff member's current choice (see
// `purpose.ts`). A call that passes its own purpose, such as "my record", is not affected.
let defaultPurpose: string | undefined;

export function setDefaultPurpose(purpose: string | undefined): void {
  defaultPurpose = purpose;
}

/**
 * How long a request may take before it counts as not answered. A connection that is lost without a word (a laptop that
 * leaves the Wi-Fi) otherwise leaves "Loading" on the page and a button disabled for as long as it is open. Longer than
 * the 30 s the proxy gives the API, so that the proxy's own answer arrives first.
 */
export const ANSWER_WITHIN_MS = 45_000;
/** The same for a file, which may be slow to send or fetch on a poor connection. */
export const FILE_WITHIN_MS = 180_000;

/** One request through the proxy. Null when no answer came, or none in time. */
async function send(
  path: string,
  init: { method?: string; headers?: Record<string, string>; body?: BodyInit },
  purpose: string | undefined,
  within = ANSWER_WITHIN_MS,
): Promise<Response | null> {
  const p = purpose ?? defaultPurpose;
  // Not cleared when the headers arrive: it covers the body too, and does nothing once that has been read.
  const limit = new AbortController();
  setTimeout(() => limit.abort(), within);
  try {
    return await fetch(`/api/proxy${path}`, {
      ...init,
      signal: limit.signal,
      headers: { ...init.headers, ...(p ? { "x-purpose-of-use": p } : {}) },
    });
  } catch {
    return null;
  }
}

/** The JSON of an answer; null when it is empty, is not JSON, or stops half way. */
async function jsonOf(res: Response): Promise<unknown> {
  try {
    const text = await res.text();
    return text ? JSON.parse(text) : null;
  } catch {
    return null;
  }
}

export interface CallOptions<T> {
  /** A background look does not keep the session alive (CQ-8). */
  background?: boolean;
  /** A create sent with a key is run once by the API (OF-1); see `idempotency.ts`. */
  idempotencyKey?: string;
  /**
   * What a 2xx body must be (CQ-32). A read that is something else is a failed look: status 0, as when no answer came,
   * so every page says so and none shows a blank or an empty list. A write keeps its status, because it may have been
   * carried out, and loses the body. Without a shape the body is `unknown`, or believed to be `T` when a caller names
   * one, which `tests/unit/shape.test.ts` counts.
   */
  shape?: Shape<T>;
}

export async function call<T = unknown>(
  method: "GET" | "POST" | "PUT",
  path: string,
  body?: unknown,
  purpose?: string,
  { background = false, idempotencyKey, shape }: CallOptions<T> = {},
): Promise<ApiResult<T>> {
  if (!background) noteActivity();
  const res = await send(
    path,
    {
      method,
      headers: {
        ...(background ? { "x-epr-background": "1" } : {}),
        ...(idempotencyKey ? { "idempotency-key": idempotencyKey } : {}),
        ...(body === undefined ? {} : { "content-type": "application/json" }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    },
    purpose,
  );
  if (!res) return { status: 0, body: null as T };
  const answer = await jsonOf(res);
  if (shape && res.ok && !shape(answer))
    return { status: method === "GET" ? 0 : res.status, body: null as T };
  const next = nextPath(res.headers.get("link"));
  return { status: res.status, body: answer as T, ...(next ? { next } : {}) };
}

/** A read whose answer must have this shape: what most lists need. */
export const read = <T>(
  path: string,
  shape: Shape<T>,
  { purpose, background }: { purpose?: string; background?: boolean } = {},
): Promise<ApiResult<T>> =>
  call("GET", path, undefined, purpose, { background, shape });

/** Fetch a binary answer (a photo) as a Blob, with the same purpose-of-use rule as `call`. */
export async function fetchBlob(
  path: string,
  purpose?: string,
): Promise<ApiResult<Blob | null> & { next?: string }> {
  const res = await send(path, {}, purpose, FILE_WITHIN_MS);
  if (!res) return { status: 0, body: null };
  const next = res.headers.get("x-next-before") ?? undefined;
  try {
    return {
      status: res.status,
      body: res.ok ? await res.blob() : null,
      ...(next ? { next } : {}),
    };
  } catch {
    return { status: 0, body: null };
  }
}

/** Send raw bytes (a photo) with PUT or POST; the answer is JSON like `call`. */
export async function sendBytes(
  method: "PUT" | "POST",
  path: string,
  bytes: Blob | null,
  purpose?: string,
): Promise<ApiResult> {
  const type = bytes?.type || "application/octet-stream";
  const res = await send(
    path,
    { method, headers: { "content-type": type }, body: bytes ?? undefined },
    purpose,
    FILE_WITHIN_MS,
  );
  return res
    ? { status: res.status, body: await jsonOf(res) }
    : { status: 0, body: null };
}

const field = (body: unknown, name: string): unknown =>
  typeof body === "object" && body !== null
    ? (body as Record<string, unknown>)[name]
    : undefined;

/** One named part of a refusal's body, or null when it is missing or is not of this shape (CQ-32). */
export function part<T>(
  body: unknown,
  name: string,
  shape: Shape<T>,
): T | null {
  const value = field(body, name);
  return shape(value) ? value : null;
}

/** The service's reasons for a refusal (`errors`), or null when it gave none. */
export function reasonsIn(body: unknown): string[] | null {
  const errors = part(body, "errors", list(text));
  return errors && errors.length > 0 ? errors : null;
}

/** The same reasons as one text. */
export const errorsIn = (body: unknown): string | null =>
  reasonsIn(body)?.join(" ") ?? null;

/** Whether a 403 says that only the patient's refusal of disclosure closes this, and that the reader may still record (OQ-DR14). */
export const mayWrite = (status: number, body: unknown): boolean =>
  status === 403 && field(body, "may_write") === true;

/** Whether an entry says that its current version was written by somebody who could not see the record (H-108). */
export const writtenUnseen = (entry: unknown): boolean =>
  field(entry, "written_unseen") === true;

/** Whether the answer to a write came with a body that could be read: a 2xx without one says nothing of what was done. */
export const readable = (body: unknown): boolean =>
  typeof body === "object" && body !== null;

/** Whether a 403 to a write sent again says that it was already written: done, and not shown again. */
export const alreadyWritten = (status: number, body: unknown): boolean =>
  status === 403 && field(body, "already_written") === true;

/** Whether a 403 says that break-the-glass could lift it. */
export const offersBreakGlass = (body: unknown): boolean =>
  field(body, "break_glass_offer") === true;

/** The code the API gives for an idempotency key sent again with a different request (`axa-idempotency-key`). */
export const KEY_REUSED = "idempotency_key_reused";

/** The code of a 409 to a request whose first sending, under the same key, still runs: nobody else changed anything. */
export const KEY_IN_PROGRESS = "idempotency_in_progress";

/** Whether an answer says that the first sending of this request still runs. */
export const stillRuns = (status: number, body: unknown): boolean =>
  status === 409 && field(body, "code") === KEY_IN_PROGRESS;

/**
 * The message key for the answers every page treats alike, or null for the page to handle. Give the body too: a 422
 * for a key used before with a different form (HO-6) means the first sending may be stored, which a page must say,
 * and the form is not sent again under a new key without the person seeing what was recorded.
 */
export function commonProblem(
  status: number,
  body?: unknown,
):
  | "signInRequired"
  | "forbidden"
  | "rateLimited"
  | "keyReused"
  | "error"
  | null {
  if (status === 422 && field(body, "code") === KEY_REUSED) return "keyReused";
  if (status === 401) return "signInRequired";
  if (status === 403) return "forbidden";
  // The service refused before doing anything (a request limit): never an empty result.
  if (status === 429) return "rateLimited";
  if (status === 0 || status >= 500) return "error";
  return null;
}

import { noteActivity } from "./idle.js";
import { nextPath } from "./next-link.js";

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

export async function call<T = unknown>(
  method: "GET" | "POST" | "PUT",
  path: string,
  body?: unknown,
  purpose?: string,
  // A background look does not keep the session alive (CQ-8).
  // A create sent with a key is run once by the API (OF-1); see `idempotency.ts`.
  {
    background = false,
    idempotencyKey,
  }: { background?: boolean; idempotencyKey?: string } = {},
): Promise<ApiResult<T>> {
  if (!background) noteActivity();
  try {
    const res = await fetch(`/api/proxy${path}`, {
      method,
      headers: {
        ...(background ? { "x-epr-background": "1" } : {}),
        ...(idempotencyKey ? { "idempotency-key": idempotencyKey } : {}),
        ...(body === undefined ? {} : { "content-type": "application/json" }),
        ...((purpose ?? defaultPurpose)
          ? { "x-purpose-of-use": (purpose ?? defaultPurpose)! }
          : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await res.text();
    let parsed: unknown = null;
    try {
      parsed = text ? JSON.parse(text) : null;
    } catch {
      parsed = null;
    }
    const next = nextPath(res.headers.get("link"));
    return { status: res.status, body: parsed as T, ...(next ? { next } : {}) };
  } catch {
    return { status: 0, body: null as T };
  }
}

/** Fetch a binary answer (a photo) as a Blob, with the same purpose-of-use rule as `call`. */
export async function fetchBlob(
  path: string,
  purpose?: string,
): Promise<ApiResult<Blob | null> & { next?: string }> {
  try {
    const p = purpose ?? defaultPurpose;
    const res = await fetch(`/api/proxy${path}`, {
      headers: p ? { "x-purpose-of-use": p } : {},
    });
    const next = res.headers.get("x-next-before") ?? undefined;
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
export async function sendBytes<T = unknown>(
  method: "PUT" | "POST",
  path: string,
  bytes: Blob | null,
  purpose?: string,
): Promise<ApiResult<T>> {
  try {
    const p = purpose ?? defaultPurpose;
    const res = await fetch(`/api/proxy${path}`, {
      method,
      headers: {
        "content-type": bytes?.type || "application/octet-stream",
        ...(p ? { "x-purpose-of-use": p } : {}),
      },
      body: bytes ?? undefined,
    });
    const text = await res.text();
    let parsed: unknown = null;
    try {
      parsed = text ? JSON.parse(text) : null;
    } catch {
      parsed = null;
    }
    return { status: res.status, body: parsed as T };
  } catch {
    return { status: 0, body: null as T };
  }
}

/** The code the API gives for an idempotency key sent again with a different request (`axa-idempotency-key`). */
export const KEY_REUSED = "idempotency_key_reused";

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
  if (
    status === 422 &&
    typeof body === "object" &&
    body !== null &&
    (body as { code?: unknown }).code === KEY_REUSED
  )
    return "keyReused";
  if (status === 401) return "signInRequired";
  if (status === 403) return "forbidden";
  // The service refused before doing anything (a request limit): never an empty result.
  if (status === 429) return "rateLimited";
  if (status === 0 || status >= 500) return "error";
  return null;
}

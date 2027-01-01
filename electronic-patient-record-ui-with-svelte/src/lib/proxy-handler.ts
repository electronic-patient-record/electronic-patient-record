// The BFF proxy handler, with its dependencies passed in so it can be unit-tested without a server.
// The route file `routes/api/proxy/[...path]/+server.ts` wires the real ones.
import { error, json, type RequestHandler } from "@sveltejs/kit";
import { isIP } from "node:net";
import { AuthUnavailableError, type Auth } from "./auth.js";
import {
  BACKGROUND_HEADER,
  idempotencyKeyHeader,
  isBackground,
  proxyTarget,
  purposeHeader,
  versionHeader,
} from "./proxy.js";
import { nextPath } from "./next-link.js";
import {
  isHttps,
  NOT_STORED,
  sessionCookieAllowed,
} from "./security-headers.js";

/** How long the API may take to answer before the proxy gives up with a 504. */
export const UPSTREAM_TIMEOUT_MS = 30_000;

export interface ProxyDeps {
  apiUrl: string;
  getAuth: () => Auth | null;
  cookieName: (base: string, secure: boolean) => string;
  sessionCookie: string;
  sameOrigin: (request: Request, publicUrl: string) => boolean;
  forwardedProto: (request: Request) => string | null;
  /** The plain-HTTP cookie opt-in (CQ-40); off unless given. */
  insecureCookie?: boolean;
  fetchFn?: typeof fetch;
  timeoutMs?: number;
}

/**
 * The browser's address to send the API as `X-Forwarded-For`, or null. Only an IPv4 or IPv6 address
 * passes (an IPv6 zone is dropped), so nothing else can reach the header. An address SvelteKit cannot
 * give is null, never a guess.
 */
export function clientAddress(getClientAddress: () => string): string | null {
  let address: string;
  try {
    address = getClientAddress();
  } catch {
    return null;
  }
  const bare = address.trim().split("%")[0] ?? "";
  return isIP(bare) ? bare : null;
}

export function createProxyHandler(deps: ProxyDeps): RequestHandler {
  const fetchFn = deps.fetchFn ?? fetch;
  return async ({ params, url, request, cookies, getClientAddress }) => {
    const target = proxyTarget(deps.apiUrl, params.path ?? "", url.search);
    if (!target) error(404, "not found");

    const headers: Record<string, string> = {
      "content-type": request.headers.get("content-type") ?? "application/json",
    };
    const purpose = purposeHeader(request.headers.get("x-purpose-of-use"));
    if (purpose) headers["x-purpose-of-use"] = purpose;
    // API versions are chosen by this header, never by the path (spec/09-api-surface.md).
    const version = versionHeader(request.headers.get("accepts-version"));
    if (version) headers["accepts-version"] = version;
    // A create sent with a key is run once by the API (OF-1).
    const key = idempotencyKeyHeader(request.headers.get("idempotency-key"));
    if (key) headers["idempotency-key"] = key;
    // One entry, the browser's address: what the browser sent as X-Forwarded-For is never passed on, so
    // it cannot choose the address the API records and counts (OS-2, H-049).
    const address = clientAddress(getClientAddress);
    if (address) headers["x-forwarded-for"] = address;
    const auth = deps.getAuth();
    if (auth) {
      if (
        request.method !== "GET" &&
        !deps.sameOrigin(request, auth.config.publicUrl)
      ) {
        error(403, "cross-site request refused");
      }
      const secure = isHttps(url, deps.forwardedProto(request));
      const name = deps.cookieName(deps.sessionCookie, secure);
      let session: Awaited<ReturnType<typeof auth.store.get>>;
      try {
        session = await auth.store.get(
          sessionCookieAllowed(secure, deps.insecureCookie ?? false)
            ? cookies.get(name)
            : undefined,
          { activity: !isBackground(request.headers.get(BACKGROUND_HEADER)) },
        );
      } catch {
        // The shared session store is unreachable: the reader is not signed out, so keep the cookie.
        return json(
          { error: "session store unavailable, try again" },
          { status: 503, headers: { "retry-after": "5" } },
        );
      }
      let token: string | null;
      try {
        token = session ? await auth.accessToken(session) : null;
      } catch (e) {
        if (!(e instanceof AuthUnavailableError)) throw e;
        // The provider is down, not the reader signed out: keep the session and the cookie.
        return json(
          { error: "sign-in service unavailable, try again" },
          { status: 503, headers: { "retry-after": "5" } },
        );
      }
      if (!token) {
        cookies.delete(name, { path: "/", secure });
        return json({ error: "sign in required" }, { status: 401 });
      }
      headers.authorization = `Bearer ${token}`;
    }

    let upstream: Response;
    try {
      upstream = await fetchFn(target, {
        method: request.method,
        headers,
        redirect: "manual",
        // Bytes, not text: a photo is binary and text decoding would corrupt it.
        body:
          request.method === "GET" ? undefined : await request.arrayBuffer(),
        signal: AbortSignal.timeout(deps.timeoutMs ?? UPSTREAM_TIMEOUT_MS),
      });
    } catch (e) {
      const timedOut = e instanceof Error && e.name === "TimeoutError";
      return json(
        {
          error: timedOut
            ? "the service timed out"
            : "the service is unreachable",
        },
        { status: timedOut ? 504 : 502 },
      );
    }
    // A list's next page (patient search), passed on only as a path under /api/.
    const next = nextPath(upstream.headers.get("link"));
    return new Response(upstream.body, {
      status: upstream.status,
      headers: {
        ...(next ? { link: `<${next}>; rel="next"` } : {}),
        "content-type":
          upstream.headers.get("content-type") ?? "application/json",
        // Whatever the API said: nothing from the record is kept by the browser (AD-47).
        "cache-control": NOT_STORED,
        // What an image response needs to stay unsniffed.
        ...Object.fromEntries(
          [
            "x-content-type-options",
            "etag",
            "content-disposition",
            // How long a request limit asks the caller to wait.
            "retry-after",
            // Where the next page or the rest of a cut export starts (the access log's CSV).
            "x-next-before",
            // Set when the API answered a retry from the first answer (OF-1).
            "idempotent-replayed",
          ]
            .map((h) => [h, upstream.headers.get(h)] as const)
            .filter(([, v]) => v !== null) as [string, string][],
        ),
      },
    });
  };
}

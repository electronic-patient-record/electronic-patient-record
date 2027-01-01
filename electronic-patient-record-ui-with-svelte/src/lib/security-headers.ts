// Response security headers, applied to every response by `handle` in
// `src/hooks.server.ts`. The Content-Security-Policy is configured
// separately (`csp` in `vite.config.ts`) because SvelteKit must add its own
// nonces/hashes to it.

/** Sent on every response, over HTTP and HTTPS alike. */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = {
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Permissions-Policy": [
    "accelerometer=()",
    "autoplay=()",
    "bluetooth=()",
    "camera=()",
    "display-capture=()",
    "geolocation=()",
    "gyroscope=()",
    "hid=()",
    "magnetometer=()",
    "microphone=()",
    "midi=()",
    "payment=()",
    "serial=()",
    "usb=()",
  ].join(", "),
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Resource-Policy": "same-origin",
};

/** Every page and every proxied answer: nothing from the record is kept by the browser (AD-47). */
export const NOT_STORED = "private, no-store";

/** Browsers ignore HSTS over plain HTTP; sending it there is wrong. */
export const HSTS_VALUE = "max-age=31536000; includeSubDomains";

/** The `X-Forwarded-Proto` value to believe: the header's, only when the deployer says a proxy sets it. */
export function trustedForwardedProto(
  headers: Headers,
  trusted: string | undefined,
): string | null {
  return ["1", "true"].includes((trusted ?? "").trim().toLowerCase())
    ? headers.get("x-forwarded-proto")
    : null;
}

/** True when the request reached us over HTTPS, directly or via a proxy. */
export function isHttps(url: URL, forwardedProto: string | null): boolean {
  if (url.protocol === "https:") return true;
  const first = forwardedProto?.split(",")[0]?.trim().toLowerCase();
  return first === "https";
}

const on = (v: string | undefined) =>
  ["1", "true"].includes((v ?? "").trim().toLowerCase());

/**
 * The opt-in for a session cookie over plain HTTP (CQ-40): `EPR_ENVIRONMENT=local` and
 * `EPR_ALLOW_INSECURE_COOKIE` is 1 or true. `local` alone changes nothing. The opt-in alone, outside
 * `local`, is a configuration error and throws, so the boot stops there.
 */
export function insecureCookieOptIn(
  environment: string | undefined,
  allow: string | undefined,
): boolean {
  const local = (environment ?? "").trim().toLowerCase() === "local";
  if (on(allow) && !local) {
    throw new Error(
      "EPR_ALLOW_INSECURE_COOKIE needs EPR_ENVIRONMENT=local; unset it, or set both for a developer's machine",
    );
  }
  return local && on(allow);
}

/** A session cookie is set or honoured over HTTPS, or over plain HTTP only with the opt-in. */
export function sessionCookieAllowed(https: boolean, optIn: boolean): boolean {
  return https || optIn;
}

/**
 * Adds the security headers to `headers`, never overwriting one the route
 * already set. HSTS is added only for HTTPS requests.
 */
export function applySecurityHeaders(
  headers: Headers,
  https: boolean,
): Headers {
  const entries = https
    ? { "Strict-Transport-Security": HSTS_VALUE, ...SECURITY_HEADERS }
    : SECURITY_HEADERS;
  for (const [name, value] of Object.entries(entries)) {
    if (!headers.has(name)) headers.set(name, value);
  }
  return headers;
}

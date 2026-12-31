import { error, redirect, type RequestHandler } from "@sveltejs/kit";
import {
  cookieName,
  getAuth,
  localeFrom,
  LOGIN_COOKIE,
} from "#lib/auth-instance.js";
import { failureSummary, SessionStoreError } from "#lib/auth.js";
import { strings } from "#lib/i18n.js";
import { forwardedProto } from "#lib/forwarded-proto.js";
import { insecureCookieAllowed } from "#lib/insecure-cookie.js";
import { isHttps, sessionCookieAllowed } from "#lib/security-headers.js";

export const GET: RequestHandler = async ({ url, cookies, request }) => {
  const auth = getAuth();
  if (!auth) error(404, "not found");
  const secure = isHttps(url, forwardedProto(request));
  if (!sessionCookieAllowed(secure, insecureCookieAllowed())) {
    error(
      403,
      "Sign-in needs HTTPS. For a developer's machine set EPR_ENVIRONMENT=local and EPR_ALLOW_INSECURE_COOKIE=1.",
    );
  }
  let started;
  try {
    started = await auth.startLogin(url.searchParams.get("returnTo"));
  } catch (e) {
    console.error(`sign-in could not be started: ${failureSummary(e)}`);
    if (e instanceof SessionStoreError)
      error(503, strings(localeFrom(cookies)).signInUnavailable);
    error(502, "The identity provider is not reachable.");
  }
  // Lax, not Strict: the provider sends the browser back with a cross-site navigation.
  cookies.set(cookieName(LOGIN_COOKIE, secure), started.loginId, {
    path: "/",
    httpOnly: true,
    sameSite: "lax",
    secure,
    maxAge: 600,
  });
  // Only to the identity provider's own origin; anything else fails closed.
  redirect(302, started.url, {
    external: [new URL(auth.config.issuer).origin],
  });
};

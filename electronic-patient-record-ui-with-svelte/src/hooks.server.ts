import { BACKGROUND_HEADER, isBackground } from "#lib/proxy.js";
import type { Handle, ServerInit } from "@sveltejs/kit/hooks";
import { getAuth, sessionFrom } from "#lib/auth-instance.js";
import { redirect } from "@sveltejs/kit";
import {
  DEFAULT_LOCALE,
  isRtl,
  isUnlocalized,
  localeFromAcceptLanguage,
  localizePath,
  normalizeLocale,
  splitPath,
  type Locale,
} from "#lib/locales.js";
import { setLocaleSource } from "#lib/i18n.js";
import { AsyncLocalStorage } from "node:async_hooks";
import { forwardedProto } from "#lib/forwarded-proto.js";
import { insecureCookieAllowed } from "#lib/insecure-cookie.js";
import {
  applySecurityHeaders,
  isHttps,
  NOT_STORED,
  sessionCookieAllowed,
} from "#lib/security-headers.js";
import { keptTheme } from "#lib/theme-cookie.js";
import { themeAttribute } from "#lib/theme.js";

/** Remembers the reader's locale, to choose one for a bare, unprefixed URL. */
export const LOCALE_COOKIE = "locale";

/**
 * The locale of the request being handled, for `TEXT` (`src/lib/i18n.ts`). Kept per request, so two
 * pages rendered at once each get their own reader's words.
 */
const requestLocale = new AsyncLocalStorage<Locale>();
setLocaleSource(() => requestLocale.getStore());

// A bad sign-in configuration stops the server at startup rather than at the first request.
export const init: ServerInit = () => {
  // Throws when EPR_ALLOW_INSECURE_COOKIE is set outside EPR_ENVIRONMENT=local (CQ-40).
  insecureCookieAllowed();
  getAuth();
};

// BFF entry point. The browser holds one opaque session cookie and no token; the
// tokens stay in the server's session store (src/lib/session.ts).
export const handle: Handle = async (input) => {
  const { event } = input;
  const { pathname } = event.url;
  const isProxy =
    pathname === "/api/proxy" || pathname.startsWith("/api/proxy/");
  if (isProxy) {
    // The BFF proxy reads and refreshes the session itself; reading it again here doubles store
    // traffic and risks racing token refreshes on concurrent API calls.
    event.locals.user = null;
  } else {
    const secure = isHttps(event.url, forwardedProto(event.request));
    // A background look (BACKGROUND_HEADER) is not activity: it must not keep an idle session alive.
    const session = sessionCookieAllowed(secure, insecureCookieAllowed())
      ? await sessionFrom(getAuth(), event.cookies, secure, {
          activity: !isBackground(event.request.headers.get(BACKGROUND_HEADER)),
          onUnavailable: () => (event.locals.sessionsUnavailable = true),
        })
      : null;
    event.locals.user = session
      ? { subject: session.subject, name: session.name }
      : null;
  }
  const response = await localeHandle(input);
  try {
    applySecurityHeaders(
      response.headers,
      isHttps(event.url, forwardedProto(event.request)),
    );
    if (!response.headers.has("cache-control"))
      response.headers.set("cache-control", NOT_STORED);
  } catch {
    // Immutable headers (a redirect response from `fetch`): leave as is.
  }
  return response;
};

const localeHandle: Handle = async ({ event, resolve }) => {
  const { pathname, search } = event.url;
  if (!isUnlocalized(pathname)) {
    const { locale, rest } = splitPath(pathname);
    const reading =
      event.request.method === "GET" || event.request.method === "HEAD";
    if (!locale && reading) {
      const to =
        normalizeLocale(event.cookies.get(LOCALE_COOKIE)) ??
        localeFromAcceptLanguage(
          event.request.headers.get("accept-language"),
        ) ??
        DEFAULT_LOCALE;
      redirect(302, `${localizePath(rest, to)}${search}`);
    }
    if (locale) {
      event.locals.locale = locale;
      if (event.cookies.get(LOCALE_COOKIE) !== locale) {
        event.cookies.set(LOCALE_COOKIE, locale, {
          path: "/",
          maxAge: 60 * 60 * 24 * 365,
          sameSite: "lax",
          httpOnly: false,
          secure: isHttps(event.url, forwardedProto(event.request)),
        });
      }
    }
  }
  const locale = event.locals.locale ?? DEFAULT_LOCALE;
  return requestLocale.run(locale, () =>
    resolve(event, {
      transformPageChunk: ({ html }) =>
        html
          .replace('lang="%lang%"', `lang="${locale}"`)
          .replace('dir="%dir%"', `dir="${isRtl(locale) ? "rtl" : "ltr"}"`)
          .replace("%theme%", themeAttribute(keptTheme(event.cookies))),
    }),
  );
};

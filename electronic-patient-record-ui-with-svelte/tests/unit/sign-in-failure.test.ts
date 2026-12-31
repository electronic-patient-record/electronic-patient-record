import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// RV-61: why a sign-in failed is logged, without what was in it, and a session store that does not answer is not
// called the identity provider's fault.
const current = vi.hoisted(() => ({ auth: null as unknown }));
vi.mock("#lib/auth-instance.js", async (original) => ({
  ...(await original<typeof import("../../src/lib/auth-instance.js")>()),
  getAuth: () => current.auth,
}));

import { Auth } from "../../src/lib/auth";
import { loadOidcConfig } from "../../src/lib/oidc";
import { SessionStore } from "../../src/lib/session";
import { MemoryBackend } from "../../src/lib/session-backends";
import { STRINGS } from "../../src/lib/strings";
import { GET as login } from "../../src/routes/auth/login/+server";
import { GET as callback } from "../../src/routes/auth/callback/+server";

const ISSUER = "http://127.0.0.1:8081/realms/epr";
const config = loadOidcConfig({
  issuer: ISSUER,
  clientId: "epr-web",
  publicUrl: "https://epr.example",
  idleSeconds: "900",
  absoluteSeconds: "28800",
})!;
const SECRET = "eyJhbGciOiJSUzI1NiJ9.secret-token";

const discovery = () =>
  new Response(
    JSON.stringify({
      issuer: ISSUER,
      authorization_endpoint: `${ISSUER}/auth`,
      token_endpoint: `${ISSUER}/token`,
    }),
  );

const refused = Object.assign(new Error(`connect ECONNREFUSED ${SECRET}`), {
  code: "ECONNREFUSED",
});

function signIn(
  token: () => Response = () => new Response("{}"),
  provider: () => Response = discovery,
) {
  const backend = new MemoryBackend();
  const store = new SessionStore(900, 28800, undefined, backend);
  current.auth = new Auth(config, store, (async (url: RequestInfo | URL) =>
    String(url).endsWith("/token") ? token() : provider()) as typeof fetch);
  return backend;
}

function event(query: string, cookie?: string) {
  const url = new URL(`https://epr.example/auth/x${query}`);
  return {
    url,
    request: new Request(url),
    cookies: { get: () => cookie, set: vi.fn(), delete: vi.fn() },
  } as never;
}

/** What the route answered with, and every line it logged. */
async function answer(run: () => unknown) {
  const thrown = await Promise.resolve()
    .then(run)
    .then(
      () => null,
      (e: { status: number; body?: { message: string } }) => e,
    );
  return {
    status: thrown?.status,
    message: thrown?.body?.message,
    log: logged.mock.calls.map((c) => c.join(" ")).join("\n"),
  };
}

let logged: ReturnType<typeof vi.spyOn<Console, "error">>;
beforeEach(() => {
  logged = vi.spyOn(console, "error").mockImplementation(() => {});
});
afterEach(() => logged.mockRestore());

/** A callback for a sign-in that was started. */
async function returned(extra = "&code=the-code") {
  const auth = current.auth as Auth;
  const { loginId, url } = await auth.startLogin("/en-001");
  const state = new URL(url).searchParams.get("state");
  return answer(() => callback(event(`?state=${state}${extra}`, loginId)));
}

describe("a sign-in that fails (RV-61)", () => {
  it("does not blame the identity provider when the session store does not answer", async () => {
    const backend = signIn();
    backend.putAttempt = async () => {
      throw refused;
    };
    const got = await answer(() => login(event("")));
    expect(got.status).toBe(503);
    expect(got.message).toBe(STRINGS.signInUnavailable);
    expect(got.log).toBe(
      "sign-in could not be started: SessionStoreError: the session store did not answer or is full; caused by Error [ECONNREFUSED]",
    );
  });

  it("says that the identity provider is not reachable when it is not, and logs why", async () => {
    signIn(undefined, () => {
      throw new TypeError("fetch failed", { cause: refused });
    });
    const got = await answer(() => login(event("")));
    expect(got.status).toBe(502);
    expect(got.message).toBe("The identity provider is not reachable.");
    expect(got.log).toBe(
      "sign-in could not be started: TypeError; caused by Error [ECONNREFUSED]",
    );
  });

  it("logs the provider's error code and tells the browser no reason", async () => {
    signIn(
      () =>
        new Response(
          JSON.stringify({
            error: "invalid_client",
            error_description: SECRET,
          }),
          { status: 401 },
        ),
    );
    const got = await returned();
    expect(got.status).toBe(400);
    expect(got.message).toBe(
      "Sign-in failed. Close this window and try again.",
    );
    expect(got.log).toBe(
      "sign-in failed: AuthError: token endpoint returned 401 (invalid_client)",
    );
  });

  it("logs nothing of what a token answer held", async () => {
    signIn(() => new Response(SECRET));
    const got = await returned();
    expect(got.status).toBe(400);
    expect(got.log).toBe("sign-in failed: SyntaxError");
  });

  it("logs no error code that could not be one, since the address bar writes it", async () => {
    signIn();
    const got = await returned(
      `&error=${encodeURIComponent("x\nsign-in ok for " + SECRET)}`,
    );
    expect(got.log).toBe(
      "sign-in failed: AuthError: the identity provider refused the sign-in",
    );
    logged.mockClear();
    expect((await returned("&error=access_denied")).log).toBe(
      "sign-in failed: AuthError: the identity provider refused the sign-in (access_denied)",
    );
  });

  it("logs the session store's failure when the sign-in comes back", async () => {
    const backend = signIn();
    const takeAttempt = backend.takeAttempt.bind(backend);
    backend.takeAttempt = async () => {
      throw refused;
    };
    const got = await returned();
    backend.takeAttempt = takeAttempt;
    expect(got.status).toBe(400);
    expect(got.log).toContain("sign-in failed: SessionStoreError");
    expect(got.log).not.toContain(SECRET);
  });
});

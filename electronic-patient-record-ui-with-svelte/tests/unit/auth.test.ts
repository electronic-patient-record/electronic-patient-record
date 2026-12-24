import { describe, it, expect } from "vitest";
import { Auth, AuthError, AuthUnavailableError } from "../../src/lib/auth";
import { loadOidcConfig } from "../../src/lib/oidc";
import { SessionStore } from "../../src/lib/session";
import {
  MemoryBackend,
  RedisBackend,
  type RedisLike,
} from "../../src/lib/session-backends";
import { randomBytes } from "node:crypto";

const ISSUER = "http://127.0.0.1:8081/realms/epr";
const cfg = loadOidcConfig({
  issuer: ISSUER,
  clientId: "epr-web",
  publicUrl: "http://127.0.0.1:3000",
  idleSeconds: "900",
  absoluteSeconds: "28800",
})!;

const discovery = {
  issuer: ISSUER,
  authorization_endpoint: `${ISSUER}/protocol/openid-connect/auth`,
  token_endpoint: `${ISSUER}/protocol/openid-connect/token`,
  end_session_endpoint: `${ISSUER}/protocol/openid-connect/logout`,
};
const jwt = (claims: object) =>
  `h.${Buffer.from(JSON.stringify(claims)).toString("base64url")}.s`;
const reply = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });

/** A stub identity provider that records each request and answers from `handlers`. */
function idp(handlers: {
  token?: (form: URLSearchParams) => Response;
  discovery?: object;
}) {
  const calls: { url: string; form: URLSearchParams | null }[] = [];
  const fetchFn = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    const form = init?.body instanceof URLSearchParams ? init.body : null;
    calls.push({ url, form });
    if (url.endsWith("/.well-known/openid-configuration"))
      return reply(handlers.discovery ?? discovery);
    if (url.endsWith("/token")) return handlers.token!(form!);
    if (url.endsWith("/logout")) return new Response(null, { status: 204 });
    return new Response("?", { status: 404 });
  }) as typeof fetch;
  return { fetchFn, calls };
}

function make(handlers: Parameters<typeof idp>[0], clock = { t: 1000 }) {
  const stub = idp(handlers);
  const store = new SessionStore(900, 28800, () => clock.t);
  return {
    auth: new Auth(cfg, store, stub.fetchFn, () => clock.t),
    store,
    clock,
    calls: stub.calls,
  };
}

async function signIn(m: ReturnType<typeof make>, tokenOverride?: object) {
  const { loginId, url } = await m.auth.startLogin("/en-001/patients");
  const q = new URL(url).searchParams;
  return {
    loginId,
    state: q.get("state")!,
    nonce: q.get("nonce")!,
    tokenOverride,
  };
}

const goodToken = (nonce: string, extra: object = {}) =>
  reply({
    access_token: "access-1",
    refresh_token: "refresh-1",
    id_token: jwt({
      iss: ISSUER,
      aud: "epr-web",
      nonce,
      sub: "user-1",
      name: "Dr Example",
    }),
    expires_in: 300,
    ...extra,
  });

describe("Auth sign-in", () => {
  it("completes a code exchange with the PKCE verifier and creates a session", async () => {
    let nonce = "";
    const m = make({ token: () => goodToken(nonce) });
    const a = await signIn(m);
    nonce = a.nonce;
    const { session, returnTo } = await m.auth.finishLogin(a.loginId, {
      code: "c",
      state: a.state,
      error: null,
    });
    expect(returnTo).toBe("/en-001/patients");
    expect(session.subject).toBe("user-1");
    expect(session.name).toBe("Dr Example");
    const form = m.calls.find((c) => c.url.endsWith("/token"))!.form!;
    expect(form.get("grant_type")).toBe("authorization_code");
    expect(form.get("code_verifier")!.length).toBeGreaterThanOrEqual(43);
    expect(form.get("redirect_uri")).toBe(
      "http://127.0.0.1:3000/auth/callback",
    );
    expect(await m.store.get(session.id)).not.toBeNull();
  });

  it("refuses a state mismatch, a provider error, and a missing or reused login", async () => {
    const m = make({ token: () => goodToken("x") });
    const a = await signIn(m);
    await expect(
      m.auth.finishLogin(a.loginId, { code: "c", state: "other", error: null }),
    ).rejects.toThrow(AuthError);
    // the attempt was consumed by the failure: a retry with the right state is refused too
    await expect(
      m.auth.finishLogin(a.loginId, { code: "c", state: a.state, error: null }),
    ).rejects.toThrow(/no sign-in/);
    const b = await signIn(m);
    await expect(
      m.auth.finishLogin(b.loginId, {
        code: null,
        state: b.state,
        error: "access_denied",
      }),
    ).rejects.toThrow();
    await expect(
      m.auth.finishLogin(undefined, { code: "c", state: "s", error: null }),
    ).rejects.toThrow(/no sign-in/);
    expect(await m.store.size()).toBe(0);
  });

  it("refuses an id token with the wrong nonce", async () => {
    const m = make({ token: () => goodToken("not-the-nonce") });
    const a = await signIn(m);
    await expect(
      m.auth.finishLogin(a.loginId, { code: "c", state: a.state, error: null }),
    ).rejects.toThrow(/nonce/);
    expect(await m.store.size()).toBe(0);
  });

  it("refuses a discovery document for another issuer, or with an insecure endpoint", async () => {
    const other = make({
      discovery: { ...discovery, issuer: "http://127.0.0.1:8081/realms/other" },
    });
    await expect(other.auth.startLogin("/")).rejects.toThrow(/issuer/);
    const insecure = make({
      discovery: {
        ...discovery,
        token_endpoint: "http://idp.example.org/token",
      },
    });
    await expect(insecure.auth.startLogin("/")).rejects.toThrow(/insecure/);
  });

  it("never lets a hostile returnTo through", async () => {
    const m = make({ token: () => goodToken("x") });
    const { loginId } = await m.auth.startLogin("//evil.example");
    expect((await m.store.takeLogin(loginId))?.returnTo).toBe("/");
  });

  it("refuses a non-OK discovery response and retries on the next call", async () => {
    let fail = true;
    const fetchFn = (async (input: RequestInfo | URL) => {
      if (String(input).endsWith("/.well-known/openid-configuration")) {
        if (fail) return new Response("down", { status: 503 });
        return reply(discovery);
      }
      return new Response("?", { status: 404 });
    }) as typeof fetch;
    const store = new SessionStore(900, 28800);
    // Uses the default `now` clock too.
    const auth = new Auth(cfg, store, fetchFn);
    await expect(auth.startLogin("/")).rejects.toThrow(/discovery failed: 503/);
    fail = false;
    const started = await auth.startLogin("/");
    expect(started.url).toContain("response_type=code");
    expect(
      await auth.accessToken({
        id: "s",
        accessToken: "tok",
        refreshToken: null,
        idToken: null,
        accessExpiresAt: Math.floor(Date.now() / 1000) + 600,
        subject: "u",
        name: null,
        createdAt: 0,
        lastSeen: 0,
      }),
    ).toBe("tok");
  });

  it("refuses a token response without an id_token, and drops a non-string name claim", async () => {
    let nonce = "";
    const noId = make({
      token: () =>
        reply({ access_token: "a", refresh_token: "r", expires_in: 300 }),
    });
    const a1 = await signIn(noId);
    await expect(
      noId.auth.finishLogin(a1.loginId, {
        code: "c",
        state: a1.state,
        error: null,
      }),
    ).rejects.toThrow(AuthError);

    const noName = make({
      token: () =>
        reply({
          access_token: "a",
          refresh_token: "r",
          id_token: jwt({
            iss: ISSUER,
            aud: "epr-web",
            nonce,
            sub: "user-2",
            name: 42,
          }),
          expires_in: 300,
        }),
    });
    const a2 = await signIn(noName);
    nonce = a2.nonce;
    const { session } = await noName.auth.finishLogin(a2.loginId, {
      code: "c",
      state: a2.state,
      error: null,
    });
    expect(session.name).toBeNull();
  });
});

describe("Auth tokens and sign-out", () => {
  async function signedIn(m: ReturnType<typeof make>, nonceBox: { n: string }) {
    const a = await signIn(m);
    nonceBox.n = a.nonce;
    return (
      await m.auth.finishLogin(a.loginId, {
        code: "c",
        state: a.state,
        error: null,
      })
    ).session;
  }

  it("uses a fresh token as is and refreshes one near expiry, once for concurrent calls", async () => {
    const box = { n: "" };
    let refreshes = 0;
    const m = make({
      token: (form) => {
        if (form.get("grant_type") === "refresh_token") {
          refreshes++;
          return reply({
            access_token: "access-2",
            refresh_token: "refresh-2",
            expires_in: 300,
          });
        }
        return goodToken(box.n);
      },
    });
    const session = await signedIn(m, box);
    expect(await m.auth.accessToken(session)).toBe("access-1");
    m.clock.t += 290; // 10 s left: inside the margin
    const [x, y] = await Promise.all([
      m.auth.accessToken(session),
      m.auth.accessToken(session),
    ]);
    expect([x, y]).toEqual(["access-2", "access-2"]);
    expect(refreshes).toBe(1);
    const stored = await m.store.get(session.id);
    expect(stored?.refreshToken).toBe("refresh-2");
  });

  // Each request on a shared store holds a copy of its own (AD-2). The provider takes each refresh token once.
  describe.each(["memory", "redis"] as const)("on %s", (kind) => {
    async function shared() {
      const box = { n: "" };
      let good = "refresh-1";
      let refreshes = 0;
      let before: () => Promise<void> = async () => {};
      const clock = { t: 1000 };
      const data = new Map<string, string>();
      const redis: RedisLike = {
        get: async (k) => data.get(k) ?? null,
        set: async (k, v) => data.set(k, v),
        replace: async (k, old, v) =>
          data.get(k) === old && (data.set(k, v), true),
        getDel: async (k) => {
          const v = data.get(k) ?? null;
          data.delete(k);
          return v;
        },
        del: async (k) => (data.delete(k) ? 1 : 0),
      };
      const backend =
        kind === "redis"
          ? new RedisBackend(redis, randomBytes(32))
          : new MemoryBackend();
      const stub = idp({
        token: (form) => {
          if (form.get("grant_type") !== "refresh_token")
            return goodToken(box.n);
          if (form.get("refresh_token") !== good)
            return reply({ error: "invalid_grant" }, 400);
          refreshes++;
          good = `refresh-${refreshes + 1}`;
          return reply({
            access_token: `access-${refreshes + 1}`,
            refresh_token: good,
            expires_in: 300,
          });
        },
      });
      const slow = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const res = await stub.fetchFn(input, init);
        if (String(input).endsWith("/token")) await before();
        return res;
      }) as typeof fetch;
      const store = new SessionStore(900, 28800, () => clock.t, backend);
      const replica = () => new Auth(cfg, store, slow, () => clock.t);
      const auth = replica();
      const made = await signedIn(
        { auth, store, clock, calls: stub.calls },
        box,
      );
      clock.t += 290;
      const copy = async () => (await store.get(made.id))!;
      return {
        id: made.id,
        auth,
        replica,
        store,
        copy,
        refreshes: () => refreshes,
        whileAsking: (f: () => Promise<void>) => (before = f),
      };
    }

    it("gives every request the new token, from one refresh", async () => {
      const s = await shared();
      const copies = [await s.copy(), await s.copy(), await s.copy()];
      const tokens = await Promise.all(
        copies.map((c) => s.auth.accessToken(c)),
      );
      expect(tokens).toEqual(["access-2", "access-2", "access-2"]);
      expect(s.refreshes()).toBe(1);
    });

    it("a copy read before a refresh ended does not refresh again", async () => {
      const s = await shared();
      const [first, late] = [await s.copy(), { ...(await s.copy()) }];
      expect(await s.auth.accessToken(first)).toBe("access-2");
      expect(await s.auth.accessToken(late)).toBe("access-2");
      expect(s.refreshes()).toBe(1);
    });

    it("a refresh token that another replica used first does not end the session", async () => {
      const s = await shared();
      const other = s.replica();
      const [mine, theirs] = [await s.copy(), await s.copy()];
      const both = await Promise.all([
        s.auth.accessToken(mine),
        other.accessToken(theirs),
      ]);
      expect(both).toContain("access-2");
      expect(s.refreshes()).toBe(1);
    });

    it("a replica that is refused waits for the other's new token to be stored (RV-4)", async () => {
      const s = await shared();
      const [mine, theirs] = [await s.copy(), { ...(await s.copy()) }];
      const keep = s.store.keepTokens.bind(s.store);
      s.store.keepTokens = async (...args) => {
        await new Promise((resolve) => setTimeout(resolve, 150));
        return keep(...args);
      };
      const both = await Promise.all([
        s.auth.accessToken(mine),
        s.replica().accessToken(theirs),
      ]);
      expect(both).toEqual(["access-2", "access-2"]);
      expect((await s.store.get(s.id))?.refreshToken).toBe("refresh-2");
      expect(s.refreshes()).toBe(1);
    });

    it("a session that ended while the provider was asked stays ended", async () => {
      const s = await shared();
      const mine = await s.copy();
      s.whileAsking(async () => {
        await s.store.delete(s.id);
      });
      expect(await s.auth.accessToken(mine)).toBeNull();
      expect(await s.store.get(s.id)).toBeNull();
    });
  });

  it("a session store that cannot be reached is a failure to retry, not a sign-out", async () => {
    const box = { n: "" };
    const m = make({ token: () => goodToken(box.n) });
    const session = await signedIn(m, box);
    m.clock.t += 295;
    m.store.get = async () => {
      throw new Error("no Redis");
    };
    await expect(m.auth.accessToken(session)).rejects.toThrow(
      AuthUnavailableError,
    );
  });

  it("ends the session when the refresh is refused", async () => {
    const box = { n: "" };
    const m = make({
      token: (form) =>
        form.get("grant_type") === "refresh_token"
          ? reply({ error: "invalid_grant" }, 400)
          : goodToken(box.n),
    });
    const session = await signedIn(m, box);
    m.clock.t += 295;
    expect(await m.auth.accessToken(session)).toBeNull();
    expect(await m.store.get(session.id)).toBeNull();
  });

  it("keeps the session when the provider is down, slow or answers badly, and throws so the caller can retry", async () => {
    const answers: (() => Response)[] = [
      () => reply({ error: "temporarily_unavailable" }, 503),
      () => new Response("<html>bad gateway</html>", { status: 502 }),
      () => reply({ error: "invalid_client" }, 401),
      () => reply({ nothing: true }),
      () => {
        throw new TypeError("fetch failed");
      },
    ];
    for (const answer of answers) {
      const box = { n: "" };
      const m = make({
        token: (form) =>
          form.get("grant_type") === "refresh_token"
            ? answer()
            : goodToken(box.n),
      });
      const session = await signedIn(m, box);
      m.clock.t += 295;
      await expect(m.auth.accessToken(session)).rejects.toThrow(
        AuthUnavailableError,
      );
      expect(await m.store.get(session.id)).not.toBeNull();
      expect(session.refreshToken).toBe("refresh-1");
    }
  });

  it("recovers on the next call after a provider failure", async () => {
    const box = { n: "" };
    let down = true;
    const m = make({
      token: (form) =>
        form.get("grant_type") !== "refresh_token"
          ? goodToken(box.n)
          : down
            ? reply({}, 503)
            : reply({ access_token: "access-2", expires_in: 300 }),
    });
    const session = await signedIn(m, box);
    m.clock.t += 295;
    await expect(m.auth.accessToken(session)).rejects.toThrow(
      AuthUnavailableError,
    );
    down = false;
    expect(await m.auth.accessToken(session)).toBe("access-2");
  });

  it("deletes a session that holds no refresh token", async () => {
    const box = { n: "" };
    const m = make({
      token: () => goodToken(box.n, { refresh_token: undefined }),
    });
    const session = await signedIn(m, box);
    m.clock.t += 295;
    expect(await m.auth.accessToken(session)).toBeNull();
    expect(await m.store.get(session.id)).toBeNull();
  });

  it("signs out locally first, and tells the provider with the refresh token", async () => {
    const box = { n: "" };
    const m = make({ token: () => goodToken(box.n) });
    const session = await signedIn(m, box);
    await m.auth.signOut(session.id);
    expect(await m.store.get(session.id)).toBeNull();
    const logout = m.calls.find((c) => c.url.endsWith("/logout"))!;
    expect(logout.form!.get("refresh_token")).toBe("refresh-1");
    expect(logout.form!.get("client_id")).toBe("epr-web");
  });

  it("still signs out locally when the provider is unreachable", async () => {
    const box = { n: "" };
    const m = make({ token: () => goodToken(box.n) });
    const session = await signedIn(m, box);
    const down = new Auth(
      cfg,
      m.store,
      (async () => {
        throw new Error("down");
      }) as typeof fetch,
      () => m.clock.t,
    );
    await down.signOut(session.id);
    expect(await m.store.get(session.id)).toBeNull();
  });

  it("returns cleanly on signOut with no refresh token or no end_session_endpoint", async () => {
    const box = { n: "" };
    const mNoRefresh = make({
      token: () => goodToken(box.n, { refresh_token: undefined }),
    });
    await mNoRefresh.auth.signOut(undefined);
    const s1 = await signedIn(mNoRefresh, box);
    const before = mNoRefresh.calls.length;
    await mNoRefresh.auth.signOut(s1.id);
    expect(mNoRefresh.calls.length).toBe(before);

    const mNoEndpoint = make({
      discovery: {
        issuer: ISSUER,
        authorization_endpoint: discovery.authorization_endpoint,
        token_endpoint: discovery.token_endpoint,
      },
      token: () => goodToken(box.n),
    });
    const s2 = await signedIn(mNoEndpoint, box);
    const before2 = mNoEndpoint.calls.length;
    await mNoEndpoint.auth.signOut(s2.id);
    expect(mNoEndpoint.calls.length).toBe(before2);
    expect(await mNoEndpoint.store.get(s2.id)).toBeNull();
  });
});

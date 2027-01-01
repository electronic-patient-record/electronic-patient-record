// @vitest-environment node
import { describe, it, expect, vi } from "vitest";
import type { Auth } from "../../src/lib/auth";
import { AuthUnavailableError } from "../../src/lib/auth";
import { clientAddress, createProxyHandler } from "../../src/lib/proxy-handler";

const PUBLIC = "http://127.0.0.1:3000";

function setup(opts: {
  token?: () => Promise<string | null>;
  fetchFn?: typeof fetch;
  loginOff?: boolean;
  insecureCookie?: boolean;
  timeoutMs?: number;
  address?: () => string;
  storeGet?: (id: string | undefined) => unknown;
}) {
  const seen: { target: string; headers: Record<string, string> }[] = [];
  const deleted: string[] = [];
  const fetchFn =
    opts.fetchFn ??
    ((async (target: string, init: RequestInit) => {
      seen.push({ target, headers: init.headers as Record<string, string> });
      return new Response('{"ok":true}', {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as unknown as typeof fetch);
  const auth = {
    config: { publicUrl: PUBLIC },
    store: {
      get: opts.storeGet ?? ((id: string | undefined) => (id ? { id } : null)),
    },
    accessToken: opts.token ?? (async () => "tok"),
  } as unknown as Auth;
  const handler = createProxyHandler({
    apiUrl: "http://api.test",
    getAuth: () => (opts.loginOff ? null : auth),
    cookieName: (base) => base,
    sessionCookie: "epr_session",
    sameOrigin: (r, origin) => r.headers.get("origin") === origin,
    forwardedProto: () => null,
    insecureCookie: opts.insecureCookie ?? true,
    fetchFn,
    timeoutMs: opts.timeoutMs,
  });
  const call = (
    path: string,
    init: RequestInit = {},
    cookie: string | undefined = "sid",
  ) =>
    handler({
      params: { path: path.split("?")[0] },
      url: new URL(`${PUBLIC}/api/proxy/${path}`),
      request: new Request(`${PUBLIC}/api/proxy/${path}`, init),
      cookies: {
        get: () => cookie,
        delete: (name: string) => deleted.push(name),
      },
      getClientAddress: opts.address,
    } as unknown as Parameters<typeof handler>[0]);
  return { call, seen, deleted };
}

describe("plain-http cookie is an explicit opt-in (CQ-40)", () => {
  it("honours the session cookie over http only with the opt-in", async () => {
    const on = setup({ insecureCookie: true });
    expect((await on.call("api/patients")).status).toBe(200);
    const off = setup({ insecureCookie: false });
    expect((await off.call("api/patients")).status).toBe(401);
    expect(off.seen).toHaveLength(0);
  });
});

describe("proxy handler answers", () => {
  it("pass on where a cut export continues, and nothing else of the API's headers", async () => {
    const t = setup({
      fetchFn: (async () =>
        new Response("a,b\n", {
          status: 200,
          headers: {
            "content-type": "text/csv",
            "x-next-before": "41",
            "x-secret": "no",
          },
        })) as unknown as typeof fetch,
    });
    const res = await t.call("api/me/patients/x/access-log?format=csv");
    expect(res.headers.get("x-next-before")).toBe("41");
    expect(res.headers.get("x-secret")).toBeNull();
  });
});

describe("proxy handler, a list's next page", () => {
  it("passes on a next link under /api/ and drops one that points elsewhere", async () => {
    const answer = (link: string) =>
      setup({
        fetchFn: (async () =>
          new Response("{}", {
            status: 200,
            headers: { link },
          })) as unknown as typeof fetch,
      });
    const ok = await answer(
      '</api/patients?family=S&cursor=c1>; rel="next"',
    ).call("api/patients?family=S");
    expect(ok.headers.get("link")).toBe(
      '</api/patients?family=S&cursor=c1>; rel="next"',
    );
    const away = await answer('<https://evil.example/api/x>; rel="next"').call(
      "api/patients?family=S",
    );
    expect(away.headers.get("link")).toBeNull();
  });
});

// PQ-7: a token signed with ML-DSA-65 is about 6.4 KB (a 3309-byte signature, base64url-encoded). The browser never
// holds it (its cookie is the session id), so only this hop carries it: through the real fetch to a real listener.
describe("a token of post-quantum size", () => {
  it("reaches the API whole through the real fetch", async () => {
    const { createServer } = await import("node:http");
    const b64 = (bytes: number) => "A".repeat(Math.ceil(bytes / 3) * 4);
    const token = `${b64(120)}.${b64(1500)}.${b64(3309)}`;
    expect(token.length).toBeGreaterThan(6000);
    let got: string | undefined;
    const server = createServer((req, res) => {
      got = req.headers.authorization;
      res.writeHead(200, { "content-type": "application/json" });
      res.end("{}");
    });
    await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
    try {
      const port = (server.address() as { port: number }).port;
      const handler = createProxyHandler({
        apiUrl: `http://127.0.0.1:${port}`,
        getAuth: () =>
          ({
            config: { publicUrl: PUBLIC },
            store: { get: (id: string | undefined) => (id ? { id } : null) },
            accessToken: async () => token,
          }) as unknown as Auth,
        cookieName: (base) => base,
        sessionCookie: "epr_session",
        sameOrigin: () => true,
        forwardedProto: () => null,
        insecureCookie: true,
        fetchFn: fetch,
      });
      const res = await handler({
        params: { path: "api/patients" },
        url: new URL(`${PUBLIC}/api/proxy/api/patients`),
        request: new Request(`${PUBLIC}/api/proxy/api/patients`),
        cookies: { get: () => "sid", delete: () => undefined },
      } as unknown as Parameters<typeof handler>[0]);
      expect(res.status).toBe(200);
      expect(got).toBe(`Bearer ${token}`);
    } finally {
      await new Promise((ok) => server.close(ok));
    }
  });
});

describe("proxy handler", () => {
  it("forwards the token, a known purpose and the API version header", async () => {
    const t = setup({});
    const res = await t.call("api/patients", {
      headers: {
        "x-purpose-of-use": "treatment",
        "accepts-version": "2026-10-23",
      },
    });
    expect(res.status).toBe(200);
    expect(t.seen[0].target).toBe("http://api.test/api/patients");
    expect(t.seen[0].headers).toMatchObject({
      authorization: "Bearer tok",
      "x-purpose-of-use": "treatment",
      "accepts-version": "2026-10-23",
    });
  });

  it("forwards a well-formed Idempotency-Key and drops a malformed one", async () => {
    const t = setup({});
    await t.call("api/patients", {
      method: "POST",
      headers: { "idempotency-key": "abc-123", origin: PUBLIC },
    });
    await t.call("api/patients", {
      method: "POST",
      headers: { "idempotency-key": "a b", origin: PUBLIC },
    });
    expect(t.seen[0].headers["idempotency-key"]).toBe("abc-123");
    expect(t.seen[1].headers["idempotency-key"]).toBeUndefined();
  });

  it("drops a malformed version header and an unknown purpose", async () => {
    const t = setup({});
    await t.call("api/patients", {
      headers: { "x-purpose-of-use": "snooping", "accepts-version": "a b" },
    });
    expect(t.seen[0].headers["accepts-version"]).toBeUndefined();
    expect(t.seen[0].headers["x-purpose-of-use"]).toBeUndefined();
  });

  it("answers 502 JSON when the API is unreachable", async () => {
    const t = setup({
      fetchFn: (async () => {
        throw new TypeError("fetch failed");
      }) as unknown as typeof fetch,
    });
    const res = await t.call("api/patients");
    expect(res.status).toBe(502);
    expect(res.headers.get("content-type")).toContain("application/json");
    expect(await res.json()).toEqual({ error: "the service is unreachable" });
  });

  it("answers 504 JSON when the API is too slow, using a real abort signal", async () => {
    const t = setup({
      timeoutMs: 20,
      fetchFn: ((_: string, init: RequestInit) =>
        new Promise((_resolve, reject) => {
          init.signal!.addEventListener("abort", () =>
            reject(init.signal!.reason),
          );
        })) as unknown as typeof fetch,
    });
    const res = await t.call("api/patients");
    expect(res.status).toBe(504);
    expect(await res.json()).toEqual({ error: "the service timed out" });
  });

  it("answers 503 and keeps the cookie when the sign-in provider is unavailable", async () => {
    const t = setup({
      token: async () => {
        throw new AuthUnavailableError("down");
      },
    });
    const res = await t.call("api/patients");
    expect(res.status).toBe(503);
    expect(res.headers.get("retry-after")).toBe("5");
    expect(t.deleted).toEqual([]);
    expect(t.seen).toEqual([]);
  });

  it("passes a request limit's 429 and its Retry-After through to the page", async () => {
    const t = setup({
      fetchFn: (async () =>
        new Response('{"status":429,"detail":"too many requests"}', {
          status: 429,
          headers: {
            "content-type": "application/problem+json",
            "retry-after": "17",
          },
        })) as unknown as typeof fetch,
    });
    const res = await t.call("api/patients");
    expect(res.status).toBe(429);
    expect(res.headers.get("retry-after")).toBe("17");
    expect(res.headers.get("content-type")).toBe("application/problem+json");
  });

  it("answers 401 and clears the cookie when there is no valid session", async () => {
    const t = setup({ token: async () => null });
    const res = await t.call("api/patients");
    expect(res.status).toBe(401);
    expect(t.deleted).toEqual(["epr_session"]);
  });

  it("refuses a cross-site write, and a path outside /api", async () => {
    const t = setup({});
    await expect(
      t.call("api/patients", {
        method: "POST",
        body: "{}",
        headers: { origin: "http://evil.test" },
      }),
    ).rejects.toMatchObject({ status: 403 });
    await expect(t.call("fhir/R4/Patient")).rejects.toMatchObject({
      status: 404,
    });
  });

  it("forwards without a token when sign-in is off", async () => {
    const t = setup({ loginOff: true });
    const res = await t.call("api/patients");
    expect(res.status).toBe(200);
    expect(t.seen[0].headers.authorization).toBeUndefined();
  });

  it("answers 503 without deleting the cookie when the session store throws", async () => {
    const t = setup({
      storeGet: () => {
        throw new Error("redis down");
      },
    });
    const res = await t.call("api/patients");
    expect(res.status).toBe(503);
    expect(res.headers.get("retry-after")).toBe("5");
    expect(t.deleted).toEqual([]);
  });

  it("rethrows unexpected non-AuthUnavailableError failures from accessToken", async () => {
    const t = setup({
      token: async () => {
        throw new TypeError("unexpected bug");
      },
    });
    await expect(t.call("api/patients")).rejects.toThrow("unexpected bug");
  });

  it("answers 401 when the session cookie is absent, and defaults missing upstream content-type", async () => {
    const t = setup({
      fetchFn: (async () =>
        new Response(null, { status: 204 })) as unknown as typeof fetch,
    });
    const noCookie = await t.call("api/patients", {}, "");
    expect(noCookie.status).toBe(401);
    expect(t.deleted).toEqual(["epr_session"]);

    const ok = await t.call("api/patients");
    expect(ok.status).toBe(204);
    expect(ok.headers.get("content-type")).toBe("application/json");
  });

  it("uses global fetch by default and returns 404 when params.path is undefined", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockResolvedValueOnce(
      new Response('{"ok":true}', {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );
    try {
      const handler = createProxyHandler({
        apiUrl: "http://api.test",
        getAuth: () => null,
        cookieName: (base) => base,
        sessionCookie: "epr_session",
        sameOrigin: () => true,
        forwardedProto: () => null,
      });
      await expect(
        handler({
          params: {},
          url: new URL(`${PUBLIC}/api/proxy/`),
          request: new Request(`${PUBLIC}/api/proxy/`),
          cookies: { get: () => undefined, delete: () => {} },
          getClientAddress: () => "127.0.0.1",
        } as unknown as Parameters<typeof handler>[0]),
      ).rejects.toMatchObject({ status: 404 });

      const res = await handler({
        params: { path: "api/patients" },
        url: new URL(`${PUBLIC}/api/proxy/api/patients`),
        request: new Request(`${PUBLIC}/api/proxy/api/patients`),
        cookies: { get: () => undefined, delete: () => {} },
        getClientAddress: () => "127.0.0.1",
      } as unknown as Parameters<typeof handler>[0]);
      expect(res.status).toBe(200);
      expect(fetchSpy).toHaveBeenCalledTimes(1);
    } finally {
      fetchSpy.mockRestore();
    }
  });
});

describe("the browser's address (OS-2, H-049)", () => {
  it("is sent as the one X-Forwarded-For entry, and the browser's own header is not passed on", async () => {
    const t = setup({ address: () => "203.0.113.9" });
    await t.call("api/patients", {
      headers: { "x-forwarded-for": "10.0.0.1, 192.0.2.1" },
    });
    expect(t.seen[0].headers["x-forwarded-for"]).toBe("203.0.113.9");
  });

  it("is sent with login off too, and for IPv6", async () => {
    const t = setup({ loginOff: true, address: () => "2001:db8::7" });
    await t.call("api/patients", {}, undefined);
    expect(t.seen[0].headers["x-forwarded-for"]).toBe("2001:db8::7");
  });

  it("is not sent when SvelteKit cannot give one, and nothing the browser sent stands in", async () => {
    const t = setup({
      address: () => {
        throw new Error("no address");
      },
    });
    await t.call("api/patients", {
      headers: { "x-forwarded-for": "10.0.0.1" },
    });
    expect(t.seen[0].headers).not.toHaveProperty("x-forwarded-for");
  });

  it("passes only an IPv4 or IPv6 address", () => {
    expect(clientAddress(() => "198.51.100.4")).toBe("198.51.100.4");
    expect(clientAddress(() => " ::ffff:127.0.0.1 ")).toBe("::ffff:127.0.0.1");
    expect(clientAddress(() => "fe80::1%eth0")).toBe("fe80::1");
    for (const bad of [
      "",
      "unknown",
      "1.2.3.4, 5.6.7.8",
      "1.2.3.4\r\nx-evil: 1",
      "localhost",
    ]) {
      expect(
        clientAddress(() => bad),
        bad,
      ).toBeNull();
    }
  });
});

describe("what a browser may keep (AD-47)", () => {
  it("is nothing, whatever the API said or did not say", async () => {
    for (const said of [undefined, "no-store", "public, max-age=600"]) {
      const t = setup({
        fetchFn: (async () =>
          new Response("{}", {
            status: 200,
            headers: said ? { "cache-control": said } : {},
          })) as unknown as typeof fetch,
      });
      const res = await t.call("api/patients");
      expect(res.headers.get("cache-control")).toBe("private, no-store");
    }
  });
});

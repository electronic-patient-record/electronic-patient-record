// @vitest-environment node
// "Stay signed in" (CQ-8, AD-20): the page ends only on a 401, so the answer must not be one unless the session is over.
import { describe, expect, it, vi } from "vitest";

vi.mock("#lib/auth-instance.js", () => ({
  getAuth: () => ({ config: { publicUrl: "https://epr.example" } }),
  sameOrigin: (r: Request, o: string) => r.headers.get("origin") === o,
}));
import { POST } from "../../src/routes/auth/keepalive/+server";

const ask = async (locals: object, origin = "https://epr.example") =>
  POST({
    request: new Request("https://epr.example/auth/keepalive", {
      method: "POST",
      headers: { origin },
    }),
    locals,
  } as unknown as Parameters<typeof POST>[0]);

describe("keepalive", () => {
  it("is 204 with a session and 401 when it is over", async () => {
    expect((await ask({ user: { subject: "s", name: null } })).status).toBe(
      204,
    );
    expect((await ask({ user: null })).status).toBe(401);
  });

  it("is 503, to try again, when the session store did not answer", async () => {
    const res = await ask({ user: null, sessionsUnavailable: true });
    expect(res.status).toBe(503);
    expect(res.headers.get("retry-after")).toBe("5");
  });

  it("refuses another site", async () => {
    await expect(ask({ user: null }, "https://evil")).rejects.toMatchObject({
      status: 403,
    });
  });
});

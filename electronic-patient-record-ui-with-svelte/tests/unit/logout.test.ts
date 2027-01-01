// @vitest-environment node
// Sign-out (AD-47): the session ends, and the browser is told to drop what it kept.
import { describe, expect, it, vi } from "vitest";

const signOut = vi.hoisted(() => vi.fn(async () => {}));
vi.mock("#lib/auth-instance.js", () => ({
  getAuth: () => ({ config: { publicUrl: "https://epr.example" }, signOut }),
  sameOrigin: (r: Request, o: string) => r.headers.get("origin") === o,
  cookieName: (base: string) => base,
  localeFrom: () => "en-001",
  SESSION_COOKIE: "epr_session",
}));
import { POST } from "../../src/routes/auth/logout/+server";

const ask = async (origin = "https://epr.example") => {
  const deleted: string[] = [];
  const res = await POST({
    url: new URL("https://epr.example/auth/logout"),
    request: new Request("https://epr.example/auth/logout", {
      method: "POST",
      headers: { origin },
    }),
    cookies: {
      get: () => "sid",
      delete: (name: string) => deleted.push(name),
    },
  } as unknown as Parameters<typeof POST>[0]);
  return { res, deleted };
};

describe("sign-out", () => {
  it("ends the session, drops the cookie and clears the browser's cache", async () => {
    const { res, deleted } = await ask();
    expect(res.status).toBe(303);
    expect(res.headers.get("location")).toBe("/en-001");
    expect(res.headers.get("clear-site-data")).toBe('"cache"');
    expect(signOut).toHaveBeenCalledWith("sid");
    expect(deleted).toEqual(["epr_session"]);
  });

  it("refuses another site", async () => {
    await expect(ask("https://evil")).rejects.toMatchObject({ status: 403 });
  });
});

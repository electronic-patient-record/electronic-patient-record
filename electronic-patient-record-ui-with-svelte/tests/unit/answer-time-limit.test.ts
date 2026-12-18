// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  ANSWER_WITHIN_MS,
  call,
  fetchBlob,
  FILE_WITHIN_MS,
  sendBytes,
} from "../../src/lib/api";
import { UPSTREAM_TIMEOUT_MS } from "../../src/lib/proxy-handler";

/** A connection lost without a word: nothing arrives until the request is given up. */
const lost = (_: unknown, init?: RequestInit) =>
  new Promise<Response>((_resolve, reject) => {
    init?.signal?.addEventListener("abort", () => reject(init.signal?.reason));
  });
/** The headers arrive and the body never ends. */
const cutShort = (_: unknown, init?: RequestInit) =>
  Promise.resolve(
    new Response(
      new ReadableStream({
        start(body) {
          body.enqueue(new TextEncoder().encode('{"entries":['));
          init?.signal?.addEventListener("abort", () =>
            body.error(init.signal?.reason),
          );
        },
      }),
    ),
  );

/** Whether `request` has ended just before, and just after, `ms`. */
async function endsAt<T>(request: Promise<T>, ms: number) {
  let answer: T | undefined;
  void request.then((r) => (answer = r));
  await vi.advanceTimersByTimeAsync(ms - 1);
  expect(answer).toBeUndefined();
  await vi.advanceTimersByTimeAsync(2);
  return answer;
}

describe("a request that is never answered (CQ-77)", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("is given up, as when no answer came, after the proxy would have answered", async () => {
    vi.stubGlobal("fetch", lost);
    expect(ANSWER_WITHIN_MS).toBeGreaterThan(UPSTREAM_TIMEOUT_MS);
    for (const method of ["GET", "POST"] as const)
      expect(await endsAt(call(method, "/api/x"), ANSWER_WITHIN_MS)).toEqual({
        status: 0,
        body: null,
      });
  });

  it("is given up when the answer stops half way, and is not an empty list", async () => {
    vi.stubGlobal("fetch", cutShort);
    const shape = (v: unknown): v is object => v !== null;
    const read = call("GET", "/api/x", undefined, undefined, { shape });
    expect((await endsAt(read, ANSWER_WITHIN_MS))?.status).toBe(0);
  });

  it("gives a file longer, both ways", async () => {
    vi.stubGlobal("fetch", lost);
    for (const file of [
      () => fetchBlob("/api/x"),
      () => sendBytes("PUT", "/api/x", new Blob(["x"])),
    ])
      expect((await endsAt(file(), FILE_WITHIN_MS))?.status).toBe(0);
  });
});

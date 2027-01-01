// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  idleWarning,
  lastActivityAt,
  noteActivity,
  noteSignOut,
  shareActivity,
  WARN_SECONDS,
  type ActivityChannel,
} from "../../src/lib/idle";

describe("idleWarning (CQ-8)", () => {
  const idle = 900;
  it("says nothing while there is time left", () => {
    expect(idleWarning(0, 0, idle)).toBeNull();
    expect(idleWarning((idle - WARN_SECONDS - 1) * 1000, 0, idle)).toBeNull();
  });
  it("warns in the last minutes with the whole minutes left, never fewer than one", () => {
    expect(idleWarning((idle - WARN_SECONDS) * 1000, 0, idle)).toBe(2);
    expect(idleWarning((idle - 61) * 1000, 0, idle)).toBe(2);
    expect(idleWarning((idle - 30) * 1000, 0, idle)).toBe(1);
  });
  it("says 0 once the time is up, and nothing when sign-in is off", () => {
    expect(idleWarning((idle + 5) * 1000, 0, idle)).toBe(0);
    expect(idleWarning(10_000_000, 0, null)).toBeNull();
  });
});

describe("activity in the other tabs of one session (RV-2)", () => {
  function channel() {
    const posted: unknown[] = [];
    let closed = false;
    const it: ActivityChannel = {
      postMessage: (at) => posted.push(at),
      onmessage: null,
      close: () => (closed = true),
    };
    const hear = (data: unknown) => it.onmessage?.({ data } as MessageEvent);
    return { it, posted, hear, closed: () => closed };
  }
  it("is heard, told, and stops when the page goes", () => {
    noteActivity(1000);
    const c = channel();
    const stop = shareActivity(c.it, () => false);
    // Loading the page counts.
    expect(c.posted).toEqual([1000]);
    noteActivity(2000);
    expect(c.posted).toEqual([1000, 2000]);
    c.hear(5000);
    expect(lastActivityAt()).toBe(5000);
    // What was heard is not told again, or two tabs would never stop.
    expect(c.posted).toHaveLength(2);
    stop();
    expect(c.closed()).toBe(true);
    noteActivity(6000);
    expect(c.posted).toHaveLength(2);
  });
  it("never makes this tab's clock older, or later than now, or something else", () => {
    noteActivity(9000);
    const c = channel();
    const stop = shareActivity(c.it, () => false);
    for (const data of [8000, Date.now() + 60_000, Number.NaN, "9500", null])
      c.hear(data);
    expect(lastActivityAt()).toBe(9000);
    stop();
  });
  it("does not open a page that has closed", () => {
    noteActivity(1000);
    const c = channel();
    const stop = shareActivity(c.it, () => true);
    c.hear(5000);
    expect(lastActivityAt()).toBe(1000);
    stop();
  });
});

describe("signing out in one tab (AD-47)", () => {
  it("is told to the others, which act on it even when their page has closed", () => {
    const posted: unknown[] = [];
    const channel: ActivityChannel = {
      postMessage: (m) => posted.push(m),
      onmessage: null,
      close: () => {},
    };
    let out = 0;
    const stop = shareActivity(
      channel,
      () => true,
      () => (out += 1),
    );
    noteSignOut();
    expect(posted.at(-1)).toBe("signed-out");
    expect(out).toBe(0);
    channel.onmessage?.({ data: "signed-out" } as MessageEvent);
    expect(out).toBe(1);
    stop();
  });
});

// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { firstSentence, TEXT } from "#lib/i18n.js";
import ReferralsPage from "../../src/routes/referrals/+page.svelte";
import { repliesHandled } from "./late.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/referrals"),
  },
}));

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

describe("/referrals worklist page (PC-2, PC-3, RS-3, CQ-6, H-044)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("shows forbidden on 403 and empty state when worklist is empty", async () => {
    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    const first = render(ReferralsPage);
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();
    first.unmount();

    fetchMock.mockImplementation(async (input) => {
      if (String(input).includes("/referrals/worklist")) {
        return json(200, { items: [], limit: 50, more: false });
      }
      return json(200, { count: 0 });
    });
    render(ReferralsPage);
    expect(await screen.findByText(TEXT.wlNone)).toBeTruthy();
  });

  it("renders untimed warning, cut-list note, drill mark, reply vs open-suspicion items, and acknowledges with 409 reload", async () => {
    let acks = 0;
    fetchMock.mockImplementation(async (input, init) => {
      const url = String(input);
      if (init?.method === "POST" && url.includes("/acknowledge")) {
        acks++;
        if (acks === 1) return json(409, { error: "conflict" });
        return json(200, { acknowledged: true });
      }
      if (url.includes("/referrals/worklist")) {
        return json(200, {
          items: [
            {
              referral_id: "r-1",
              patient_id: "p-1",
              version: 2,
              state: "declined",
              why: "reply",
              recorded_at: "2026-10-20T09:00:00Z",
              drill: true,
            },
            {
              referral_id: "r-2",
              patient_id: "p-2",
              version: 1,
              state: "completed",
              why: "open-suspicion",
              recorded_at: "2026-10-19T09:00:00Z",
              waiting_since: "2026-10-18T09:00:00Z",
            },
          ],
          limit: 50,
          more: true,
          untimed: { no_response: ["routine"], no_outcome: [] },
          site_time_zone: "UTC",
        });
      }
      return json(200, { count: 2 });
    });

    render(ReferralsPage);

    expect(
      await screen.findByText(TEXT.wlCount.replace("{n}", "2")),
    ).toBeTruthy();
    expect(screen.getByText(TEXT.wlMore.replace("{n}", "50"))).toBeTruthy();
    expect(screen.getByText(firstSentence(TEXT.bannerDrill))).toBeTruthy();
    expect(
      screen.getByText(
        TEXT.wlUntimed.replace("{list}", TEXT.referralPriorities.routine),
      ),
    ).toBeTruthy();
    // Only the reply item gets an Acknowledge button, never open-suspicion (RS-3).
    const ackButtons = screen.getAllByRole("button", {
      name: TEXT.wlAcknowledge,
    });
    expect(ackButtons).toHaveLength(1);

    await fireEvent.click(ackButtons[0]!);
    expect(await screen.findByText(TEXT.wlChanged)).toBeTruthy();

    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.wlAcknowledge })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.wlAcknowledge }),
    );
    expect(await screen.findByText(TEXT.wlSeen)).toBeTruthy();
  });

  it("drops late acknowledge replies after unmount without issuing extra loads (CQ-6)", async () => {
    const ackDeferred = deferred<Response>();
    let worklistGets = 0;
    fetchMock.mockImplementation(async (input, init) => {
      const url = String(input);
      if (init?.method === "POST") return ackDeferred.promise;
      if (url.includes("/referrals/worklist")) {
        worklistGets++;
        return json(200, {
          items: [
            {
              referral_id: "r-1",
              patient_id: "p-1",
              version: 1,
              state: "declined",
              why: "reply",
              recorded_at: "2026-10-20T09:00:00Z",
            },
          ],
          limit: 50,
          more: false,
        });
      }
      return json(200, { count: 1 });
    });

    const { unmount } = render(ReferralsPage);
    const btn = await screen.findByRole("button", {
      name: TEXT.wlAcknowledge,
    });
    await fireEvent.click(btn);
    const beforeUnmount = worklistGets;
    unmount();

    ackDeferred.resolve(json(200, { acknowledged: true }));
    await repliesHandled();
    expect(worklistGets).toBe(beforeUnmount);
  });
});

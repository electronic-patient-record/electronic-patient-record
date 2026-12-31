// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import { firstSentence, TEXT } from "#lib/i18n.js";
import WatchListPage from "../../src/routes/watch-list/+page.svelte";
import { repliesHandled } from "./late.js";
import { ListRead } from "#lib/list-read.svelte.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/watch-list"),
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

describe("/watch-list page (WL-6, CQ-6, H-055)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("shows forbidden on 403 and error on 500 (never empty)", async () => {
    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    const first = render(WatchListPage);
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();
    expect(screen.queryByText(TEXT.myWatchNone)).toBeNull();
    first.unmount();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    render(WatchListPage);
    expect(await screen.findByText(TEXT.error)).toBeTruthy();
    expect(screen.queryByText(TEXT.myWatchNone)).toBeNull();
  });

  it("renders lapsed entries, active entries, drill marks, and cut-list notices", async () => {
    fetchMock.mockResolvedValueOnce(
      json(200, {
        items: [
          {
            id: "wl-1",
            version: 1,
            patient_id: "p-1",
            since: "2026-10-20T09:00:00Z",
            until: "2026-12-01",
            drill: true,
          },
        ],
        limit: 200,
        more: true,
        lapsed: [
          {
            id: "wl-2",
            version: 1,
            patient_id: "p-2",
            since: "2026-09-01T09:00:00Z",
            until: "2026-10-01",
          },
        ],
        lapsed_more: true,
      }),
    );

    render(WatchListPage);

    expect(
      await screen.findByRole("heading", { name: TEXT.myWatchLapsedTitle }),
    ).toBeTruthy();
    expect(
      screen.getByText(TEXT.myWatchCount.replace("{n}", "1")),
    ).toBeTruthy();
    expect(
      screen.getAllByText(TEXT.myWatchMore.replace("{n}", "200")),
    ).toHaveLength(2);
    expect(screen.getByText(firstSentence(TEXT.bannerDrill))).toBeTruthy();
    expect(
      screen.getByRole("link", { name: TEXT.myWatchLapsedOpen }),
    ).toBeTruthy();
    expect(screen.getByRole("link", { name: TEXT.myWatchOpen })).toBeTruthy();
  });

  it("renders empty state and drops late replies after unmount (CQ-6)", async () => {
    fetchMock.mockResolvedValueOnce(
      json(200, {
        items: [],
        limit: 200,
        more: false,
        lapsed: [],
        lapsed_more: false,
      }),
    );
    const first = render(WatchListPage);
    expect(await screen.findByText(TEXT.myWatchNone)).toBeTruthy();
    first.unmount();

    const pending = deferred<Response>();
    fetchMock.mockReturnValueOnce(pending.promise);
    const keeps = vi.spyOn(ListRead.prototype, "keeps");
    const second = render(WatchListPage);
    second.unmount();

    pending.resolve(
      json(200, {
        items: [],
        limit: 200,
        more: false,
        lapsed: [],
        lapsed_more: false,
      }),
    );
    await repliesHandled();
    // Not the words: a page that has gone can show none. The first thing it does with a reply it takes is this.
    expect(keeps).not.toHaveBeenCalled();
    keeps.mockRestore();
  });
});

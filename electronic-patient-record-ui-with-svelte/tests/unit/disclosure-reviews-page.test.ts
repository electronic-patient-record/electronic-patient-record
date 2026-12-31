// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import { firstSentence, TEXT } from "#lib/i18n.js";
import DisclosureReviewsPage from "../../src/routes/disclosure-reviews/+page.svelte";
import { repliesHandled } from "./late.js";
import { ListRead } from "#lib/list-read.svelte.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/disclosure-reviews"),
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

describe("/disclosure-reviews page (OM-4, CQ-6, H-090)", () => {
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
    const first = render(DisclosureReviewsPage);
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();
    expect(screen.queryByText(TEXT.dvNone)).toBeNull();
    first.unmount();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    render(DisclosureReviewsPage);
    expect(await screen.findByText(TEXT.error)).toBeTruthy();
    expect(screen.queryByText(TEXT.dvNone)).toBeNull();
  });

  it("renders due disclosures, drill mark, cut-list notice, and empty state", async () => {
    fetchMock.mockResolvedValueOnce(
      json(200, {
        items: [
          {
            disclosure_id: "dc-1",
            patient_id: "p-1",
            version: 1,
            review_on: "2026-10-01",
            told: "not-yet",
            drill: true,
          },
        ],
        limit: 50,
        more: true,
      }),
    );

    const first = render(DisclosureReviewsPage);
    expect(
      await screen.findByText(TEXT.dvCount.replace("{n}", "1")),
    ).toBeTruthy();
    expect(screen.getByText(TEXT.dvMore.replace("{n}", "50"))).toBeTruthy();
    expect(screen.getByText(firstSentence(TEXT.bannerDrill))).toBeTruthy();
    expect(screen.getByRole("link", { name: TEXT.orOpen })).toBeTruthy();
    first.unmount();

    fetchMock.mockResolvedValueOnce(
      json(200, { items: [], limit: 50, more: false }),
    );
    render(DisclosureReviewsPage);
    expect(await screen.findByText(TEXT.dvNone)).toBeTruthy();
  });

  it("drops late load replies after unmount (CQ-6)", async () => {
    const pending = deferred<Response>();
    fetchMock.mockReturnValueOnce(pending.promise);

    const keeps = vi.spyOn(ListRead.prototype, "keeps");
    const { unmount } = render(DisclosureReviewsPage);
    unmount();

    pending.resolve(json(200, { items: [], limit: 50, more: false }));
    await repliesHandled();
    // Not the words: a page that has gone can show none. The first thing it does with a reply it takes is this.
    expect(keeps).not.toHaveBeenCalled();
    keeps.mockRestore();
  });
});

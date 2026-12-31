// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import { firstSentence, TEXT } from "#lib/i18n.js";
import DeathReportsPage from "../../src/routes/death-reports/+page.svelte";
import { repliesHandled } from "./late.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/death-reports"),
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

describe("/death-reports page (BV-9, CQ-6, H-046)", () => {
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
    const first = render(DeathReportsPage);
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();
    expect(screen.queryByText(TEXT.drNone)).toBeNull();
    first.unmount();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    render(DeathReportsPage);
    expect(await screen.findByText(TEXT.error)).toBeTruthy();
    expect(screen.queryByText(TEXT.drNone)).toBeNull();
  });

  it("renders waiting reports, drill mark, cut-list notice, and empty state", async () => {
    fetchMock.mockResolvedValue(
      json(200, {
        items: [
          {
            assertion_id: "d-1",
            patient_id: "p-1",
            version: 1,
            reported_at: "2026-10-20T09:00:00Z",
            drill: true,
          },
        ],
        limit: 50,
        more: true,
        site_time_zone: "UTC",
      }),
    );

    const first = render(DeathReportsPage);
    expect(
      await screen.findByText(TEXT.drCount.replace("{n}", "1")),
    ).toBeTruthy();
    expect(screen.getByText(TEXT.drMore.replace("{n}", "50"))).toBeTruthy();
    expect(screen.getByText(firstSentence(TEXT.bannerDrill))).toBeTruthy();
    expect(screen.getByRole("link", { name: TEXT.drOpen })).toBeTruthy();
    first.unmount();

    fetchMock.mockResolvedValue(
      json(200, { items: [], limit: 50, more: false, site_time_zone: "UTC" }),
    );
    render(DeathReportsPage);
    expect(await screen.findByText(TEXT.drNone)).toBeTruthy();
  });

  it("drops late load replies after unmount without triggering count refresh (CQ-6)", async () => {
    const pending = deferred<Response>();
    fetchMock.mockReturnValueOnce(pending.promise);

    const { unmount } = render(DeathReportsPage);
    unmount();

    pending.resolve(
      json(200, { items: [], limit: 50, more: false, site_time_zone: "UTC" }),
    );
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(screen.queryByText(TEXT.drNone)).toBeNull();
  });
});

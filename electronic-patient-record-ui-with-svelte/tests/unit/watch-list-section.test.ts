// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import WatchListSection from "#lib/WatchListSection.svelte";
import { repliesHandled } from "./late.js";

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

function watchEntry(
  overrides: Partial<{
    id: string;
    version: number;
    state: "active" | "lapsed" | "ended";
    until: string | null;
    end_reason: string | null;
    written_unseen: boolean;
  }> = {},
) {
  return {
    id: overrides.id ?? "wl-1",
    patient_id: "p-1",
    version: overrides.version ?? 1,
    owner: "dr-patel",
    state: overrides.state ?? "active",
    since: "2026-10-20T09:00:00Z",
    recorded_at: "2026-10-20T09:00:00Z",
    until: overrides.until === undefined ? "2026-11-20" : overrides.until,
    reason: "Waiting for biopsy result",
    end_reason: overrides.end_reason ?? null,
    written_unseen: overrides.written_unseen ?? false,
  };
}

describe("WatchListSection (WL-6, CQ-6, AD-24, H-055)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("renders loading, 403, 500, and 403 may_write unseen states distinctly", async () => {
    const pending = deferred<Response>();
    fetchMock.mockReturnValueOnce(pending.promise);
    const { rerender } = render(WatchListSection, { patientId: "p-1" });
    expect(screen.getByText(TEXT.loading)).toBeTruthy();

    pending.resolve(json(403, { error: "forbidden" }));
    expect(await screen.findByText(TEXT.watchNotShown)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2" });
    expect(await screen.findByText(TEXT.watchCouldNot)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(403, { error: "refusal", may_write: true }),
    );
    await rerender({ patientId: "p-3" });
    expect(await screen.findByText(TEXT.writeUnseen)).toBeTruthy();
    expect(screen.getByRole("button", { name: TEXT.watchAdd })).toBeTruthy();
  });

  it("validates and adds a watch entry, handles 409 already-on-list, and ends with 404/409/200", async () => {
    fetchMock
      .mockResolvedValueOnce(json(200, { entries: [] }))
      .mockResolvedValueOnce(json(409, { error: "already_active" }))
      .mockResolvedValueOnce(json(201, { id: "wl-1", version: 1 }))
      .mockResolvedValueOnce(
        json(200, {
          entries: [
            watchEntry({ id: "wl-1", version: 1, written_unseen: true }),
            watchEntry({
              id: "wl-2",
              version: 2,
              state: "ended",
              end_reason: "Result reviewed",
            }),
          ],
        }),
      )
      .mockResolvedValueOnce(json(404, { error: "not_owner" }))
      .mockResolvedValueOnce(json(409, { error: "conflict" }))
      .mockResolvedValueOnce(
        json(200, { entries: [watchEntry({ id: "wl-1", version: 2 })] }),
      )
      .mockResolvedValueOnce(json(200, { id: "wl-1", version: 3 }))
      .mockResolvedValueOnce(
        json(200, {
          entries: [
            watchEntry({
              id: "wl-1",
              version: 3,
              state: "ended",
              end_reason: "Reviewed",
            }),
          ],
        }),
      );

    render(WatchListSection, { patientId: "p-1", entryZone: "UTC" });
    expect(await screen.findByText(TEXT.watchNone)).toBeTruthy();

    // Blank reason is blocked.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchAdd }));
    expect(await screen.findByText(TEXT.watchNeedReason)).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.watchAddReason), {
      target: { value: "Check potassium" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchAdd }));
    expect(await screen.findByText(TEXT.watchAlready)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchAdd }));
    expect(await screen.findByText(TEXT.watchAdded)).toBeTruthy();
    expect(await screen.findByText(TEXT.writtenUnseen)).toBeTruthy();
    expect(screen.getByText(/Result reviewed/)).toBeTruthy();

    // Open end form -> empty reason blocked -> 404 not owner -> 409 closes form -> re-open v2 -> 200.
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.watchEnd })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchEnd }));
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.watchEndSend }),
    );
    expect(await screen.findByText(TEXT.watchNeedReason)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(TEXT.watchEndLabel), {
      target: { value: "Reviewed" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.watchEndSend }),
    );
    expect(await screen.findByText(TEXT.watchNotOwner)).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.watchEndSend }),
    );
    expect(await screen.findByText(TEXT.referralChanged)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.watchEndLabel)).toBeNull();

    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.watchEnd })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchEnd }));
    await fireEvent.input(screen.getByLabelText(TEXT.watchEndLabel), {
      target: { value: "Reviewed" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.watchEndSend }),
    );
    expect(await screen.findByText(TEXT.watchEnded)).toBeTruthy();
  });

  it("resets drafts on patient switch and drops late write replies after unmount (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { entries: [] }))
      .mockReturnValueOnce(postDeferred.promise)
      .mockResolvedValueOnce(json(200, { entries: [] }));

    const { rerender, unmount } = render(WatchListSection, {
      patientId: "p-1",
    });
    await screen.findByText(TEXT.watchNone);

    await fireEvent.input(screen.getByLabelText(TEXT.watchAddReason), {
      target: { value: "Pending MRI" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.watchAdd }));
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    await rerender({ patientId: "p-2" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(
      ((await screen.findByLabelText(TEXT.watchAddReason)) as HTMLInputElement)
        .value,
    ).toBe("");

    postDeferred.resolve(json(201, { id: "wl-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(screen.queryByText(TEXT.watchAdded)).toBeNull();
    unmount();
  });
});

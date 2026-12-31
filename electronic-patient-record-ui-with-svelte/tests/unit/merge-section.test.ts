// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import MergeSection from "#lib/MergeSection.svelte";
import { repliesHandled } from "./late.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/p-1"),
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

describe("MergeSection (ID-5, RF-5, CQ-38, CQ-6, H-020)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("requires a reason, handles 404/422 refusals, reviewed merge with conflict reasons, and unmerge with unseen refusals", async () => {
    const onchange = vi.fn();
    fetchMock
      .mockResolvedValueOnce(json(404, { error: "not_found" }))
      .mockResolvedValueOnce(
        json(422, {
          error: "refusals",
          refusal: "refusals_not_seen",
          refusals_unseen: ["ref-a"],
        }),
      )
      .mockResolvedValueOnce(
        json(200, {
          match_decision: "review",
          conflict_codes: [{ code: "field_unavailable", field: "birth_date" }],
        }),
      )
      .mockResolvedValueOnce(
        json(422, {
          error: "refusals",
          refusal: "refusals_not_seen",
          refusals_unseen: ["ref-b"],
        }),
      )
      .mockResolvedValueOnce(json(200, { undone: true }));

    render(MergeSection, {
      patientId: "p-1",
      replaces: ["p-old"],
      merges: [{ source: "p-old", target: "p-1" }],
      onchange,
    });

    // Empty reason blocks merge.
    await fireEvent.input(screen.getByLabelText(TEXT.mergeSource), {
      target: { value: "p-2" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeDo }));
    expect((await screen.findByRole("status")).textContent).toBe(TEXT.mergeWhy);
    expect(fetchMock).not.toHaveBeenCalled();

    // 404 not found.
    await fireEvent.input(screen.getByLabelText(TEXT.mergeWhy), {
      target: { value: "Confirmed same patient" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeDo }));
    expect(await screen.findByText(TEXT.notFound)).toBeTruthy();

    // 422 refusals_not_seen opens confirmation checkbox; ticking and confirming sends refusals_seen and shows reviewed reasons.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeDo }));
    expect(
      await screen.findByText(TEXT.mergeRefusals.replace("{n}", "1")),
    ).toBeTruthy();
    await fireEvent.click(screen.getByLabelText(TEXT.mergeRefusalsLooked));
    const mergeButtons = screen.getAllByRole("button", { name: TEXT.mergeDo });
    await fireEvent.click(mergeButtons[1]!);

    expect(await screen.findByText(new RegExp(TEXT.mergeDone))).toBeTruthy();
    expect(onchange).toHaveBeenCalledTimes(1);
    const confirmBody = JSON.parse(String(fetchMock.mock.calls[2]?.[1]?.body));
    expect(confirmBody.refusals_seen).toEqual(["ref-a"]);

    // Unmerge with unseen refusals -> confirm -> succeeds.
    await fireEvent.input(screen.getByLabelText(TEXT.mergeWhy), {
      target: { value: "Merged in error" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeUndo }));
    expect(
      await screen.findByText(TEXT.unmergeRefusals.replace("{n}", "1")),
    ).toBeTruthy();
    await fireEvent.click(screen.getByLabelText(TEXT.mergeRefusalsLooked));
    const undoButtons = screen.getAllByRole("button", { name: TEXT.mergeUndo });
    await fireEvent.click(undoButtons[1]!);
    expect(await screen.findByText(TEXT.mergeUndone)).toBeTruthy();
    expect(onchange).toHaveBeenCalledTimes(2);
  });

  it("does not say a merge was done when the 200 cannot be read (RV-72)", async () => {
    const onchange = vi.fn();
    fetchMock.mockResolvedValue(new Response("<html>", { status: 200 }));
    render(MergeSection, {
      patientId: "p-1",
      replaces: [],
      merges: [],
      onchange,
    });
    await fireEvent.input(screen.getByLabelText(TEXT.mergeSource), {
      target: { value: "p-2" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.mergeWhy), {
      target: { value: "Same person" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeDo }));
    expect(await screen.findByText(TEXT.saveUnknown)).toBeTruthy();
    expect(screen.queryByText(TEXT.mergeDone)).toBeNull();
    expect(
      (screen.getByLabelText(TEXT.mergeSource) as HTMLInputElement).value,
    ).toBe("p-2");
    expect(onchange).not.toHaveBeenCalled();
  });

  it("clears pending unmerge confirmation when link disappears, resets on patient switch, and drops late replies (CQ-6)", async () => {
    const onchange = vi.fn();
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(
        json(422, {
          error: "refusals",
          refusal: "refusals_not_seen",
          refusals_unseen: ["ref-1"],
        }),
      )
      .mockReturnValueOnce(postDeferred.promise);

    const { rerender, unmount } = render(MergeSection, {
      patientId: "p-1",
      replaces: ["p-old"],
      merges: [{ source: "p-old", target: "p-1" }],
      onchange,
    });

    await fireEvent.input(screen.getByLabelText(TEXT.mergeWhy), {
      target: { value: "Undo test" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeUndo }));
    expect(
      await screen.findByText(TEXT.unmergeRefusals.replace("{n}", "1")),
    ).toBeTruthy();

    // Link disappears on refresh -> pending unmerge confirmation clears.
    await rerender({
      patientId: "p-1",
      replaces: [],
      merges: [],
      onchange,
    });
    expect(screen.queryByLabelText(TEXT.mergeRefusalsLooked)).toBeNull();

    // In-flight merge dropped when switching patient.
    await fireEvent.input(screen.getByLabelText(TEXT.mergeSource), {
      target: { value: "p-other" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.mergeDo }));
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    await rerender({
      patientId: "p-2",
      replaces: [],
      merges: [],
      onchange,
    });
    expect(
      (screen.getByLabelText(TEXT.mergeSource) as HTMLInputElement).value,
    ).toBe("");

    postDeferred.resolve(json(200, { merged: true }));
    await repliesHandled();
    expect(onchange).not.toHaveBeenCalled();
    unmount();
  });
});

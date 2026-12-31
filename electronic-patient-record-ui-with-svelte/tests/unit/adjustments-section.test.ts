// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import AdjustmentsSection from "#lib/AdjustmentsSection.svelte";
import type { AdjustmentLoad, StoredAdjustment } from "#lib/adjustments.js";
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

function storedAdjustment(
  overrides: Partial<{
    id: string;
    version: number;
    status: "active" | "ended";
    written_unseen: boolean;
  }> = {},
): StoredAdjustment {
  return {
    id: overrides.id ?? "adj-1",
    patient_id: "p-1",
    version: overrides.version ?? 1,
    author: "clinician",
    recorded_at: "2026-10-21T09:00:00Z",
    category: "interpreting",
    display: "BSL interpreter",
    overdue: false,
    ...(overrides.written_unseen ? { written_unseen: true } : {}),
    adjustment: {
      code: "interpreter-bsl",
      note: "Prefers female interpreter",
      review_by: "2027-01-01",
      status: overrides.status ?? "active",
      reason: "Patient requested at booking",
    },
  } as StoredAdjustment;
}

describe("AdjustmentsSection (PA-6, CQ-6, AD-24, H-048)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("renders loading, 403, 500, empty, unseen, and readOnly states cleanly", async () => {
    const onchange = vi.fn();
    const { rerender } = render(AdjustmentsSection, {
      patientId: "p-1",
      load: null,
      onchange,
    });
    expect(screen.getByText(TEXT.loading)).toBeTruthy();

    await rerender({
      patientId: "p-1",
      load: { status: 403, adjustments: [] },
      onchange,
    });
    expect(screen.getByText(TEXT.bannerNeedsNotShown)).toBeTruthy();

    await rerender({
      patientId: "p-1",
      load: { status: 500, adjustments: [] },
      onchange,
    });
    expect(screen.getByText(TEXT.bannerNeedsFailed)).toBeTruthy();

    await rerender({
      patientId: "p-1",
      load: { status: 403, may_write: true, adjustments: [] },
      onchange,
    });
    expect(screen.getByText(TEXT.writeUnseen)).toBeTruthy();
    expect(
      screen.getByRole("button", { name: TEXT.adjustmentAdd }),
    ).toBeTruthy();

    await rerender({
      patientId: "p-1",
      load: { status: 200, adjustments: [storedAdjustment()] },
      onchange,
      readOnly: true,
      own: true,
    });
    expect(screen.getByText(TEXT.adjustmentHelpOwn)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: TEXT.adjustmentAdd }),
    ).toBeNull();
    expect(
      screen.queryByRole("button", { name: TEXT.adjustmentReview }),
    ).toBeNull();
  });

  it("validates and records a new adjustment, and reviews or ends a standing adjustment", async () => {
    const onchange = vi.fn();
    fetchMock
      .mockResolvedValueOnce(json(201, { id: "adj-2", version: 1 }))
      .mockResolvedValueOnce(json(200, { id: "adj-1", version: 2 }))
      .mockResolvedValueOnce(json(409, { error: "conflict" }));

    const load: AdjustmentLoad = {
      status: 200,
      adjustments: [
        storedAdjustment({ id: "adj-1", version: 1, written_unseen: true }),
        storedAdjustment({ id: "adj-old", version: 2, status: "ended" }),
      ],
    };

    render(AdjustmentsSection, {
      patientId: "p-1",
      load,
      onchange,
      entryZone: "UTC",
    });

    expect(screen.getByText(TEXT.writtenUnseen)).toBeTruthy();
    expect(
      screen.getByText(TEXT.adjustmentEndedTitle.replace("{n}", "1")),
    ).toBeTruthy();

    // Record a new adjustment.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentAdd }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentSave }),
    );
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).not.toHaveBeenCalled();

    await fireEvent.change(screen.getByLabelText(TEXT.adjustmentNeed), {
      target: { value: "quiet-space" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.adjustmentReason), {
      target: { value: "Sensory overload in main waiting room" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentSave }),
    );
    expect(await screen.findByText(TEXT.adjustmentSaved)).toBeTruthy();
    expect(onchange).toHaveBeenCalledTimes(1);

    // Review standing adjustment.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentReview }),
    );
    await fireEvent.input(screen.getByLabelText(TEXT.adjustmentReason), {
      target: { value: "Confirmed still needed" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentConfirmReview }),
    );
    expect(await screen.findByText(TEXT.adjustmentSaved)).toBeTruthy();
    expect(onchange).toHaveBeenCalledTimes(2);

    // End standing adjustment -> 409 conflict closes form and calls onchange.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentEnd }),
    );
    await fireEvent.input(screen.getByLabelText(TEXT.adjustmentReason), {
      target: { value: "No longer needed" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentConfirmEnd }),
    );
    expect(await screen.findByText(TEXT.adjustmentConflict)).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: TEXT.adjustmentConfirmEnd }),
    ).toBeNull();
    expect(onchange).toHaveBeenCalledTimes(3);
  });

  it("says nothing about somebody else when the list only could not be read, or the patient changes (RV-62)", async () => {
    const load = (status: number, version: number) => ({
      status,
      adjustments:
        status === 200
          ? [storedAdjustment({ id: "adj-1", version })]
          : ([] as StoredAdjustment[]),
    });
    const onchange = vi.fn();
    const { rerender } = render(AdjustmentsSection, {
      patientId: "p-1",
      load: load(200, 1),
      onchange,
    });
    const open = () =>
      fireEvent.click(
        screen.getByRole("button", { name: TEXT.adjustmentReview }),
      );
    await open();
    await rerender({ patientId: "p-1", load: load(500, 1), onchange });
    expect(screen.queryByText(TEXT.rfChanged)).toBeNull();
    await rerender({ patientId: "p-1", load: load(200, 1), onchange });
    await open();
    await rerender({ patientId: "p-2", load: load(200, 2), onchange });
    expect(
      screen.queryByRole("button", { name: TEXT.adjustmentConfirmReview }),
    ).toBeNull();
    expect(screen.queryByText(TEXT.rfChanged)).toBeNull();
  });

  it("closes version-bound change form when version bumps and drops late writes after patient switch (CQ-6, AD-24)", async () => {
    const onchange = vi.fn();
    const putDeferred = deferred<Response>();
    fetchMock.mockReturnValueOnce(putDeferred.promise);

    const { rerender, unmount } = render(AdjustmentsSection, {
      patientId: "p-1",
      load: {
        status: 200,
        adjustments: [storedAdjustment({ id: "adj-1", version: 1 })],
      },
      onchange,
    });

    // Open review on v1, then refresh bumps to v2 -> form closes automatically.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentReview }),
    );
    expect(
      screen.getByRole("button", { name: TEXT.adjustmentConfirmReview }),
    ).toBeTruthy();
    await rerender({
      patientId: "p-1",
      load: {
        status: 200,
        adjustments: [storedAdjustment({ id: "adj-1", version: 2 })],
      },
      onchange,
    });
    expect(
      screen.queryByRole("button", { name: TEXT.adjustmentConfirmReview }),
    ).toBeNull();
    // RV-62: and the page says why, since what was typed has gone with it.
    expect(screen.getByText(TEXT.rfChanged)).toBeTruthy();

    // Start a write on p-1, switch to p-2 before reply -> late reply must not call onchange.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentEnd }),
    );
    await fireEvent.input(screen.getByLabelText(TEXT.adjustmentReason), {
      target: { value: "Ended" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.adjustmentConfirmEnd }),
    );
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));

    await rerender({
      patientId: "p-2",
      load: { status: 200, adjustments: [] },
      onchange,
    });
    putDeferred.resolve(json(200, { id: "adj-1", version: 3 }));
    await repliesHandled();
    expect(onchange).not.toHaveBeenCalled();
    unmount();
  });
});

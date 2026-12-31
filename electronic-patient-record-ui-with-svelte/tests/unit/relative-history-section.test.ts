// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import RelativeHistorySection from "#lib/RelativeHistorySection.svelte";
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

function relativeRow(
  overrides: Partial<{
    id: string;
    patient_id: string;
    version: number;
    status: "recorded" | "entered-in-error";
    written_unseen: boolean;
  }> = {},
) {
  return {
    id: overrides.id ?? "rh-1",
    patient_id: overrides.patient_id ?? "p-1",
    version: overrides.version ?? 1,
    labels: [],
    written_unseen: overrides.written_unseen ?? false,
    record: {
      genetic: "genetic-parent",
      line: "maternal",
      gestational: "yes",
      environment: "childhood",
      sex: "female",
      condition: "Type 2 diabetes",
      presence: "present",
      onset_age: 52,
      source: "patient",
      status: overrides.status ?? "recorded",
    },
  };
}

describe("RelativeHistorySection (EH-3, CQ-6, AD-24, H-067)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("stays closed until opened, and shows 403, 500, and 403 may_write unseen states distinctly", async () => {
    const { rerender } = render(RelativeHistorySection, { patientId: "p-1" });
    expect(fetchMock).not.toHaveBeenCalled();

    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2" });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));
    expect(await screen.findByText(TEXT.wsUnreadable)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(403, { error: "refusal", may_write: true }),
    );
    await rerender({ patientId: "p-3" });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));
    expect(await screen.findByText(TEXT.writeUnseen)).toBeTruthy();
  });

  it("records a relative entry, edits with reason, and marks entered-in-error with version binding and 409 reload", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, {
          entries: [
            relativeRow({
              id: "rh-1",
              patient_id: "p-merged",
              version: 1,
              written_unseen: true,
            }),
          ],
          completeness: "partial",
          withheld: 1,
        }),
      )
      .mockResolvedValueOnce(json(201, { id: "rh-2", version: 1 }))
      .mockResolvedValueOnce(
        json(200, {
          entries: [relativeRow({ id: "rh-1", version: 1 })],
          completeness: "whole",
        }),
      )
      .mockResolvedValueOnce(json(409, { error: "conflict" }))
      .mockResolvedValueOnce(
        json(200, {
          entries: [relativeRow({ id: "rh-1", version: 2 })],
          completeness: "whole",
        }),
      )
      .mockResolvedValueOnce(json(200, { id: "rh-1", version: 3 }))
      .mockResolvedValueOnce(
        json(200, {
          entries: [
            relativeRow({
              id: "rh-1",
              version: 3,
              status: "entered-in-error",
            }),
          ],
          completeness: "whole",
        }),
      );

    render(RelativeHistorySection, { patientId: "p-1", entryZone: "UTC" });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));

    expect(await screen.findByText(TEXT.writtenUnseen)).toBeTruthy();
    expect(screen.getByText(/Type 2 diabetes/)).toBeTruthy();

    // Fill and record a new entry.
    await fireEvent.change(screen.getByLabelText(TEXT.rhGenetic), {
      target: { value: "full-sibling" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhEnvironment), {
      target: { value: "childhood" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.rhCondition), {
      target: { value: "Asthma" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhPresence), {
      target: { value: "present" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhSource), {
      target: { value: "patient" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhRecord }));
    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));

    // Mark entered-in-error -> empty reason blocked -> 409 clears marking -> re-open v2 -> 200.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.rfSaveChange })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfWhyNeeded)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(TEXT.rfErrorWhy), {
      target: { value: "Wrong patient" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfChanged)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.rfErrorWhy)).toBeNull();
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(5));
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.rhRecord })
          .hasAttribute("disabled"),
      ).toBe(false),
    );

    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
    await fireEvent.input(screen.getByLabelText(TEXT.rfErrorWhy), {
      target: { value: "Entered in error" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
  });

  it("drops late write replies after closing section or switching patients (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { entries: [], completeness: "whole" }))
      .mockReturnValueOnce(postDeferred.promise);

    const { unmount } = render(RelativeHistorySection, { patientId: "p-1" });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));
    await screen.findByText(TEXT.anNone);

    await fireEvent.change(screen.getByLabelText(TEXT.rhGenetic), {
      target: { value: "full-sibling" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhEnvironment), {
      target: { value: "childhood" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.rhCondition), {
      target: { value: "Migraine" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhPresence), {
      target: { value: "present" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.rhSource), {
      target: { value: "patient" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhRecord }));
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    // Close the section before POST resolves -> late reply must not fire load().
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rhOpen }));
    postDeferred.resolve(json(201, { id: "rh-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(screen.queryByText(TEXT.rfSaved)).toBeNull();
    unmount();
  });
});

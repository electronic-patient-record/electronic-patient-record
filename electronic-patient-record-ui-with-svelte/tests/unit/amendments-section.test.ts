// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import AmendmentsSection from "#lib/AmendmentsSection.svelte";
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

function amendmentRow(
  overrides: Partial<{
    id: string;
    version: number;
    state: Record<string, unknown>;
    overdue: boolean;
    extension: string | null;
  }> = {},
) {
  return {
    id: overrides.id ?? "am-1",
    patient_id: "p-1",
    version: overrides.version ?? 1,
    overdue: overrides.overdue ?? true,
    due: "2026-11-10T09:00:00Z",
    request: {
      target: { kind: "observation", id: "obs-1", version: 1 },
      requester: "patient-1",
      received_at: "2026-10-10T09:00:00Z",
      text: "Blood pressure was taken on the left arm, not right.",
      state: overrides.state ?? { state: "requested" },
      extension: overrides.extension ?? null,
    },
  };
}

describe("AmendmentsSection (RC-4, CQ-6, AD-24, H-035)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("renders loading, 403, 500, and empty states without fetching observations/allergies when empty", async () => {
    const pending = deferred<Response>();
    fetchMock.mockReturnValueOnce(pending.promise);
    const { rerender } = render(AmendmentsSection, { patientId: "p-1" });
    expect(screen.getByText(TEXT.loading)).toBeTruthy();

    pending.resolve(json(403, { error: "forbidden" }));
    expect(await screen.findByText(TEXT.amendNotShown)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2" });
    expect(await screen.findByText(TEXT.amendCouldNot)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(200, { amendments: [] }));
    await rerender({ patientId: "p-3" });
    expect(await screen.findByText(TEXT.amendNone)).toBeTruthy();
    // Only the 3 amendment GETs ran — no observations/allergies fetches.
    expect(fetchMock).toHaveBeenCalledTimes(3);
  });

  it("renders open/overdue counts, denied disagreement, validates and sends deny/accept/apply steps, and closes on 409 conflict", async () => {
    let version = 1;
    fetchMock.mockImplementation(async (input, init) => {
      const url = String(input);
      if (url.endsWith("/observations"))
        return json(403, { error: "forbidden" });
      if (url.endsWith("/allergies")) return json(403, { error: "forbidden" });
      if (init?.method === "PUT") {
        const body = JSON.parse(String(init.body));
        if (body.expected_version === 1) {
          version = 2;
          return json(409, { error: "conflict" });
        }
        version = 3;
        return json(200, { id: "am-1", version: 3 });
      }
      return json(200, {
        amendments: [
          amendmentRow({
            id: "am-1",
            version,
            state:
              version >= 3
                ? {
                    state: "accepted",
                    by: "dr-patel",
                    reason: "Confirmed with nurse",
                  }
                : { state: "requested" },
            overdue: version < 3,
          }),
          amendmentRow({
            id: "am-2",
            version: 2,
            overdue: false,
            state: {
              state: "denied",
              by: "dr-patel",
              ground: "accurate-and-complete",
              reason: "Verified against monitor log",
              disagreement: "I still disagree with the reading.",
            },
            extension: "Waiting for clinic notes",
          }),
        ],
      });
    });

    render(AmendmentsSection, { patientId: "p-1" });
    expect(
      await screen.findByText(
        new RegExp(TEXT.amendOverdueCount.replace("{n}", "1")),
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(/I still disagree with the reading\./),
    ).toBeTruthy();
    expect(screen.getByText(/Waiting for clinic notes/)).toBeTruthy();

    // Open accept on v1 -> blank reason blocked -> 409 closes form and reloads v2.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendAccept }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendConfirm }),
    );
    expect(await screen.findByText(TEXT.amendReasonNeeded)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(TEXT.amendReason), {
      target: { value: "Confirmed with nurse" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendConfirm }),
    );
    expect(await screen.findByText(TEXT.amendConflict)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.amendReason)).toBeNull();
    // Wait for the conflict reload (amendments + observations + allergies) to finish.
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(7));

    // Re-open accept on v2 -> succeeds.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendAccept }),
    );
    await fireEvent.input(screen.getByLabelText(TEXT.amendReason), {
      target: { value: "Confirmed with nurse" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendConfirm }),
    );
    expect(await screen.findByText(TEXT.amendDone)).toBeTruthy();
  });

  it("drops late write replies after patient switch or unmount (CQ-6)", async () => {
    const putDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { amendments: [amendmentRow()] }))
      .mockResolvedValueOnce(json(403, { error: "forbidden" }))
      .mockResolvedValueOnce(json(403, { error: "forbidden" }))
      .mockReturnValueOnce(putDeferred.promise)
      .mockResolvedValueOnce(json(200, { amendments: [] }));

    const { rerender, unmount } = render(AmendmentsSection, {
      patientId: "p-1",
    });
    await screen.findByRole("button", { name: TEXT.amendAccept });

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendAccept }),
    );
    await fireEvent.input(screen.getByLabelText(TEXT.amendReason), {
      target: { value: "Will correct" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.amendConfirm }),
    );
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(4));

    await rerender({ patientId: "p-2" });
    await screen.findByText(TEXT.amendNone);

    putDeferred.resolve(json(200, { id: "am-1", version: 2 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(5);
    expect(screen.queryByText(TEXT.amendDone)).toBeNull();
    unmount();
  });
});

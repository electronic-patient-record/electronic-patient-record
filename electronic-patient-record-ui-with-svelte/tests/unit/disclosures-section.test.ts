// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import DisclosuresSection from "#lib/DisclosuresSection.svelte";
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

function disclosureRow(
  overrides: Partial<{
    id: string;
    version: number;
    state: "recorded" | "entered-in-error";
    told: "yes" | "no" | "not-yet";
    told_at?: string;
    not_told_because?: string;
    review_on?: string;
    compelled: boolean;
    from_merged_record: boolean;
  }> = {},
) {
  const told = overrides.told ?? "not-yet";
  return {
    id: overrides.id ?? "dc-1",
    version: overrides.version ?? 1,
    state: overrides.state ?? "recorded",
    from_merged_record: overrides.from_merged_record ?? false,
    disclosure: {
      what: "Summary letter",
      to: "Public Health",
      why: "Notifiable disease",
      basis: "law",
      compelled: overrides.compelled ?? true,
      decided_by: "Dr Khan",
      disclosed_at: "2026-10-21T09:00:00Z",
      told,
      ...(told === "yes"
        ? { told_at: overrides.told_at ?? "2026-10-21T10:00:00Z" }
        : {
            not_told_because:
              overrides.not_told_because ?? "Investigation in progress",
            review_on: overrides.review_on ?? "2026-11-01",
          }),
    },
  };
}

describe("DisclosuresSection (OM-4, CQ-6, AD-24, HO-6, H-090)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("hides on 403 and shows dcLoadFailed on 500", async () => {
    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    const { rerender } = render(DisclosuresSection, {
      patientId: "p-1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("heading", { name: TEXT.dcTitle })).toBeNull();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2", siteZone: "UTC", entryZone: "UTC" });
    expect(await screen.findByText(TEXT.dcLoadFailed)).toBeTruthy();
  });

  it("shows treating-team-only refusal while keeping form values, then records a told disclosure and clears", async () => {
    fetchMock
      .mockResolvedValueOnce(json(200, { disclosures: [] }))
      .mockResolvedValueOnce(json(403, { error: "not_treating_team" }))
      .mockResolvedValueOnce(json(201, { id: "dc-2", version: 1 }))
      .mockResolvedValueOnce(
        json(200, {
          disclosures: [disclosureRow({ id: "dc-2", told: "yes" })],
        }),
      );

    render(DisclosuresSection, {
      patientId: "p-1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    expect(await screen.findByText(TEXT.dcNone)).toBeTruthy();

    // Empty submit is blocked.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.dcSave }));
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.dcWhat), {
      target: { value: "Lab report" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcTo), {
      target: { value: "Coroner" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcWhy), {
      target: { value: "Statutory notice" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.dcBasis), {
      target: { value: "law" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.dcCompelled));
    await fireEvent.input(screen.getByLabelText(TEXT.dcDecidedBy), {
      target: { value: "Dr Smith" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.timeNow));
    await fireEvent.change(screen.getByLabelText(TEXT.dcTold), {
      target: { value: "no" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcNotToldBecause), {
      target: { value: "Risk of harm" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcReviewOn), {
      target: { value: "2026-12-01" },
    });

    await fireEvent.click(screen.getByRole("button", { name: TEXT.dcSave }));
    expect(await screen.findByText(TEXT.dcTreatingTeamOnly)).toBeTruthy();
    // Form values stay intact so the user can change told to yes.
    expect((screen.getByLabelText(TEXT.dcWhat) as HTMLInputElement).value).toBe(
      "Lab report",
    );

    await fireEvent.change(screen.getByLabelText(TEXT.dcTold), {
      target: { value: "yes" },
    });
    const nowBoxes = screen.getAllByLabelText(TEXT.timeNow);
    await fireEvent.click(nowBoxes[1]!);
    await fireEvent.click(screen.getByRole("button", { name: TEXT.dcSave }));

    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    await vi.waitFor(() =>
      expect(
        (screen.getByLabelText(TEXT.dcWhat) as HTMLInputElement).value,
      ).toBe(""),
    );
    expect(await screen.findByText("Public Health")).toBeTruthy();
  });

  it("handles told-later and entered-in-error steps with version binding and 409 conflict reload", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, {
          disclosures: [
            disclosureRow({ id: "dc-1", version: 1, told: "not-yet" }),
          ],
        }),
      )
      .mockResolvedValueOnce(json(200, { id: "dc-1", version: 2 }))
      .mockResolvedValueOnce(
        json(200, {
          disclosures: [disclosureRow({ id: "dc-1", version: 2, told: "yes" })],
        }),
      )
      .mockResolvedValueOnce(json(409, { error: "conflict" }))
      .mockResolvedValueOnce(
        json(200, {
          disclosures: [
            disclosureRow({
              id: "dc-1",
              version: 3,
              told: "yes",
              state: "entered-in-error",
            }),
          ],
        }),
      );

    render(DisclosuresSection, {
      patientId: "p-1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    await screen.findByText("Public Health");

    await fireEvent.click(screen.getByRole("button", { name: TEXT.dcTell }));
    // Submit without time -> validation alert.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    const nowBoxes = screen.getAllByLabelText(TEXT.timeNow);
    await fireEvent.click(nowBoxes[0]!);
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    const toldCall = fetchMock.mock.calls[1];
    expect(toldCall?.[0]).toBe(
      "/api/proxy/api/patients/p-1/disclosures/dc-1/told",
    );
    expect(JSON.parse(String(toldCall?.[1]?.body)).expected_version).toBe(1);

    // Wait for reload to finish before clicking Entered in error on v2.
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.dcSave })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfWhyNeeded)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(TEXT.rfErrorWhy), {
      target: { value: "Wrong record" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfChanged)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.rfErrorWhy)).toBeNull();
  });

  it("resets drafts on patient switch and drops late write replies after unmount (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { disclosures: [] }))
      .mockReturnValueOnce(postDeferred.promise)
      .mockResolvedValueOnce(json(200, { disclosures: [] }));

    const { rerender, unmount } = render(DisclosuresSection, {
      patientId: "p-1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    await screen.findByText(TEXT.dcNone);

    await fireEvent.input(screen.getByLabelText(TEXT.dcWhat), {
      target: { value: "Discharge note" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcTo), {
      target: { value: "Social care" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcWhy), {
      target: { value: "Care coordination" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.dcBasis), {
      target: { value: "consent" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.dcDecidedBy), {
      target: { value: "Dr B" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.timeNow));
    await fireEvent.change(screen.getByLabelText(TEXT.dcTold), {
      target: { value: "yes" },
    });
    const nowBoxes = screen.getAllByLabelText(TEXT.timeNow);
    await fireEvent.click(nowBoxes[1]!);
    await fireEvent.click(screen.getByRole("button", { name: TEXT.dcSave }));
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    await rerender({ patientId: "p-2", siteZone: "UTC", entryZone: "UTC" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(
      ((await screen.findByLabelText(TEXT.dcWhat)) as HTMLInputElement).value,
    ).toBe("");

    postDeferred.resolve(json(201, { id: "dc-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(screen.queryByText(TEXT.rfSaved)).toBeNull();

    unmount();
  });
});

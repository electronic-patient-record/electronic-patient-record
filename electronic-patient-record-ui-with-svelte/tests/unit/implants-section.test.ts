// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import ImplantsSection from "#lib/ImplantsSection.svelte";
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

function implantRow(
  overrides: Partial<{
    id: string;
    version: number;
    state: "stands" | "entered-in-error";
    mri: "safe" | "conditional" | "unsafe" | "not-known";
    removed_on: string | null;
    from_merged_record: boolean;
    written_unseen: boolean;
  }> = {},
) {
  return {
    id: overrides.id ?? "im-1",
    patient_id: "p-1",
    version: overrides.version ?? 1,
    author: "clinician",
    state: overrides.state ?? "stands",
    from_merged_record: overrides.from_merged_record ?? false,
    written_unseen: overrides.written_unseen ?? false,
    implant: {
      device: "Dual-chamber pacemaker",
      udi: "(01)00844588012345",
      site: "Left chest",
      implanted_on: "2024-06-15",
      mri: overrides.mri ?? "unsafe",
      removed_on: overrides.removed_on ?? null,
      source: "Cardiology implant card",
    },
  };
}

function implantList(
  implants: ReturnType<typeof implantRow>[],
  unsafeIds: string[] = [],
  notKnownIds: string[] = [],
) {
  return {
    implants,
    summary: {
      state: implants.length > 0 ? "recorded" : "none-recorded",
      in_place: implants
        .filter((i) => i.state !== "entered-in-error" && !i.implant.removed_on)
        .map((i) => i.id),
      mri_unsafe_in_place: unsafeIds,
      mri_not_known_in_place: notKnownIds,
    },
  };
}

describe("ImplantsSection (OM-8, CQ-6, AD-24, H-092)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("hides on 403 without may_write, shows load error on 500, and shows WriteUnseen form on 403 may_write", async () => {
    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    const { rerender } = render(ImplantsSection, { patientId: "p-1" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    expect(
      screen.queryByRole("heading", { name: TEXT.summaryImplants }),
    ).toBeNull();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2" });
    expect(await screen.findByText(TEXT.implantsLoadFailed)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(403, { error: "refusal", may_write: true }),
    );
    await rerender({ patientId: "p-3" });
    expect(await screen.findByText(TEXT.writeUnseen)).toBeTruthy();
    expect(screen.getByRole("button", { name: TEXT.implantSave })).toBeTruthy();
  });

  it("shows MRI check warning, validates required fields (including conditional & unknown day), and records an implant with Idempotency-Key", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(
          200,
          implantList(
            [
              implantRow({
                id: "im-1",
                mri: "unsafe",
                from_merged_record: true,
                written_unseen: true,
              }),
              implantRow({
                id: "im-2",
                mri: "safe",
                removed_on: "2025-01-10",
                state: "entered-in-error",
              }),
            ],
            ["im-1"],
          ),
        ),
      )
      .mockResolvedValueOnce(json(201, { id: "im-3", version: 1 }))
      .mockResolvedValueOnce(json(200, implantList([])));

    render(ImplantsSection, { patientId: "p-1" });

    expect(await screen.findByText(TEXT.implantsMriCheck)).toBeTruthy();
    expect(screen.getByText(TEXT.writtenUnseen)).toBeTruthy();

    // Empty submit is blocked.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.implantSave }),
    );
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.implantDevice), {
      target: { value: "Cochlear implant" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantUdi), {
      target: { value: "UDI-99" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantSite), {
      target: { value: "Right ear" },
    });
    // Untick day known -> requires notKnownBecause.
    await fireEvent.click(screen.getByLabelText(TEXT.implantDayKnown));
    await fireEvent.input(screen.getByLabelText(TEXT.implantOnNotKnown), {
      target: { value: "Done abroad in childhood" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.implantMriLabel), {
      target: { value: "conditional" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantConditions), {
      target: { value: "1.5T only, head coil" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantSource), {
      target: { value: "ENT clinic letter" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.implantSave }),
    );

    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    const post = fetchMock.mock.calls[1];
    expect(post?.[0]).toBe("/api/proxy/api/patients/p-1/implants");
    expect(new Headers(post?.[1]?.headers).get("Idempotency-Key")).toBeTruthy();
    expect(JSON.parse(String(post?.[1]?.body)).implant).toEqual({
      device: "Cochlear implant",
      udi: "UDI-99",
      site: "Right ear",
      implanted_on_not_known_because: "Done abroad in childhood",
      mri: "conditional",
      mri_conditions: "1.5T only, head coil",
      source: "ENT clinic letter",
    });
    expect(await screen.findByText(TEXT.implantsNoneRecorded)).toBeTruthy();
  });

  it("handles removal and entered-in-error with version binding and 409 conflict reload", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, implantList([implantRow({ id: "im-1", version: 1 })])),
      )
      .mockResolvedValueOnce(json(200, { id: "im-1", version: 2 }))
      .mockResolvedValueOnce(
        json(
          200,
          implantList([
            implantRow({ id: "im-1", version: 2, removed_on: "2026-09-01" }),
          ]),
        ),
      )
      .mockResolvedValueOnce(json(409, { error: "conflict" }))
      .mockResolvedValueOnce(
        json(
          200,
          implantList([
            implantRow({
              id: "im-1",
              version: 3,
              removed_on: "2026-09-01",
              state: "entered-in-error",
            }),
          ]),
        ),
      );

    render(ImplantsSection, { patientId: "p-1" });
    await screen.findByRole("button", { name: TEXT.implantRemove });

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.implantRemove }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.implantRemovedOn), {
      target: { value: "2026-09-01" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.implantSave })
          .hasAttribute("disabled"),
      ).toBe(false),
    );

    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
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
  });

  it("resets drafts on patient switch and drops late write replies after unmount (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, implantList([])))
      .mockReturnValueOnce(postDeferred.promise)
      .mockResolvedValueOnce(json(200, implantList([])));

    const { rerender, unmount } = render(ImplantsSection, { patientId: "p-1" });
    await screen.findByText(TEXT.implantsNoneRecorded);

    await fireEvent.input(screen.getByLabelText(TEXT.implantDevice), {
      target: { value: "Stent" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantSite), {
      target: { value: "LAD" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantOn), {
      target: { value: "2026-01-01" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.implantMriLabel), {
      target: { value: "safe" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.implantSource), {
      target: { value: "Cath lab" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.implantSave }),
    );
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    await rerender({ patientId: "p-2" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(
      ((await screen.findByLabelText(TEXT.implantDevice)) as HTMLInputElement)
        .value,
    ).toBe("");

    postDeferred.resolve(json(201, { id: "im-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(screen.queryByText(TEXT.rfSaved)).toBeNull();
    unmount();
  });
});

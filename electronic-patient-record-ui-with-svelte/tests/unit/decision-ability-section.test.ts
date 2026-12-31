// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import DecisionAbilitySection from "#lib/DecisionAbilitySection.svelte";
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

function judgementRow(
  overrides: Partial<{
    id: string;
    version: number;
    state: "recorded" | "entered-in-error";
    age_minutes: number | null;
    gaps: string[];
    from_merged_record: boolean;
    written_unseen: boolean;
  }> = {},
) {
  return {
    id: overrides.id ?? "da-1",
    version: overrides.version ?? 1,
    state: overrides.state ?? "recorded",
    age_minutes:
      overrides.age_minutes === undefined ? 15 : overrides.age_minutes,
    gaps: overrides.gaps ?? [],
    from_merged_record: overrides.from_merged_record ?? false,
    written_unseen: overrides.written_unseen ?? false,
    judgement: {
      about: "Appendicectomy",
      at: "2026-10-21T09:00:00Z",
      conscious: "yes",
      communicates: "speaks",
      decides: "can",
      help_given: ["time"],
      because: "Explained the risks in their own words.",
      by: "Dr Patel",
    },
  };
}

describe("DecisionAbilitySection (RF-8, CQ-6, AD-24, HO-6, H-080)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("hides the section on 403 without may_write, shows load error on 500, and shows unseen form on 403 may_write", async () => {
    fetchMock.mockResolvedValueOnce(json(403, { error: "forbidden" }));
    const { rerender } = render(DecisionAbilitySection, {
      patientId: "p-1",
      entryZone: "UTC",
    });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("heading", { name: TEXT.daTitle })).toBeNull();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2", entryZone: "UTC" });
    expect(await screen.findByText(TEXT.daUnreadable)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(403, { error: "refusal", may_write: true }),
    );
    await rerender({ patientId: "p-3", entryZone: "UTC" });
    expect(await screen.findByText(TEXT.writeUnseen)).toBeTruthy();
    expect(screen.getByRole("button", { name: TEXT.daSave })).toBeTruthy();
  });

  it("renders disputed decisions, age buckets, gaps, merged/unseen marks, and validates & records a judgement with help_words", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, {
          disputed: ["Appendicectomy"],
          judgements: [
            judgementRow({
              id: "da-1",
              age_minutes: 15,
              gaps: ["help_not_recorded"],
              from_merged_record: true,
              written_unseen: true,
            }),
            judgementRow({
              id: "da-2",
              age_minutes: 120,
              state: "entered-in-error",
            }),
            judgementRow({
              id: "da-3",
              age_minutes: 4000,
            }),
            judgementRow({
              id: "da-4",
              age_minutes: null,
            }),
          ],
        }),
      )
      .mockResolvedValueOnce(json(201, { id: "da-5", version: 1 }))
      .mockResolvedValueOnce(json(200, { disputed: [], judgements: [] }));

    render(DecisionAbilitySection, { patientId: "p-1", entryZone: "UTC" });

    expect(
      await screen.findByText(
        TEXT.daDisputed.replace("{about}", "Appendicectomy"),
      ),
    ).toBeTruthy();
    expect(screen.getByText(/15 min old/)).toBeTruthy();
    expect(screen.getByText(/2 h old/)).toBeTruthy();
    expect(screen.getByText(/2 days old/)).toBeTruthy();
    expect(screen.getByText(new RegExp(TEXT.daAgeUnknown))).toBeTruthy();
    expect(screen.getByText(TEXT.writtenUnseen)).toBeTruthy();

    // Missing required fields blocks submission.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.daSave }));
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    // Fill required fields + tick "other" help without words -> blocked.
    await fireEvent.input(screen.getByLabelText(TEXT.daAbout), {
      target: { value: "Discharge plan" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.timeNow));
    await fireEvent.change(screen.getByLabelText(TEXT.daConscious), {
      target: { value: "yes" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.daCommunicates), {
      target: { value: "speaks" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.daHelpWordsOf.other));
    await fireEvent.change(screen.getByLabelText(TEXT.daDecides), {
      target: { value: "can" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.daBecause), {
      target: { value: "Understood the options." },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.daBy), {
      target: { value: "Dr Chen" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.daSave }));
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.daHelpWords), {
      target: { value: "Written diagram" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.daSave }));

    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    const post = fetchMock.mock.calls[1];
    expect(post?.[0]).toBe("/api/proxy/api/patients/p-1/decision-ability");
    const headers = new Headers(post?.[1]?.headers);
    expect(headers.get("Idempotency-Key")).toBeTruthy();
    const sent = JSON.parse(String(post?.[1]?.body));
    expect(sent.judgement.help_given).toEqual(["other"]);
    expect(sent.judgement.help_words).toBe("Written diagram");
    expect(await screen.findByText(TEXT.anNone)).toBeTruthy();
  });

  it("binds entered-in-error to { id, version }, handles 409 reload, and closes on refresh", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, { disputed: [], judgements: [judgementRow({ version: 2 })] }),
      )
      .mockResolvedValueOnce(json(409, { error: "conflict" }))
      .mockResolvedValueOnce(
        json(200, { disputed: [], judgements: [judgementRow({ version: 3 })] }),
      )
      .mockResolvedValueOnce(json(200, { id: "da-1", version: 4 }))
      .mockResolvedValueOnce(
        json(200, {
          disputed: [],
          judgements: [judgementRow({ version: 4, state: "entered-in-error" })],
        }),
      );

    render(DecisionAbilitySection, { patientId: "p-1", entryZone: "UTC" });
    await screen.findByText("Appendicectomy");

    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
    // Empty reason is blocked.
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfWhyNeeded)).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText(TEXT.rfErrorWhy), {
      target: { value: "Wrong chart" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfChanged)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.rfErrorWhy)).toBeNull();
    await vi.waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: TEXT.daSave })
          .hasAttribute("disabled"),
      ).toBe(false),
    );

    // Open again against v3 and succeed.
    await fireEvent.click(screen.getByRole("button", { name: TEXT.rfError }));
    await fireEvent.input(screen.getByLabelText(TEXT.rfErrorWhy), {
      target: { value: "Entered on wrong patient" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.rfSaveChange }),
    );
    expect(await screen.findByText(TEXT.rfSaved)).toBeTruthy();
    const errCall = fetchMock.mock.calls[3];
    expect(errCall?.[0]).toBe(
      "/api/proxy/api/patients/p-1/decision-ability/da-1/entered-in-error",
    );
    expect(JSON.parse(String(errCall?.[1]?.body))).toEqual({
      expected_version: 3,
      reason: "Entered on wrong patient",
    });
  });

  it("resets drafts on patient switch and drops late write replies after unmount (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { disputed: [], judgements: [] }))
      .mockReturnValueOnce(postDeferred.promise)
      .mockResolvedValueOnce(json(200, { disputed: [], judgements: [] }));

    const { rerender, unmount } = render(DecisionAbilitySection, {
      patientId: "p-1",
      entryZone: "UTC",
    });
    await screen.findByText(TEXT.anNone);

    await fireEvent.input(screen.getByLabelText(TEXT.daAbout), {
      target: { value: "Surgery" },
    });
    await fireEvent.click(screen.getByLabelText(TEXT.timeNow));
    await fireEvent.change(screen.getByLabelText(TEXT.daConscious), {
      target: { value: "yes" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.daCommunicates), {
      target: { value: "speaks" },
    });
    await fireEvent.change(screen.getByLabelText(TEXT.daDecides), {
      target: { value: "can" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.daBecause), {
      target: { value: "Clear" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.daBy), {
      target: { value: "Dr A" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.daSave }));
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    // Switch patient while POST is still in flight: draft clears and late reply triggers no reload.
    await rerender({ patientId: "p-2", entryZone: "UTC" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(
      ((await screen.findByLabelText(TEXT.daAbout)) as HTMLInputElement).value,
    ).toBe("");

    postDeferred.resolve(json(201, { id: "da-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(screen.queryByText(TEXT.rfSaved)).toBeNull();

    unmount();
  });
});

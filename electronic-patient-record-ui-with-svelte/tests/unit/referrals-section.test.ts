// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import ReferralsSection from "#lib/ReferralsSection.svelte";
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

function referralRow(
  overrides: Partial<{
    id: string;
    patient_id: string;
    version: number;
    state: string;
    next: unknown[];
    written_unseen: boolean;
  }> = {},
) {
  return {
    id: overrides.id ?? "ref-1",
    patient_id: overrides.patient_id ?? "p-1",
    version: overrides.version ?? 1,
    author: "clinician",
    recorded_at: "2026-10-20T09:00:00Z",
    state: overrides.state ?? "requested",
    referral: {
      recipient: "Cardiology",
      reason: "Palpitations",
      question: "Exclude AF",
      priority: "urgent",
    },
    next: overrides.next ?? [
      { event: "accept", by: "recipient", needs_note: false },
      { event: "decline", by: "recipient", needs_note: true },
      {
        event: "no-show",
        by: "recipient",
        needs_note: false,
        reasons: [{ code: "did-not-attend", words: "Did not attend" }],
      },
    ],
    written_unseen: overrides.written_unseen ?? false,
  };
}

describe("ReferralsSection (CA-3, CQ-6, AD-24, H-044)", () => {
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
    const { rerender } = render(ReferralsSection, { patientId: "p-1" });
    expect(screen.getByText(TEXT.loading)).toBeTruthy();

    pending.resolve(json(403, { error: "forbidden" }));
    expect(await screen.findByText(TEXT.referralsNotShown)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-2" });
    expect(await screen.findByText(TEXT.referralsCouldNot)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(403, { error: "refusal", may_write: true }),
    );
    await rerender({ patientId: "p-3" });
    expect(await screen.findByText(TEXT.writeUnseen)).toBeTruthy();
    expect(
      screen.getByRole("button", { name: TEXT.referralSend }),
    ).toBeTruthy();
  });

  it("sends a referral with Idempotency-Key and runs direct and note-requiring next steps with 409 reload", async () => {
    fetchMock.mockImplementation(async (input, init) => {
      const url = String(input);
      if (url.includes("/suspicion")) {
        return json(403, { error: "forbidden" });
      }
      if (init?.method === "POST" && url.endsWith("/referrals")) {
        return json(201, { id: "ref-1", version: 1 });
      }
      if (init?.method === "POST" && url.endsWith("/events")) {
        const body = JSON.parse(String(init.body));
        if (body.event === "accept")
          return json(200, { id: "ref-1", version: 2 });
        return json(409, { error: "conflict" });
      }
      // GET referrals: first call empty, later calls return referralRow
      const gets = fetchMock.mock.calls.filter(
        ([u, i]) =>
          (!i?.method || i.method === "GET") &&
          String(u).endsWith("/referrals"),
      );
      if (gets.length === 1) return json(200, { referrals: [] });
      return json(200, {
        referrals: [
          referralRow({
            id: "ref-1",
            patient_id: "p-merged",
            version: gets.length,
            written_unseen: true,
          }),
        ],
      });
    });

    render(ReferralsSection, { patientId: "p-1", entryZone: "UTC" });
    expect(await screen.findByText(TEXT.referralsNone)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText(TEXT.referralRecipient), {
      target: { value: "Cardiology" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.referralReason), {
      target: { value: "Palpitations" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.referralQuestion), {
      target: { value: "Exclude AF" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.referralSend }),
    );

    expect(await screen.findByText(TEXT.referralSent)).toBeTruthy();
    const post = fetchMock.mock.calls.find(
      ([u, i]) => i?.method === "POST" && String(u).endsWith("/referrals"),
    );
    expect(new Headers(post?.[1]?.headers).get("Idempotency-Key")).toBeTruthy();
    expect(await screen.findByText(TEXT.writtenUnseen)).toBeTruthy();

    // Direct step (accept) runs immediately.
    const acceptBtn = screen.getByRole("button", {
      name: new RegExp(TEXT.referralEvents.accept),
    });
    await vi.waitFor(() =>
      expect(acceptBtn.hasAttribute("disabled")).toBe(false),
    );
    await fireEvent.click(acceptBtn);
    expect(await screen.findByText(TEXT.referralStepDone)).toBeTruthy();

    // Step needing note (decline) opens form; 409 closes form and reloads.
    const declineBtn = screen.getByRole("button", {
      name: new RegExp(TEXT.referralEvents.decline),
    });
    await vi.waitFor(() =>
      expect(declineBtn.hasAttribute("disabled")).toBe(false),
    );
    await fireEvent.click(declineBtn);
    await fireEvent.input(screen.getByLabelText(TEXT.referralNote), {
      target: { value: "See neurology instead" },
    });
    const submitDecline = screen.getByRole("button", {
      name: TEXT.referralEvents.decline,
    });
    await fireEvent.click(submitDecline);
    expect(await screen.findByText(TEXT.referralChanged)).toBeTruthy();
    expect(screen.queryByLabelText(TEXT.referralNote)).toBeNull();
  });

  it("resets drafts on patient switch and drops late write replies after unmount (CQ-6)", async () => {
    const postDeferred = deferred<Response>();
    fetchMock
      .mockResolvedValueOnce(json(200, { referrals: [] }))
      .mockReturnValueOnce(postDeferred.promise)
      .mockResolvedValueOnce(json(200, { referrals: [] }));

    const { rerender, unmount } = render(ReferralsSection, {
      patientId: "p-1",
    });
    await screen.findByText(TEXT.referralsNone);

    await fireEvent.input(screen.getByLabelText(TEXT.referralRecipient), {
      target: { value: "ENT" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.referralReason), {
      target: { value: "Vertigo" },
    });
    await fireEvent.input(screen.getByLabelText(TEXT.referralQuestion), {
      target: { value: "Assess" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.referralSend }),
    );
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));

    await rerender({ patientId: "p-2" });
    await vi.waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(
      (
        (await screen.findByLabelText(
          TEXT.referralRecipient,
        )) as HTMLInputElement
      ).value,
    ).toBe("");

    postDeferred.resolve(json(201, { id: "ref-late", version: 1 }));
    await repliesHandled();
    expect(fetchMock).toHaveBeenCalledTimes(3);
    expect(screen.queryByText(TEXT.referralSent)).toBeNull();
    unmount();
  });
});

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AskingNowSection from "../../src/lib/AskingNowSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, RF-10, EC-6, CQ-6, AD-24: asking now / leaving against advice list, pack notices,
// not-known-for-the-rest, confirmed retry, version-bound entered-in-error, and visit isolation.

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

function askedList(version = 1) {
  return {
    left_against_advice: 1,
    pack: {
      id: "gb-ew",
      place: "England and Wales",
      law_as_of: "2026-01-01",
      review: "unreviewed",
    },
    records: [
      {
        id: "an-1",
        version,
        state: "recorded",
        from_merged_record: true,
        written_unseen: true,
        pack_gaps: ["written", "signed"],
        asked: {
          offered: "Overnight observation",
          explained: {
            risks: "yes",
            benefits: "yes",
            alternatives: "not-known",
          },
          refused: "Staying overnight",
          accepted: "Safety netting leaflet",
          told_may_change_mind: "yes",
          in_private: "no",
          with_whom: "nurse",
          leaving_against_advice: true,
          written: "no",
          signed: "no",
          witnessed: "yes",
          at: "2026-12-20T10:00:00Z",
          by: "Dr Patel, registrar",
        },
      },
    ],
  };
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let listResponse: () => Response | Promise<Response>;
let writeResponse: () => Response | Promise<Response>;
let reads: string[];
let writes: { url: string; init: RequestInit }[];

beforeEach(() => {
  reads = [];
  writes = [];
  listResponse = () => json(200, askedList(1));
  writeResponse = () => json(201, {});
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      if ((init.method ?? "GET") !== "GET") {
        writes.push({ url, init });
        return writeResponse();
      }
      reads.push(url);
      return listResponse();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

const settle = () => new Promise((r) => setTimeout(r, 0));

describe("AskingNowSection (QA-15, RF-10, CQ-6, AD-24)", () => {
  it("renders pack notice, pack gaps, 403 hidden, 500 error, and validates/records with confirmed retry", async () => {
    listResponse = () => json(403, {});
    const v1 = render(AskingNowSection, { patientId: "p1" });
    await settle();
    expect(screen.queryByRole("heading", { name: STRINGS.anTitle })).toBeNull();
    v1.unmount();

    listResponse = () => json(500, {});
    const v2 = render(AskingNowSection, { patientId: "p1" });
    await screen.findByText(STRINGS.anUnreadable);
    v2.unmount();

    listResponse = () => json(200, askedList(1));
    render(AskingNowSection, {
      patientId: "p1",
      siteZone: "UTC",
      entryZone: "UTC",
    });
    await screen.findByText(/England and Wales/);
    expect(screen.getByText(/put in writing, signed/)).toBeTruthy();
    expect(screen.getByText(STRINGS.writtenUnseen)).toBeTruthy();

    // Empty submit reports unanswered fields.
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.anSave }));
    await screen.findByText(/Answer, or mark as not known:/);
    expect(writes).toHaveLength(0);

    // Fill offered, by, Now, and use "not known for the rest", then 503 -> 403 already_written.
    await fireEvent.input(screen.getByLabelText(STRINGS.anOffered), {
      target: { value: "CT scan" },
    });
    await fireEvent.click(screen.getByLabelText(STRINGS.timeNow));
    await fireEvent.input(screen.getByLabelText(STRINGS.anBy), {
      target: { value: "Dr Adams" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfNotKnownRest }),
    );

    writeResponse = () => json(503, {});
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.anSave }));
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    writeResponse = () => json(403, { already_written: true });
    await fireEvent.click(screen.getByRole("button", { name: STRINGS.anSave }));
    await screen.findByText(STRINGS.rfSaved);
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(
      (screen.getByLabelText(STRINGS.anOffered) as HTMLInputElement).value,
    ).toBe("");
  });

  it("binds entered-in-error to version, resets drafts on patient switch, and drops late replies after unmount", async () => {
    let ver = 1;
    listResponse = () => json(200, askedList(ver));
    const view = render(AskingNowSection, {
      patientId: "p1",
      refresh: "init",
      entryZone: "UTC",
    });

    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    // Access refresh with version 2 closes the open marking form.
    ver = 2;
    await view.rerender({
      patientId: "p1",
      refresh: "ended",
      entryZone: "UTC",
    });
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: STRINGS.rfSaveChange }),
      ).toBeNull(),
    );

    // Patient switch clears draft.
    await fireEvent.input(await screen.findByLabelText(STRINGS.anOffered), {
      target: { value: "Old patient draft" },
    });
    await view.rerender({
      patientId: "p2",
      refresh: "ended",
      entryZone: "UTC",
    });
    await waitFor(() =>
      expect(
        (screen.getByLabelText(STRINGS.anOffered) as HTMLInputElement).value,
      ).toBe(""),
    );

    // Unmount during entered-in-error POST must not trigger extra GETs.
    await fireEvent.click(
      await screen.findByRole("button", { name: STRINGS.rfError }),
    );
    await fireEvent.input(screen.getByLabelText(STRINGS.rfErrorWhy), {
      target: { value: "Entered on wrong chart" },
    });
    const pending = deferred<Response>();
    writeResponse = () => pending.promise;
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.rfSaveChange }),
    );
    const readsBefore = reads.length;
    view.unmount();
    pending.resolve(json(200, {}));
    await settle();
    expect(reads).toHaveLength(readsBefore);
  });
});

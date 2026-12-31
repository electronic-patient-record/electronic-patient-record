// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import ComparePage from "../../src/routes/patients/compare/+page.svelte";
import { repliesHandled, watched } from "./late.js";
import { comparePatients } from "#lib/patient.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/compare"),
  },
}));

vi.mock("#lib/patient.js", async (original) => {
  const actual = await original<typeof import("#lib/patient.js")>();
  return { ...actual, comparePatients: vi.fn(actual.comparePatients) };
});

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

describe("/patients/compare page (ID-2, CQ-6, H-001)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("handles 401, 403, and 500 with their distinct alert messages", async () => {
    fetchMock
      .mockResolvedValueOnce(json(401, { error: "unauthorized" }))
      .mockResolvedValueOnce(json(403, { error: "forbidden" }))
      .mockResolvedValueOnce(json(500, { error: "boom" }));

    render(ComparePage);

    await fireEvent.click(screen.getByRole("button", { name: TEXT.compare }));
    expect(await screen.findByText(TEXT.signInRequired)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: TEXT.compare }));
    expect(await screen.findByText(TEXT.forbidden)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: TEXT.compare }));
    expect(await screen.findByText(TEXT.compareFailed)).toBeTruthy();
  });

  it("renders decision, score, deterministic reason, conflicts, and per-field similarities (including missing similarity)", async () => {
    fetchMock.mockResolvedValueOnce(
      json(200, {
        decision: "review",
        score: 0.84,
        deterministic: "Shared national number with missing birth date",
        conflicts: ["Birth date missing on one record"],
        conflict_codes: [{ code: "field_unavailable", field: "birth_date" }],
        fields: [
          { field: "family", similarity: 1, weight: 0.4, note: "exact match" },
          {
            field: "birth_date",
            similarity: null,
            weight: 0.3,
            note: "absent",
          },
        ],
      }),
    );

    render(ComparePage);
    const families = screen.getAllByLabelText(TEXT.family);
    const givens = screen.getAllByLabelText(TEXT.given);
    const births = screen.getAllByLabelText(TEXT.birthDate);
    await fireEvent.input(families[0]!, { target: { value: "Smith" } });
    await fireEvent.input(givens[0]!, { target: { value: "Ada" } });
    await fireEvent.input(births[0]!, { target: { value: "1980-05-12" } });
    await fireEvent.input(families[1]!, { target: { value: "Smith" } });

    await fireEvent.click(screen.getByRole("button", { name: TEXT.compare }));

    expect(
      await screen.findByRole("heading", {
        name: `${TEXT.decision}: ${TEXT.decisions.review}`,
      }),
    ).toBeTruthy();
    expect(screen.getByText(`${TEXT.score}: 0.84`)).toBeTruthy();
    expect(
      screen.getByText("Shared national number with missing birth date"),
    ).toBeTruthy();
    expect(screen.getByText("1.00")).toBeTruthy();
    expect(screen.getByText(TEXT.notAvailable)).toBeTruthy();
    expect(screen.getByText(TEXT.conflicts)).toBeTruthy();
  });

  it("drops late comparison replies after unmount", async () => {
    type Compared = Awaited<ReturnType<typeof comparePatients>>;
    const pending = deferred<Compared>();
    vi.mocked(comparePatients).mockReturnValueOnce(pending.promise);

    const { unmount } = render(ComparePage);
    await fireEvent.click(screen.getByRole("button", { name: TEXT.compare }));
    await vi.waitFor(() => expect(comparePatients).toHaveBeenCalled());

    unmount();
    const looked = vi.fn();
    pending.resolve(
      watched({ status: 200, body: null } as unknown as Compared, looked),
    );
    await repliesHandled();
    expect(looked).not.toHaveBeenCalled();
  });
});

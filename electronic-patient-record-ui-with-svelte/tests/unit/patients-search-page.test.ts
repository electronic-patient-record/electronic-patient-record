// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import PatientsPage from "../../src/routes/patients/+page.svelte";
import { repliesHandled, watched } from "./late.js";
import { searchPatients } from "#lib/patient.js";

vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients"),
  },
}));

vi.mock("#lib/patient.js", async (original) => {
  const actual = await original<typeof import("#lib/patient.js")>();
  return { ...actual, searchPatients: vi.fn(actual.searchPatients) };
});

function json(
  status: number,
  body: unknown,
  headers: Record<string, string> = {},
): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...headers },
  });
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function storedPatient(
  id: string,
  family: string,
  given: string,
  opts: { temporary?: boolean; nhs?: string } = {},
) {
  return {
    id,
    version: 1,
    author: "clinician",
    patient: {
      names: [{ family, given: [given], use: "official" }],
      birth_date: "1980-05-12",
      identifiers: opts.nhs
        ? [
            {
              system: "https://fhir.nhs.uk/Id/nhs-number",
              value: opts.nhs,
              verified: true,
            },
          ]
        : [],
      addresses: [],
      telecom: [],
      temporary_identity: opts.temporary ?? false,
    },
  };
}

describe("/patients search page (ID-3, CQ-49, RV-20, H-002)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("refuses empty search without calling the API and shows searchFailed on 500 or 422 problem list", async () => {
    render(PatientsPage);

    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    expect(await screen.findByText(TEXT.searchNothing)).toBeTruthy();
    expect(fetchMock).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText(TEXT.family), {
      target: { value: "Smith" },
    });
    fetchMock.mockResolvedValueOnce(json(500, { error: "down" }));
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    expect(await screen.findByText(TEXT.searchFailed)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(
      json(422, {
        error: "invalid",
        reasons: ["birth_date is not a valid date"],
        error_codes: ["birth_date_invalid"],
      }),
    );
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(TEXT.searchFailed);
  });

  it("never shows noResults on an empty page with a next link (CQ-49), appends and deduplicates moreNow, and keeps results on next-page failure", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(
          200,
          { results: [] },
          { link: '</api/patients?family=Smith&after=1>; rel="next"' },
        ),
      )
      .mockResolvedValueOnce(
        json(
          200,
          {
            results: [
              storedPatient("p-1", "Smith", "Ada", {
                temporary: true,
                nhs: "9434765919",
              }),
            ],
          },
          { link: '</api/patients?family=Smith&after=2>; rel="next"' },
        ),
      )
      .mockResolvedValueOnce(
        json(200, {
          results: [
            storedPatient("p-1", "Smith", "Ada"),
            storedPatient("p-2", "Smith", "Ben"),
          ],
        }),
      );

    render(PatientsPage);
    await fireEvent.input(screen.getByLabelText(TEXT.family), {
      target: { value: "Smith" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));

    expect(await screen.findByText(TEXT.resultsCapped)).toBeTruthy();
    expect(screen.queryByText(TEXT.noResults)).toBeNull();

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.searchMore }),
    );
    expect(
      await screen.findByRole("link", { name: /Smith, Ada/ }),
    ).toBeTruthy();
    expect(screen.getByText(new RegExp(TEXT.temporaryIdentity))).toBeTruthy();
    expect(screen.getByText("943 476 5919")).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.searchMore }),
    );
    expect(
      await screen.findByRole("link", { name: /Smith, Ben/ }),
    ).toBeTruthy();
    // Deduplicated: Ada appears once in the table rows.
    expect(screen.getAllByRole("link", { name: /Smith, Ada/ })).toHaveLength(1);
    expect(screen.queryByRole("button", { name: TEXT.searchMore })).toBeNull();
  });

  it("keeps shown results when loading the next page fails and shows noResults when empty with no next link", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(
          200,
          { results: [storedPatient("p-1", "Jones", "Sam")] },
          { link: '</api/patients?family=Jones&after=1>; rel="next"' },
        ),
      )
      .mockResolvedValueOnce(json(500, { error: "timeout" }))
      .mockResolvedValueOnce(json(200, { results: [] }));

    render(PatientsPage);
    await fireEvent.input(screen.getByLabelText(TEXT.family), {
      target: { value: "Jones" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    expect(
      await screen.findByRole("link", { name: /Jones, Sam/ }),
    ).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: TEXT.searchMore }),
    );
    expect(await screen.findByText(TEXT.error)).toBeTruthy();
    expect(screen.getByRole("link", { name: /Jones, Sam/ })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    expect(await screen.findByText(TEXT.noResults)).toBeTruthy();
  });

  type Found = Awaited<ReturnType<typeof searchPatients>>;
  const answer = (looked: () => void, next?: string): Found =>
    watched(
      {
        status: 200,
        body: { results: [storedPatient("p-9", "Late", "Z")] },
        next,
      } as unknown as Found,
      looked,
    );

  it("drops late search replies after unmount", async () => {
    const pending = deferred<Found>();
    vi.mocked(searchPatients).mockReturnValueOnce(pending.promise);

    const { unmount } = render(PatientsPage);
    await fireEvent.input(screen.getByLabelText(TEXT.family), {
      target: { value: "Late" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));

    unmount();
    const looked = vi.fn();
    pending.resolve(answer(looked));
    await repliesHandled();
    expect(looked).not.toHaveBeenCalled();
  });

  it("drops a late next page after unmount", async () => {
    const pending = deferred<Found>();
    vi.mocked(searchPatients)
      .mockResolvedValueOnce(answer(() => {}, "/api/patients?after=1"))
      .mockReturnValueOnce(pending.promise);

    const { unmount } = render(PatientsPage);
    await fireEvent.input(screen.getByLabelText(TEXT.family), {
      target: { value: "Late" },
    });
    await fireEvent.click(screen.getByRole("button", { name: TEXT.search }));
    await fireEvent.click(
      await screen.findByRole("button", { name: TEXT.searchMore }),
    );

    unmount();
    const looked = vi.fn();
    pending.resolve(answer(looked));
    await repliesHandled();
    expect(looked).not.toHaveBeenCalled();
  });
});

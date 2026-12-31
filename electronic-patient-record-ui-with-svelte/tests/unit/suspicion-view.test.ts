// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import { TEXT } from "#lib/i18n.js";
import SuspicionView from "#lib/SuspicionView.svelte";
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

function basePlan(overrides: Record<string, unknown> = {}) {
  return {
    pathway: "uk-ng12-lung",
    version: 1,
    title: "Suspected lung cancer",
    approved: false,
    latest_version: 2,
    clock_from: "point-of-suspicion",
    clock_start: "2026-10-01T09:00:00Z",
    time_zone: "Europe/London",
    priority: "urgent",
    instruction: "Arrange urgent chest CT.",
    targets: [
      {
        id: "t-1",
        text: "First specialist appointment",
        days: 14,
        due_on: "2026-10-15",
        overdue: true,
      },
    ],
    no_target_reason: null,
    subtype: {
      scheme: "icd10",
      title: "Site",
      code: "C34",
      name: "Bronchus and lung",
    },
    rule_source: null,
    ...overrides,
  };
}

describe("SuspicionView (RS-1..7, CQ-6, H-054)", () => {
  const fetchMock = vi.fn<typeof fetch>();

  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it("shows loading, 403 refusal, and 500 failure states distinctly (never none)", async () => {
    const first = deferred<Response>();
    fetchMock.mockReturnValueOnce(first.promise);
    const { rerender } = render(SuspicionView, {
      patientId: "p-1",
      referralId: "r-1",
    });
    expect(screen.getByText(TEXT.loading)).toBeTruthy();

    first.resolve(json(403, { error: "forbidden" }));
    expect(await screen.findByText(TEXT.suspicionNotShown)).toBeTruthy();

    fetchMock.mockResolvedValueOnce(json(500, { error: "boom" }));
    await rerender({ patientId: "p-1", referralId: "r-2" });
    expect(await screen.findByText(TEXT.suspicionCouldNot)).toBeTruthy();
  });

  it("renders open suspicion with not-told warning, draft, newer version, subtype, instruction, overdue target, and outcomes_in_error", async () => {
    fetchMock.mockResolvedValueOnce(
      json(200, {
        current: {
          version: 1,
          suspicion: {
            condition: "Lung cancer",
            subtype: { scheme: "icd10", code: "C34" },
            point_of_suspicion: "2026-10-01T09:00:00Z",
            patient_told: "not-told",
            instruction: "Arrange urgent chest CT.",
          },
          plan: basePlan(),
        },
        open: true,
        outcome: null,
        outcomes_in_error: [{ seq: 1 }],
      }),
    );

    render(SuspicionView, {
      patientId: "p-1",
      referralId: "r-1",
      siteZone: "UTC",
      entryZone: "UTC",
    });

    expect(
      await screen.findByText(
        TEXT.suspicionTitle.replace("{condition}", "Lung cancer"),
      ),
    ).toBeTruthy();
    expect(screen.getByText(TEXT.suspicionToldNo)).toBeTruthy();
    expect(screen.getByText(TEXT.suspicionDraft)).toBeTruthy();
    expect(
      screen.getByText(TEXT.suspicionNewer.replace("{latest}", "2")),
    ).toBeTruthy();
    expect(screen.getByText(/Bronchus and lung/)).toBeTruthy();
    expect(screen.getByText(/Arrange urgent chest CT\./)).toBeTruthy();
    expect(screen.getByText(TEXT.suspicionOverdue)).toBeTruthy();
    expect(screen.getByText(TEXT.suspicionOpen)).toBeTruthy();
    expect(
      screen.getByText(TEXT.suspicionInError.replace("{n}", "1")),
    ).toBeTruthy();
  });

  it("renders ended suspicion with passed-at-outcome target, no_target_reason, and SuspicionRaise fallback when no suspicion exists", async () => {
    fetchMock
      .mockResolvedValueOnce(
        json(200, {
          current: {
            version: 2,
            suspicion: {
              condition: "Colorectal cancer",
              point_of_suspicion: "2026-10-01T09:00:00Z",
              patient_told: "told",
            },
            plan: basePlan({
              approved: true,
              latest_version: 1,
              subtype: null,
              instruction: null,
            }),
          },
          open: false,
          outcome: {
            seq: 1,
            outcome: {
              kind: "confirmed",
              diagnosis: "Adenocarcinoma",
              detail: "Biopsy confirmed.",
            },
          },
          outcomes_in_error: [],
        }),
      )
      .mockResolvedValueOnce(
        json(200, {
          current: {
            version: 1,
            suspicion: {
              condition: "Lymphoma",
              point_of_suspicion: "2026-10-01T09:00:00Z",
              patient_told: "told",
            },
            plan: basePlan({
              approved: true,
              latest_version: 1,
              targets: [],
              no_target_reason: "Local pathway has no numeric target.",
            }),
          },
          open: true,
          outcome: null,
          outcomes_in_error: [],
        }),
      )
      .mockResolvedValueOnce(
        json(200, {
          current: null,
          open: false,
          outcome: null,
          outcomes_in_error: [],
          pathways: [
            {
              id: "uk-ng12-lung",
              version: 1,
              title: "Suspected lung cancer",
              approved_by: "Dr Lead",
              needs_agreement: false,
              band: [],
              factor: [],
            },
          ],
        }),
      );

    const { rerender } = render(SuspicionView, {
      patientId: "p-1",
      referralId: "r-1",
      siteZone: "UTC",
    });

    expect(await screen.findByText(TEXT.suspicionToldYes)).toBeTruthy();
    expect(
      screen.getByText(new RegExp(TEXT.suspicionPassedAtOutcome)),
    ).toBeTruthy();
    expect(screen.getByText(/Adenocarcinoma/)).toBeTruthy();

    await rerender({ patientId: "p-1", referralId: "r-2", siteZone: "UTC" });
    expect(
      await screen.findByText(
        TEXT.suspicionNoTarget.replace(
          "{reason}",
          "Local pathway has no numeric target.",
        ),
      ),
    ).toBeTruthy();

    await rerender({ patientId: "p-1", referralId: "r-3", siteZone: "UTC" });
    expect(
      await screen.findByRole("button", { name: TEXT.suspicionSave }),
    ).toBeTruthy();
  });

  it("drops late load replies after unmount or referral switch", async () => {
    const first = deferred<Response>();
    fetchMock
      .mockReturnValueOnce(first.promise)
      .mockResolvedValueOnce(json(403, { error: "forbidden" }));

    const { rerender, unmount } = render(SuspicionView, {
      patientId: "p-1",
      referralId: "r-1",
    });
    await rerender({ patientId: "p-1", referralId: "r-2" });
    expect(await screen.findByText(TEXT.suspicionNotShown)).toBeTruthy();

    first.resolve(
      json(200, {
        current: {
          version: 1,
          suspicion: {
            condition: "Stale condition",
            point_of_suspicion: "2026-10-01T09:00:00Z",
            patient_told: "told",
          },
          plan: basePlan(),
        },
        open: true,
        outcome: null,
        outcomes_in_error: [],
      }),
    );
    await repliesHandled();
    expect(screen.queryByText(/Stale condition/)).toBeNull();
    unmount();
  });
});

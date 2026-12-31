import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import RegisterPage from "../../src/routes/patients/new/+page.svelte";
import { STRINGS } from "../../src/lib/strings";

// QA-15, RV-25, H-002, H-043: patient registration, duplicate review with override,
// 422 problem list, and retiring Idempotency-Key on 403 already_written.
const gotoMock = vi.fn(async () => {});

vi.mock("$app/navigation", () => ({
  goto: (url: string) => gotoMock(url),
}));
vi.mock("$app/state", () => ({
  page: {
    params: {},
    data: { locale: "en-001" },
    url: new URL("http://x/en-001/patients/new"),
  },
}));

const json = (status: number, body: unknown = {}) =>
  new Response(JSON.stringify(body), { status });

let writes: { url: string; init: RequestInit }[];
let reply: () => Response | Promise<Response>;

const SAVED = (id: string) => ({
  id,
  version: 1,
  author: "admin",
  patient: { names: [], identifiers: [], addresses: [], telecom: [] },
});

beforeEach(() => {
  writes = [];
  gotoMock.mockClear();
  reply = () => json(201, SAVED("p-new"));
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      writes.push({ url, init });
      return reply();
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

describe("/patients/new registration page (QA-15, RV-25, H-002, H-043)", () => {
  it("handles 409 duplicates with override and navigates on 201", async () => {
    reply = () =>
      json(409, {
        candidates_cut: true,
        candidates: [
          { restricted: true },
          {
            decision: "review",
            score: 0.88,
            fields: [],
            deterministic: null,
            conflicts: ["birth_date differs"],
            conflict_codes: [],
            existing: {
              id: "p-old",
              version: 1,
              author: "admin",
              patient: {
                names: [{ family: "Rivers", given: ["Morgan"] }],
                birth_date: "1980-02-14",
                identifiers: [],
                addresses: [],
                telecom: [],
              },
            },
          },
        ],
      });

    render(RegisterPage);
    await fireEvent.input(screen.getByLabelText(STRINGS.family), {
      target: { value: "Rivers" },
    });
    await fireEvent.input(screen.getByLabelText(STRINGS.given), {
      target: { value: "Morgan" },
    });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.register }),
    );
    await screen.findByText(STRINGS.duplicateTitle);
    expect(screen.getByText(STRINGS.candidatesCut)).toBeTruthy();
    expect(screen.getByText(STRINGS.restrictedCandidate)).toBeTruthy();

    // Register anyway requires a written override reason.
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.registerAnyway }),
    );
    await screen.findByText(STRINGS.overrideNeeded);
    expect(writes).toHaveLength(1);

    await fireEvent.input(screen.getByLabelText(STRINGS.overrideReason), {
      target: { value: "Twin sibling" },
    });
    reply = () => json(201, SAVED("p-new"));
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.registerAnyway }),
    );
    await waitFor(() =>
      expect(gotoMock).toHaveBeenCalledWith("/en-001/patients/p-new"),
    );
  });

  it("keeps key on 503 and clears form, rotates key and announces registered on 403 already_written (RV-25)", async () => {
    render(RegisterPage);
    const family = screen.getByLabelText(STRINGS.family) as HTMLInputElement;
    await fireEvent.input(family, { target: { value: "Patel" } });

    reply = () => json(503, {});
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.register }),
    );
    await screen.findByText(STRINGS.saveUnknown);
    const key1 = new Headers(writes[0]!.init.headers).get("idempotency-key");
    expect(key1).toBeTruthy();

    // Confirmed retry under a patient refusal returns 403 already_written: must not say forbidden.
    reply = () => json(403, { already_written: true });
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.register }),
    );
    await screen.findByText("Registered. Version 1.");
    expect(screen.queryByText(STRINGS.forbidden)).toBeNull();
    expect(new Headers(writes[1]!.init.headers).get("idempotency-key")).toBe(
      key1,
    );
    expect(family.value).toBe("");
    expect(gotoMock).not.toHaveBeenCalled();

    // Next registration gets a fresh Idempotency-Key.
    await fireEvent.input(family, { target: { value: "Next" } });
    reply = () => json(201, SAVED("p-2"));
    await fireEvent.click(
      screen.getByRole("button", { name: STRINGS.register }),
    );
    await waitFor(() => expect(writes).toHaveLength(3));
    const key2 = new Headers(writes[2]!.init.headers).get("idempotency-key");
    expect(key2).toBeTruthy();
    expect(key2).not.toBe(key1);
  });

  // RV-39, CQ-44: a 201 that cannot be read is not a registration anyone can be told about.
  it.each([
    ["empty", ""],
    ["an HTML page", "<html>gateway</html>"],
    ["without an id", '{"version":1}'],
    ["cut off", '{"id":"p-'],
  ])(
    "says it is not known, and keeps the form and key, for a 201 that is %s (RV-39)",
    async (_, body) => {
      render(RegisterPage);
      const family = screen.getByLabelText(STRINGS.family) as HTMLInputElement;
      await fireEvent.input(family, { target: { value: "Patel" } });

      reply = () => new Response(body, { status: 201 });
      await fireEvent.click(
        screen.getByRole("button", { name: STRINGS.register }),
      );
      await screen.findByText(STRINGS.saveUnknown);
      expect(screen.queryByText("Registered. Version 1.")).toBeNull();
      expect(family.value).toBe("Patel");
      expect(gotoMock).not.toHaveBeenCalled();

      // The same key again: the service gives its kept answer, with the record.
      reply = () => json(201, SAVED("p-kept"));
      await fireEvent.click(
        screen.getByRole("button", { name: STRINGS.register }),
      );
      await waitFor(() =>
        expect(gotoMock).toHaveBeenCalledWith("/en-001/patients/p-kept"),
      );
      const keys = writes.map((w) =>
        new Headers(w.init.headers).get("idempotency-key"),
      );
      expect(keys[0]).toBeTruthy();
      expect(keys[1]).toBe(keys[0]);
    },
  );

  // RV-40, H-002: what is registered is what is on the screen. "Register anyway" answers the list that was shown; once
  // the details change, they are checked again first.
  it("checks corrected details before registering anyway, and never sends the earlier ones (RV-40)", async () => {
    const duplicate = () => json(409, { candidates: [{ restricted: true }] });
    const sent = (i: number) =>
      JSON.parse(String(writes[i]!.init.body)) as {
        patient: { names: { family: string }[] };
        override_reason?: string;
      };
    const press = (name: string) =>
      fireEvent.click(screen.getByRole("button", { name }));

    reply = duplicate;
    render(RegisterPage);
    const family = screen.getByLabelText(STRINGS.family) as HTMLInputElement;
    await fireEvent.input(family, { target: { value: "Smtih" } });
    await press(STRINGS.register);
    await screen.findByText(STRINGS.duplicateTitle);
    await fireEvent.input(screen.getByLabelText(STRINGS.overrideReason), {
      target: { value: "Twin sibling" },
    });

    await fireEvent.input(family, { target: { value: "Smith" } });
    await press(STRINGS.registerAnyway);
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(sent(1).patient.names[0]!.family).toBe("Smith");
    expect(sent(1).override_reason).toBeUndefined();

    // The corrected details have their own list; now the override answers it.
    await screen.findByText(STRINGS.duplicateTitle);
    reply = () => json(201, SAVED("p-twin"));
    await press(STRINGS.registerAnyway);
    await waitFor(() =>
      expect(gotoMock).toHaveBeenCalledWith("/en-001/patients/p-twin"),
    );
    expect(sent(2).patient.names[0]!.family).toBe("Smith");
    expect(sent(2).override_reason).toBe("Twin sibling");
  });
});

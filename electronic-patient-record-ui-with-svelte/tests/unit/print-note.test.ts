import { render } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import PrintNote from "../../src/lib/PrintNote.svelte";
import { STRINGS } from "../../src/lib/strings";

// AD-53, OM-5: a print waits a moment to hear that it was recorded, and no longer.
const props = {
  patientId: "p1",
  page: "emergency" as const,
  version: 3,
  zone: "UTC",
};
const line = (words: string) => words.split("{when}")[0]!;
let printed: (string | null)[];
let posts: number;
let answer: () => Promise<Response>;

beforeEach(() => {
  vi.useFakeTimers();
  printed = [];
  posts = 0;
  answer = () => new Promise<Response>(() => {});
  vi.stubGlobal(
    "fetch",
    vi.fn(() => {
      posts++;
      return answer();
    }),
  );
  // What the paper says is what is on the page when the browser is asked to print it.
  vi.stubGlobal("print", () =>
    printed.push(document.querySelector(".print-only")?.textContent ?? null),
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("PrintNote's Print (AD-53)", () => {
  it("prints after about two seconds, saying it is not known, when no answer comes; a second press does nothing", async () => {
    const view = render(PrintNote, props);
    void view.component.print();
    await vi.advanceTimersByTimeAsync(1900);
    void view.component.print();
    expect(printed).toEqual([]);
    await vi.advanceTimersByTimeAsync(100);
    expect(printed).toHaveLength(1);
    expect(printed[0]).toContain(line(STRINGS.printUnknown));
    expect(posts).toBe(1);
    // And the button works again.
    void view.component.print();
    await vi.advanceTimersByTimeAsync(2000);
    expect(printed).toHaveLength(2);
  });

  it("does not wait when the answer is there", async () => {
    answer = async () =>
      new Response(
        JSON.stringify({
          page: "emergency",
          printed_at: "2026-12-31T10:00:00Z",
        }),
        { status: 201 },
      );
    const view = render(PrintNote, props);
    void view.component.print();
    await vi.advanceTimersByTimeAsync(10);
    expect(printed).toHaveLength(1);
    expect(printed[0]).toContain(line(STRINGS.printRecorded));
  });

  it("says it is not known on a print from the browser's menu while it waits, and records it once", async () => {
    const view = render(PrintNote, props);
    void view.component.print();
    await vi.advanceTimersByTimeAsync(500);
    window.dispatchEvent(new Event("beforeprint"));
    await vi.advanceTimersByTimeAsync(0);
    expect(document.querySelector(".print-only")?.textContent).toContain(
      line(STRINGS.printUnknown),
    );
    expect(posts).toBe(1);
  });

  it("prints nothing when the reader has gone to another patient, or left, while it waited", async () => {
    let reply!: (r: Response) => void;
    answer = () => new Promise<Response>((resolve) => (reply = resolve));
    const recorded = () => new Response("{}", { status: 500 });
    const view = render(PrintNote, props);
    void view.component.print();
    await view.rerender({ ...props, patientId: "p2" });
    reply(recorded());
    await vi.advanceTimersByTimeAsync(2000);
    expect(printed).toEqual([]);

    void view.component.print();
    view.unmount();
    reply(recorded());
    await vi.advanceTimersByTimeAsync(2000);
    expect(printed).toEqual([]);
  });
});

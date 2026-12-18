import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import PhotoSection from "../../src/lib/PhotoSection.svelte";
import { STRINGS } from "../../src/lib/strings";

// CQ-35. The whole section, with only the network replaced.
const PNG = Uint8Array.from(
  atob(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  ),
  (c) => c.charCodeAt(0),
);

/** A picked file. jsdom's own has no `arrayBuffer` in every version, and a large one need not be made. */
const picked = (type = "image/png", size = PNG.length) =>
  ({
    name: "face",
    type,
    size,
    arrayBuffer: async () => PNG.slice().buffer,
  }) as unknown as File;

type Sent = { url: URL; method: string | undefined };
/** Answer each request with the next status; `hold` keeps them waiting until it is released. */
function network(...statuses: number[]) {
  const sent: Sent[] = [];
  let release = () => {};
  const held = { until: Promise.resolve() };
  const hold = () => {
    held.until = new Promise((resolve) => (release = resolve));
  };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      sent.push({ url: new URL(url, "http://x"), method: init.method });
      await held.until;
      const status = statuses.shift() ?? 500;
      if (status === 0) throw new TypeError("no network");
      return new Response("{}", { status });
    }),
  );
  return { sent, hold, release: () => release() };
}

function show(over: Record<string, unknown> = {}) {
  const onchange = vi.fn();
  const onconflict = vi.fn();
  const props = {
    patientId: "p1",
    shown: true,
    version: 3,
    onchange,
    onconflict,
    ...over,
  };
  return { onchange, onconflict, ...render(PhotoSection, props) };
}
const pick = (file: File) =>
  fireEvent.change(screen.getByLabelText(STRINGS.photoFile), {
    target: { files: [file] },
  });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const said = (words: string) =>
  waitFor(() => expect(screen.getByRole("status").textContent).toBe(words));

afterEach(() => vi.unstubAllGlobals());

describe("PhotoSection (CQ-35, H-017)", () => {
  it("sends nothing without a file, or with one that is too large or not a picture", async () => {
    const { sent } = network(200);
    show();
    await press(STRINGS.photoUpload);
    await said(STRINGS.photoPick);
    await pick(picked("image/png", 512 * 1024 + 1));
    await press(STRINGS.photoUpload);
    await said(STRINGS.photoTooBig);
    await pick(picked("image/gif"));
    await press(STRINGS.photoUpload);
    await said(STRINGS.photoWrongType);
    // Named a JPEG, and it is not one.
    await pick(picked("image/jpeg"));
    await press(STRINGS.photoUpload);
    await said(STRINGS.photoWrongType);
    expect(sent).toHaveLength(0);
  });

  it("uploads against the version it was given, and then has the record read again", async () => {
    const { sent } = network(200);
    const { onchange, onconflict } = show();
    await pick(picked());
    await fireEvent.input(screen.getByLabelText(STRINGS.photoWhy), {
      target: { value: " new photo " },
    });
    await press(STRINGS.photoUpload);
    await said(STRINGS.photoSaved);
    expect(sent).toHaveLength(1);
    expect(sent[0]!.method).toBe("PUT");
    expect(sent[0]!.url.pathname).toBe("/api/proxy/api/patients/p1/photo");
    expect(Object.fromEntries(sent[0]!.url.searchParams)).toEqual({
      expected_version: "3",
      reason: "new photo",
    });
    expect(onchange).toHaveBeenCalledTimes(1);
    expect(onconflict).not.toHaveBeenCalled();
  });

  it("offers to remove a photo only when there is one", async () => {
    const { sent } = network(200);
    const { unmount } = show({ shown: false });
    expect(
      screen.queryByRole("button", { name: STRINGS.photoWithdraw }),
    ).toBeNull();
    unmount();
    show();
    await press(STRINGS.photoWithdraw);
    await said(STRINGS.photoRemoved);
    expect(sent[0]!.method).toBe("POST");
    expect(sent[0]!.url.pathname).toMatch(/\/photo\/withdraw$/);
  });

  it("calls nothing done that was refused, or that nobody answered", async () => {
    network(409, 403, 0);
    const { onchange, onconflict } = show();
    await press(STRINGS.photoWithdraw);
    await waitFor(() => expect(onconflict).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("status")).toBeNull();
    await press(STRINGS.photoWithdraw);
    await said(STRINGS.forbidden);
    await press(STRINGS.photoWithdraw);
    await said(STRINGS.saveUnknown);
    expect(onchange).not.toHaveBeenCalled();
  });

  it("sends one request for two clicks", async () => {
    const net = network(200, 200);
    net.hold();
    const { onchange } = show();
    const button = screen.getByRole("button", { name: STRINGS.photoWithdraw });
    // Both land before the page redraws, so the button is not yet disabled for the second.
    button.click();
    button.click();
    net.release();
    await said(STRINGS.photoRemoved);
    expect(net.sent).toHaveLength(1);
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it("says nothing, and has nothing read, when the page has moved to another patient (H-016)", async () => {
    const net = network(200);
    net.hold();
    const { onchange, rerender } = show();
    await press(STRINGS.photoWithdraw);
    await waitFor(() => expect(net.sent).toHaveLength(1));
    await rerender({ patientId: "p2" });
    net.release();
    const button = screen.getByRole("button", { name: STRINGS.photoWithdraw });
    await waitFor(() =>
      expect((button as HTMLButtonElement).disabled).toBe(false),
    );
    expect(screen.queryByRole("status")).toBeNull();
    expect(onchange).not.toHaveBeenCalled();
  });
});

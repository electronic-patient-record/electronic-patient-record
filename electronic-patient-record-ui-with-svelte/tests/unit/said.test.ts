import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, expect, it } from "vitest";
import Said from "../../src/lib/Said.svelte";
import { handle, type WriteMessage } from "../../src/lib/answers";
import { setLocaleSource, TEXT } from "../../src/lib/i18n";

afterEach(() => {
  cleanup();
  setLocaleSource(() => undefined);
});

it("editing dismisses only the saved message across forms and locales", async () => {
  const words = TEXT.allergySaved;
  async function form(status: number) {
    const section = document.createElement("section");
    document.body.append(section);
    const input = document.createElement("input");
    section.append(input);
    let message: WriteMessage | null = null;
    const outcome = { say: words };
    await handle({ status, body: {} }, (m) => (message = m), {
      ok: outcome,
      invalid: outcome,
    });
    render(Said, { target: section, props: { message } });
    expect(section.textContent).toContain(words);
    return { section, input };
  }
  const saved = await form(201);
  setLocaleSource(() => "fr-001");
  const refused = await form(422);
  await fireEvent.input(refused.input);
  expect(refused.section.textContent).toContain(words);
  expect(saved.section.textContent).toContain(words);
  await fireEvent.input(saved.input);
  expect(saved.section.textContent).not.toContain(words);
  expect(refused.section.textContent).toContain(words);
});

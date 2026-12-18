import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { watchTyping, type Typing } from "../../src/lib/typed";

// CQ-73: what the layout asks before a change of language starts the page again.
describe("watchTyping", () => {
  let root: HTMLElement;
  let typing: Typing;
  const field = <T extends HTMLElement>(id: string) =>
    root.querySelector<T>(`#${id}`)!;

  beforeEach(() => {
    root = document.createElement("main");
    root.innerHTML = `<input id="name" value="Smith" /><input id="tick" type="checkbox" />
      <select id="sex"><option value="">-</option><option value="f">f</option></select>`;
    document.body.append(root);
    typing = watchTyping(root);
  });
  afterEach(() => {
    typing.stop();
    root.remove();
  });

  const type = (value: string) => {
    const name = field<HTMLInputElement>("name");
    name.focus();
    name.value = value;
    name.dispatchEvent(new Event("input", { bubbles: true }));
  };

  it("is false until a field changes, and again when it is put back", () => {
    field("name").focus();
    expect(typing.typed()).toBe(false);
    type("Smythe");
    expect(typing.typed()).toBe(true);
    type("Smith");
    expect(typing.typed()).toBe(false);
  });

  it("counts a tick box and a list", () => {
    const tick = field<HTMLInputElement>("tick");
    tick.focus();
    tick.checked = true;
    expect(typing.typed()).toBe(true);
    tick.checked = false;
    const sex = field<HTMLSelectElement>("sex");
    sex.focus();
    sex.value = "f";
    expect(typing.typed()).toBe(true);
  });

  it("counts a field changed without being entered, as a page filled before it was ready is", () => {
    field("name").dispatchEvent(new Event("input", { bubbles: true }));
    expect(typing.typed()).toBe(true);
  });

  it("does not count a field that has left the page, or one from before the page moved on", () => {
    type("Smythe");
    typing.forget();
    expect(typing.typed()).toBe(false);
    field("tick").focus();
    field<HTMLInputElement>("tick").checked = true;
    expect(typing.typed()).toBe(true);
    field("tick").remove();
    expect(typing.typed()).toBe(false);
  });
});

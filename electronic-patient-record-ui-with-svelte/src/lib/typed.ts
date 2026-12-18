// Whether something on the page has been typed and is still there (CQ-73). A change of language starts the page again, so
// the layout asks first. Each field's value is kept from when it was first entered, so a field put back, or a form emptied
// after it was sent, counts as nothing typed. A field saved and left as it is still counts: this cannot know it was saved.

type Field = HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;

const isField = (e: EventTarget | null): e is Field =>
  e instanceof HTMLInputElement ||
  e instanceof HTMLSelectElement ||
  e instanceof HTMLTextAreaElement;

const valueOf = (f: Field): string =>
  f instanceof HTMLInputElement && (f.type === "checkbox" || f.type === "radio")
    ? String(f.checked)
    : f.value;

export interface Typing {
  /** True when a field still on the page differs from what it held when it was first entered. */
  typed(): boolean;
  /** Forget everything: the page has moved on. */
  forget(): void;
  /** Stop listening. */
  stop(): void;
}

/** Watch the fields inside `root`. */
export function watchTyping(root: HTMLElement): Typing {
  // `null`: changed without having been entered first, so what it held before is not known.
  const before = new Map<Field, string | null>();
  const entered = (e: Event) => {
    if (isField(e.target) && !before.has(e.target))
      before.set(e.target, valueOf(e.target));
  };
  const changed = (e: Event) => {
    if (isField(e.target) && !before.has(e.target)) before.set(e.target, null);
  };
  root.addEventListener("focusin", entered);
  root.addEventListener("input", changed);
  return {
    typed: () =>
      [...before].some(([f, was]) => f.isConnected && valueOf(f) !== was),
    forget: () => before.clear(),
    stop: () => {
      root.removeEventListener("focusin", entered);
      root.removeEventListener("input", changed);
    },
  };
}

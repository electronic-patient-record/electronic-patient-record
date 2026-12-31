/**
 * Waits until a reply given just now has been read and acted on. A body is read over several turns of the event loop, so
 * two microtasks end before the page has looked at it: nothing can be seen to happen, and the test cannot fail (RV-45).
 */
export const repliesHandled = (): Promise<void> =>
  new Promise((done) => setTimeout(done, 30));

/** The same answer, telling when a page looks at it: a page that has gone must not (RV-45). */
export const watched = <R extends { status: number }>(
  answer: R,
  looked: () => void,
): R =>
  new Proxy(answer, {
    get: (target, name) => {
      if (name === "status") looked();
      return Reflect.get(target, name) as unknown;
    },
  });

// Checks that an answer from the API is what a page takes it for (CQ-32). A body was believed to have its type
// (`as T`), so a garbled one showed as a blank field or an empty list, which on a record reads as "nothing here".
// `call` takes one of these; a read that does not fit is then a failed look, like no answer at all.
//
// `object` asks for a check of every field of its type, so a field added to a type and not here does not compile. A
// field the type does not have is let through: a newer service may send more.

export type Shape<T> = (value: unknown) => value is T;

/** For a part the page only counts or passes on. */
export const anything: Shape<unknown> = (_v): _v is unknown => true;
export const text: Shape<string> = (v): v is string => typeof v === "string";
export const count: Shape<number> = (v): v is number =>
  typeof v === "number" && Number.isFinite(v);
export const flag: Shape<boolean> = (v): v is boolean => typeof v === "boolean";

/** One of these words. For a word that decides what is shown: a new one is not guessed at. */
export const word = <T extends string | boolean | null>(
  ...words: readonly T[]
): Shape<T> =>
  ((v: unknown) => (words as readonly unknown[]).includes(v)) as Shape<T>;

/** Any text, for a word the page shows or copes with when it does not know it. */
export const anyWord = <T extends string>(): Shape<T> => text as Shape<T>;

/** Absent, or null, or of this shape. The service leaves out or nulls what is not recorded. */
export const maybe = <T>(shape: Shape<T>): Shape<T | undefined> =>
  ((v: unknown) => v === undefined || v === null || shape(v)) as Shape<
    T | undefined
  >;

export const list = <T>(shape: Shape<T>): Shape<T[]> =>
  ((v: unknown) => Array.isArray(v) && v.every(shape)) as Shape<T[]>;

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

export const object = <T extends object>(fields: {
  [K in keyof T]-?: Shape<T[K]>;
}): Shape<T> =>
  ((v: unknown) =>
    isObject(v) &&
    Object.entries<Shape<unknown>>(fields).every(([k, shape]) =>
      shape(v[k]),
    )) as Shape<T>;

/** Values of one shape under any key, such as notices by the id of what they are about. */
export const byKey = <T>(shape: Shape<T>): Shape<Record<string, T>> =>
  ((v: unknown) => isObject(v) && Object.values(v).every(shape)) as Shape<
    Record<string, T>
  >;

export const either = <A, B>(a: Shape<A>, b: Shape<B>): Shape<A | B> =>
  ((v: unknown) => a(v) || b(v)) as Shape<A | B>;

// Every version of one entry on a list that keeps them (the problem list, conditions in relatives; EH-15): what it said,
// who wrote it, when and why. The service decides who may read them.
import { read } from "./api.js";
import { count, list, maybe, object, text, type Shape } from "./shape.js";

export interface EntryVersion<R> {
  version: number;
  author: string;
  recorded_at: string;
  reason?: string | null;
  record: R;
}

/** The lists whose entries have versions, as the service spells them. */
export type EntryKind = "problems" | "relative-history";

/** Oldest first. `record` is what a record of this kind must be: a version that is not one is not shown (CQ-32). */
export const loadEntryVersions = <R>(
  patientId: string,
  kind: EntryKind,
  id: string,
  record: Shape<R>,
) =>
  read(
    `/api/patients/${patientId}/${kind}/${id}/versions`,
    object<{ versions: EntryVersion<R>[] }>({
      versions: list(
        object<EntryVersion<R>>({
          version: count,
          author: text,
          recorded_at: text,
          reason: maybe(text),
          record,
        }),
      ),
    }),
  );

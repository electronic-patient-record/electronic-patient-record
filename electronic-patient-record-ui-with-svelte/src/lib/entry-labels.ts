// The security labels of one entry (EH-8, EH-15, H-007, H-072): which it carries, who added or lifted one, and the change to
// send. The service decides who may, and what a label hides from whom; nothing here works that out.
import { siteWhenText } from "./access-log.js";
import { read } from "./api.js";
import type { EntryKind } from "./entry-history.js";
import { TEXT } from "./i18n.js";
import { count, list, maybe, object, text, word } from "./shape.js";

/** The labels a person can choose. `ETH` is HL7's older code for `SUD` and hides the same: shown where there, not offered. */
export const CHOICES = ["R", "V", "PSY", "HIV", "SUD"] as const;
export type LabelCode = (typeof CHOICES)[number];
/** Custody is the service's own, never a person's. */
export const BASES = ["clinical", "patient-asked"] as const;
export type Basis = (typeof BASES)[number];

export interface LabelAct {
  seq: number;
  recorded_at: string;
  act: "added" | "lifted";
  label: string;
  by?: string | null;
  basis: Basis | "custody";
  reason?: string | null;
}

export const loadLabels = (patientId: string, kind: EntryKind, id: string) =>
  read(
    `/api/patients/${patientId}/${kind}/${id}/labels`,
    object<{ acts: LabelAct[] }>({
      acts: list(
        object<LabelAct>({
          seq: count,
          recorded_at: text,
          act: word("added", "lifted"),
          label: text,
          by: maybe(text),
          basis: word(...BASES, "custody"),
          reason: maybe(text),
        }),
      ),
    }),
  );

/** A label in words. One the page does not know is said to be that, with its code: it still hides the entry. */
export const labelName = (code: string): string =>
  (TEXT.elWords as Record<string, string>)[code] ??
  TEXT.elUnknown.replace("{code}", () => code);

/** "Labelled: Mental health, Restricted"; null when it has none. */
export const labelledText = (
  labels: readonly string[] | null | undefined,
): string | null =>
  labels?.length
    ? TEXT.elOn.replace("{labels}", () => labels.map(labelName).join(", "))
    : null;

/** One act in a line. */
export const actText = (a: LabelAct, zone?: string): string => {
  const parts: Record<string, string> = {
    label: labelName(a.label),
    who: a.by ?? TEXT.elService,
    when: siteWhenText(a.recorded_at, zone),
    basis: TEXT.elBasisWords[a.basis],
    reason: a.reason ?? "",
  };
  return (a.act === "added" ? TEXT.elAdded : TEXT.elLifted).replace(
    /\{(\w+)\}/g,
    (_, name: string) => parts[name] ?? "",
  );
};

export interface LabelForm {
  label: string;
  basis: Basis | "";
  reason: string;
}

/** The change to send, or which questions have no answer. Nothing is chosen for the reader. */
export function buildLabelChange(
  act: "add" | "lift",
  f: LabelForm,
): { change: Record<string, string> } | { problem: string } {
  const reason = f.reason.trim();
  const unanswered = [
    [f.label, TEXT.elLabel],
    [f.basis, TEXT.elBasis],
    [act === "add" || reason, TEXT.elLiftWhy],
  ]
    .filter(([answer]) => !answer)
    .map(([, label]) => label);
  if (unanswered.length > 0)
    return {
      problem: TEXT.rfUnanswered.replace("{fields}", unanswered.join(", ")),
    };
  return {
    change: {
      act,
      label: f.label,
      basis: f.basis,
      ...(act === "lift" ? { reason } : {}),
    },
  };
}

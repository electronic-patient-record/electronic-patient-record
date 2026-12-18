// A pain score as it is entered (PN-4, H-096 to H-098): the patient's own number from 0 to 10, or why there is none. Pure.
// Nothing is chosen beforehand, so a score nobody gave can never be sent as 0.
import { TEXT } from "./i18n.js";
import type { AbsentReason, ScoreAbsentReason } from "./vitals.js";

/** LOINC 72514-3: the number the patient says. The code is the scale. */
const PAIN_NUMERIC = "72514-3";

export const SCORES = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] as const;
/** Why there is no score, as the service takes them for one. */
export const NO_SCORE = [
  "unable-to-self-report",
  "declined",
  "asleep",
  "not-asked",
] as const satisfies readonly (AbsentReason | ScoreAbsentReason)[];

export type PainPick = (typeof SCORES)[number] | (typeof NO_SCORE)[number];

/** A choice in words. The two ends say what they mean; what lies between is the number alone. */
export function pickWords(pick: PainPick): string {
  if (typeof pick === "string")
    return TEXT.painNone.replace(
      "{why}",
      () => ({ ...TEXT.vitalAbsent, ...TEXT.painAbsent })[pick],
    );
  if (pick === 0) return `0: ${TEXT.painLeast}`;
  return pick === 10 ? `10: ${TEXT.painMost}` : String(pick);
}

/** The observation to send. */
export const painRecord = (pick: PainPick, effective_at: string) => ({
  code: PAIN_NUMERIC,
  ...(typeof pick === "number"
    ? { value: pick, unit: "{score}" }
    : { absent_reason: pick }),
  effective_at,
  status: "final",
});

// A pain score as it is entered (PN-4, H-096 to H-098): the patient's own number from 0 to 10, or why there is none. Pure.
// Nothing is chosen beforehand, so a score nobody gave can never be sent as 0.
import { siteWhenText } from "./access-log.js";
import { TEXT } from "./i18n.js";
import {
  gapText,
  valueText,
  type AbsentReason,
  type Reassessment,
  type ScoreAbsentReason,
  type StoredObservation,
} from "./vitals.js";

/** LOINC 72514-3: the number the patient says. The code is the scale. */
export const PAIN_NUMERIC = "72514-3";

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

/** A score that a later one may follow, with its time. */
export const scoreText = (o: StoredObservation, siteZone?: string): string =>
  `${valueText(o)}, ${siteWhenText(o.effective_at, siteZone)}`;

/**
 * What a score taken after an intervention follows (PN-8, H-100): when the intervention was, how long after it the score
 * was taken (left out with no `taken`), and the score before it as it stands now. One entered in error since is said to
 * be, without its number; one that is not among `all` is said not to be.
 */
export function followsText(
  link: Reassessment,
  all: readonly StoredObservation[],
  siteZone?: string,
  taken?: string,
): string {
  const before = all.find((o) => o.id === link.observation_id);
  const minutes = taken
    ? (Date.parse(taken) - Date.parse(link.intervention_at)) / 60_000
    : null;
  return [
    `${TEXT.painDone}: ${siteWhenText(link.intervention_at, siteZone)}`,
    ...(minutes === null ? [] : [`${TEXT.painGap}: ${gapText(minutes)}`]),
    `${TEXT.painBefore}: ${
      !before
        ? TEXT.painBeforeGone
        : before.status === "entered-in-error"
          ? TEXT.anEnteredInError
          : scoreText(before, siteZone)
    }`,
  ].join(" · ");
}

/** The observation to send. */
export const painRecord = (
  pick: PainPick,
  effective_at: string,
  reassesses: Reassessment | null = null,
) => ({
  code: PAIN_NUMERIC,
  ...(typeof pick === "number"
    ? { value: pick, unit: "{score}" }
    : { absent_reason: pick }),
  ...(reassesses ? { reassesses } : {}),
  effective_at,
  status: "final",
});

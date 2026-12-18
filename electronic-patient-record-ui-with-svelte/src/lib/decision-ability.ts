// The fixed words the service gives for what a judgement of whether a person can decide does not record (RF-8,
// `decision_ability::gaps` in the service's domain crate), and the page's key for each. A unit test checks each against
// the service's source, so a change there is not shown in English on a Welsh page in silence.

import { call } from "./api.js";
import {
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import type { Strings } from "./i18n.js";

export const GAP_KEYS = {
  "no help is recorded before a judgement that they cannot decide":
    "daGapNoHelp",
  "they communicate by other means and no communication aid is recorded":
    "daGapNoAid",
  "whether they were conscious is not known": "daGapConscious",
} as const satisfies Record<string, keyof Strings>;

/** A gap in the page's words, or as the service said it when the page does not know it. */
export function gapText(gap: string, text: Strings): string {
  const key = (GAP_KEYS as Record<string, keyof Strings>)[gap];
  const words = key ? text[key] : undefined;
  return typeof words === "string" ? words : gap;
}

export type Known = "yes" | "no" | "not-known";
export type Communicates = "speaks" | "other-means" | "no" | "not-known";
export type Decides = "can" | "cannot" | "not-known";
export type Help =
  | "interpreter"
  | "communication-aid"
  | "time"
  | "place"
  | "supporter"
  | "information"
  | "other";
export interface Judgement {
  about: string;
  at: string;
  conscious: Known;
  communicates: Communicates;
  decides: Decides;
  help_given: Help[];
  help_words?: string;
  because: string;
  by: string;
}
export interface Listed {
  id: string;
  version: number;
  state: "recorded" | "entered-in-error";
  judgement: Judgement;
  age_minutes: number | null;
  gaps: string[];
  from_merged_record: boolean;
}

const known = word<Known>("yes", "no", "not-known");
const JUDGEMENTS = object<{ judgements: Listed[]; disputed: string[] }>({
  judgements: list(
    object<Listed>({
      id: text,
      version: count,
      state: word<Listed["state"]>("recorded", "entered-in-error"),
      judgement: object<Judgement>({
        about: text,
        at: text,
        conscious: known,
        communicates: word<Communicates>(
          "speaks",
          "other-means",
          "no",
          "not-known",
        ),
        decides: word<Decides>("can", "cannot", "not-known"),
        help_given: list(
          word<Help>(
            "interpreter",
            "communication-aid",
            "time",
            "place",
            "supporter",
            "information",
            "other",
          ),
        ),
        help_words: maybe(text),
        because: text,
        by: text,
      }),
      age_minutes: maybe(count) as Shape<number | null>,
      gaps: list(text),
      from_merged_record: flag,
    }),
  ),
  disputed: list(text),
});

export const loadJudgements = (patientId: string) =>
  call(
    "GET",
    `/api/patients/${patientId}/decision-ability`,
    undefined,
    undefined,
    { shape: JUDGEMENTS },
  );

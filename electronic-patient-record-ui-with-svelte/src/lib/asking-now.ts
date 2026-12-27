// What a person was asked now, and leaving against advice (RF-10), as the API sends it. "Not known" is an answer; a word
// the page does not know is not.
import { call } from "./api.js";
import { count, flag, list, maybe, object, text, word } from "./shape.js";

export type Known = "yes" | "no" | "not-known";
export interface Asked {
  offered: string;
  explained: {
    risks: Known;
    benefits: Known;
    alternatives: Known;
    language?: string | null;
    helped_by?: string | null;
  };
  refused?: string | null;
  accepted?: string | null;
  told_may_change_mind: Known;
  in_private: Known;
  with_whom?: string | null;
  leaving_against_advice: boolean;
  written: Known;
  signed: Known;
  witnessed: Known;
  at: string;
  by: string;
}
export interface Listed {
  id: string;
  version: number;
  state: "recorded" | "entered-in-error";
  reason?: string | null;
  asked: Asked;
  from_merged_record: boolean;
  /** What the place's pack asks for that this record does not show as done; null with no pack in force. */
  pack_gaps?: string[] | null;
}
export interface InForce {
  id: string;
  place: string;
  law_as_of: string;
  lawyer?: string | null;
  clinician?: string | null;
  reviewed_on?: string | null;
  review: "unreviewed" | "lapsed" | "current";
}

export interface AskedList {
  records: Listed[];
  left_against_advice: number;
  pack?: InForce | null;
}

const known = word<Known>("yes", "no", "not-known");
const ASKED = object<AskedList>({
  records: list(
    object<Listed>({
      id: text,
      version: count,
      state: word<Listed["state"]>("recorded", "entered-in-error"),
      reason: maybe(text),
      asked: object<Asked>({
        offered: text,
        explained: object<Asked["explained"]>({
          risks: known,
          benefits: known,
          alternatives: known,
          language: maybe(text),
          helped_by: maybe(text),
        }),
        refused: maybe(text),
        accepted: maybe(text),
        told_may_change_mind: known,
        in_private: known,
        with_whom: maybe(text),
        leaving_against_advice: flag,
        written: known,
        signed: known,
        witnessed: known,
        at: text,
        by: text,
      }),
      pack_gaps: maybe(list(text)),
      from_merged_record: flag,
    }),
  ),
  left_against_advice: count,
  pack: maybe(
    object<InForce>({
      id: text,
      place: text,
      law_as_of: text,
      lawyer: maybe(text),
      clinician: maybe(text),
      reviewed_on: maybe(text),
      review: word<InForce["review"]>("unreviewed", "lapsed", "current"),
    }),
  ),
});

export const loadAsked = (patientId: string) =>
  call("GET", `/api/patients/${patientId}/asking-now`, undefined, undefined, {
    shape: ASKED,
  });

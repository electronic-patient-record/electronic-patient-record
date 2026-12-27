// Who speaks for a person who cannot (RF-9), as the API sends it. Who it is, whether a paper was seen and what they say
// are each a word the page must know: a power the page cannot name is not shown as none.
import { call } from "./api.js";
import { LATE_ENTRY, type LateEntry } from "./allergies.js";
import { count, flag, list, maybe, object, text, word } from "./shape.js";

export type Role =
  "attorney" | "guardian" | "court" | "parent" | "relative" | "nobody";
export type Paper = "original" | "copy" | "register" | "not-seen";
export type Says = "agrees" | "refuses" | "undecided";
export interface View {
  about: string;
  says: Says;
}
export interface Speaker {
  role: Role;
  name?: string | null;
  paper?: Paper | null;
  seen_by?: string | null;
  covers?: string | null;
  views: View[];
  late_entry?: LateEntry | null;
}
export interface Listed {
  id: string;
  version: number;
  state: "stands" | "entered-in-error";
  speaker: Speaker;
  from_merged_record: boolean;
}
export interface Summary {
  powers_seen: string[];
  claimed_not_seen: string[];
  without_power: string[];
  nobody_recorded: boolean;
  contradicts: boolean;
  powers_disagree: string[];
}

const SPEAKERS = object<{ speakers: Listed[]; summary: Summary }>({
  speakers: list(
    object<Listed>({
      id: text,
      version: count,
      state: word<Listed["state"]>("stands", "entered-in-error"),
      speaker: object<Speaker>({
        role: word<Role>(
          "attorney",
          "guardian",
          "court",
          "parent",
          "relative",
          "nobody",
        ),
        name: maybe(text),
        paper: maybe(word<Paper>("original", "copy", "register", "not-seen")),
        seen_by: maybe(text),
        covers: maybe(text),
        views: list(
          object<View>({
            about: text,
            says: word<Says>("agrees", "refuses", "undecided"),
          }),
        ),
        late_entry: maybe(LATE_ENTRY),
      }),
      from_merged_record: flag,
    }),
  ),
  summary: object<Summary>({
    powers_seen: list(text),
    claimed_not_seen: list(text),
    without_power: list(text),
    nobody_recorded: flag,
    contradicts: flag,
    powers_disagree: list(text),
  }),
});

export const loadSpeakers = (patientId: string) =>
  call("GET", `/api/patients/${patientId}/speakers`, undefined, undefined, {
    shape: SPEAKERS,
  });

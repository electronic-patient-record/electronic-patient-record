// What was told to someone outside, and whether the patient was told of it, as the API sends it: for the clinician's
// section and the patient's own page.
import { call, read } from "./api.js";
import {
  anyWord,
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
} from "./shape.js";

export type Basis =
  "consent" | "law" | "court-order" | "vital-interests" | "public-interest";
export type Told = "yes" | "no" | "not-yet";
export interface Disclosure {
  what: string;
  to: string;
  why: string;
  basis: Basis;
  compelled: boolean;
  decided_by: string;
  disclosed_at: string;
  told: Told;
  told_at?: string | null;
  not_told_because?: string | null;
  review_on?: string | null;
}
export interface Listed {
  id: string;
  version: number;
  state: "recorded" | "entered-in-error";
  disclosure: Disclosure;
  from_merged_record: boolean;
}

// The pages show a basis they do not know as it came.
const DISCLOSURES = object<{ disclosures: Listed[] }>({
  disclosures: list(
    object<Listed>({
      id: text,
      version: count,
      state: word<Listed["state"]>("recorded", "entered-in-error"),
      disclosure: object<Disclosure>({
        what: text,
        to: text,
        why: text,
        basis: anyWord<Basis>(),
        compelled: flag,
        decided_by: text,
        disclosed_at: text,
        told: word<Told>("yes", "no", "not-yet"),
        told_at: maybe(text),
        not_told_because: maybe(text),
        review_on: maybe(text),
      }),
      from_merged_record: flag,
    }),
  ),
});

export const loadDisclosures = (patientId: string) =>
  call("GET", `/api/patients/${patientId}/disclosures`, undefined, undefined, {
    shape: DISCLOSURES,
  });

/** One disclosure whose patient has not been told, that someone must look at again. */
export interface DueDisclosure {
  disclosure_id: string;
  patient_id: string;
  version: number;
  review_on: string;
  told: "no" | "not-yet";
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean | null;
}
export interface DueList {
  items: DueDisclosure[];
  limit: number;
  more: boolean;
}
const DUE = object<DueList>({
  items: list(
    object<DueDisclosure>({
      disclosure_id: text,
      patient_id: text,
      version: count,
      review_on: text,
      told: word<"no" | "not-yet">("no", "not-yet"),
      drill: maybe(flag),
    }),
  ),
  limit: count,
  more: flag,
});
export const loadDueDisclosures = () => read("/api/disclosure-reviews", DUE);

// What a list said at a past time (EH-2, EH-15, H-068): rebuilt by the service from the versions stored by then. It is
// never the record as it is now, and never what anyone was shown, and the page says so.
import {
  ADJUSTMENTS,
  type AdjustmentList,
  type StoredAdjustment,
} from "./adjustments.js";
import {
  ALLERGIES,
  type AllergyData,
  type StoredAllergy,
} from "./allergies.js";
import { siteWhenText } from "./access-log.js";
import { read } from "./api.js";
import { IMPLANTS, type ImplantList, type StoredImplant } from "./implants.js";
import { TEXT } from "./i18n.js";
import {
  PROBLEMS,
  type ProblemList,
  type StoredProblem,
} from "./problem-list.js";
import {
  RELATIVES,
  type RelativeList,
  type StoredRelative,
} from "./relative-history.js";
import { REFERRAL_FACTS, type ReferralFacts } from "./referrals.js";
import { flag, list, object, text, type Shape } from "./shape.js";
import {
  REFUSALS,
  type ListedRefusal,
  type RefusalData,
} from "./treatment-refusals.js";
import {
  OBSERVATIONS,
  type ObservationList,
  type StoredObservation,
} from "./vitals.js";

/** On every entry: whose record it is on, and whether a later version exists, so that the record no longer says this. */
export interface Since {
  patient_id: string;
  changed_since: boolean;
}
export interface PastFacts {
  /** The time the answer is for, as the service read it (UTC). */
  as_at: string;
  left_out: string[];
}
type Past<T, K extends keyof T, E> = Omit<T, K> &
  PastFacts &
  Record<K, (E & Since)[]>;
export type AdjustmentsAt = Past<
  AdjustmentList,
  "adjustments",
  StoredAdjustment
>;
export type AllergiesAt = Past<AllergyData, "allergies", StoredAllergy>;
export type ProblemsAt = Past<ProblemList, "entries", StoredProblem>;
export type RelativesAt = Past<RelativeList, "entries", StoredRelative>;
export type ImplantsAt = Past<ImplantList, "implants", StoredImplant>;
export type ObservationsAt = Past<
  ObservationList,
  "observations",
  StoredObservation
>;
export type ReferralsAt = Past<
  { referrals: ReferralFacts[] },
  "referrals",
  ReferralFacts
>;
export type RefusalsAt = Past<RefusalData, "refusals", ListedRefusal>;

const FACTS = object<PastFacts>({ as_at: text, left_out: list(text) });
const SINCE = list(object<Since>({ patient_id: text, changed_since: flag }));

/**
 * The list's own shape, and what an answer about the past must also say. One that does not say its time, or whether an
 * entry has changed since, is not shown: it could be taken for today's.
 */
const past = <T>(today: Shape<unknown>, key: string): Shape<T> =>
  ((v: unknown) =>
    today(v) &&
    FACTS(v) &&
    SINCE((v as unknown as Record<string, unknown>)[key])) as Shape<T>;

const ADJUSTMENTS_AT = past<AdjustmentsAt>(ADJUSTMENTS, "adjustments");
const ALLERGIES_AT = past<AllergiesAt>(ALLERGIES, "allergies");
const PROBLEMS_AT = past<ProblemsAt>(PROBLEMS, "entries");
const RELATIVES_AT = past<RelativesAt>(RELATIVES, "entries");
const IMPLANTS_AT = past<ImplantsAt>(IMPLANTS, "implants");
const OBSERVATIONS_AT = past<ObservationsAt>(OBSERVATIONS, "observations");
const REFERRALS_AT = past<ReferralsAt>(REFERRAL_FACTS, "referrals");
const REFUSALS_AT = past<RefusalsAt>(REFUSALS, "refusals");

const path = (patientId: string, kind: string, at: string) =>
  `/api/patients/${patientId}/${kind}/as-at?time=${encodeURIComponent(at)}`;

export const loadAdjustmentsAt = (patientId: string, at: string) =>
  read(path(patientId, "adjustments", at), ADJUSTMENTS_AT);
export const loadAllergiesAt = (patientId: string, at: string) =>
  read(path(patientId, "allergies", at), ALLERGIES_AT);
export const loadImplantsAt = (patientId: string, at: string) =>
  read(path(patientId, "implants", at), IMPLANTS_AT);
export const loadObservationsAt = (patientId: string, at: string) =>
  read(path(patientId, "observations", at), OBSERVATIONS_AT);
export const loadReferralsAt = (patientId: string, at: string) =>
  read(path(patientId, "referrals", at), REFERRALS_AT);
export const loadRefusalsAt = (patientId: string, at: string) =>
  read(path(patientId, "treatment-refusals", at), REFUSALS_AT);
export const loadProblemsAt = (patientId: string, at: string) =>
  read(path(patientId, "problems", at), PROBLEMS_AT);
export const loadRelativesAt = (patientId: string, at: string) =>
  read(path(patientId, "relative-history", at), RELATIVES_AT);

/** "Allergies and intolerances, as stored at 2026-12-13 22:15 UTC": a past list is never headed with its name alone. */
export const pastTitle = (name: string, at: string, zone?: string): string =>
  TEXT.asStored
    .replace("{list}", () => name)
    .replace("{when}", () => siteWhenText(at, zone));

/** What an answer leaves out, in words. One the page does not know is shown as the service spells it, never dropped. */
export const leftOutText = (word: string): string =>
  (TEXT.asLeftOutWords as Record<string, string>)[word] ?? word;

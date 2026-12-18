// Where one version of one rule comes from (OM-1): a task rule's on a team's list, a suspicion pathway's on a referral.
// The words are the rule's own, so they are in the language it was written in; `not-known` is a value, shown as one.

import { maybe, object, text, word, type Shape } from "./shape.js";

/** What nobody has said is `not-known`, never blank. */
export interface RuleAttributes {
  author: string;
  evidence: string;
  /** YYYY-MM-DD, or `not-known`. */
  evidence_on: string;
  population: string;
  limits: string;
  predictive: "yes" | "no" | "not-known";
}

/** The attributes with who approved that version; null for a draft. */
export interface RuleSource extends RuleAttributes {
  approved_by: string | null;
  approved_on: string | null;
}

const orNull = maybe(text) as Shape<string | null>;
const PREDICTIVE = word<RuleAttributes["predictive"]>("yes", "no", "not-known");

export const RULE_ATTRIBUTES = object<RuleAttributes>({
  author: text,
  evidence: text,
  evidence_on: text,
  population: text,
  limits: text,
  predictive: PREDICTIVE,
});

export const RULE_SOURCE = object<RuleSource>({
  author: text,
  evidence: text,
  evidence_on: text,
  population: text,
  limits: text,
  predictive: PREDICTIVE,
  approved_by: orNull,
  approved_on: orNull,
});

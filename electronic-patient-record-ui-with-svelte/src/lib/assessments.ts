// Assessments under versioned forms (WL-3, H-052), as a clinician records and reads them. Pure, apart from the loader. Every
// question is asked, with nothing chosen beforehand, and each is answered or has the reason it was not: a blank is never
// sent as a "no". An assessment is always shown with the questions of the form version it was made on.
import { LATE_ENTRY, type LateEntry } from "./allergies.js";
import { call } from "./api.js";
import { TEXT } from "./i18n.js";
import {
  anyWord,
  count,
  either,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";

export interface Question {
  id: string;
  text: string;
  kind: "yes-no" | "choice";
  choices?: string[];
}
/** One version of a form. Empty approver and day: a draft. */
export interface Form {
  id: string;
  version: number;
  title: string;
  approved_by: string;
  approved_on: string;
  question: Question[];
}
type Value = boolean | string | null;
export interface StoredAnswer {
  question: string;
  text: string;
  value: Value;
  absent_reason: string | null;
}
export interface StoredAssessment {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  recorded_at: string;
  form: {
    id: string;
    version: number;
    title: string;
    approved: boolean;
    approved_by: string | null;
    approved_on: string | null;
    latest_version: number;
  };
  answers: StoredAnswer[];
  late_entry?: LateEntry | null;
  entered_in_error?: {
    author: string;
    recorded_at: string;
    reason: string;
  } | null;
}
export interface AssessmentList {
  forms: Form[];
  assessments: StoredAssessment[];
}

const orNull = maybe(text) as Shape<string | null>;
const VALUE = either(either(flag, text), word(null)) as Shape<Value>;
export const ASSESSMENTS = object<AssessmentList>({
  forms: list(
    object<Form>({
      id: text,
      version: count,
      title: text,
      approved_by: text,
      approved_on: text,
      question: list(
        object<Question>({
          id: text,
          text,
          kind: word<Question["kind"]>("yes-no", "choice"),
          choices: maybe(list(anyWord<string>())),
        }),
      ),
    }),
  ),
  assessments: list(
    object<StoredAssessment>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      recorded_at: text,
      form: object<StoredAssessment["form"]>({
        id: text,
        version: count,
        title: text,
        approved: flag,
        approved_by: orNull,
        approved_on: orNull,
        latest_version: count,
      }),
      answers: list(
        object<StoredAnswer>({
          question: text,
          text,
          value: VALUE,
          absent_reason: orNull,
        }),
      ),
      late_entry: maybe(LATE_ENTRY),
      entered_in_error: maybe(
        object<NonNullable<StoredAssessment["entered_in_error"]>>({
          author: text,
          recorded_at: text,
          reason: text,
        }),
      ),
    }),
  ),
});

export interface AssessmentLoad {
  status: number;
  data: AssessmentList | null;
}

/** The forms and the patient's assessments. Any status but 200 is a look that failed, never "none recorded". */
export async function loadAssessments(
  patientId: string,
): Promise<AssessmentLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/assessments`,
    undefined,
    undefined,
    { shape: ASSESSMENTS },
  );
  return { status: res.status, data: res.status === 200 ? res.body : null };
}

/** The newest version of each form: the only one a new assessment is made on. */
export const newestForms = (forms: Form[]): Form[] =>
  forms.filter(
    (f) => !forms.some((g) => g.id === f.id && g.version > f.version),
  );

export const formKey = (f: { id: string; version: number }): string =>
  `${f.id} ${f.version}`;

/** What was chosen for one question. `none` is no answer, with why; null is not looked at yet. */
export type Pick =
  { kind: "value"; value: boolean | string } | { kind: "none" } | null;
export interface Filled {
  pick: Pick;
  why: string;
}
export const blank = (form: Form): Record<string, Filled> =>
  Object.fromEntries(
    form.question.map((q) => [q.id, { pick: null, why: "" } as Filled]),
  );

/** The answers a question offers, in order, with the words shown. A choice keeps the form's own words. */
export const offered = (
  q: Question,
): { value: boolean | string; words: string; ofForm: boolean }[] =>
  q.kind === "yes-no"
    ? [
        { value: true, words: TEXT.anKnown.yes, ofForm: false },
        { value: false, words: TEXT.anKnown.no, ofForm: false },
      ]
    : (q.choices ?? []).map((c) => ({ value: c, words: c, ofForm: true }));

type Built = { body: unknown; problem?: undefined } | { problem: string };

/** The body to send, or the first question that still needs an answer or a reason. */
export function buildAssessment(
  form: Form,
  filled: Record<string, Filled>,
  late?: LateEntry,
): Built {
  const answers = [];
  for (const q of form.question) {
    const { pick, why } = filled[q.id] ?? { pick: null, why: "" };
    if (pick?.kind === "value")
      answers.push({ question: q.id, value: pick.value });
    else if (pick && why.trim())
      answers.push({
        question: q.id,
        value: null,
        absent_reason: why.trim(),
      });
    else
      return {
        problem: (pick
          ? TEXT.assessWhyNeeded
          : TEXT.assessAnswerNeeded
        ).replace("{question}", () => q.text),
      };
  }
  return {
    body: {
      assessment: {
        form: form.id,
        form_version: form.version,
        answers,
        ...(late ? { late_entry: late } : {}),
      },
    },
  };
}

/** An answer in words. No answer says so with its reason, and is never a "no". */
export const answerWords = (a: StoredAnswer): string =>
  a.value === null
    ? TEXT.assessNotAnswered.replace("{reason}", () => a.absent_reason ?? "")
    : a.value === true
      ? TEXT.anKnown.yes
      : a.value === false
        ? TEXT.anKnown.no
        : a.value;

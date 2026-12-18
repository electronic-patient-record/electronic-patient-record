// Results and their sign-off (OR-4, WL-1, H-050). The service decides what is signed: a signature is on a version, and a
// result changed since is not signed. This file only orders and words what it says. No flag is never "normal".
import { call } from "./api.js";
import { ltr, TEXT } from "./i18n.js";
import { count, list, maybe, object, text, word, type Shape } from "./shape.js";

export type Interpretation = "normal" | "abnormal" | "critical";
export type SignOffState =
  "unsigned" | "signed" | "changed-since-sign-off" | "not-applicable";

export type ResultRecord = {
  test: string;
  value?: string | null;
  unit?: string | null;
  reference_range?: string | null;
  interpretation?: Interpretation | null;
  status:
    "preliminary" | "final" | "amended" | "corrected" | "entered-in-error";
  issued: string;
  performer?: string | null;
};

export type StoredResult = {
  id: string;
  patient_id: string;
  version: number;
  reason: string | null;
  result: ResultRecord;
};

export type ResultView = {
  current: StoredResult;
  sign_off: SignOffState;
  last_sign_off: {
    version: number;
    signed_by: string;
    signed_at: string;
  } | null;
  signed_version: StoredResult | null;
};

const STORED = object<StoredResult>({
  id: text,
  patient_id: text,
  version: count,
  reason: maybe(text) as Shape<string | null>,
  result: object<ResultRecord>({
    test: text,
    value: maybe(text),
    unit: maybe(text),
    reference_range: maybe(text),
    // A flag this page does not know refuses the list (CQ-32): it must not be read as none.
    interpretation: maybe(
      word<Interpretation>("normal", "abnormal", "critical"),
    ),
    status: word<ResultRecord["status"]>(
      "preliminary",
      "final",
      "amended",
      "corrected",
      "entered-in-error",
    ),
    issued: text,
    performer: maybe(text),
  }),
});

export const RESULTS = object<{ results: ResultView[] }>({
  results: list(
    object<ResultView>({
      current: STORED,
      sign_off: word<SignOffState>(
        "unsigned",
        "signed",
        "changed-since-sign-off",
        "not-applicable",
      ),
      last_sign_off: maybe(
        object({ version: count, signed_by: text, signed_at: text }),
      ) as Shape<ResultView["last_sign_off"]>,
      signed_version: maybe(STORED) as Shape<StoredResult | null>,
    }),
  ),
});

export const loadResults = async (patientId: string) => {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/results`,
    undefined,
    undefined,
    { shape: RESULTS },
  );
  return {
    status: res.status,
    data: res.status === 200 ? res.body.results : null,
  };
};

/** Whether somebody still has to sign it: never signed, or changed since. */
export const toSign = (r: ResultView): boolean =>
  r.sign_off === "unsigned" || r.sign_off === "changed-since-sign-off";

/** Entered in error after somebody signed it off, and may have acted on it. Nobody can clear it, so it does not wait. */
export const withdrawn = (r: ResultView): boolean =>
  r.sign_off === "not-applicable" && r.last_sign_off !== null;

/** Critical, abnormal, no flag, normal. No flag comes before normal: nobody has said it is normal. */
const urgency = (r: ResultView): number => {
  const flag = r.current.result.interpretation;
  return flag === "critical" ? 0 : flag === "abnormal" ? 1 : flag ? 3 : 2;
};

/** Those waiting for a signature by urgency, then the rest, withdrawn ones first; newest reported first within each. */
export function inOrder(results: ResultView[]): {
  waiting: ResultView[];
  rest: ResultView[];
} {
  const newest = (a: ResultView, b: ResultView) =>
    Date.parse(b.current.result.issued) - Date.parse(a.current.result.issued);
  return {
    waiting: results
      .filter(toSign)
      .sort((a, b) => urgency(a) - urgency(b) || newest(a, b)),
    rest: results
      .filter((r) => !toSign(r))
      .sort(
        (a, b) => Number(withdrawn(b)) - Number(withdrawn(a)) || newest(a, b),
      ),
  };
}

/** The value and unit as reported, or that none was: never an empty space. */
export const valueText = (r: ResultRecord): string =>
  r.value ? ltr(r.unit ? `${r.value} ${r.unit}` : r.value) : TEXT.resNoValue;

/** The reporting service's flag, or that it gave none. */
export const flagText = (r: ResultRecord): string =>
  r.interpretation ? TEXT.resFlags[r.interpretation] : TEXT.resNoFlag;

export const statusText = (r: ResultRecord): string =>
  r.status === "entered-in-error"
    ? TEXT.anEnteredInError
    : TEXT.resStatuses[r.status];

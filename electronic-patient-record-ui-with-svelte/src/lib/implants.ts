// Implants (OM-8): loaded from the service's list, shown on the summary. The service decides what stands and what is in
// place; this file only words it. The MRI status is the service's, as recorded: nothing here infers one.
import { call, mayWrite } from "./api.js";
import {
  anyWord,
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";
import { ltr, TEXT } from "./i18n.js";

export type MriSafety = "safe" | "conditional" | "unsafe" | "not-known";

export type Implant = {
  device: string;
  udi?: string | null;
  site: string;
  implanted_on?: string | null;
  implanted_on_not_known_because?: string | null;
  removed_on?: string | null;
  mri: MriSafety;
  mri_conditions?: string | null;
  source: string;
};

export type StoredImplant = {
  id: string;
  patient_id: string;
  version: number;
  author: string;
  state: "stands" | "entered-in-error";
  reason: string | null;
  implant: Implant;
  from_merged_record?: boolean;
};

export type ImplantSummary = {
  state: "none-recorded" | "recorded";
  in_place: string[];
  mri_unsafe_in_place: string[];
  mri_not_known_in_place: string[];
};

export type ImplantList = {
  implants: StoredImplant[];
  summary: ImplantSummary;
};

const orNull = maybe(text) as Shape<string | null>;
/** An MRI status this page does not know is shown as the service gave it (`mriText`), never as safe. */
export const IMPLANTS = object<ImplantList>({
  implants: list(
    object<StoredImplant>({
      id: text,
      patient_id: text,
      version: count,
      author: text,
      state: word<StoredImplant["state"]>("stands", "entered-in-error"),
      reason: orNull,
      implant: object<Implant>({
        device: text,
        udi: maybe(text),
        site: text,
        implanted_on: maybe(text),
        implanted_on_not_known_because: maybe(text),
        removed_on: maybe(text),
        mri: anyWord<MriSafety>(),
        mri_conditions: maybe(text),
        source: text,
      }),
      from_merged_record: maybe(flag),
    }),
  ),
  summary: object<ImplantSummary>({
    state: word<ImplantSummary["state"]>("none-recorded", "recorded"),
    in_place: list(text),
    mri_unsafe_in_place: list(text),
    mri_not_known_in_place: list(text),
  }),
});

export interface ImplantLoad {
  status: number;
  data: ImplantList | null;
  /** On a 403: only the patient's refusal closes the list, and the reader may still record. */
  may_write?: boolean;
}

export async function loadImplants(patientId: string): Promise<ImplantLoad> {
  const res = await call(
    "GET",
    `/api/patients/${patientId}/implants`,
    undefined,
    undefined,
    { shape: IMPLANTS },
  );
  return {
    status: res.status,
    data: res.status === 200 ? res.body : null,
    ...(mayWrite(res.status, res.body) ? { may_write: true } : {}),
  };
}

/** The implants the service says are in place, in its order. */
export function inPlace(list: ImplantList): StoredImplant[] {
  return list.implants.filter((i) => list.summary.in_place.includes(i.id));
}

/** The MRI status in the reader's words, with the conditions of a conditional one. */
export function mriText(i: Implant): string {
  const words = TEXT.implantMri[i.mri] ?? i.mri;
  return i.mri === "conditional" && i.mri_conditions
    ? `${words}: ${i.mri_conditions}`
    : words;
}

/** {@link implantLine}, and whether it was taken out or entered in error: for a list that shows every one. */
export const implantFullLine = (s: StoredImplant): string =>
  [
    implantLine(s),
    s.implant.removed_on
      ? TEXT.implantRemoved.replace("{day}", ltr(s.implant.removed_on))
      : null,
    s.state === "entered-in-error" ? TEXT.anEnteredInError : null,
  ]
    .filter((part): part is string => part !== null)
    .join(" · ");

/** One implant as a line: what, where, since when, and its MRI status. */
export function implantLine(s: StoredImplant): string {
  const i = s.implant;
  const since = i.implanted_on
    ? TEXT.implantSince.replace("{day}", ltr(i.implanted_on))
    : TEXT.implantSinceNotKnown;
  return `${i.device} · ${i.site} · ${since} · ${mriText(i)}`;
}

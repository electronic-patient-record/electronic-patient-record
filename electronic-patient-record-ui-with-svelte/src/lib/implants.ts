// Implants (OM-8): loaded from the service's list, shown on the summary. The service decides what stands and what is in
// place; this file only words it. The MRI status is the service's, as recorded: nothing here infers one.
import { call } from "./api.js";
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

export type ImplantLoad = { status: number; data: ImplantList | null };

export async function loadImplants(patientId: string): Promise<ImplantLoad> {
  const res = await call<ImplantList>(
    "GET",
    `/api/patients/${patientId}/implants`,
  );
  return { status: res.status, data: res.status === 200 ? res.body : null };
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

/** One implant as a line: what, where, since when, and its MRI status. */
export function implantLine(s: StoredImplant): string {
  const i = s.implant;
  const since = i.implanted_on
    ? TEXT.implantSince.replace("{day}", ltr(i.implanted_on))
    : TEXT.implantSinceNotKnown;
  return `${i.device} · ${i.site} · ${since} · ${mriText(i)}`;
}

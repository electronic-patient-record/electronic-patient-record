// The identity form's draft (CQ-70): Lily's record editor keeps what was typed apart from the record it was opened on,
// and gives back only the fields that changed. A draft is made from a record once, when the form opens or starts
// again; a background look never touches it.
import {
  createRecordDraft,
  type RecordDraft,
  type RecordField,
  type RecordValues,
} from "@lilydesignsystem/svelte-record-editor";
import { TEXT } from "./i18n.js";
import {
  SEXES,
  nationalNumbers,
  patientToForm,
  type PatientForm,
  type PatientRecord,
} from "./patient.js";

/** The form's fields. `correcting` is there only when the record holds several national numbers. */
export type IdentityKey = keyof PatientForm;
export type IdentityDraft = RecordDraft<IdentityKey>;

/** A ticked box as the draft keeps it; an empty string is not ticked. */
export const TICKED = "yes";

// The words are read when a draft is made; a change of language starts the page, and so the draft, again.
// Not trimmed: a space typed is still typing that a background look must not replace.
const fields = (several: boolean): RecordField<IdentityKey>[] => [
  {
    key: "family",
    kind: "text",
    trim: false,
    attributes: { autocomplete: "off" },
    label: TEXT.family,
  },
  {
    key: "given",
    kind: "text",
    trim: false,
    attributes: { autocomplete: "off" },
    label: TEXT.given,
    hint: TEXT.givenHint,
  },
  {
    key: "birthDate",
    kind: "text",
    trim: false,
    attributes: { autocomplete: "off", inputmode: "numeric" },
    label: TEXT.birthDate,
  },
  {
    key: "sex",
    kind: "choice",
    label: TEXT.sex,
    options: [
      { value: "", label: TEXT.sexUnset },
      ...SEXES.map((s) => ({ value: s, label: TEXT.sexes[s] })),
    ],
  },
  ...(several
    ? [
        {
          key: "correcting" as const,
          kind: "custom" as const,
          label: TEXT.nationalNumberWhich,
        },
      ]
    : []),
  {
    key: "nationalNumber",
    kind: "text",
    trim: false,
    attributes: { autocomplete: "off", inputmode: "numeric" },
    label: TEXT.nationalNumber,
  },
  {
    key: "postalCode",
    kind: "text",
    trim: false,
    attributes: { autocomplete: "off" },
    label: TEXT.postalCode,
  },
  {
    key: "temporaryIdentity",
    kind: "custom",
    ownLabel: true,
    label: TEXT.temporaryIdentity,
    hint: TEXT.temporaryIdentityHint,
  },
];

/** A new draft of `patient`, as it was read. */
export function identityDraft(patient: PatientRecord): IdentityDraft {
  const form = patientToForm(patient);
  const values: Partial<RecordValues<IdentityKey>> = {
    ...form,
    temporaryIdentity: form.temporaryIdentity ? TICKED : "",
    correcting: "",
  };
  return createRecordDraft(fields(nationalNumbers(patient).length > 1), values);
}

/** What the person changed, as the form's own types: an untouched field is not there. */
export function identityPatch(draft: IdentityDraft): Partial<PatientForm> {
  const { changed, draft: typed } = draft;
  const patch: Partial<PatientForm> = {};
  for (const key of changed) {
    if (key === "temporaryIdentity") patch[key] = typed[key] === TICKED;
    else if (key === "sex") patch[key] = typed[key] as PatientForm["sex"];
    else patch[key] = typed[key];
  }
  // Which number is being corrected says nothing without the number typed, even one typed back to the first shown.
  if (patch.correcting !== undefined)
    patch.nationalNumber = typed.nationalNumber;
  return patch;
}

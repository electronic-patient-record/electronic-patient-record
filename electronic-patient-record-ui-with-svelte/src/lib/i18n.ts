// The UI's words in the reader's locale (WL-8).
//
// `STRINGS` (`strings.ts`) is the English source and its key set is the contract. A locale with a
// table of its own (`TABLES`) must give every key: the table is typed `Strings`, so a missing or
// extra key is a type error, and `tests/unit/i18n.test.ts` checks that no value is empty and that
// every `{placeholder}` is kept. A locale with no table reads English for every key.
//
// Pages and `src/lib` read `TEXT`, which answers in the current locale. Where the current locale
// comes from is set once per side, because one module serves both:
//   - the server (`hooks.server.ts`): the request's locale, kept per request in an
//     AsyncLocalStorage, so two requests rendered at once never see each other's locale;
//   - the browser (`routes/+layout.svelte`): `page.data.locale`, which is reactive, so a template
//     that reads `TEXT` updates when the locale changes.
// Until either is set (unit tests, module start-up) the locale is English.
//
// No translation here is reviewed: see `REVIEW` and `governance/translation-review.md`.
import { STRINGS } from "./strings.js";
import { AR } from "./strings.ar.js";
import { ES } from "./strings.es.js";
import { FR } from "./strings.fr.js";
import { CY } from "./strings.cy.js";
import { HI } from "./strings.hi.js";
import { BN } from "./strings.bn.js";
import { ID } from "./strings.id.js";
import { JA } from "./strings.ja.js";
import { KO } from "./strings.ko.js";
import { RU } from "./strings.ru.js";
import { NL } from "./strings.nl.js";
import { VI } from "./strings.vi.js";
import { DE } from "./strings.de.js";
import { PT } from "./strings.pt.js";
import { UR } from "./strings.ur.js";
import { DA } from "./strings.da.js";
import { IT } from "./strings.it.js";
import { SV } from "./strings.sv.js";
import { SW } from "./strings.sw.js";
import { ZH } from "./strings.zh.js";
import { ZH_TW } from "./strings.zhtw.js";
import { baseLocale, DEFAULT_LOCALE, isRtl, type Locale } from "./locales.js";

/** The shape of `STRINGS` with every literal widened to `string`: what a locale's table must fill. */
export type Widen<T> = {
  readonly [K in keyof T]: T[K] extends string ? string : Widen<T[K]>;
};
export type Strings = Widen<typeof STRINGS>;

/** English, typed as a table like any other. */
export const ENGLISH: Strings = STRINGS;

/** The locales with a table of their own. Every other locale reads {@link ENGLISH}. */
export const TABLES = {
  "ar-001": AR,
  "es-001": ES,
  "fr-001": FR,
  "cy-001": CY,
  "hi-001": HI,
  "ru-001": RU,
  "id-001": ID,
  "ja-001": JA,
  "ko-001": KO,
  "sw-001": SW,
  "sv-001": SV,
  "nl-001": NL,
  "vi-001": VI,
  "de-001": DE,
  "pt-001": PT,
  "ur-001": UR,
  "da-001": DA,
  "it-001": IT,
  "bn-001": BN,
  "zh-001": ZH,
  "zh-tw": ZH_TW,
} as const satisfies Partial<Record<Locale, Strings>>;

const BY_LOCALE: Partial<Record<Locale, Strings>> = TABLES;

/** Who has reviewed each locale's table. `reviewed` may be true only with a named reviewer and a date. */
export interface Review {
  /** How the table was written. */
  written: "source" | "machine";
  /** Whether a speaker of the language has read every string. */
  reviewed: boolean;
  /** The reviewer's name, or null while nobody has. */
  reviewer: string | null;
  /** The day of the review (YYYY-MM-DD), or null. */
  date: string | null;
}

/** The review status of each table. Nothing may claim review without a name (AGENTS.md). */
export const REVIEW: Record<"en-001" | keyof typeof TABLES, Review> = {
  "en-001": { written: "source", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-11-09 for WL-8. Not read by a Welsh speaker, nor by a clinician who
  // speaks Welsh. It must not be called reviewed until a named reviewer has read it.
  // Machine-written on 2026-12-01 for WL-8. Not read by an Arabic speaker. Not reviewed.
  "ar-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  "es-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  "fr-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  "cy-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Hindi speaker, nor by a clinician who speaks Hindi.
  "hi-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Bengali speaker, nor by a clinician who speaks Bengali.
  "bn-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by an Indonesian speaker, nor by a clinician who speaks Indonesian.
  "id-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Japanese speaker, nor by a clinician who speaks Japanese.
  "ja-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Korean speaker, nor by a clinician who speaks Korean.
  "ko-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Swahili speaker, nor by a clinician who speaks Swahili.
  "sw-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Swedish speaker, nor by a clinician who speaks Swedish.
  "sv-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Dutch speaker, nor by a clinician who speaks Dutch.
  "nl-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Vietnamese speaker, nor by a clinician who speaks Vietnamese.
  "vi-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a German speaker, nor by a clinician who speaks German.
  "de-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Portuguese speaker, nor by a clinician who speaks Portuguese.
  "pt-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by an Urdu speaker, nor by a clinician who speaks Urdu.
  "ur-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Danish speaker, nor by a clinician who speaks Danish.
  "da-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by an Italian speaker, nor by a clinician who speaks Italian.
  "it-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Russian speaker, nor by a clinician who speaks Russian.
  "ru-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Machine-written on 2026-12-01. Not read by a Chinese speaker, nor by a clinician who speaks Chinese.
  "zh-001": { written: "machine", reviewed: false, reviewer: null, date: null },
  // Converted from `zh-001` on 2026-12-01 (OpenCC s2twp). Not read by a speaker of Taiwanese Mandarin.
  "zh-tw": { written: "machine", reviewed: false, reviewer: null, date: null },
};

/**
 * Where a region says a thing differently from its language's `-001` table, the words it swaps:
 * each pair is [the base's word, the region's word], applied to every string of the base table.
 * Every other word is the base's (`es-mx` reads `es-001`). Machine-written, not reviewed.
 */
export const REGION_WORDS: Partial<
  Record<Locale, readonly (readonly [string, string])[]>
> = {
  "en-us": [
    ["Postcode", "ZIP code"],
    ["organisation", "organization"],
    ["judgement", "judgment"],
    ["Judgement", "Judgment"],
    ["Cancelled", "Canceled"],
    ["programme", "program"],
  ],
  "pt-pt": [
    ["Eletrônico", "Eletrónico"],
    [
      "A solicitação falhou. Não presuma que ela foi concluída",
      "O pedido falhou. Não presuma que foi concluído",
    ],
    [
      "entre em contato com a pessoa nem com a família",
      "contacte a pessoa nem a família",
    ],
    ["egistr", "egist"],
    ["equipe", "equipa"],
    ["Equipe", "Equipa"],
    ["nesta aba", "neste separador"],
    ["desta aba", "deste separador"],
    ["esta aba", "este separador"],
    ["fechar a aba", "fechar o separador"],
    ["feche a aba", "feche o separador"],
    ["Aceito", "Aceite"],
    ["verificando…", "a verificar…"],
    ["Verificando…", "A verificar…"],
    ["Carregando", "A carregar"],
    ["Entre para continuar.", "Inicie sessão para continuar."],
    ["Entrar", "Iniciar sessão"],
    ["Sair", "Terminar sessão"],
    ["Conectado como", "Sessão iniciada como"],
    ["Continuar conectado", "Manter a sessão iniciada"],
    ["login", "início de sessão"],
    ["aplicativo", "aplicação"],
    ["contato", "contacto"],
    ["Contato", "Contacto"],
    ["Sobrenome", "Apelido"],
    ["sobrenome", "apelido"],
    ["plantão", "serviço"],
    ["aguardando você", "à sua espera"],
    ["aguardando uma pessoa", "à espera de uma pessoa"],
    ["aguardando decisão", "à espera de decisão"],
    ["Aguardando decisão", "À espera de decisão"],
    ["Aguardando uma pessoa", "À espera de uma pessoa"],
    ["aguardando", "à espera"],
    ["Esta linha de cuidado", "Este percurso"],
    ["desta linha de cuidado", "deste percurso"],
    ["da linha de cuidado", "do percurso"],
    ["a linha de cuidado", "o percurso"],
    ["Linha de cuidado", "Percurso"],
    ["linha de cuidado", "percurso"],
    ["Banheiro", "Casa de banho"],
    ["banheiro", "casa de banho"],
    ["Salvar", "Guardar"],
    ["salvá-las", "guardá-las"],
    ["Salvo.", "Guardado."],
    ["Foto salva", "Foto guardada"],
    ["Comunicação salva", "Comunicação guardada"],
    ["Correção salva", "Correção guardada"],
    ["não salvas", "não guardadas"],
    ["estiver salvo", "estiver guardado"],
    ["estava salvo", "estava guardado"],
    ["Arquivo", "Ficheiro"],
    ["arquivo", "ficheiro"],
    ["Baixar", "Transferir"],
    ["Nenhuma tela", "Nenhum ecrã"],
    ["conexão", "ligação"],
    ["configurações", "definições"],
    ["em cartório", "na conservatória"],
    ["o cartório", "a conservatória"],
    ["uma casa de repouso", "um lar"],
    ["Informe ", "Indique "],
    ["Insira", "Introduza"],
    ["O que você insere", "O que introduz"],
  ],
};

const EDITED = new Map<Locale, Strings>();

function swap<T>(value: T, pairs: readonly (readonly [string, string])[]): T {
  if (typeof value === "string") {
    return pairs.reduce(
      (text, [from, to]) => text.split(from).join(to),
      value as string,
    ) as T;
  }
  if (Array.isArray(value)) return value.map((v) => swap(v, pairs)) as T;
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([k, v]) => [k, swap(v, pairs)]),
    ) as T;
  }
  return value;
}

/** The table for `locale`: its own, its language's `-001` table with the region's edits, or English. */
export function strings(locale: Locale | null | undefined): Strings {
  if (!locale) return ENGLISH;
  const own = BY_LOCALE[locale];
  if (own) return own;
  const base = BY_LOCALE[baseLocale(locale)] ?? ENGLISH;
  const pairs = REGION_WORDS[locale];
  if (!pairs) return base;
  let made = EDITED.get(locale);
  if (!made) {
    made = swap(base, pairs);
    EDITED.set(locale, made);
  }
  return made;
}

let source: () => Locale = () => DEFAULT_LOCALE;

/** Say where the current locale comes from (once on the server, once in the browser). */
export function setLocaleSource(read: () => Locale | null | undefined): void {
  source = () => read() ?? DEFAULT_LOCALE;
}

/** The current locale, as the source set by {@link setLocaleSource} reports it. */
export function currentLocale(): Locale {
  return source();
}

/**
 * The first sentence of a text, without its full stop: what must be said where there is no room for the rest. Chinese and
 * Japanese put no space after a full stop.
 */
export const firstSentence = (text: string): string =>
  text.split(/[.।۔]\s|。/)[0] ?? text;

/**
 * `value` (a date, a time, a number with spaces or a unit, a code) as it must be read: left to right. After Arabic
 * letters a browser lays such text out in reversed groups, "943 476 5919" as "5919 476 943" and "1980-03-14" as
 * "14-03-1980" (CQ-74), so in a right-to-left locale it is put between Unicode isolates (U+2066, U+2069). In every
 * other locale, and when empty, it is `value` itself. For showing only: never send or compare the result.
 */
export function ltr(value: string): string {
  return value && isRtl(currentLocale()) ? `\u{2066}${value}\u{2069}` : value;
}

/**
 * The words in the current locale. Each top-level key is a getter, so a read is decided when it
 * happens, not when a module loads: never copy a value from `TEXT` into a module-level constant.
 */
export const TEXT: Strings = Object.defineProperties(
  {},
  Object.fromEntries(
    Object.keys(STRINGS).map((key) => [
      key,
      {
        enumerable: true,
        get: () => strings(source())[key as keyof Strings],
      },
    ]),
  ),
) as Strings;

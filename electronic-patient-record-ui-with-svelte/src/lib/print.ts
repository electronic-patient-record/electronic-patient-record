// A print of a patient's page is recorded (OM-5): the screen tells the service before it prints, and
// the paper says whether that worked. A print is never stopped because it could not be recorded: an
// emergency sheet that will not print is the greater harm.
import { call } from "./api.js";
import { object, text } from "./shape.js";

/** The pages that can be printed, as the service names them. */
export type PrintPage = "record" | "summary" | "emergency";

/** What the paper says about the print: recorded, not recorded, or not known yet. */
export type PrintState =
  | { kind: "none" }
  | { kind: "unknown"; at: string }
  | { kind: "recorded"; at: string }
  | { kind: "not-recorded"; at: string };

/**
 * Tell the service that `page` of this patient's record is being printed, and the `version` of the identity record it
 * shows when one was read. `recorded` with the
 * service's time when it answers 201; otherwise `not-recorded` with the browser's time, never an
 * error that stops the print.
 */
export async function recordPrint(
  patientId: string,
  page: PrintPage,
  version: number | null,
  now: () => Date = () => new Date(),
): Promise<PrintState> {
  const at = now().toISOString();
  try {
    const r = await call(
      "POST",
      `/api/patients/${encodeURIComponent(patientId)}/printed`,
      version === null ? { page } : { page, version },
      undefined,
      { shape: object<{ printed_at: string }>({ printed_at: text }) },
    );
    if (r.status === 201 && r.body) {
      return { kind: "recorded", at: r.body.printed_at };
    }
  } catch {
    // Fall through: a print that could not be recorded still prints, and says so.
  }
  return { kind: "not-recorded", at };
}

/** How long a press of Print waits to hear that the print was recorded (AD-53). */
export const PRINT_WAIT_MS = 2000;

/**
 * `recordPrint`, but no longer waited for than PRINT_WAIT_MS: then "not known". The request goes on, so the print may
 * still be recorded.
 */
export async function recordWithinWait(
  patientId: string,
  page: PrintPage,
  version: number | null,
): Promise<PrintState> {
  const at = new Date().toISOString();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<PrintState>((resolve) => {
    timer = setTimeout(() => resolve({ kind: "unknown", at }), PRINT_WAIT_MS);
  });
  try {
    return await Promise.race([recordPrint(patientId, page, version), late]);
  } finally {
    clearTimeout(timer);
  }
}

/** The words the paper's line is made from, in the reader's language. */
export interface PrintWords {
  printRecorded: string;
  printNotRecorded: string;
  printUnknown: string;
  printBy: string;
}

/**
 * The line on paper: when, whether the print was recorded, and who printed when someone is signed
 * in. `when` is already written in the site's zone. Empty when nothing has been printed.
 */
export function printLine(
  state: PrintState,
  when: string,
  who: string | null,
  words: PrintWords,
): string {
  if (state.kind === "none") return "";
  const base =
    state.kind === "recorded"
      ? words.printRecorded
      : state.kind === "not-recorded"
        ? words.printNotRecorded
        : words.printUnknown;
  const line = base.replace("{when}", when);
  const name = who?.trim();
  return name ? `${line} ${words.printBy.replace("{who}", name)}` : line;
}

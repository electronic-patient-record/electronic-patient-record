// A print of a patient's page is recorded (OM-5): the screen tells the service before it prints, and
// the paper says whether that worked. A print is never stopped because it could not be recorded: an
// emergency sheet that will not print is the greater harm.
import { call } from "./api.js";

/** The pages that can be printed, as the service names them. */
export type PrintPage = "record" | "summary" | "emergency";

/** What the paper says about the print: recorded, not recorded, or not known yet. */
export type PrintState =
  | { kind: "none" }
  | { kind: "unknown"; at: string }
  | { kind: "recorded"; at: string }
  | { kind: "not-recorded"; at: string };

/**
 * Tell the service that `page` of this patient's record is being printed. `recorded` with the
 * service's time when it answers 201; otherwise `not-recorded` with the browser's time, never an
 * error that stops the print.
 */
export async function recordPrint(
  patientId: string,
  page: PrintPage,
  now: () => Date = () => new Date(),
): Promise<PrintState> {
  const at = now().toISOString();
  try {
    const r = await call<{ printed_at?: string }>(
      "POST",
      `/api/patients/${encodeURIComponent(patientId)}/printed`,
      { page },
    );
    if (r.status === 201 && typeof r.body?.printed_at === "string") {
      return { kind: "recorded", at: r.body.printed_at };
    }
  } catch {
    // Fall through: a print that could not be recorded still prints, and says so.
  }
  return { kind: "not-recorded", at };
}

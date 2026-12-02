// The one place that reads the plain-HTTP cookie opt-in (CQ-40), so every route decides alike.
import * as env from "$app/env/private";
import { insecureCookieOptIn } from "./security-headers.js";

/** Throws when the opt-in is set outside `local`; call it at boot. */
export function insecureCookieAllowed(): boolean {
  return insecureCookieOptIn(
    env.EPR_ENVIRONMENT,
    env.EPR_ALLOW_INSECURE_COOKIE,
  );
}

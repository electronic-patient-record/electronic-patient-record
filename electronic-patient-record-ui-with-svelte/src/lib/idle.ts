// The idle-session warning (CQ-8). The BFF ends a session after `EPR_SESSION_IDLE_SECONDS` without
// activity; background looks (the patient page's minute poll) do not count. The page keeps its own
// note of the last request that did count, and the other tabs of this browser, which share the session, tell it of
// theirs (RV-2). It can only be older than the server's, so the warning comes early, never late.

/** How long before the idle limit the warning shows. */
export const WARN_SECONDS = 120;

let lastActivity = Date.now();
let tell: ((at: number) => void) | null = null;
let tellOut: (() => void) | null = null;

/** Record that a request which counts as activity was just made. */
export function noteActivity(now = Date.now()): void {
  lastActivity = now;
  tell?.(now);
}

/** Sent to the other tabs when this one signs out (AD-47). */
const SIGNED_OUT = "signed-out";

/** What a tab needs to hear the others and be heard: a `BroadcastChannel`. A time or a sign-out is sent; nothing is kept. */
export interface ActivityChannel {
  postMessage(message: number | typeof SIGNED_OUT): void;
  onmessage: ((event: MessageEvent) => void) | null;
  close(): void;
}

/** Tell the other tabs that this one is signing out. */
export function noteSignOut(): void {
  tellOut?.();
}

/**
 * Share activity with the other tabs until the returned function is called. Once `ended` says that this tab has closed
 * its page, another tab's activity does not open it again: somebody else may have signed in there.
 */
export function shareActivity(
  channel: ActivityChannel,
  ended: () => boolean,
  signedOut: () => void = () => {},
): () => void {
  const post = (at: number) => channel.postMessage(at);
  const postOut = () => channel.postMessage(SIGNED_OUT);
  tell = post;
  tellOut = postOut;
  channel.onmessage = ({ data }: MessageEvent) => {
    if (data === SIGNED_OUT) return signedOut();
    if (typeof data !== "number" || !(data > lastActivity)) return;
    if (data <= Date.now() && !ended()) lastActivity = data;
  };
  // The page was just loaded, which the server counts.
  post(lastActivity);
  return () => {
    if (tell === post) tell = null;
    if (tellOut === postOut) tellOut = null;
    channel.close();
  };
}

export function lastActivityAt(): number {
  return lastActivity;
}

/**
 * Whole minutes left before the session ends for inactivity (at least 1 while any time is left,
 * 0 once it is up), or null when no warning is due or sign-in is off.
 */
export function idleWarning(
  nowMs: number,
  lastMs: number,
  idleSeconds: number | null,
): number | null {
  if (idleSeconds === null) return null;
  const left = idleSeconds - (nowMs - lastMs) / 1000;
  if (left > WARN_SECONDS) return null;
  if (left <= 0) return 0;
  return Math.max(1, Math.ceil(left / 60));
}

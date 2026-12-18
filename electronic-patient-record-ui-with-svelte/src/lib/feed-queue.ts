// The work queue for refused HL7 messages (service `feed_queue.rs`): the API's entries as text.
import {
  object,
  list,
  text,
  count,
  flag,
  word,
  maybe,
  type Shape,
} from "./shape.js";
import { read } from "./api.js";
import { siteWhenText } from "./access-log.js";
import { TEXT } from "./i18n.js";

export type Resolution = {
  resolved_by: string;
  resolved_at: string;
  outcome: "handled" | "dismissed";
  reason: string;
};

export type Refusal = {
  id: string;
  received_at: string;
  agent: string;
  peer: string | null;
  event: string;
  control_id: string;
  kind: "unsupported" | "conflict";
  reasons: string[];
  message?: string | null;
  resolution: Resolution | null;
};

export const OUTCOMES = ["handled", "dismissed"] as const;
export type Outcome = (typeof OUTCOMES)[number];

/**
 * Whether a control id is the service's fingerprint of one (IH-3: `sha256:…`, or a keyed tag such as `d1.k1:…`) rather
 * than the sender's own id. A fingerprint means nothing to a person; the sender's id is in the message itself.
 */
export function isFingerprint(controlId: string): boolean {
  return (
    /^sha256:[0-9a-f]{16,}$/.test(controlId) ||
    /^[a-z0-9]+\.[A-Za-z0-9_-]+:[A-Za-z0-9+/=_-]{16,}$/.test(controlId)
  );
}

/**
 * "A08 · message M-1 · received 2026-10-21 09:00 UTC": which message, from the sender's own ids. An entry from 2026-11-17
 * on keeps only a fingerprint of the id, so its headline leaves the id out.
 */
export function headline(r: Refusal, siteZone?: string): string {
  const id = isFingerprint(r.control_id)
    ? ""
    : ` · ${TEXT.feedControl} ${r.control_id}`;
  return `${r.event}${id} · ${TEXT.feedReceived} ${siteWhenText(r.received_at, siteZone)}`;
}

/** The message as a person reads it: HL7 separates segments with a carriage return, shown as lines. */
export function readable(message: string): string {
  return message.replace(/\r\n|\r/g, "\n").trimEnd();
}

/** The body of a resolve request; null while the reason is blank, which the API would refuse. */
export function resolveBody(
  outcome: Outcome,
  reason: string,
): { outcome: Outcome; reason: string } | null {
  const text = reason.trim();
  return text ? { outcome, reason: text } : null;
}

const REFUSAL = object<Refusal>({
  id: text,
  received_at: text,
  agent: text,
  peer: maybe(text) as Shape<string | null>,
  event: text,
  control_id: text,
  kind: word<Refusal["kind"]>("unsupported", "conflict"),
  reasons: list(text),
  message: maybe(text),
  resolution: maybe(
    object<Resolution>({
      resolved_by: text,
      resolved_at: text,
      outcome: word<Outcome>("handled", "dismissed"),
      reason: text,
    }),
  ) as Shape<Resolution | null>,
});
export type RefusalList = {
  refusals: Refusal[];
  limit: number;
  more?: boolean;
  site_time_zone?: string;
};
export const loadFeedRefusals = () =>
  read(
    "/api/feed/refusals",
    object<RefusalList>({
      refusals: list(REFUSAL),
      limit: count,
      more: maybe(flag),
      site_time_zone: maybe(text),
    }),
  );
/** One, with its message. */
export const loadFeedRefusal = (id: string) =>
  read(`/api/feed/refusals/${id}`, REFUSAL);

// Break-the-glass grants that nobody has reviewed yet (RF-6, PI-10), as the API sends them.
import { read } from "./api.js";
import {
  count,
  flag,
  list,
  maybe,
  object,
  text,
  word,
  type Shape,
} from "./shape.js";

export type Grant = {
  id: string;
  patient_id: string;
  subject: string;
  reason: string;
  /** The opener's answers. Null for a grant opened before they were asked; absent from an older API. */
  emergency?: {
    threat: "life" | "limb" | "neither" | "not-known";
    time_to_harm: "minutes" | "hours" | "days" | "not-known";
    can_be_asked: "yes" | "no" | "not-known";
    asked_and_said: string | null;
  } | null;
  granted_at: string;
  expires_at: string;
  /** Unreviewed for longer than the service's limit. Absent from an older API: not overdue. */
  overdue?: boolean;
  /** A drill or test record, not a real patient (EC-10). Absent from an older API. */
  drill?: boolean;
};
export type GrantList = {
  grants: Grant[];
  limit?: number;
  more?: boolean;
  site_time_zone?: string;
};
type Emergency = NonNullable<Grant["emergency"]>;

const GRANTS = object<GrantList>({
  grants: list(
    object<Grant>({
      id: text,
      patient_id: text,
      subject: text,
      reason: text,
      emergency: maybe(
        object<Emergency>({
          threat: word<Emergency["threat"]>(
            "life",
            "limb",
            "neither",
            "not-known",
          ),
          time_to_harm: word<Emergency["time_to_harm"]>(
            "minutes",
            "hours",
            "days",
            "not-known",
          ),
          can_be_asked: word<Emergency["can_be_asked"]>(
            "yes",
            "no",
            "not-known",
          ),
          asked_and_said: maybe(text) as Shape<string | null>,
        }),
      ),
      granted_at: text,
      expires_at: text,
      overdue: maybe(flag),
      drill: maybe(flag),
    }),
  ),
  limit: maybe(count),
  more: maybe(flag),
  site_time_zone: maybe(text),
});
export const loadUnreviewed = () => read("/api/break-glass/reviews", GRANTS);

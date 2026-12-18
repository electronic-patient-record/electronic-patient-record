// How many refused HL7 messages wait, shown in the navigation on the admin pages only. Each fetch is
// an audited search of the queue on the server, so it is not made on other pages, and a role that
// may not see the queue (any status but 200) shows nothing.
import { read } from "./api.js";
import { count, object } from "./shape.js";

const OPEN = object<{ open: number }>({ open: count });
/** How many wait, or null when that is not known: any status but 200, or an answer that is no count. */
async function openCount(path: string): Promise<number | null> {
  const res = await read(path, OPEN);
  return res.status === 200 ? res.body.open : null;
}

/**
 * Whether the refused-message count is fetched on this path: the queue itself and a patient's access
 * page. Not the emergency-access review page, which is the auditor's: the auditor's role is refused the
 * count, and every refusal is an audit row.
 */
export function isAdminPage(pathname: string): boolean {
  return (
    /\/admin\/feed\/?$/.test(pathname) ||
    /\/admin\/referral-queue\/?$/.test(pathname) ||
    /\/patients\/[^/]+\/access\/?$/.test(pathname)
  );
}

export const feedCount = $state<{ open: number | null }>({ open: null });

export async function refreshFeedCount(): Promise<void> {
  feedCount.open = await openCount("/api/feed/refusals/count");
}

// How many inbound referral messages wait unmatched (PC-2). Same rules as the feed count: admin pages only,
// and a role that may not see the queue (any status but 200) shows nothing.
export const referralQueueCount = $state<{ open: number | null }>({
  open: null,
});

export async function refreshReferralQueueCount(): Promise<void> {
  referralQueueCount.open = await openCount("/api/referral-queue/count");
}

/** Whether the referral-reply count is fetched on this path: the list itself and a patient's record, where a
 *  clinician works. A role that may not have a worklist makes one audited refusal per load there. */
export function isWorklistPage(pathname: string): boolean {
  return (
    /\/referrals\/?$/.test(pathname) ||
    /\/patients\/(?!new\/?$|compare\/?$)[^/]+\/?$/.test(pathname)
  );
}

/** Whether the count of death reports is fetched on this path: wherever staff start and where they work. A role
 *  that may not see the list makes one audited refusal per load there. */
export function isDeathReportsPage(pathname: string): boolean {
  return (
    /\/death-reports\/?$/.test(pathname) ||
    /\/patients\/?$/.test(pathname) ||
    /^(\/[a-z]{2,3}(-[A-Za-z0-9]+)*)?\/?$/.test(pathname) ||
    /\/patients\/(?!new\/?$|compare\/?$)[^/]+\/?$/.test(pathname)
  );
}

// How many reports of a death wait for a person (H-046, OQ-BV4). Any status but 200 shows nothing.
export const deathReportsCount = $state<{ open: number | null }>({
  open: null,
});

export async function refreshDeathReportsCount(): Promise<void> {
  deathReportsCount.open = await openCount("/api/death-reports/count");
}

// How many of this person's referrals have an answer they have not seen (H-044). Any status but 200 shows nothing.
export const worklistCount = $state<{ open: number | null }>({ open: null });

export async function refreshWorklistCount(): Promise<void> {
  worklistCount.open = await openCount("/api/referrals/worklist/count");
}

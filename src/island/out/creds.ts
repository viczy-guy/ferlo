/**
 * A bot found a credential (21/12): what was not seen before comes out of
 * the small island, said by the bot's kid: where and what kind, never the
 * value. What was seen is kept in the island's storage by key only (a note's
 * path and kind, an alert's id). No imports but types: `scripts/check-out.mjs`
 * runs `sift` in Node.
 */

import type { JiraAlert, NoteListed, NoteSecret } from "../../shared/ipc";

export interface Found {
  bot: "obs" | "jira";
  key: string;
  kind: NoteSecret["kind"];
  critical: boolean;
  /** A note's or a page's title, a card's key. */
  where: string;
  place: "note" | "page" | "card";
  /** Several came at once: told in one balloon, how many. */
  count?: number;
}

/** The keys kept, the newest. */
export const MAX_SEEN = 2_000;

export const fromNotes = (notes: readonly NoteListed[]): Found[] =>
  notes.flatMap((note): Found[] => (note.credential ? [{ bot: "obs", key: `${note.path}\n${note.credential.kind}`, kind: note.credential.kind, critical: note.credential.critical, where: note.title, place: "note" }] : []));

/** The ones you have not said you changed. */
export const fromAlerts = (alerts: readonly JiraAlert[]): Found[] =>
  alerts.filter((alert) => !alert.done).map((alert): Found => ({ bot: "jira", key: alert.id, kind: alert.kind, critical: alert.critical, where: alert.page ? alert.title : alert.key ?? alert.title, place: alert.page ? "page" : "card" }));

/**
 * What was not seen before, and the keys seen now. Several at once (the very
 * first look, `seen` null, finds the whole vault) are one balloon, never a
 * flood: critical if any is.
 */
export function sift(found: readonly Found[], seen: readonly string[] | null): { fresh: Found[]; seen: string[] } {
  const known = new Set(seen ?? []);
  const fresh = found.filter((one) => !known.has(one.key));
  const keys = [...new Set([...(seen ?? []), ...found.map((one) => one.key)])].slice(-MAX_SEEN);
  const [first] = fresh;
  if (!first || fresh.length === 1) return { fresh, seen: keys };
  return { fresh: [{ ...first, critical: fresh.some((one) => one.critical), count: fresh.length }], seen: keys };
}

const STORE = { obs: "ferlo.creds.obs", jira: "ferlo.creds.jira" } as const;

/** The island's own storage: what is new from this look, the seen keys written back. */
export function siftSeen(bot: Found["bot"], found: readonly Found[]): Found[] {
  let seen: string[] | null = null;
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORE[bot]) ?? "null");
    seen = Array.isArray(kept) ? kept.filter((key): key is string => typeof key === "string") : null;
  } catch {
    // Unreadable: as on the first look, at most one balloon.
  }
  const sifted = sift(found, seen);
  try {
    localStorage.setItem(STORE[bot], JSON.stringify(sifted.seen));
  } catch {
    // Kept for this run only.
  }
  return sifted.fresh;
}

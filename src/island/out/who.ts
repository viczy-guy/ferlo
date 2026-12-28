/**
 * Who comes out of the island to say it (19/12): the conversation's own
 * critter for what one conversation tells (it ended, it waits for you), the
 * mascot for the rest (GitHub, Atlantis, several at once). No imports but
 * types: `scripts/check-out.mjs` runs it in Node.
 */

import type { SessionKey } from "../../shared/ipc";

/** The mascot, or the conversation by its key (`agent/session`). */
export type Teller = { kind: "mascot" } | { kind: "chat"; key: string };

/** A notice as far as this goes: the session it is about, if any. */
interface Told {
  session?: { key: SessionKey };
}

const keyOf = (key: SessionKey): string => `${key.agent}/${key.session_id}`;

/** The one who tells these notices: a conversation alone tells its own; any mix, the mascot. */
export function teller(notices: readonly Told[]): Teller {
  const [one, ...more] = notices;
  return one?.session && more.length === 0 ? { kind: "chat", key: keyOf(one.session.key) } : { kind: "mascot" };
}

/** The same teller: drawn again, it does not come out again. */
export const sameTeller = (a: Teller | null, b: Teller | null): boolean =>
  a?.kind === b?.kind && (a?.kind !== "chat" || (b?.kind === "chat" && a.key === b.key));

/** The mascot was out and is not now: it goes back into the island, once. */
export const mascotBack = (before: Teller | null, now: Teller | null): boolean => before?.kind === "mascot" && now?.kind !== "mascot";

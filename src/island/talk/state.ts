import type { TalkListed } from "../../shared/ipc";
import type { Talk } from "./talk";

export const fresh = (): Talk => ({ id: Date.now(), turns: [], sent: "[]", saved: "[]", gone: false, busy: 0 });
export const state = {
  /** The open conversation. */
  chat: fresh(),
  /** The earlier ones, the newest first; `null` until read. */
  listed: null as TalkListed[] | null,
  /** "Conversas" open in place of the thread. */
  listing: false,
  /** The last save failed: said under the conversation. */
  failed: false,
  redraw: (): void => undefined,
  /** The thread stays at its last message until you scroll up; then where you left it. */
  pinned: true,
  scrolled: 0,
  /** Opening one, or "Nova conversa": the last asked is the one that opens. */
  opening: 0,
};

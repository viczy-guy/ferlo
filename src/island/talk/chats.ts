/**
 * A list of conversations kept on this computer (23/12): Ferlo's, the
 * JiraBot's and the ObsidianBot's, each row opening one, with its ☆ (it does
 * not go by itself) and its 🗑. Rust keeps them (`cortex_core::kept`).
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { waited } from "../github/reviews";
import { keepFocus } from "../history/history";

export interface ChatRow {
  id: number;
  title: string;
  at_ms: number;
  star: boolean;
  /** The one open now. */
  on: boolean;
  /** Why it cannot be opened nor deleted now. */
  stuck?: string;
  open: () => void;
  setStar: (on: boolean) => void;
  remove: () => void;
}

function act(glyph: string, words: string, title: string, key: string, go: () => void): HTMLButtonElement {
  const node = keepFocus(button("out-x peek-chats-x", glyph, go), key);
  node.title = words;
  node.setAttribute("aria-label", `${words}: ${title}`);
  return node;
}

/** `who` names the list, for the keys to stay where they were. */
export function chatList(who: string, rows: ChatRow[]): HTMLElement {
  const list = el("ul", "peek-chats");
  for (const one of rows) {
    const row = el("li", `peek-chats-row${one.on ? " on" : ""}`);
    const open = keepFocus(button("peek-chats-open", "", one.open), `${who} chat ${one.id}`);
    if (one.on) open.setAttribute("aria-current", "true");
    open.append(el("span", undefined, one.title), el("small", undefined, waited(new Date(one.at_ms).toISOString())));
    const star = act(one.star ? "★" : "☆", t(one.star ? "chats.unstar" : "chats.star"), one.title, `${who} star ${one.id}`, () => one.setStar(!one.star));
    star.classList.toggle("on", one.star);
    star.setAttribute("aria-pressed", String(one.star));
    const bin = act("🗑", t("talk.chats.delete"), one.title, `${who} delete ${one.id}`, one.remove);
    if (one.stuck !== undefined) {
      open.disabled = bin.disabled = true;
      open.title = bin.title = one.stuck;
    }
    row.append(open, star, bin);
    list.append(row);
  }
  return list;
}

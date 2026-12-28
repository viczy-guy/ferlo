/**
 * A conversation's helpers (#257). Each is a sticker: the mascot picked in
 * Settings, small, in a color fixed by the helper's name. They stick to
 * their agent's icon on the closed island, list under the conversation in
 * the Agents tab, and show on the card a helper asks with.
 */

import { el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { HelperView, SessionView } from "../../shared/ipc";
import { type Mascot, mascotSvg } from "../../shared/mascots";

/** The helper colors in `tokens.css`. None is amber or red: on the island those mean "waits for you" and "failed". */
const HUES = 6;

/** One color per name, the same every time. */
export function helperHue(name: string): number {
  let hash = 7;
  for (const char of name) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return hash % HUES;
}

/** A helper's sticker. With no mascot, the name's first letter. */
export function sticker(name: string, mascot: Mascot, done = false): HTMLElement {
  const node = el("span", `helper-sticker helper-c${helperHue(name)}${done ? " helper-done" : ""}`);
  node.setAttribute("aria-hidden", "true");
  node.append(mascotSvg(mascot, "helper-mascot") ?? el("span", "helper-initial", [...name][0]?.toUpperCase() ?? "?"));
  return node;
}

export const busyHelpers = (session: SessionView): HelperView[] => session.helpers.filter((helper) => helper.finished_ms === null);

/** "waiting on 2 helpers": what a conversation that stopped says while its helpers still work. */
export function waitingOn(session: SessionView): string | null {
  const left = busyHelpers(session).length;
  return session.stopped && left > 0 ? t("helpers.waiting", left) : null;
}


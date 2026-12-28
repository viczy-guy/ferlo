/**
 * Out of the island (19/12): who tells something comes out under it, says it
 * in a bubble of its color, and goes back once it is said. The mascot for
 * Ferlo's own notices, a conversation's critter for its own (who.ts). View
 * helpers only.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";

/** Who, beside its bubble in `color`; `fresh`, it comes out now; `more`, how many wait their turn; a click on it, `go`; its × or Esc, `ignore`. */
export function outBalloon(who: Element, parts: HTMLElement[], color: string, fresh: boolean, more: number, go: () => void, ignore: () => void): HTMLElement {
  const node = el("div", `out-balloon${fresh ? " out-balloon--new" : ""}`);
  node.style.setProperty("--out", color);
  const bubble = el("div", "out-bubble");
  bubble.append(...parts);
  if (more > 0) bubble.append(el("span", "out-more", t("out.more", more)));
  // Not now (20/12): back into the island without opening anything; what it tells stays where it is.
  const off = button("out-x", "×", ignore);
  off.title = t("out.ignore");
  off.setAttribute("aria-label", t("out.ignore"));
  bubble.append(off);
  node.append(seat(who), bubble);
  // Its own click: its place, not the island's, nor a poke for the mascot out here. A button to the keys and to a screen reader.
  node.setAttribute("role", "button");
  node.tabIndex = 0;
  node.addEventListener("click", (event) => {
    event.stopPropagation();
    go();
  });
  node.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      ignore();
      return;
    }
    if (event.target !== node || (event.key !== "Enter" && event.key !== " ")) return;
    event.preventDefault();
    event.stopPropagation();
    go();
  });
  return node;
}

/** A conversation's card (an approval, a question): its critter out beside it, the card as it is; its × or Esc, `ignore`: back into the island, still waiting. */
export function outCard(who: Element, card: HTMLElement, fresh: boolean, ignore: () => void): HTMLElement {
  const node = el("div", `out-balloon out-card${fresh ? " out-balloon--new" : ""}`);
  const off = button("out-x out-x--card", "×", ignore);
  off.title = t("out.later");
  off.setAttribute("aria-label", t("out.later"));
  node.append(seat(who), card, off);
  node.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    ignore();
  });
  return node;
}

/** Where the mascot sits while it is out: its room kept, so the island does not move. */
export function mascotGap(width: number): HTMLElement {
  const node = el("span", "mascot-gap");
  node.style.setProperty("--gap-w", `${width}px`);
  node.setAttribute("aria-hidden", "true");
  return node;
}

function seat(who: Element): HTMLElement {
  const node = el("span", "out-who");
  node.append(who);
  return node;
}

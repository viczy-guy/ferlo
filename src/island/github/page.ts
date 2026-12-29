/**
 * The GitHub section's page (#324), laid out and colored as GitHub's own:
 * the bar with where you are, and what it shows under it.
 */

import { button, el } from "../../shared/dom";
import type { Checks, PullCheck } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { since, timer } from "../atlantis/atlantis";
import { keepFocus } from "../history/history";
import { GITHUB, glyph } from "../side/side";

/** GitHub's own icons (Octicons, MIT). */
const ICONS = {
  mark: GITHUB,
  pull: "M1.5 3.25a2.25 2.25 0 1 1 3 2.122v5.256a2.251 2.251 0 1 1-1.5 0V5.372A2.25 2.25 0 0 1 1.5 3.25Zm5.677-.177L9.573.677A.25.25 0 0 1 10 .854V2.5h1A2.5 2.5 0 0 1 13.5 5v5.628a2.251 2.251 0 1 1-1.5 0V5a1 1 0 0 0-1-1h-1v1.646a.25.25 0 0 1-.427.177L7.177 3.427a.25.25 0 0 1 0-.354ZM3.75 2.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm0 9.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm8.25.75a.75.75 0 1 0 1.5 0 .75.75 0 0 0-1.5 0Z",
  merge: "M5.45 5.154A4.25 4.25 0 0 0 9.25 7.5h1.378a2.251 2.251 0 1 1 0 1.5H9.25A5.734 5.734 0 0 1 5 7.123v3.505a2.25 2.25 0 1 1-1.5 0V5.372a2.25 2.25 0 1 1 1.95-.218ZM4.25 13.5a.75.75 0 1 0 0-1.5.75.75 0 0 0 0 1.5Zm8.5-4.5a.75.75 0 1 0 0-1.5.75.75 0 0 0 0 1.5ZM5 3.25a.75.75 0 1 0 0 .005V3.25Z",
  passing: "M8 16A8 8 0 1 1 8 0a8 8 0 0 1 0 16Zm3.78-9.72a.751.751 0 0 0-.018-1.042.751.751 0 0 0-1.042-.018L6.75 9.19 5.28 7.72a.751.751 0 0 0-1.042.018.751.751 0 0 0-.018 1.042l2 2a.75.75 0 0 0 1.06 0Z",
  failing: "M2.343 13.657A8 8 0 1 1 13.658 2.343 8 8 0 0 1 2.343 13.657ZM6.03 4.97a.751.751 0 0 0-1.042.018.751.751 0 0 0-.018 1.042L6.94 8 4.97 9.97a.749.749 0 0 0 .326 1.275.749.749 0 0 0 .734-.215L8 9.06l1.97 1.97a.749.749 0 0 0 1.275-.326.749.749 0 0 0-.215-.734L9.06 8l1.97-1.97a.749.749 0 0 0-.326-1.275.749.749 0 0 0-.734.215L8 6.94Z",
  pending: "M8 4a4 4 0 1 1 0 8 4 4 0 0 1 0-8Z",
  skip: "M8 0a8 8 0 1 1 0 16A8 8 0 0 1 8 0ZM1.5 8a6.5 6.5 0 1 0 13 0 6.5 6.5 0 0 0-13 0Zm9.78-2.22-5.5 5.5a.749.749 0 0 1-1.275-.326.749.749 0 0 1 .215-.734l5.5-5.5a.751.751 0 0 1 1.042.018.751.751 0 0 1 .018 1.042Z",
  dir: "M1.75 2.5h4.2l1.6 1.6h6.7c.55 0 1 .45 1 1v7.4c0 .55-.45 1-1 1H1.75c-.55 0-1-.45-1-1v-9c0-.55.45-1 1-1z",
  file: "M3.75 1.5a.25.25 0 0 0-.25.25v12.5c0 .14.11.25.25.25h8.5a.25.25 0 0 0 .25-.25V5.1L8.9 1.5zM2 1.75C2 .78 2.78 0 3.75 0h5.6L14 4.65v9.6A1.75 1.75 0 0 1 12.25 16h-8.5A1.75 1.75 0 0 1 2 14.25z",
} as const;

export function ghIcon(id: keyof typeof ICONS, tone = ""): SVGSVGElement {
  const icon = glyph(ICONS[id]);
  icon.setAttribute("class", `gh-icon${tone && ` gh-${tone}`}`);
  return icon;
}

const STATES = { passing: "gh.passed", failing: "gh.didFail", pending: "gh.running" } as const;

/** A check's or a commit's state, as GitHub signs it, named for a screen reader; none, nothing. */
export function stateSign(state: Checks): SVGSVGElement[] {
  if (state === "none") return [];
  const icon = ghIcon(state, state);
  icon.removeAttribute("aria-hidden");
  icon.setAttribute("role", "img");
  icon.setAttribute("aria-label", t(STATES[state]));
  return [icon];
}

type Stands = Pick<PullCheck, "state" | "waiting" | "odd" | "started" | "ended">;

/** "running", "in the queue", "passed": where a check, a run or a step stands. */
export const standWords = ({ state, waiting, odd }: Stands): string => t(odd ? `gh.${odd}` : waiting ? "gh.queued" : state === "none" ? "gh.passed" : STATES[state]);

/** Its sign: a ring turning while it runs, still while it waits. */
export function standSign(one: Stands): Element {
  const sign = one.state === "pending" ? el("span", one.waiting ? "gh-queue" : "gh-spin") : ghIcon(one.odd ? "skip" : one.state === "failing" ? "failing" : "passing", one.odd ? "dim" : one.state === "failing" ? "failing" : "passing");
  sign.removeAttribute("aria-hidden");
  sign.setAttribute("role", "img");
  sign.setAttribute("aria-label", standWords(one));
  return sign;
}

/** "2:05": how long it took, or a clock while it runs; none before it starts. */
export function standClock({ state, waiting, odd, started, ended }: Stands): HTMLElement[] {
  if (!started || waiting || odd === "skipped") return [];
  if (state === "pending") return [timer(started)];
  return ended ? [el("small", "gh-took", since(started, Date.parse(ended)))] : [];
}

/** GitHub's bar of tabs. */
export function ghTabs<T extends string>(label: string, key: string, all: [T, string, (number | null)?][], on: T, go: (id: T) => void): HTMLElement {
  const bar = el("nav", "gh-nav");
  bar.setAttribute("aria-label", label);
  for (const [id, name, count] of all) {
    const node = keepFocus(button(`gh-tab${on === id ? " on" : ""}`, name, () => go(id)), `${key} ${id}`);
    if (on === id) node.setAttribute("aria-current", "page");
    if (count !== null && count !== undefined) node.append(el("span", "gh-count", String(count)));
    bar.append(node);
  }
  return bar;
}

/** Lines in and out: "+12 −3". */
export function sizeWords(added: number, removed: number): HTMLElement {
  const node = el("span", "gh-size");
  node.append(el("i", "gh-passing", `+${added}`), " ", el("i", "gh-failing", `−${removed}`));
  return node;
}

/** A box with its head, as GitHub draws a list. */
export function ghBox(head: (Node | string)[], ...rows: Node[]): HTMLElement {
  const box = el("section", "gh-box");
  const top = el("div", "gh-boxhead");
  top.append(...head);
  box.append(top, ...rows);
  return box;
}

export interface GhPage {
  /** Where its scroll is kept across redraws; one page's, never another's. */
  key: string;
  /** "loja/site"; without one, every repository. */
  repo?: string;
  /** The way out of it, before its name. */
  back?: HTMLElement;
  /** At the end of the bar. */
  buttons: HTMLElement[];
  body: Node[];
  /** Its parts scroll, each on its own. */
  still?: boolean;
  /** Back to it, it is where it was left. */
  stays?: boolean;
}

/** Where each list was left: back from a pull request, say, it is there again. */
const left = new Map<string, number>();

export function ghPage({ key, repo, back, buttons, body, still, stays }: GhPage): HTMLElement {
  const page = el("div", "gh");
  const top = el("header", "gh-top");
  const where = el("h2", "gh-where");
  if (repo) {
    const [owner = "", name = ""] = repo.split("/");
    where.append(`${owner} `, el("i", "gh-dim", "/"), " ", el("b", undefined, name));
  } else where.append(el("b", undefined, "GitHub"));
  top.append(ghIcon("mark"), ...(back ? [back] : []), where, el("span", "gh-grow"), ...buttons);
  const inside = el("div", `gh-body${still ? " gh-body--still" : ""}`);
  inside.dataset.scroll = key;
  inside.append(...body);
  if (stays) {
    const at = left.get(key) ?? 0;
    // A redraw of its own puts it back itself.
    queueMicrotask(() => {
      if (inside.scrollTop === 0) inside.scrollTop = at;
    });
    inside.addEventListener("scroll", () => {
      if (inside.isConnected) left.set(key, inside.scrollTop);
    });
  }
  page.append(top, inside);
  return page;
}

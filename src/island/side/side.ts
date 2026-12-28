/**
 * The open island's sidebar: its sections, each with what it holds, and the
 * line that drags it wider or down to its icons. The sections are in the
 * order you dragged them (20/12), Settings and the music at the end of the
 * list, after the room left (21/12); only what is not used is left out (no
 * GitHub, no PRs).
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type IslandTab } from "../../shared/ipc";
import { aim, keepPace, type Layered, layeredMascot } from "../../shared/mascot-layers";
import type { Mascot } from "../../shared/mascots";
import { FLASK } from "../../shared/ui/kit";
import { keepFocus } from "../history/history";
import { atlantisIcon, type Tone } from "../notch";
import { inOrder } from "./order";
import { savedOrder, sortable, sorting } from "./sort";
import { SIDE_MAX, SIDE_MIN, SIDE_NORMAL, sideKey, sideWidth } from "./width";

/** "notices" is Home: the name it has in the saved preferences and in What's new. */
export type Section = IslandTab | "tasks" | "notes" | "jira" | "terminal" | "cleanup" | "catalog" | "sheets" | "flows" | "rooms" | "music" | "settings" | "ferlo";

export interface SideItem {
  id: Section;
  /** How many it holds; in color when they wait for you. */
  count?: number;
  tone?: Tone;
  /** Said in place of a count: a size. */
  say?: string;
  /** Something of it runs now: a green dot. */
  live?: boolean;
  /** What it holds, under its name: the agents' guides (19/12). Not when only icons show. */
  under?: HTMLElement;
  /** ▾ / ▸ beside its name: what it holds shown or folded away (20/12). */
  fold?: { open: boolean; toggle: () => void };
}

export interface Side {
  mascot: Element;
  /** A click on it or on Ferlo's name: his page (23/12). */
  touch: () => void;
  /** The bulb beside his name: a suggestion. */
  suggest: () => void;
  /** Beside the mascot, under the name: what waits and who works. */
  status: HTMLElement;
  home: SideItem;
  /** The test build's own, over the rest; none in the main one. */
  fresh: SideItem[];
  /** Under Home, before the work's title: Tasks and Notes (21/12). */
  top: SideItem[];
  work: SideItem[];
  tools: SideItem[];
  /** What plays, over Settings. */
  foot: HTMLElement | null;
  shown: Section;
  width: number;
  /** At a side of the screen, only its icons: no line to drag. */
  fixed: boolean;
  pick: (section: Section) => void;
  /** The line let go: what came meanwhile is drawn. */
  dropped: () => void;
}

const SVG = "http://www.w3.org/2000/svg";
/** On the 16-point grid of the island's icons. */
const GLYPHS = {
  notices: "M2.8 7.2L8 3l5.2 4.2V13H9.6V9.8H6.4V13H2.8z",
  agents: "M4 3h8a1.5 1.5 0 0 1 1.5 1.5v5A1.5 1.5 0 0 1 12 11H8l-3 2.5V11H4a1.5 1.5 0 0 1-1.5-1.5v-5A1.5 1.5 0 0 1 4 3zM5.5 7h.01M8 7h.01M10.5 7h.01",
  tasks: "M5.4 8.2l1.8 1.8 3.4-3.6M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 0 0 0-11z",
  notes: "M4.5 6.2a1.7 1.7 0 1 0 0-3.4a1.7 1.7 0 0 0 0 3.4zM11.5 7.2a1.7 1.7 0 1 0 0-3.4a1.7 1.7 0 0 0 0 3.4zM6.5 13.2a1.7 1.7 0 1 0 0-3.4a1.7 1.7 0 0 0 0 3.4zM6 4.8l3.9.7M5 6.1l1 3.7M10.6 6.9l-3 3.3",
  jira: "M3.7 4h8.6a1.2 1.2 0 0 1 1.2 1.2v1.5a1.3 1.3 0 0 0 0 2.6v1.5a1.2 1.2 0 0 1-1.2 1.2H3.7a1.2 1.2 0 0 1-1.2-1.2V9.3a1.3 1.3 0 0 0 0-2.6V5.2A1.2 1.2 0 0 1 3.7 4zM9.9 4.2v1.4M9.9 7.3v1.4M9.9 10.4v1.4",
  terminal: "M3.8 3h8.4a1.3 1.3 0 0 1 1.3 1.3v7.4a1.3 1.3 0 0 1-1.3 1.3H3.8a1.3 1.3 0 0 1-1.3-1.3V4.3A1.3 1.3 0 0 1 3.8 3zM5 6.4l1.8 1.7L5 9.8M8.6 10h2.6",
  cleanup: "M8 2v3M8 11v3M2 8h3M11 8h3M3.8 3.8l2.1 2.1M10.1 10.1l2.1 2.1M12.2 3.8l-2.1 2.1M5.9 10.1l-2.1 2.1",
  catalog: "M3 2.8h3.6v3.6H3zM9.4 2.8H13v3.6H9.4zM3 9.6h3.6v3.6H3zM11.2 9.4v4M9.2 11.4h4",
  sheets: "M4.2 2.6h7.6a1.2 1.2 0 0 1 1.2 1.2v8.4a1.2 1.2 0 0 1-1.2 1.2H4.2A1.2 1.2 0 0 1 3 12.2V3.8a1.2 1.2 0 0 1 1.2-1.2zM8 8a1.6 1.6 0 1 0 0-3.2A1.6 1.6 0 0 0 8 8zM5.4 11.2c.3-1.2 1.3-1.8 2.6-1.8s2.3.6 2.6 1.8",
  flows: "M2.6 3h3.6v3.2H2.6zM9.8 3h3.6v3.2H9.8zM6.2 9.8h3.6V13H6.2zM6.2 4.6h3.6M4.4 6.2c0 2.4 1.2 3 3.6 3.6M11.6 6.2c0 2.4-1.2 3-3.6 3.6",
  rooms: "M2.8 5.4L8 2.6l5.2 2.8v5.2L8 13.4l-5.2-2.8zM6.3 9.8V7.6a1.7 1.7 0 0 1 3.4 0v2.2z",
  music: "M6 11.6V3.9l6.6-1.4v7.8M6 11.6a1.8 1.8 0 1 1-3.6 0a1.8 1.8 0 1 1 3.6 0zM12.6 10.3a1.8 1.8 0 1 1-3.6 0a1.8 1.8 0 1 1 3.6 0z",
  settings: "M8 5.6a2.4 2.4 0 1 0 0 4.8a2.4 2.4 0 0 0 0-4.8zM8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1",
  ferlo: "M8 2.2l5.3 2.9v5.8L8 13.8l-5.3-2.9V5.1zM2.7 5.1L8 8l5.3-2.9M8 8v5.8",
};

/** GitHub's mark. */
export const GITHUB = "M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z";

/** A light bulb: a suggestion. */
export const BULB = "M5.8 11.2c0-1.2-1.9-2.2-1.9-4.6a4.1 4.1 0 0 1 8.2 0c0 2.4-1.9 3.4-1.9 4.6zM6.3 13.8h3.4";

/** The mascot asleep in an empty section, one for all: a single section shows at a time. */
let sleeper: Layered | null = null;

/** A section with nothing in it: the mascot asleep, small and gray, and what comes there. */
export function sectionEmpty(section: "agents" | "atlantis", mascot: Mascot): HTMLElement {
  const node = el("div", "tab-empty");
  // The same one each draw (22/12): a new one started its breath and its "z" over, a blink at each event.
  if (sleeper?.mascot !== mascot) {
    sleeper = layeredMascot(mascot, { w: 44, island: true, float: "always", floatPx: 1, floatS: 5.2, gray: true }, "tab-sleep");
    if (sleeper) {
      sleeper.root.classList.add("asleep");
      aim(sleeper, 0, 0.5, { turn: false, mood: false });
    }
  }
  if (sleeper) {
    keepPace(sleeper.root);
    node.append(sleeper.root);
  }
  node.append(el("b", undefined, t("tabs.nothing")), el("p", undefined, t(`tabs.empty.${section}`)));
  return node;
}

/** A line drawing on the 16-point grid, in the color of its text. */
export function glyph(d: string): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", d);
  svg.append(path);
  return svg;
}

/** A section's icon on its color. */
export function sectionIcon(id: Section): HTMLElement {
  const tile = el("span", `side-icon sec-${id}`);
  tile.setAttribute("aria-hidden", "true");
  tile.append(id === "prs" ? glyph(GITHUB) : id === "atlantis" ? atlantisIcon() : glyph(GLYPHS[id]));
  return tile;
}

/** The line being dragged: the island is not drawn again under it. */
let drag: { id: number; x: number; from: number; width: number } | null = null;
export const sideDragging = (): boolean => drag !== null || sorting();
/** Two presses this close put the width as it comes back; a redraw between them may take the line a double click would need. */
const DOUBLE_PRESS_MS = 400;
let lastPress = 0;

/** The line on top while the test build is the one in use, and the way back. */
export function testBar(back: () => void): HTMLElement {
  const bar = el("div", "test-bar");
  bar.setAttribute("role", "note");
  bar.append(glyph(FLASK), el("b", undefined, t("test.bar")), el("span", undefined, t("test.barAbout")), keepFocus(button("test-back", t("test.back"), back), "test back"));
  return bar;
}

/** The sidebar and its line. */
export function sidebar(s: Side): HTMLElement[] {
  const nav = el("nav", "side");
  nav.setAttribute("aria-label", t("side.label"));
  const head = el("div", `side-head${s.shown === "ferlo" ? " on" : ""}`);
  const name = el("div", "side-name");
  // His name, a button: it and his face open his page (23/12).
  const ferlo = keepFocus(button("side-ferlo", "Ferlo", s.touch), "side ferlo");
  ferlo.title = t("ferlo.open");
  ferlo.setAttribute("aria-label", `Ferlo · ${t("ferlo.open")}`);
  if (s.shown === "ferlo") ferlo.setAttribute("aria-current", "page");
  name.append(ferlo, s.status);
  const idea = keepFocus(button("side-idea", "", s.suggest), "side idea");
  idea.append(glyph(BULB));
  idea.title = t("test.suggest");
  idea.setAttribute("aria-label", t("test.suggest"));
  head.append(s.mascot, name, idea);
  // It is the same node at every draw: the click is its place's.
  head.addEventListener("click", (event) => {
    if (event.target instanceof Node && s.mascot.contains(event.target)) s.touch();
  });
  // The sections scroll and keep their place through a redraw; the music and Settings stay in view under them (27/12).
  const middle = el("div", "side-scroll");
  middle.dataset.scroll = "side";
  if (s.fresh.length > 0) {
    const fresh = el("div", "side-list side-fresh");
    fresh.append(el("span", "side-title", t("test.fresh")), ...s.fresh.map((one) => {
      const node = item(one, s);
      const mark = glyph(FLASK);
      mark.classList.add("side-flask");
      node.append(mark);
      return node;
    }));
    middle.append(fresh);
  }
  middle.append(sections(s));
  nav.append(head, middle, ...(s.foot ? [s.foot] : []), item({ id: "settings" }, s));
  const show = (width: number): void => {
    nav.style.width = `${width}px`;
    nav.classList.toggle("side--compact", width === SIDE_MIN);
  };
  show(s.fixed ? SIDE_MIN : s.width);
  return s.fixed ? [nav] : [nav, line(s, show)];
}

/** Home, then each group's title and sections, in the order dragged: a title stays where it is, the sections move past it. */
function sections(s: Side): HTMLElement {
  const lines = new Map<string, HTMLElement>([s.home, ...s.top].map((one) => [one.id, slot(one, s)]));
  for (const [group, items] of [["g:work", s.work], ["g:tools", s.tools]] as const) {
    const title = el("span", "side-title", t(group === "g:work" ? "side.work" : "side.tools"));
    title.dataset.sort = group;
    title.dataset.fixed = "";
    lines.set(group, title);
    for (const one of items) lines.set(one.id, slot(one, s));
  }
  const list = el("div", "side-list");
  list.append(...inOrder([...lines.keys()], savedOrder("side")).flatMap((name) => lines.get(name) ?? []));
  // A title with none of its sections after it says nothing.
  for (const title of list.querySelectorAll<HTMLElement>(":scope > .side-title")) {
    const next = title.nextElementSibling;
    title.hidden = next === null || next.classList.contains("side-title");
  }
  sortable(list, "side", s.dropped);
  return list;
}

/** A section, and what it holds under it: they move together. */
function slot(one: SideItem, s: Side): HTMLElement {
  const node = el("div", "side-slot");
  node.dataset.sort = one.id;
  const line = item(one, s);
  if (one.fold) {
    const row = el("div", "side-fold-row");
    const { open, toggle } = one.fold;
    const fold = keepFocus(button("side-fold", open ? "▾" : "▸", toggle), `side fold ${one.id}`);
    fold.setAttribute("aria-expanded", String(open));
    fold.setAttribute("aria-label", `${t(`tabs.${one.id}`)} · ${t(open ? "ag.fold" : "ag.unfold")}`);
    fold.title = t(open ? "ag.fold" : "ag.unfold");
    // The fold before its icon (21/12); folded while something runs, its head glows.
    row.append(fold, line);
    node.append(row);
    node.classList.toggle("side-slot--glow", !open && one.live === true);
  } else node.append(line);
  if (one.under) node.append(one.under);
  return node;
}

function item(one: SideItem, s: Side): HTMLElement {
  // Jira's section is the place; JiraBot, under Bots, is who talks in it (21/12).
  const name = one.id === "jira" ? t("side.jira") : t(`tabs.${one.id}`);
  const node = keepFocus(button(`side-item sec-${one.id}`, "", () => s.pick(one.id)), `side ${one.id}`);
  node.dataset.section = one.id;
  if (s.shown === one.id) node.setAttribute("aria-current", "page");
  node.append(sectionIcon(one.id), el("span", "side-label", name));
  // Who runs and who waits for you, side by side (21/12): the agents' as three dots that hop.
  if (one.live) {
    const dot = el("span", one.id === "agents" ? "side-live side-live--dots" : "side-live");
    if (one.id === "agents") dot.append(el("i"), el("i"), el("i"));
    dot.title = t("side.live");
    node.append(dot);
  }
  if (one.count) node.append(el("span", `badge tone-${one.tone ?? "gray"}`, String(one.count)));
  else if (one.say && !one.live) node.append(el("span", "badge tone-gray", one.say));
  // Its icon alone still says its name and its number.
  node.title = one.count || one.say ? `${name} · ${one.count || one.say}` : name;
  node.setAttribute("aria-label", one.live ? `${node.title} · ${t("side.live")}` : node.title);
  if (one.id !== "settings") {
    node.title += ` · ${t("ag.hold")}`;
    node.setAttribute("aria-keyshortcuts", "Alt+ArrowUp Alt+ArrowDown");
  }
  return node;
}

function line(s: Side, show: (width: number) => void): HTMLElement {
  const node = keepFocus(el("div", "side-line"), "side line");
  node.tabIndex = 0;
  node.title = t("side.lineHint");
  node.setAttribute("role", "separator");
  node.setAttribute("aria-orientation", "vertical");
  node.setAttribute("aria-label", t("side.line"));
  node.setAttribute("aria-valuemin", String(SIDE_MIN));
  node.setAttribute("aria-valuemax", String(SIDE_MAX));
  node.setAttribute("aria-valuenow", String(s.width));
  const set = (width: number): void => {
    show(width);
    node.setAttribute("aria-valuenow", String(width));
  };
  const keep = (width: number): void => {
    set(width);
    void api.islandSetSide(width).catch(() => { /* As it was at the next launch. */ });
  };
  node.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // Not a drag of the island along its edge.
    event.stopPropagation();
    event.preventDefault();
    node.focus({ preventScroll: true });
    const now = performance.now();
    if (now - lastPress < DOUBLE_PRESS_MS) {
      lastPress = 0;
      keep(SIDE_NORMAL);
      return;
    }
    lastPress = now;
    node.setPointerCapture(event.pointerId);
    if (!node.hasPointerCapture(event.pointerId)) return;
    drag = { id: event.pointerId, x: event.clientX, from: s.width, width: s.width };
    node.classList.add("on");
  });
  node.addEventListener("pointermove", (event) => {
    if (!drag || event.pointerId !== drag.id) return;
    drag.width = sideWidth(drag.from + event.clientX - drag.x, drag.width);
    set(drag.width);
  });
  const drop = (event: PointerEvent): void => {
    if (!drag || event.pointerId !== drag.id) return;
    const { from, width } = drag;
    drag = null;
    node.classList.remove("on");
    if (width !== from) keep(width);
    s.dropped();
  };
  node.addEventListener("pointerup", drop);
  node.addEventListener("pointercancel", drop);
  node.addEventListener("lostpointercapture", drop);
  node.addEventListener("keydown", (event) => {
    const width = sideKey(event.key, s.width);
    if (width === null) return;
    event.preventDefault();
    keep(width);
  });
  return node;
}

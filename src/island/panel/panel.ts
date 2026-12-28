/**
 * The side panel (20/12): what is opened (a task, a step, a note, a Jira
 * card) shows beside its list, never in the middle of it; ⤢ gives it the
 * whole island. The island grows wider while one is open. View helpers only.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { keepFocus } from "../history/history";

export interface PanelParts {
  /** What is open ("task t1", "step t1 0"): another one comes in with its motion. */
  key: string;
  /** What it is, for a screen reader: "Tarefa", "Passo". */
  label: string;
  /** Its name, or the field that changes it. */
  title: HTMLElement;
  /** Where it lives, under its name. */
  where: string;
  /** Whether what is written is kept; left out, nothing is said. */
  saved?: boolean;
  /** ‹ before its name: back to what it came from. */
  back?: () => void;
  /** "Abrir no Obsidian ↗": where it really lives. */
  open?: { label: string; go: () => void };
  close: () => void;
  /** Under its head: a change proposed, with Aceitar and Desfazer, or its views. */
  bar?: HTMLElement;
  body: HTMLElement[];
  /** The body drawn as where it lives (a note as in Obsidian, a page as in Confluence). */
  look?: string;
  foot?: HTMLElement[];
}

let full = false;
let shownKey: string | null = null;
/** When the one shown came in; its motion lasts this long (panel.css `panel-in`). */
let shownAt = -Infinity;
const IN_MS = 240;

/** Nothing open any more: the next one comes in anew, split. */
export function panelGone(): void {
  shownKey = null;
  full = false;
}

export function sidePanel(parts: PanelParts, redraw: () => void): HTMLElement {
  if (parts.key !== shownKey) shownAt = performance.now();
  shownKey = parts.key;
  // Drawn again while it comes in (the note read, a step), it goes on from where it was (22/12): cut, it blinked whole.
  const since = Math.round(performance.now() - shownAt);
  const node = el("section", `side-panel${full ? " side-panel--full" : ""}${since < IN_MS ? " side-panel--new" : ""}`);
  if (since < IN_MS) node.style.setProperty("--panel-since", `${-since}ms`);
  node.setAttribute("aria-label", parts.label);
  const head = el("div", "panel-head");
  if (parts.back) head.append(icon("‹", t("panel.back"), "panel back", parts.back));
  const words = el("div", "panel-words");
  const where = el("small", undefined, parts.where);
  if (parts.saved !== undefined) where.append(" · ", el("span", `panel-state${parts.saved ? "" : " panel-state--dirty"}`, t(parts.saved ? "panel.saved" : "panel.unsaved")));
  words.append(parts.title, where);
  head.append(words);
  if (parts.open) {
    const { label, go } = parts.open;
    head.append(button("panel-open", `${label} ↗`, go));
  }
  const wide = icon("⤢", t(full ? "panel.split" : "panel.full"), "panel full", () => {
    full = !full;
    redraw();
  });
  wide.setAttribute("aria-pressed", String(full));
  head.append(wide, icon("×", t("panel.close"), "panel close", parts.close));
  node.append(head);
  if (parts.bar) node.append(parts.bar);
  const body = el("div", `panel-body${parts.look ? ` panel-body--${parts.look}` : ""}`);
  body.dataset.scroll = `side-panel ${parts.key}`;
  body.append(...parts.body);
  node.append(body);
  if (parts.foot && parts.foot.length > 0) {
    const foot = el("div", "panel-foot");
    foot.append(...parts.foot);
    node.append(foot);
  }
  return node;
}

/** What is written waits, or is kept: said in the head without drawing it again. */
export function panelSaved(saved: boolean): void {
  const state = document.querySelector(".side-panel .panel-state");
  if (!state) return;
  state.textContent = t(saved ? "panel.saved" : "panel.unsaved");
  state.classList.toggle("panel-state--dirty", !saved);
}

function icon(text: string, label: string, key: string, act: () => void): HTMLElement {
  const node = keepFocus(button("panel-icon", text, act), key);
  node.title = label;
  node.setAttribute("aria-label", label);
  return node;
}

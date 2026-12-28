/**
 * The catalog (27/12): everything Ferlo can use, each with whether it is
 * connected, what it is good for, who uses it and where its key lives, and
 * what is still coming. Only in the test build. View helpers only: it changes nothing itself, each is
 * connected on its own page.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { SettingsPage } from "../../shared/ipc";
import { fold } from "../../shared/ui/kit";
import { guideIcon } from "../agents/agents";
import { keepFocus } from "../history/history";
import { face as jiraFace } from "../jira/face";
import { botFace } from "../notes/bot";
import { fieldText, textField } from "../notices/field";
import { sidePanel } from "../panel/panel";
import { BULB, glyph, type Section, sectionIcon } from "../side/side";
import { type Conn, type ConnId, CONNS, type ConnState, type Facts, GROUPS, isNew, passes, type Show, standing } from "./list";

export interface CatalogActions {
  redraw: () => void;
  /** Its page in Settings, where it is connected. */
  settings: (page: SettingsPage) => void;
  /** Where it is used. */
  go: (section: Section) => void;
  /** The suggestion's page, started about one of them. */
  suggest: (about?: string) => void;
}

const FIELD = "catalog";
const SHOWS: readonly Show[] = ["all", "on", "try", "soon"];
let show: Show = "all";
let open: ConnId | null = null;

/** Where each one is used, open. */
const USED: Partial<Record<ConnId, Section>> = { claude: "agents", codex: "agents", github: "prs", atlantis: "atlantis", jira: "jira", obsidian: "notes", spotify: "music" };
/** The ones to come, and what Ferlo has no face for: letters on their color. */
const LETTERS: Partial<Record<ConnId, string>> = { sheets: "Ag", flows: "Fx", caipe: "CA", backstage: "Bs", grafana: "Gf", docker: "Dk", kubernetes: "K8", mcp: "MCP" };

/** What is open beside the list goes, and the keys that were in it go back to its card once drawn. */
function shut(): void {
  const key = `catalog ${open}`;
  open = null;
  if (document.activeElement?.closest(".side-panel")) queueMicrotask(() => document.querySelector<HTMLElement>(`[data-focus="${key}"]`)?.focus({ preventScroll: true }));
}

/** Esc: what is open goes first. */
export function catalogEscape(): boolean {
  if (open === null) return false;
  shut();
  return true;
}

function logo(id: ConnId): HTMLElement {
  const node = el("span", `cat-logo cat-logo--${id}`);
  node.setAttribute("aria-hidden", "true");
  if (id === "claude" || id === "codex") node.append(guideIcon(id === "claude" ? "claude-code" : id, undefined, 30));
  else if (id === "jira") node.append(jiraFace(30));
  else if (id === "obsidian") node.append(botFace(30));
  else if (id === "github") node.append(sectionIcon("prs"));
  else if (id === "atlantis" || id === "spotify") node.append(sectionIcon(id === "spotify" ? "music" : id));
  else node.append(el("span", "cat-mono", LETTERS[id]));
  return node;
}

const stateWord = (state: ConnState): HTMLElement => el("small", `cat-state cat-state--${state}`, t(`catalog.state.${state}`));

/** Found by its name, what it does, what it gives or its group, accents or not. */
const found = (conn: Conn, words: string): boolean =>
  words === "" || fold([t(`catalog.${conn.id}.name`), t(`catalog.${conn.id}.what`), t(`catalog.group.${conn.group}`), ...conn.gives.map((g) => t(`catalog.gives.${g}`))].join(" ")).includes(words);

/** A page's name and what it is, with the suggestion one click away. */
function headOf(section: "catalog" | NewSection, suggest: () => void): HTMLElement {
  const words = el("div");
  words.append(el("h2", undefined, t(`tabs.${section}`)), el("p", undefined, t(`side.about.${section}`)));
  const head = el("div", "main-head");
  const idea = keepFocus(button("btn-allow test-idea", t("test.suggest"), suggest), `${section} suggest`);
  idea.prepend(glyph(BULB));
  head.append(words, idea);
  return head;
}

function cards(conns: readonly Conn[], facts: Facts, redraw: () => void): HTMLElement {
  const grid = el("div", "cat-grid");
  grid.append(...conns.map((conn) => card(conn, standing(conn.id, facts).state, redraw)));
  return grid;
}

/** The test build's own sections, and what each is in its catalog. */
export type NewSection = "sheets" | "flows" | "rooms";
const NEW: Record<NewSection, ConnId> = { sheets: "sheets", flows: "flows", rooms: "docker" };
export const isNewSection = (section: string): section is NewSection => section in NEW;

/** One of them before it is built: what it will do, and how it will look. */
export function newItems(section: NewSection, facts: Facts, { suggest }: CatalogActions): HTMLElement[] {
  const id = NEW[section];
  const { state } = standing(id, facts);
  const sketch = el("div", `test-sketch test-sketch--${section}`);
  sketch.append(...t(`test.${section}.sketch`).split(" › ").map((one) => el("span", undefined, one)));
  return [
    headOf(section, () => suggest(t(`tabs.${section}`))),
    stateWord(state),
    el("p", "cat-text", t(`catalog.${id}.uses`)),
    el("div", "main-title", t("test.sketch")),
    sketch,
    el("p", "cat-why", t(isNew(state) ? `catalog.${state as "soon" | "try"}` : "catalog.try")),
  ];
}

export function catalogItems(facts: Facts, { redraw, suggest }: CatalogActions): HTMLElement[] {
  const field = textField(FIELD, {
    placeholder: t("catalog.search"),
    label: t("catalog.search"),
    max: 80,
    line: true,
    onInput: redraw,
    onSubmit: () => undefined,
    // Esc empties the search, then lets the keys go.
    onEscape: () => {
      if (field.value === "") field.blur();
      else {
        field.value = "";
        redraw();
      }
    },
  });
  const picks = el("span", "notes-seg");
  picks.setAttribute("role", "group");
  picks.setAttribute("aria-label", t("catalog.show"));
  for (const one of SHOWS) {
    const pick = keepFocus(button(one === show ? "on" : "", t(`catalog.show.${one}`), () => {
      show = one;
      redraw();
    }), `catalog show ${one}`);
    pick.setAttribute("aria-pressed", String(one === show));
    picks.append(pick);
  }
  const bar = el("div", "cat-bar");
  bar.append(field, picks);

  const asked = fold(fieldText(FIELD).trim());
  const shown = CONNS.filter((conn) => found(conn, asked) && passes(show, standing(conn.id, facts).state));
  const list = GROUPS.flatMap((group) => {
    const here = shown.filter((conn) => conn.group === group);
    if (here.length === 0) return [];
    return [el("div", "main-title", t(`catalog.group.${group}`)), cards(here, facts, redraw)];
  });
  return [headOf("catalog", () => suggest()), bar, ...(list.length > 0 ? list : [el("p", "clean-none", t(asked ? "catalog.noneFound" : "catalog.none"))])];
}

function card({ id }: Conn, state: ConnState, redraw: () => void): HTMLElement {
  const node = keepFocus(button(`cat-card${open === id ? " cat-card--on" : ""}`, "", () => {
    open = open === id ? null : id;
    redraw();
  }), `catalog ${id}`);
  node.setAttribute("aria-expanded", String(open === id));
  const name = el("span", "cat-name");
  name.append(el("b", undefined, t(`catalog.${id}.name`)), stateWord(state));
  const top = el("span", "cat-top");
  top.append(logo(id), name);
  node.append(top, el("span", "cat-what", t(`catalog.${id}.what`)));
  return node;
}

/** One open, beside its list. */
export function catalogPanel(facts: Facts, { redraw, settings, go, suggest }: CatalogActions): HTMLElement | null {
  if (open === null) return null;
  const id = open;
  const { state, why, fix } = standing(id, facts);
  const part = (title: string, text: string): HTMLElement[] => [el("div", "main-title", title), el("p", "cat-text", text)];
  const used = USED[id];
  const about = el("div", "cat-about");
  about.append(logo(id), el("p", "cat-text", t(`catalog.${id}.what`)));
  const gives = el("div", "cat-gives");
  gives.append(...(CONNS.find((conn) => conn.id === id)?.gives ?? []).map((one) => el("span", undefined, t(`catalog.gives.${one}`))));
  const body: HTMLElement[] = [about, gives];
  if (why) body.push(el("p", `cat-why${state === "look" ? " cat-why--look" : ""}`, t(`catalog.why.${why}`)));
  if (state === "soon" || state === "try") body.push(el("p", "cat-why", t(`catalog.${state}`)));
  body.push(...part(t(isNew(state) ? "catalog.willUse" : "catalog.uses"), t(`catalog.${id}.uses`)));
  body.push(...part(t("catalog.key"), t(`catalog.${id}.key`)));

  const foot: HTMLElement[] = [];
  // In color, the one thing to do first: use it, or connect it.
  const ready = state === "on" || state === "ask";
  if (fix) foot.push(keepFocus(button(ready ? "btn-neutral" : "btn-allow", t(ready ? "catalog.settings" : state === "look" ? "catalog.fix" : "catalog.connect"), () => {
    if (fix !== "section") settings(fix);
    else if (used) go(used);
  }), `catalog fix ${id}`));
  // Not before its section is there: GitHub still being checked has none. The JiraBot is asked to know.
  if (used && (state === "on" || why === "askJira")) foot.push(keepFocus(button("btn-allow", t("catalog.open"), () => go(used)), `catalog open ${id}`));
  if (isNew(state)) foot.push(keepFocus(button("btn-allow", t("test.suggest"), () => suggest(t(`catalog.${id}.name`))), `catalog suggest ${id}`));
  return sidePanel({
    key: `catalog ${id}`,
    label: t(`catalog.${id}.name`),
    title: el("b", undefined, t(`catalog.${id}.name`)),
    where: t(`catalog.state.${state}`),
    close: () => {
      shut();
      redraw();
    },
    body,
    foot,
  }, redraw);
}

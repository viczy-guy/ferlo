import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Guide, type ModelInfo, type RequestAgent, type RequestMode, type RequestsView } from "../../shared/ipc";
import { agentName } from "../notch";
import { foldersOf, rerender, seed, state } from "./ask";

/** In the reply's field (21/12): the model, with its effort, for the next message. */
export function modelChip(view: RequestsView | null, agent: RequestAgent, open: Menu | null, setOpen: (menu: Menu | null) => void, guide?: Guide): HTMLElement {
  seed(view, []);
  const own = ownModel(view, agent, guide);
  if (own) return ownChip(own);
  const chosen = chosenModel(view, agent);
  const effort = effortFor(chosen, agent);
  const node = button(`hist-model ask-opt${open === "model" ? " on" : ""}`, [modelName(chosen, false), ...(effort ? [effortName(effort)] : [])].join(" · "), () => setOpen(open === "model" ? null : "model"));
  node.dataset.menu = "model";
  node.title = t("ask.model.title");
  node.setAttribute("aria-expanded", String(open === "model"));
  return node;
}

/** The talk box's menu open (21/12): its own, apart from the box's. */
export type TalkMenu = "who" | "folder" | "model" | "effort" | "mode";
let talkMenu: TalkMenu | null = null;
export const talkMenuOpen = (): TalkMenu | null => talkMenu;
export function setTalkMenu(menu: TalkMenu | null): void {
  talkMenu = menu;
  rerender();
}

/** The model one of your agents has of its own, in words (23/12); `null`, it goes with the box's pick. */
export function ownModel(view: RequestsView | null, agent: RequestAgent, guide: Guide | undefined): string | null {
  // Its base changed since: the conversation stays with the one it began with.
  if (!guide?.model || guide.base !== agent) return null;
  return modelsOf(view, guide.base).find((m) => m.id === guide.model)?.name || guide.model;
}

/**
 * Under the talk box (21/12): who answers (`who`, on the lists), the folder,
 * the model and its effort, the box's own picks; the mode only when it is
 * not the agent's first, so a freer one is never out of sight. `guide`: one
 * of yours, whose own model and only reading are said, not picked (23/12;
 * Rust sends with them).
 */
export function talkChips(view: RequestsView | null, sessionFolders: string[], agent: RequestAgent, who: { name: string; menu: () => HTMLElement } | null, guide?: Guide): HTMLElement {
  const folders = foldersOf(view, sessionFolders);
  seed(view, folders);
  const line = el("div", "talk-chips");
  const close = (): void => setTalkMenu(null);
  const chip = (menu: TalkMenu, word: string, value: string, drop: () => HTMLElement): HTMLElement => {
    const wrap = el("span", "talk-pick");
    const press = button(`talk-chip${talkMenu === menu ? " on" : ""}`, word ? `${word}: ` : "", () => setTalkMenu(talkMenu === menu ? null : menu));
    press.dataset.focus = `talk ${menu}`;
    press.append(el("b", undefined, value), " ▾");
    press.setAttribute("aria-expanded", String(talkMenu === menu));
    wrap.append(press);
    if (talkMenu === menu) {
      const shown = drop();
      shown.classList.add("talk-menu");
      wrap.append(shown);
    }
    return wrap;
  };
  if (who) line.append(chip("who", "", who.name, who.menu));
  const where = state.folder;
  line.append(chip("folder", t("ask.folderWord"), where ? (where.split(/[\\/]/).filter(Boolean).at(-1) ?? where) : t("ask.folderPick"), () => folderMenu(folders, close)));
  const chosen = chosenModel(view, agent);
  const own = ownModel(view, agent, guide);
  if (own) line.append(ownChip(own));
  else line.append(chip("model", t("ask.model.title"), modelName(chosen, false), () => modelMenu(view, agent, close)));
  if (!own && chosen.efforts.length > 0) {
    const effort = effortFor(chosen, agent);
    line.append(chip("effort", t("ask.effort"), effort ? effortName(effort) : t("ask.effort.default"), () => effortMenu(chosen, agent, close)));
  }
  const mode = state.modes[agent];
  if (guide?.read_only) line.append(ownChip(t("ag.readOnly")));
  else if (mode !== modesOf(view, agent)[0]) line.append(chip("mode", t("ask.mode.title"), t(`ask.mode.${mode}`), () => modeMenu(view, agent, close)));
  return line;
}

/** What is one of your agents' own: changed on its form, not here. */
export function ownChip(text: string): HTMLElement {
  const node = el("span", "talk-chip talk-chip--own", text);
  node.title = t("ag.ownHint");
  return node;
}

/** "Opus 5.5 · alto": the model and the effort a new conversation of `agent` goes with. */
export function pickedSay(view: RequestsView | null, agent: RequestAgent): string {
  seed(view, []);
  const chosen = chosenModel(view, agent);
  const effort = effortFor(chosen, agent);
  return [chosen.id === "" ? t("ask.modelDefaultOf", agentName(agent)) : modelName(chosen, false), ...(chosen.efforts.length > 0 ? [effort ? effortName(effort) : t("ask.effort.default")] : [])].join(" · ");
}

/** The effort, by name: each level the model takes, and its own. */
function effortMenu(model: ModelInfo, agent: RequestAgent, done: () => void): HTMLElement {
  const menu = el("div", "ask-menu");
  const effort = effortFor(model, agent);
  for (const level of ["", ...model.efforts]) {
    const item = button(`ask-item${level === effort ? " on" : ""}`, level ? effortName(level) : t("ask.effort.default"), () => {
      state.efforts = { ...state.efforts, [agent]: level };
      done();
    });
    item.setAttribute("aria-pressed", String(level === effort));
    menu.append(item);
  }
  return menu;
}

/** What a message to `agent` goes with: the model, its effort, the mode and Ultracode picked. */
export function choicesFor(view: RequestsView | null, agent: RequestAgent): { model: string; mode: RequestMode; effort: string; ultracode: boolean } {
  seed(view, []);
  const model = chosenModel(view, agent);
  return { model: model.id, mode: state.modes[agent], effort: effortFor(model, agent), ultracode: ultracodeOn(view, agent) };
}

/** "Run the plan" (#219): it goes on in this mode, which stays picked, as one picked by hand would. */
export function useMode(view: RequestsView | null, agent: RequestAgent, mode: RequestMode): void {
  seed(view, []);
  if (modesOf(view, agent).includes(mode)) state.modes = { ...state.modes, [agent]: mode };
}

export type Menu = "folder" | "model" | "mode";

/** "Folder loja-web ▾": what it is, what is picked, its menu under the line. */
export function option(menu: Menu, word: string, value: string, open: string | null, toggle: (menu: Menu) => void): HTMLButtonElement {
  const node = button(`ask-pick ask-opt${open === menu ? " on" : ""}`, `${word} `, () => toggle(menu));
  node.dataset.menu = menu;
  node.append(el("b", undefined, value));
  node.setAttribute("aria-expanded", String(open === menu));
  return node;
}

export function toggleMenu(menu: Menu): void {
  state.menu = state.menu === menu ? null : menu;
  rerender();
}

export function closeMenu(): void {
  state.menu = null;
  rerender();
}

export const modeAbout = (agent: RequestAgent, mode: RequestMode): string =>
  agent === "codex" && mode !== "manual" ? t(`ask.mode.codex.${mode}.about`) : t(`ask.mode.${mode}.about`);

/** The agent's modes as Rust says them, its default first; before the view comes, the one picked. */
export function modesOf(view: RequestsView | null, agent: RequestAgent): RequestMode[] {
  return view?.agents.find((a) => a.id === agent)?.modes ?? [state.modes[agent]];
}

/** The mode menu: each of the agent's modes, what it does, the one picked. */
export function modeMenu(view: RequestsView | null, agent: RequestAgent, done: () => void): HTMLElement {
  const menu = el("div", "ask-menu ask-menu--modes");
  menu.append(el("div", "ask-menu-title", t("ask.mode.title")));
  for (const mode of modesOf(view, agent)) {
    const on = mode === state.modes[agent];
    const item = button(`ask-item ask-rich${on ? " on" : ""}`, "", () => {
      state.modes = { ...state.modes, [agent]: mode };
      done();
    });
    const text = el("span", "ask-rich-text");
    text.append(el("b", undefined, t(`ask.mode.${mode}`)), el("small", undefined, modeAbout(agent, mode)));
    item.append(modeGlyph(mode), text, el("span", "ask-check", on ? "✓" : ""));
    item.setAttribute("aria-pressed", String(on));
    menu.append(item);
  }
  return menu;
}

/** Each mode's mark, as in the agents' own menus: a hand, the code marks, a list, a bolt. */
const MODE_PATHS: Record<RequestMode, string> = {
  manual: "M5 8.5V4.6a1 1 0 0 1 2 0V7.5M7 7V3.6a1 1 0 0 1 2 0V7M9 7.2V4.6a1 1 0 0 1 2 0v4.6c0 2.4-1.6 4.3-3.8 4.3-1.5 0-2.6-.8-3.3-2.1L2.8 8.8a1 1 0 0 1 1.7-1l.5.7",
  edits: "M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M9 3.5 7 12.5",
  plan: "M3 4.5h10M3 8h10M3 11.5h6",
  auto: "M9 2 4 9h4l-1 5 5-7H8z",
};

function modeGlyph(mode: RequestMode): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "ask-mode-icon");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", MODE_PATHS[mode]);
  svg.append(path);
  return svg;
}

export function folderMenu(folders: string[], done: () => void = closeMenu): HTMLElement {
  const menu = el("div", "ask-menu");
  for (const folder of folders.slice(0, 8)) {
    const item = button(`ask-item${folder === state.folder ? " on" : ""}`, shortFolder(folder), () => {
      state.folder = folder;
      done();
    });
    item.title = folder;
    menu.append(item);
  }
  menu.append(button("ask-item ask-choose", t("ask.folderChoose"), () => {
    state.picking = true;
    api.requestsPickFolder().then((folder) => {
      if (folder) state.folder = folder;
    }).catch(() => { /* Cancelled, or no picker: the folder stays. */ }).finally(() => {
      state.picking = false;
      // The picker took the keyboard: the box takes it back, still open.
      if (state.open) state.wantKeys = true;
      done();
    });
  }));
  return menu;
}

/** The agent's own menu of models (its default first), as its CLI gave it; the default alone until it comes. */
function modelsOf(view: RequestsView | null, agent: RequestAgent): ModelInfo[] {
  const models = view?.agents.find((a) => a.id === agent)?.models ?? [];
  return models.length > 0 ? models : [{ id: "", name: "", about: "", efforts: [] }];
}

/** The model picked, as its menu lists it; one the menu no longer has shows as its name alone. */
export function chosenModel(view: RequestsView | null, agent: RequestAgent): ModelInfo {
  const id = state.models[agent];
  return modelsOf(view, agent).find((m) => m.id === id) ?? { id, name: id, about: "", efforts: [] };
}

/** The effort picked, if the model takes it: otherwise the agent's own. */
export const effortFor = (model: ModelInfo, agent: RequestAgent): string => (model.efforts.includes(state.efforts[agent]) ? state.efforts[agent] : "");

/** The levels with a word of their own; another one shows as the CLI names it. */
const EFFORT_NAMES = ["low", "medium", "high", "xhigh", "max", "ultra"] as const;
const isEffortName = (effort: string): effort is (typeof EFFORT_NAMES)[number] => (EFFORT_NAMES as readonly string[]).includes(effort);
export const effortName = (effort: string): string => (isEffortName(effort) ? t(`ask.effort.${effort}`) : effort);

/** Ultracode is on, and Claude Code says it can be. */
export const ultracodeOn = (view: RequestsView | null, agent: RequestAgent): boolean =>
  agent === "claude-code" && state.ultracode && view?.agents.some((a) => a.id === agent && a.ultracode) === true;

/** The model menu: each model with what it is for; under them the effort, and Ultracode for Claude Code. */
export function modelMenu(view: RequestsView | null, agent: RequestAgent, done: () => void): HTMLElement {
  const menu = el("div", "ask-menu ask-menu--models");
  menu.append(el("div", "ask-menu-title", t("ask.model.title")));
  const list = el("div", "ask-menu-list");
  const chosen = chosenModel(view, agent);
  for (const model of modelsOf(view, agent)) {
    const on = model.id === chosen.id;
    const item = button(`ask-item ask-rich${on ? " on" : ""}`, "", () => {
      state.models = { ...state.models, [agent]: model.id };
      done();
    });
    const about = model.about || (model.id ? "" : t(agent === "codex" ? "ask.modelDefaultCodex" : "ask.modelDefaultClaude"));
    const text = el("span", "ask-rich-text");
    text.append(el("b", undefined, modelName(model, true)));
    if (about) text.append(el("small", undefined, about));
    item.append(text, el("span", "ask-check", on ? "✓" : ""));
    item.setAttribute("aria-pressed", String(on));
    list.append(item);
  }
  menu.append(list);
  if (chosen.efforts.length > 0) menu.append(effortRow(chosen, agent));
  if (agent === "claude-code" && view?.agents.some((a) => a.id === agent && a.ultracode)) menu.append(ultracodeRow());
  return menu;
}

/** The effort as dots, one per level the model takes; the one picked again goes back to the agent's own. */
function effortRow(model: ModelInfo, agent: RequestAgent): HTMLElement {
  const row = el("div", "ask-effort");
  const effort = effortFor(model, agent);
  row.append(el("span", "ask-effort-name", `${t("ask.effort")} (${effort ? effortName(effort) : t("ask.effort.default")})`));
  const dots = el("span", "ask-dots");
  const upTo = model.efforts.indexOf(effort);
  model.efforts.forEach((level, i) => {
    const dot = button(`ask-dot${i <= upTo ? " on" : ""}`, "", () => {
      state.efforts = { ...state.efforts, [agent]: level === effort ? "" : level };
      rerender();
    });
    dot.title = effortName(level);
    dot.setAttribute("aria-label", `${t("ask.effort")}: ${effortName(level)}`);
    dot.setAttribute("aria-pressed", String(level === effort));
    dots.append(dot);
  });
  row.append(dots);
  return row;
}

/** Ultracode: a switch, with what it costs. */
function ultracodeRow(): HTMLElement {
  const row = button(`ask-item ask-rich ask-ultra${state.ultracode ? " on" : ""}`, "", () => {
    state.ultracode = !state.ultracode;
    rerender();
  });
  const text = el("span", "ask-rich-text");
  text.append(el("b", undefined, t("ask.ultracode")), el("small", undefined, t("ask.ultracode.about")));
  row.append(text, el("span", `ask-switch${state.ultracode ? " on" : ""}`));
  row.setAttribute("role", "switch");
  row.setAttribute("aria-checked", String(state.ultracode));
  return row;
}

/** Its own name; the default's in the menu ("Default (recommended)") or, short, beside "model". */
export function modelName(model: ModelInfo, long: boolean): string {
  if (!model.id) return t(long ? "ask.modelDefaultLong" : "ask.modelDefault");
  return model.name || model.id;
}

/** "…/projetos/api": the last two folders of a path. */
export function shortFolder(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length <= 2 ? path : `…/${parts.slice(-2).join("/")}`;
}

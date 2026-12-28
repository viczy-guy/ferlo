import { attaches } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Guide, type RequestAgent, type RequestsView } from "../../shared/ipc";
import { agentGlyph, agentName } from "../notch";
import { openShell } from "./shell";
import { settingsAt } from "../settings/settings";
import { putIn } from "./typed";
import { asItCame, MAX_FIELD_HEIGHT, MAX_PROMPT, type Pending, rerender, seed, state } from "./ask";
import { chosenModel, effortFor, effortName, type Menu, modeAbout, modelChip, modelMenu, modelName, modeMenu, option, ownChip, shortFolder, toggleMenu, ultracodeOn } from "./menus";
import { send, submit } from "./send";

function textField(): HTMLTextAreaElement {
  if (!state.area) {
    const node = document.createElement("textarea");
    node.className = "ask-text";
    node.rows = 1;
    node.maxLength = MAX_PROMPT;
    node.spellcheck = true;
    node.addEventListener("input", () => {
      state.draft = node.value;
      state.error = null;
      grow(node);
    });
    node.addEventListener("select", keepCaret);
    node.addEventListener("keyup", keepCaret);
    node.addEventListener("click", keepCaret);
    node.addEventListener("focus", keepCaret);
    node.addEventListener("blur", () => {
      // A redraw moves it, which blurs it in Chromium (WebView2) while still drawn (#281): judged once
      // the island drew and gave the keys back. Only a blur with the box drawn, without them, is yours.
      queueMicrotask(() => {
        if (node.isConnected && document.activeElement !== node) state.focus = null;
      });
    });
    node.addEventListener("compositionstart", () => {
      state.composing = true;
    });
    node.addEventListener("compositionend", () => {
      state.composing = false;
      state.draft = node.value;
      rerender();
    });
    node.addEventListener("keydown", (event) => {
      // WebKit ends a composition before the Enter that confirms it: that Enter comes as 229.
      if (event.key === "Enter" && !event.shiftKey && !event.isComposing && event.keyCode !== 229) {
        event.preventDefault();
        void submit();
      }
    });
    state.area = node;
  }
  state.area.placeholder = t("ask.placeholder");
  state.area.setAttribute("aria-label", t("ask.placeholder"));
  if (state.area.value !== state.draft) state.area.value = state.draft;
  state.area.disabled = state.sending;
  // Measured once it is drawn: detached, it has no height.
  const node = state.area;
  requestAnimationFrame(() => grow(node));
  return state.area;
}

/** The field grows with what you write, up to five lines; then it scrolls. */
function grow(node: HTMLTextAreaElement): void {
  if (!node.isConnected) return;
  node.style.height = "auto";
  node.style.height = `${Math.min(node.scrollHeight, MAX_FIELD_HEIGHT)}px`;
}

function keepCaret(): void {
  if (state.area) state.focus = { start: state.area.selectionStart, end: state.area.selectionEnd };
}

/** "With" the programs, each by name. */
export function whoRow(view: RequestsView | null, bots: HTMLElement[]): HTMLElement {
  const row = el("div", "ask-who");
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", t("ask.who"));
  row.append(el("span", "ask-with", t("ask.with")));
  for (const who of WHO) row.append(puck(who, view, () => pick(who)));
  row.append(...bots);
  return row;
}

const WHO = ["claude-code", "codex", "terminal"] as const;

/** One who answers, in its color, its icon and name; the one answering now has its ring. The terminal's leads to its section. */
function puck(who: (typeof WHO)[number], view: RequestsView | null, act: () => void): HTMLButtonElement {
  const found = who === "terminal" || !view || view.agents.some((a) => a.id === who && a.path !== null);
  const node = button(`ask-puck ask-puck--named${state.who === who ? " on" : ""}${found ? "" : " missing"}`, "", act);
  node.dataset.who = who;
  node.append(who === "terminal" ? terminalGlyph() : agentGlyph(who));
  const name = who === "terminal" ? t("ask.terminal") : agentName(who);
  node.append(el("span", undefined, name));
  node.title = found ? name : t("ask.install", name);
  node.setAttribute("aria-label", node.title);
  node.setAttribute("aria-pressed", String(state.who === who));
  return node;
}

/** What is attached here (23/12). */
export const BOX = "ask box";
function addPath(path: string): void {
  const kept = state.draft.trim() ? `${state.draft.trimEnd()} ${path}` : path;
  if (kept.length > MAX_PROMPT) return;
  state.draft = kept;
  putIn(BOX, path);
  if (state.area) state.area.value = kept;
}

/** The field: its icon, what you write, Enter. */
export function field(): HTMLElement {
  const node = el("div", "ask-field");
  const lead = el("span", "ask-lead");
  lead.append(agentGlyph(state.who));
  const send = button("ask-send", "↵", () => void submit());
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = state.sending;
  const text = textField();
  const files = attaches(text, BOX, addPath);
  node.append(lead, text, files.plus, send);
  if (files.strip.length === 0) return node;
  const all = el("div", "ask-files");
  all.append(...files.strip, node);
  return all;
}

/** The reviewer on: its name, that it only reads, what it looks at; and what it misses to run. "Adjust…" opens its settings. */
export function reviewerBadge(view: RequestsView): HTMLElement {
  const reviewer = view.reviewer;
  const runs = view.agents.some((a) => a.id === "claude-code" && a.path !== null);
  const badge = el("div", runs ? "ask-reviewer" : "ask-reviewer ask-reviewer--warn");
  badge.style.setProperty("--reviewer", reviewer.color);
  badge.append(el("b", undefined, reviewer.name), el("span", "ask-chip", t("ask.reviewer.experimental")));
  if (runs) {
    const looks = reviewer.looks.map((look) => t(`reviewer.look.${look}`).toLowerCase()).join(", ");
    badge.append(el("span", undefined, t("ask.reviewer.reads")), el("span", undefined, t(asItCame(reviewer) ? "ask.reviewer.looksDefault" : "ask.reviewer.looks", looks)));
  } else {
    badge.append(el("span", "ask-reviewer-missing", t("ask.reviewer.noClaude")));
  }
  badge.append(button("ask-reviewer-adjust", t("ask.reviewer.adjust"), () => void settingsAt("reviewer")));
  return badge;
}

function pick(who: (typeof WHO)[number]): void {
  if (who === "terminal") {
    openShell();
    return;
  }
  state.who = who;
  state.chosen = true;
  state.menu = null;
  state.error = null;
  // "Trust this folder?" was for the request to the one before: it goes with it.
  state.trust = null;
  state.focusField = true;
  // Picked: the caret is back in the field, where it was.
  state.focus = state.area ? { start: state.area.selectionStart, end: state.area.selectionEnd } : { start: state.draft.length, end: state.draft.length };
  rerender();
}

/** A terminal's mark: a window, its bar, and a cursor in the brand's color. */
function terminalGlyph(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "tag-icon");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M2.5 3h11v10h-11zM2.5 6h11");
  const cursor = document.createElementNS(ns, "rect");
  cursor.setAttribute("class", "ask-cursor");
  cursor.setAttribute("x", "4.5");
  cursor.setAttribute("y", "8");
  cursor.setAttribute("width", "2.5");
  cursor.setAttribute("height", "3");
  svg.append(path, cursor);
  return svg;
}

/** "Trust this folder?": once per folder, and it says what trusting means. "Trust and send" sends the request you sent, as it was. */
export function trustPrompt(pending: Pending): HTMLElement {
  const box = el("div", "ask-trust");
  box.append(el("b", undefined, t("ask.trust.title")), el("code", "ask-path", pending.folder), el("p", undefined, t("ask.trust.text")));
  const actions = el("div", "actions");
  const yes = button("btn-allow", t("ask.trust.yes"), () => {
    if (state.trusting) return;
    state.trusting = true;
    rerender();
    api.requestsTrust(pending.folder).then((resolved) => {
      // Closed, or another request since: this answer is for nothing now.
      if (state.trust !== pending) return;
      state.trust = null;
      if (resolved !== pending.folder) {
        state.error = "invalid";
        return;
      }
      void send(pending);
    }).catch((error: unknown) => {
      if (state.trust !== pending) return;
      state.trust = null;
      state.error = error === "folder-changed" ? "folder-moved" : "invalid";
    }).finally(() => {
      state.trusting = false;
      rerender();
    });
  });
  yes.disabled = state.trusting;
  actions.append(
    yes,
    button("btn-neutral", t("ask.trust.no"), () => {
      state.trust = null;
      rerender();
    }),
  );
  box.append(actions);
  return box;
}

/** Where and how it runs, each by name and a click to change (#263): the folder, the model, the mode (#219); the reviewer's switch beside them. */
export function quietLine(view: RequestsView | null): HTMLElement {
  const line = el("div", "ask-line");
  const where = state.folder;
  const folder = option("folder", t("ask.folderWord"), where ? shortFolder(where) : t("ask.folderPick"), state.menu, toggleMenu);
  folder.title = where ?? t("ask.folderPick");
  line.append(folder);
  line.append(...agentOptions(view, state.who, state.menu, toggleMenu));
  return line;
}

/** The model, the mode and the reviewer's switch: the box's line, and a reply's (#263). */
function agentOptions(view: RequestsView | null, agent: RequestAgent, open: string | null, toggle: (menu: Menu) => void): HTMLElement[] {
  const chosen = chosenModel(view, agent);
  const effort = effortFor(chosen, agent);
  const label = [modelName(chosen, false), ...(effort ? [effortName(effort)] : []), ...(ultracodeOn(view, agent) ? [t("ask.ultracode")] : [])];
  const mode = state.modes[agent];
  const pick = option("mode", t("ask.mode.title"), t(`ask.mode.${mode}`), open, toggle);
  pick.title = modeAbout(agent, mode);
  const out: HTMLElement[] = [option("model", t("ask.model.title"), label.join(" · "), open, toggle), pick];
  // Ferlo remembers the reviewer's last choice.
  if (view && agent === "claude-code") {
    const reviewer = view.reviewer;
    const switched = button(`ask-pick ask-reviewer-pick${reviewer.on ? " on" : ""}`, t(reviewer.on ? "ask.reviewer.on" : "ask.reviewer.off", reviewer.name), () => {
      void api.requestsReviewerOn(!reviewer.on).catch(() => { /* Unchanged: the switch shows it. */ });
    });
    switched.style.setProperty("--reviewer", reviewer.color);
    switched.setAttribute("aria-pressed", String(reviewer.on));
    switched.title = `${t("ask.reviewer.reads")} ${t("ask.reviewer.looks", reviewer.looks.map((look) => t(`reviewer.look.${look}`).toLowerCase()).join(", "))}`;
    out.push(switched);
  }
  return out;
}

/**
 * Under a conversation's history, its reply (#263): the folder is the
 * conversation's (another one is a new conversation); the model, the mode and
 * the reviewer are the box's, remembered for both. `open`: the reply's menu.
 */
export function replyOptions(view: RequestsView | null, agent: RequestAgent, folder: string, open: Menu | null, setOpen: (menu: Menu | null, picked?: true) => void, guide?: Guide): { picks: HTMLElement[]; menus: HTMLElement[] } {
  // Opened from a notice, before the box was ever drawn: the last choices still come first.
  seed(view, []);
  const [, mode, ...rest] = agentOptions(view, agent, open, (menu) => setOpen(open === menu ? null : menu));
  // Its value says it (25/12): "Ask first", "Edit alone".
  mode?.firstChild?.remove();
  mode?.setAttribute("aria-label", `${t("ask.mode.title")}: ${mode.textContent ?? ""}`);
  const picks = [guide?.read_only ? ownChip(t("ag.readOnly")) : mode!, modelChip(view, agent, open, setOpen, guide), ...rest];
  picks[0]!.title += ` · ${folder} · ${t("convs.replyFolder")}`;
  const menus: HTMLElement[] = [];
  if (open === "model") menus.push(modelMenu(view, agent, () => setOpen(null, true)));
  if (open === "mode") menus.push(modeMenu(view, agent, () => setOpen(null, true)));
  return { picks, menus };
}

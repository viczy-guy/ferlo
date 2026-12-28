/**
 * The box (#86, ADR 0006), at the top of the Agents tab with the
 * conversations under it (#263). Closed, it is one line: what you wrote,
 * who answers and where; a click on it, or on the mascot, opens it. Open,
 * who answers by name (Claude Code, the Codex, the terminal), what you ask
 * in one field with its icon, and under it the folder, the model and the
 * mode. Enter sends; Close or Esc closes it and keeps what you wrote.
 * Only a gesture here starts an agent: nothing that arrives writes in it.
 *
 * View state only: the requests themselves live in Rust.
 */

import { attached, attachError, attaches, attachFits, attachPut, attachReady, attachSent, withFiles } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Guide, type ModelInfo, type RequestAgent, type RequestMode, type RequestsView, type Reviewer, type Attached } from "../../shared/ipc";
import { agentGlyph, agentName } from "../notch";
import { openShell } from "./shell";
import { settingsAt } from "../settings/settings";
import { emptied, putIn, typedIn, wroteIt } from "./typed";

/** A request as you sent it: what "Trust and send" sends, exactly. */
interface Pending {
  agent: RequestAgent;
  model: string;
  mode: RequestMode;
  effort: string;
  ultracode: boolean;
  folder: string;
  prompt: string;
  /** What of it you wrote yourself. */
  typed: string;
  resume: string | null;
  files: Attached[];
}

const MAX_PROMPT = 20_000;
/** Five lines of the field. */
const MAX_FIELD_HEIGHT = 96;

const state = {
  open: false,
  who: "claude-code" as RequestAgent,
  models: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
  modes: { "claude-code": "manual", codex: "edits" } as Record<RequestAgent, RequestMode>,
  /** "" is the agent's own effort. */
  efforts: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
  /** Claude Code's Ultracode: while Ferlo runs, kept nowhere (Claude Code keeps it nowhere either). */
  ultracode: false,
  folder: null as string | null,
  draft: "",
  menu: null as "folder" | "model" | "mode" | null,
  /** The request waiting for "Trust this folder?", its folder as the system resolves it. */
  trust: null as Pending | null,
  trusting: false,
  /** The system's folder picker is open: the island's blur is not a click elsewhere. */
  picking: false,
  /** An input method is composing a character: the island does not redraw meanwhile. */
  composing: false,
  /** Opened: the keyboard is taken once the box is drawn, not before. */
  wantKeys: false,
  error: null as string | null,
  sending: false,
  /** The last choices, taken once from the log. */
  seeded: false,
  /** The models new conversations start with, as last read: a new one in Settings › Inteligência reaches the box. */
  seededModels: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
  /** A pick: the keys go where the one picked takes them (its field), not back to the icon clicked. */
  focusField: false,
  /** Who answers was picked: the log's last one does not take its place. */
  chosen: false,
};

/** The reviewer as it comes (`Reviewer::default` in cortex-core): nobody adjusted it. */
const asItCame = (r: Reviewer): boolean =>
  [...r.looks].sort().join() === "logic,security,tests" && r.strictness === "normal" && r.model === "same" && r.instruction === "";

/** The requests' view as the box last drew it: Enter sends what it showed. */
let lastView: RequestsView | null = null;

/** One of the row's icons had the keys when the island redrew: they go back to it. */
let puckHadFocus: string | null = null;
/** Something out of the box had the keys when the island redrew (the list below it): a redraw never moves them into the box. */
let keysElsewhere = false;

let rerender: () => void = () => {
  /* Set by the island. */
};
let sent: (id: string) => void = () => {
  /* Set by the island. */
};
/** Opened by a click on its line, or a conversation's Continue: the island shows it, over the Agents tab's list, as for the mascot's click. */
let opened: () => void = () => {
  /* Set by the island. */
};

/** One text field across redraws: an agent's event redraws the island while you type. */
let area: HTMLTextAreaElement | null = null;
let focus: { start: number; end: number } | null = null;
/** A press on one of the box's buttons: once the redraw took that button, the field gets the focus back. */
let pressedButton = false;
/** The keys go to the box's line once drawn: closed by you, or it had them. */
let lineKeys = false;

export function setAskHooks(redraw: () => void, onSent: (id: string) => void, onOpened: () => void): void {
  rerender = redraw;
  sent = onSent;
  opened = onOpened;
}

export const asking = (): boolean => state.open;

/**
 * Who holds the keyboard (ADR 0006: the island never takes it by itself):
 * the box, a click that keeps the island open (#255), a field
 * you clicked (a notice's, #91; a reply's, #263). The island holds it
 * while one does, and gives it back once
 * none does: one giving it back never takes it from another.
 */
export type KeyHolder = "box" | "click" | "field";
const keyHolders = new Set<KeyHolder>();

export function holdKeys(who: KeyHolder, on: boolean): void {
  const had = keyHolders.size > 0;
  if (on) keyHolders.add(who);
  else keyHolders.delete(who);
  if (had === keyHolders.size > 0) return;
  void api.islandKeys(!had).catch(() => {
    // Not taken: nobody holds it, and the next one asks again. Not given back: a click elsewhere takes it.
    if (!had) keyHolders.clear();
  });
}

export const askPicking = (): boolean => state.picking;
export const askComposing = (): boolean => state.composing;

/** Opened: the island may take the keyboard until it closes. `picked` answers it. */
function openAsk(picked?: RequestAgent): void {
  state.open = true;
  state.menu = null;
  state.error = null;
  state.trust = null;
  if (picked) {
    state.who = picked;
    state.chosen = true;
  }
  focus = { start: state.draft.length, end: state.draft.length };
  state.wantKeys = true;
}

/** A message that failed before its agent started a conversation (#263): its notice's click puts it back in the box, above what you wrote, with why; `typed`, what of it you wrote yourself. */
export function retryInBox(agent: RequestAgent, folder: string, prompt: string, typed: string, why: string): void {
  // Already there (a second click): left as it is.
  const kept = state.draft.includes(prompt) ? state.draft : state.draft.trim() ? `${prompt}\n\n${state.draft}` : prompt;
  // Past the limit, what you wrote stays as it was, with its agent and folder: never sent elsewhere.
  const fits = kept.length <= MAX_PROMPT;
  openAsk(fits ? agent : undefined);
  if (fits) {
    state.folder = folder;
    state.draft = kept;
    putIn(BOX, prompt, typed);
    // The caret after it, before what was kept.
    const caret = kept.indexOf(prompt) + prompt.length;
    focus = { start: caret, end: caret };
  }
  state.error = why;
}

/** Closed (Esc, Close, a click elsewhere): what you wrote waits for the next time. */
export function closeAsk(): void {
  if (!state.open) return;
  state.open = false;
  state.menu = null;
  state.trust = null;
  state.wantKeys = false;
  focus = null;
  area?.blur();
  holdKeys("box", false);
}

/** The last agent, folder, and each agent's model, mode and effort, once, when the log first comes. */
function seed(view: RequestsView | null, folders: string[]): void {
  if (!view) return;
  const models = { "claude-code": view.last.claude_model, codex: view.last.codex_model };
  if (state.seeded) {
    for (const agent of ["claude-code", "codex"] as const) {
      if (models[agent] === state.seededModels[agent]) continue;
      state.seededModels[agent] = models[agent];
      state.models[agent] = models[agent];
    }
    return;
  }
  state.seeded = true;
  state.seededModels = { ...models };
  if (view.last.agent && !state.chosen) state.who = view.last.agent;
  // One a click brought ("+ New in this folder", #263) stays.
  state.folder ??= view.last.folder ?? folders[0] ?? null;
  const last = view.last;
  state.models = { "claude-code": last.claude_model, codex: last.codex_model };
  state.modes = { "claude-code": last.claude_mode ?? modesOf(view, "claude-code")[0] ?? "manual", codex: last.codex_mode ?? modesOf(view, "codex")[0] ?? "edits" };
  state.efforts = { "claude-code": last.claude_effort, codex: last.codex_effort };
}

/** The folders to pick from: the one picked, the log's, the agents' at work. */
const foldersOf = (view: RequestsView | null, sessionFolders: string[]): string[] =>
  [...new Set([...(state.folder ? [state.folder] : []), ...(view?.folders ?? []), ...sessionFolders])];

/** Where what you write outside the box goes (19/12): the box's agent (the log's last until you pick one) and its folder. */
export function askChoice(view: RequestsView | null, sessionFolders: string[]): { who: RequestAgent; folder: string | null } {
  seed(view, foldersOf(view, sessionFolders));
  return { who: state.who, folder: state.folder };
}

/** The box has something to show: it is open, or keeps what you wrote. */
export const askHolds = (): boolean => state.open || state.draft.trim() !== "";

/** The box at the top of the Agents tab, drawn again on every redraw (the text field is kept): one line closed, all of it open. `bots`, after the terminal: each leads to its own section. */
export function askBox(view: RequestsView | null, sessionFolders: string[], bots: HTMLElement[]): HTMLElement {
  const folders = foldersOf(view, sessionFolders);
  lastView = view;
  seed(view, folders);
  // Its line had the keys when the island redrew: they go back to it.
  if (document.activeElement instanceof HTMLElement && document.activeElement.matches(".ask-closed")) lineKeys = true;
  if (!state.open) return closedLine();
  const box = el("div", "ask");
  box.dataset.who = state.who;
  box.tabIndex = -1;
  box.setAttribute("role", "group");
  box.setAttribute("aria-label", t("ask.title"));
  box.addEventListener("pointerdown", (event) => {
    if (event.target instanceof Element && event.target.closest("button")) pressedButton = true;
  }, true);
  // Esc closes the box from anywhere in it, unless a character is being composed.
  const active = document.activeElement;
  keysElsewhere = active instanceof HTMLElement && active !== document.body && active.closest(".ask") === null;
  const focused = active instanceof HTMLElement ? active.closest<HTMLElement>(".ask .ask-puck") : null;
  puckHadFocus = focused?.dataset.who ?? null;
  box.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      shut();
    }
  });
  box.append(head());
  box.append(whoRow(view, bots));
  if (state.trust) {
    box.append(trustPrompt(state.trust));
    return box;
  }
  // With the reviewer on, the box says what it is, and what it misses, before you send (ADR 0006, 12).
  if (state.who === "claude-code" && view?.reviewer.on) box.append(reviewerBadge(view));
  box.append(field());
  if (state.error) box.append(el("div", "ask-error", errorText(state.error)));
  box.append(quietLine(view));
  if (state.menu === "folder") box.append(folderMenu(folders));
  if (state.menu === "model") box.append(modelMenu(view, state.who, closeMenu));
  if (state.menu === "mode") box.append(modeMenu(view, state.who, closeMenu));
  box.append(el("div", "ask-hint", t("ask.keys")));
  return box;
}

/** Closed: one line, what you wrote kept ("Draft: …"), who answers and where; a click opens it. */
function closedLine(): HTMLElement {
  const folder = state.folder;
  const where = [agentName(state.who), ...(folder ? [shortFolder(folder)] : [])].join(" · ");
  const draft = state.draft.trim().replace(/\s+/g, " ");
  const line = button("ask-closed", "", () => {
    openAsk();
    opened();
  });
  line.append(el("b", undefined, `+ ${t("ask.title")}`), el("span", draft ? "ask-draft on" : "ask-draft", draft ? t("ask.draft", draft) : t("ask.placeholder")), el("small", undefined, where));
  line.setAttribute("aria-expanded", "false");
  return line;
}

/** Esc or Close: the box is one line again, what you wrote kept, and the focus on that line (the keys, while the island has them). */
function shut(): void {
  closeAsk();
  lineKeys = true;
  rerender();
}

/** Over it: a new conversation, the list staying under it. Close on the right. */
function head(): HTMLElement {
  const node = el("div", "ask-head");
  node.append(el("b", undefined, t("ask.title")), el("span", "ask-below", t("ask.below")));
  const close = button("btn-neutral ask-close", t("common.close"), shut);
  close.title = t("ask.close");
  node.append(close);
  return node;
}

/** Called once the island drew: the keyboard is taken (only now, the box in sight), and the text field gets back its focus and caret; with none (the trust question), the box takes the focus, so Esc reaches it. */
export function askDrawn(): void {
  const box = document.querySelector<HTMLElement>(".ask");
  const pressed = pressedButton;
  pressedButton = false;
  if (lineKeys) {
    lineKeys = false;
    if (!state.open) document.querySelector<HTMLElement>(".ask-closed")?.focus({ preventScroll: true });
  }
  if (!state.open || !box) return;
  // Into the box when it just opened, or when nothing out of it had them: a pending command must not take an Enter meant for the list (#263).
  const free = !box.contains(document.activeElement) && (state.wantKeys || !keysElsewhere);
  if (state.wantKeys) {
    state.wantKeys = false;
    holdKeys("box", true);
    // Opened over a list scrolled down: back in sight.
    box.scrollIntoView({ block: "nearest" });
  }
  // A redraw while you pick keeps them on the same icon.
  const keysOn = state.focusField ? null : puckHadFocus;
  state.focusField = false;
  puckHadFocus = null;
  const puck = keysOn ? box.querySelector<HTMLElement>(`.ask-puck[data-who="${keysOn}"]`) : null;
  if (puck) {
    puck.focus({ preventScroll: true });
    return;
  }
  if (area?.isConnected) {
    if (focus) {
      // Read first: the focus event itself notes the caret it finds.
      const { start, end } = focus;
      area.focus({ preventScroll: true });
      area.setSelectionRange(start, end);
    } else if (pressed && !box.contains(document.activeElement) && (document.activeElement === document.body || document.activeElement === null)) {
      // A click on one of the box's buttons took the focus, and the redraw
      // took the button: back to the field, or Esc and typing reach nothing.
      // Never from elsewhere: a selection, another field.
      area.focus({ preventScroll: true });
    }
  } else if (free) {
    box.focus({ preventScroll: true });
  }
}

function textField(): HTMLTextAreaElement {
  if (!area) {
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
        if (node.isConnected && document.activeElement !== node) focus = null;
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
    area = node;
  }
  area.placeholder = t("ask.placeholder");
  area.setAttribute("aria-label", t("ask.placeholder"));
  if (area.value !== state.draft) area.value = state.draft;
  area.disabled = state.sending;
  // Measured once it is drawn: detached, it has no height.
  const node = area;
  requestAnimationFrame(() => grow(node));
  return area;
}

/** The field grows with what you write, up to five lines; then it scrolls. */
function grow(node: HTMLTextAreaElement): void {
  if (!node.isConnected) return;
  node.style.height = "auto";
  node.style.height = `${Math.min(node.scrollHeight, MAX_FIELD_HEIGHT)}px`;
}

function keepCaret(): void {
  if (area) focus = { start: area.selectionStart, end: area.selectionEnd };
}

/** "With" the programs, each by name. */
function whoRow(view: RequestsView | null, bots: HTMLElement[]): HTMLElement {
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
const BOX = "ask box";
function addPath(path: string): void {
  const kept = state.draft.trim() ? `${state.draft.trimEnd()} ${path}` : path;
  if (kept.length > MAX_PROMPT) return;
  state.draft = kept;
  putIn(BOX, path);
  if (area) area.value = kept;
}

/** The field: its icon, what you write, Enter. */
function field(): HTMLElement {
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
  focus = area ? { start: area.selectionStart, end: area.selectionEnd } : { start: state.draft.length, end: state.draft.length };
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
function trustPrompt(pending: Pending): HTMLElement {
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
function quietLine(view: RequestsView | null): HTMLElement {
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

/** In the reply's field (21/12): the model, with its effort, for the next message. */
function modelChip(view: RequestsView | null, agent: RequestAgent, open: Menu | null, setOpen: (menu: Menu | null) => void, guide?: Guide): HTMLElement {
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
function ownChip(text: string): HTMLElement {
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
function option(menu: Menu, word: string, value: string, open: string | null, toggle: (menu: Menu) => void): HTMLButtonElement {
  const node = button(`ask-pick ask-opt${open === menu ? " on" : ""}`, `${word} `, () => toggle(menu));
  node.dataset.menu = menu;
  node.append(el("b", undefined, value));
  node.setAttribute("aria-expanded", String(open === menu));
  return node;
}

function toggleMenu(menu: Menu): void {
  state.menu = state.menu === menu ? null : menu;
  rerender();
}

function closeMenu(): void {
  state.menu = null;
  rerender();
}

const modeAbout = (agent: RequestAgent, mode: RequestMode): string =>
  agent === "codex" && mode !== "manual" ? t(`ask.mode.codex.${mode}.about`) : t(`ask.mode.${mode}.about`);

/** The agent's modes as Rust says them, its default first; before the view comes, the one picked. */
function modesOf(view: RequestsView | null, agent: RequestAgent): RequestMode[] {
  return view?.agents.find((a) => a.id === agent)?.modes ?? [state.modes[agent]];
}

/** The mode menu: each of the agent's modes, what it does, the one picked. */
function modeMenu(view: RequestsView | null, agent: RequestAgent, done: () => void): HTMLElement {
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

function folderMenu(folders: string[], done: () => void = closeMenu): HTMLElement {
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
function chosenModel(view: RequestsView | null, agent: RequestAgent): ModelInfo {
  const id = state.models[agent];
  return modelsOf(view, agent).find((m) => m.id === id) ?? { id, name: id, about: "", efforts: [] };
}

/** The effort picked, if the model takes it: otherwise the agent's own. */
const effortFor = (model: ModelInfo, agent: RequestAgent): string => (model.efforts.includes(state.efforts[agent]) ? state.efforts[agent] : "");

/** The levels with a word of their own; another one shows as the CLI names it. */
const EFFORT_NAMES = ["low", "medium", "high", "xhigh", "max", "ultra"] as const;
const isEffortName = (effort: string): effort is (typeof EFFORT_NAMES)[number] => (EFFORT_NAMES as readonly string[]).includes(effort);
const effortName = (effort: string): string => (isEffortName(effort) ? t(`ask.effort.${effort}`) : effort);

/** Ultracode is on, and Claude Code says it can be. */
const ultracodeOn = (view: RequestsView | null, agent: RequestAgent): boolean =>
  agent === "claude-code" && state.ultracode && view?.agents.some((a) => a.id === agent && a.ultracode) === true;

/** The model menu: each model with what it is for; under them the effort, and Ultracode for Claude Code. */
function modelMenu(view: RequestsView | null, agent: RequestAgent, done: () => void): HTMLElement {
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
function modelName(model: ModelInfo, long: boolean): string {
  if (!model.id) return t(long ? "ask.modelDefaultLong" : "ask.modelDefault");
  return model.name || model.id;
}

/** "…/projetos/api": the last two folders of a path. */
export function shortFolder(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length <= 2 ? path : `…/${parts.slice(-2).join("/")}`;
}

/** What Rust answers when a request does not start, worded for you (the box's, or a reply's to `who`, #263); anything else is the CLI's own. */
export function errorText(code: string, who: RequestAgent = state.who): string {
  switch (code) {
    case "missing-agent":
      return t("ask.err.missing", agentName(who));
    case "busy":
      return t("ask.err.busy");
    case "invalid":
      return t("ask.err.invalid");
    case "no-folder":
      return t("ask.err.folder");
    case "codex-mcp":
      return t("ask.err.codexMcp");
    case "closing":
      return t("ask.err.closing");
    case "folder-moved":
      return t("ask.err.folderMoved");
    case "chat-busy":
      return t("ask.err.chatBusy");
    case "queue-full":
      return t("ag.queueFull");
    default:
      return attachError(code) ?? code;
  }
}

/**
 * Talk to the agent from the peek or under its guide (19/12): what you wrote goes alone, as the
 * box sends it, to its agent, in its folder, with its model ("sent"). Not
 * sent, the box holds it above what it had, open on why: no folder, a folder
 * to trust, an error ("boxed"); too long for the box with it, the peek keeps it ("kept").
 */
export async function askNow(prompt: string, view: RequestsView | null, sessionFolders: string[], agent?: RequestAgent, files: Attached[] = [], typed = ""): Promise<"sent" | "boxed" | "kept"> {
  lastView = view;
  seed(view, foldersOf(view, sessionFolders));
  const who = agent ?? state.who;
  const asked = state.trust;
  if (state.folder && (await send(pendingOf(prompt, typed, state.folder, who, files)))) return "sent";
  // The box holds another agent's words, or would be too long with them: the line keeps it.
  const kept = state.draft.trim() ? `${prompt}\n\n${state.draft}` : prompt;
  if (kept.length > MAX_PROMPT || !attachFits(BOX, files) || (who !== state.who && (state.draft.trim() || attached(BOX).length > 0))) return "kept";
  const why = state.folder ? state.error : "no-folder";
  // Only this one's folder to trust: one asked before was for other words.
  const trust = state.trust === asked ? null : state.trust;
  // Under a guide in Agents: that guide answers it, in the box.
  state.who = who;
  if (agent) state.chosen = true;
  openAsk();
  state.draft = kept;
  putIn(BOX, prompt, typed);
  if (area) area.value = kept;
  focus = { start: prompt.length, end: prompt.length };
  state.error = why;
  state.trust = trust;
  attachPut(BOX, files);
  return "boxed";
}

/** Your Enter: the request goes, or the box says why not. */
async function submit(): Promise<void> {
  if (state.sending) return;
  const prompt = withFiles(BOX, state.draft);
  if (!prompt || !attachReady(BOX, () => void submit())) return;
  if (!state.folder) {
    state.error = "no-folder";
    rerender();
    return;
  }
  await send(pendingOf(prompt, typedIn(BOX, state.draft), state.folder, state.who, attached(BOX)));
}

/** A request with the box's choices: its agent, model, mode and effort. */
function pendingOf(prompt: string, typed: string, folder: string, agent: RequestAgent, files: Attached[]): Pending {
  const model = chosenModel(lastView, agent);
  return { agent, model: model.id, mode: state.modes[agent], effort: effortFor(model, agent), ultracode: ultracodeOn(lastView, agent), folder, prompt, typed, resume: null, files };
}

/** One request, exactly as it was sent; true once it went. */
async function send(pending: Pending): Promise<boolean> {
  if (state.sending) return false;
  state.sending = true;
  state.error = null;
  rerender();
  try {
    const id = await api.requestsStart(pending);
    wroteIt(id, pending.typed);
    attachSent(BOX, pending.files);
    // What you wrote since, if anything, stays; so does what was there before a message from the peek put above it.
    const kept = state.draft.trim() === pending.prompt ? "" : state.draft.startsWith(`${pending.prompt}\n\n`) ? state.draft.slice(pending.prompt.length + 2) : null;
    if (kept !== null) {
      state.draft = kept;
      if (!kept) emptied(BOX);
      if (area) area.value = kept;
    }
    state.sending = false;
    closeAsk();
    sent(id);
    rerender();
    return true;
  } catch (error) {
    state.sending = false;
    const code = typeof error === "string" ? error : String(error);
    if (code.startsWith("untrusted:")) state.trust = { ...pending, folder: code.slice("untrusted:".length) };
    else state.error = code;
  }
  rerender();
  return false;
}

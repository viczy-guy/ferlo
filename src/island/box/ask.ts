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

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type RequestAgent, type RequestMode, type RequestsView, type Reviewer, type Attached } from "../../shared/ipc";
import { agentName } from "../notch";
import { putIn } from "./typed";
import { BOX, field, quietLine, reviewerBadge, trustPrompt, whoRow } from "./field";
import { closeMenu, folderMenu, modelMenu, modeMenu, modesOf, shortFolder } from "./menus";
import { errorText } from "./send";

export { replyOptions, reviewerBadge } from "./field";
export { choicesFor, type Menu, ownModel, pickedSay, setTalkMenu, shortFolder, talkChips, type TalkMenu, talkMenuOpen, useMode } from "./menus";
export { askNow, errorText } from "./send";

/** A request as you sent it: what "Trust and send" sends, exactly. */
export interface Pending {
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

export const MAX_PROMPT = 20_000;
/** Five lines of the field. */
export const MAX_FIELD_HEIGHT = 96;

export const state = {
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
  /** The requests' view as the box last drew it: Enter sends what it showed. */
  lastView: null as RequestsView | null,
  /** One text field across redraws: an agent's event redraws the island while you type. */
  area: null as HTMLTextAreaElement | null,
  focus: null as { start: number; end: number } | null,
};

/** The reviewer as it comes (`Reviewer::default` in ferlo-core): nobody adjusted it. */
export const asItCame = (r: Reviewer): boolean =>
  [...r.looks].sort().join() === "logic,security,tests" && r.strictness === "normal" && r.model === "same" && r.instruction === "";

/** One of the row's icons had the keys when the island redrew: they go back to it. */
let puckHadFocus: string | null = null;
/** Something out of the box had the keys when the island redrew (the list below it): a redraw never moves them into the box. */
let keysElsewhere = false;

export let rerender: () => void = () => {
  /* Set by the island. */
};
export let sent: (id: string) => void = () => {
  /* Set by the island. */
};
/** Opened by a click on its line, or a conversation's Continue: the island shows it, over the Agents tab's list, as for the mascot's click. */
let opened: () => void = () => {
  /* Set by the island. */
};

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
export function openAsk(picked?: RequestAgent): void {
  state.open = true;
  state.menu = null;
  state.error = null;
  state.trust = null;
  if (picked) {
    state.who = picked;
    state.chosen = true;
  }
  state.focus = { start: state.draft.length, end: state.draft.length };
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
    state.focus = { start: caret, end: caret };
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
  state.focus = null;
  state.area?.blur();
  holdKeys("box", false);
}

/** The last agent, folder, and each agent's model, mode and effort, once, when the log first comes. */
export function seed(view: RequestsView | null, folders: string[]): void {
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
export const foldersOf = (view: RequestsView | null, sessionFolders: string[]): string[] =>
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
  state.lastView = view;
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
  if (state.area?.isConnected) {
    if (state.focus) {
      // Read first: the focus event itself notes the caret it finds.
      const { start, end } = state.focus;
      state.area.focus({ preventScroll: true });
      state.area.setSelectionRange(start, end);
    } else if (pressed && !box.contains(document.activeElement) && (document.activeElement === document.body || document.activeElement === null)) {
      // A click on one of the box's buttons took the focus, and the redraw
      // took the button: back to the field, or Esc and typing reach nothing.
      // Never from elsewhere: a selection, another field.
      state.area.focus({ preventScroll: true });
    }
  } else if (free) {
    box.focus({ preventScroll: true });
  }
}

/**
 * The Terminal's section (#305): your shell, or an agent going on with a
 * conversation in it (#262). It starts on your click alone (ADR 0006, 13)
 * and runs while the island is closed or on another section; the sidebar's
 * green dot says so. Its size is the section's: the island's grip grows it.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { TerminalResume } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { agentName } from "../notch";
import { blurTerminal, endTerminal, startTerminal, terminalAt, terminalDrawn, terminalError, terminalFocused, terminalHost, terminalResuming, terminalState } from "./terminal";

let hooks: { redraw: () => void; open: () => void; talk: (resume: TerminalResume) => void } = {
  redraw: () => { /* Set by the island. */ },
  open: () => { /* Set by the island. */ },
  talk: () => { /* Set by the island. */ },
};
/** `open`: the island on this section; `talk`: the conversation's own history. */
export function setShellHooks(on: typeof hooks): void {
  hooks = on;
}

export const shellLive = (): boolean => ["starting", "on"].includes(terminalState());

/** The keys go to the shell once drawn: its section was just opened, or it had them when the island redrew. */
let wantKeys = false;

/** The box at its taller size (21/12). */
let big = false;
/** A conversation to go on with while a shell runs: the Terminal asks first (21/12). */
let waiting: { resume: TerminalResume; title: string } | null = null;
/** The title of the conversation going on in it. */
let resumedTitle = "";
/** The question just came: the keys go to it, not to the shell. */
let askFresh = false;

/** The section opened by a click: a shell running takes the keys. */
export function shellOpened(): void {
  wantKeys = true;
}

/** A click on the terminal's own icon or button: the click that starts your shell, unless one runs. */
export function openShell(): void {
  if (!shellLive()) {
    // A shell of your own now: the conversation it asked about is no longer.
    waiting = null;
    startTerminal(hooks.redraw);
  }
  hooks.open();
}

/**
 * "Continue" in a conversation's history (#262): the agent goes on with it
 * there. While a shell runs, the Terminal opens asking whether to end it:
 * ending it is yours to say.
 */
export function continueInTerminal(resume: TerminalResume, title = ""): void {
  if (shellLive()) {
    waiting = { resume, title };
    askFresh = true;
  } else go(resume, title);
  hooks.open();
}

function go(resume: TerminalResume, title: string): void {
  waiting = null;
  resumedTitle = title;
  startTerminal(hooks.redraw, resume);
}

/** "The island's terminal is in use. End it and go on with “…” there?" */
function asking(): HTMLElement[] {
  const now = waiting;
  if (!now) return [];
  const node = el("div", "box-confirm term-ask");
  node.setAttribute("role", "group");
  const question = now.title ? t("ask.term.busy", now.title) : t("ask.term.busyNone");
  node.setAttribute("aria-label", question);
  const row = el("div", "box-buttons");
  row.append(keepFocus(button("btn-neutral", t("ask.term.keep"), () => {
    waiting = null;
    wantKeys = true;
    hooks.redraw();
  }), "term keep"), keepFocus(button("btn-allow", t("ask.term.swap"), () => {
    endTerminal();
    wantKeys = true;
    go(now.resume, now.title);
    hooks.redraw();
  }), "term swap"));
  node.append(el("p", undefined, question), row);
  return [node];
}

export function shellItems(): HTMLElement[] {
  wantKeys ||= terminalFocused();
  const now = terminalState();
  const resumed = now === "off" || now === "failed" ? null : terminalResuming();
  const words = el("div");
  words.append(
    el("h2", undefined, t("tabs.terminal")),
    el("p", undefined, now === "ended" ? t("ask.term.ended") : resumed ? resumedLine(resumed) : t(terminalAt() ? "ask.term.there" : "ask.term.what")),
  );
  const head = el("div", "main-head");
  head.append(words);
  const start = (): void => {
    wantKeys = true;
    waiting = null;
    startTerminal(hooks.redraw);
    hooks.redraw();
  };
  if (now === "off" || now === "failed") {
    return [
      head,
      ...asking(),
      ...(now === "failed" ? [el("div", "ask-error", failure(terminalError()))] : []),
      el("p", "tab-none", t("ask.term.hint")),
      button("btn-allow term-open", t("ask.term.open"), start),
    ];
  }
  const size = keepFocus(button("btn-neutral", t(big ? "ask.term.smaller" : "ask.term.bigger"), () => {
    big = !big;
    hooks.redraw();
  }), "term size");
  size.setAttribute("aria-pressed", String(big));
  const buttons = el("div", "term-buttons");
  buttons.append(size, now === "ended"
    ? button("btn-allow", t("ask.term.again"), start)
    : button("btn-neutral", t("ask.term.end"), () => {
      endTerminal();
      hooks.redraw();
    }));
  head.append(buttons);
  const host = terminalHost();
  host.classList.toggle("ask-term--big", big);
  return [head, ...asking(), host, ...(resumed ? [button("main-back", `‹ ${t("ask.term.talk")}`, () => hooks.talk(resumed))] : [])];
}

/** "Claude Code · continuing “…”", or the conversation without its title. */
function resumedLine(resumed: TerminalResume): string {
  const name = agentName(resumed.agent === "claude" ? "claude-code" : "codex");
  return resumedTitle ? t("ask.term.resumedTitle", name, resumedTitle) : t("ask.term.resumed", name);
}

/** Once the island drew; the keys go after a redraw's own (`keepFocus`), so the sidebar's line clicked does not keep them. */
export function shellDrawn(shown: boolean): void {
  // The question stands: the keys go to it, never to the shell behind it.
  if (shown && waiting) {
    const keys = askFresh || wantKeys;
    askFresh = false;
    wantKeys = false;
    blurTerminal();
    if (keys) queueMicrotask(() => document.querySelector<HTMLElement>(".term-ask .btn-allow")?.focus());
    return;
  }
  const keys = wantKeys && shellLive();
  wantKeys = false;
  if (!shown) blurTerminal();
  else queueMicrotask(() => terminalDrawn(keys));
}

/** Why the terminal did not start, in words. */
function failure(code: string): string {
  switch (code) {
    case "closing":
      return t("ask.err.closing");
    case "gone":
      return t("ask.term.gone");
    case "no-folder":
      return t("ask.term.noFolder");
    case "no-agent":
      return t("ask.term.noAgent");
    default:
      return t("ask.term.failed");
  }
}

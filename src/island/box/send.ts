import { attachError } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type RequestAgent, type RequestsView, type Attached } from "../../shared/ipc";
import { agentName } from "../notch";
import { wroteIt } from "./typed";
import { foldersOf, seed, sent, state } from "./ask";
import { choicesFor } from "./menus";

/** What Rust answers for a folder Ferlo has not worked in yet (ADR 0006); the folder comes after it. */
const UNTRUSTED = "untrusted:";

/** A folder to trust before the message goes, asked where the message waits. */
export interface Asked {
  folder: string;
  trusting: boolean;
}

/** What Rust answers when a request does not start, worded for you (a message to `who`); anything else is the CLI's own. */
export function errorText(code: string, who: RequestAgent): string {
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
    case "box-full":
      return t("ask.err.boxFull");
    case "queue-full":
      return t("ag.queueFull");
    default:
      return attachError(code) ?? code;
  }
}

/**
 * Starts a conversation with what you wrote in the field `key` (19/12), in
 * the folder and with the choices picked. Not sent, it waits in that field,
 * with why under it (`heldNode`).
 */
export async function askNow(key: string, prompt: string, view: RequestsView | null, sessionFolders: string[], agent: RequestAgent, files: Attached[] = [], typed = ""): Promise<boolean> {
  seed(view, foldersOf(view, sessionFolders));
  state.held.delete(key);
  if (!state.folder) {
    hold(key, agent, "no-folder");
    return false;
  }
  try {
    const id = await api.requestsStart({ agent, ...choicesFor(view, agent), folder: state.folder, prompt, typed, resume: null, files });
    wroteIt(id, typed, files);
    sent(id);
    return true;
  } catch (failure) {
    hold(key, agent, typeof failure === "string" ? failure : String(failure));
    return false;
  }
}

/** The message in the field `key` did not go: `why`, a code of Rust's or words. */
export function hold(key: string, agent: RequestAgent, why: string): void {
  const asks = why.startsWith(UNTRUSTED) ? { folder: why.slice(UNTRUSTED.length), trusting: false } : null;
  state.held.set(key, { agent, why: asks ? null : why, asks });
}

/** Writing in the field again: why it did not go is over (true: it was shown). A folder to trust still waits. */
export function heldOver(key: string): boolean {
  return state.held.get(key)?.asks === null && state.held.delete(key);
}

/** Your "Trust and send" is on its way: what it sends changes no more. */
export const trusting = (key: string): boolean => state.held.get(key)?.asks?.trusting === true;

/** Under the field `key`, why its message did not go, or its folder to trust: `go` sends it again once trusted. */
export function heldNode(key: string, go: () => void, redraw: () => void): HTMLElement[] {
  const held = state.held.get(key);
  if (!held) return [];
  if (!held.asks) return [el("div", "ask-error", errorText(held.why ?? "", held.agent))];
  return [trustBox(held.asks, (answer) => {
    // Another message since: this answer is for nothing now.
    if (state.held.get(key) !== held) return;
    state.held.delete(key);
    if (answer === "trusted") go();
    else if (answer !== "no") hold(key, held.agent, answer);
  }, redraw)];
}

/** "Trust this folder?": once per folder, and it says what trusting means. `answer`: "trusted", "no", or why it could not. */
export function trustBox(asked: Asked, answer: (said: string) => void, redraw: () => void): HTMLElement {
  const box = el("div", "ask-trust");
  box.append(el("b", undefined, t("ask.trust.title")), el("code", "ask-path", asked.folder), el("p", undefined, t("ask.trust.text")));
  const actions = el("div", "actions");
  const yes = button("btn-allow", t("ask.trust.yes"), () => {
    if (asked.trusting) return;
    asked.trusting = true;
    redraw();
    api.requestsTrust(asked.folder).then(
      (resolved) => answer(resolved === asked.folder ? "trusted" : "invalid"),
      (error: unknown) => answer(error === "folder-changed" ? "folder-moved" : "invalid"),
    ).finally(() => {
      asked.trusting = false;
      redraw();
    });
  });
  yes.disabled = asked.trusting;
  actions.append(yes, button("btn-neutral", t("ask.trust.no"), () => {
    answer("no");
    redraw();
  }));
  box.append(actions);
  return box;
}

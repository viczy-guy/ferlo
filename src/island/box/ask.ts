/**
 * What a new conversation goes with (#86, ADR 0006): the folder, and each
 * agent's model, mode and effort, shared by the fields that start one and by
 * a conversation's reply. Only a gesture starts an agent: nothing that
 * arrives writes in them.
 *
 * View state only: the requests themselves live in Rust.
 */

import { api, type RequestAgent, type RequestMode, type RequestsView, type Reviewer } from "../../shared/ipc";
import { modesOf } from "./menus";
import type { Asked } from "./send";

export { replyOptions, reviewerBadge } from "./field";
export { choicesFor, type Menu, ownModel, pickedSay, setTalkMenu, shortFolder, talkChips, talkPicked, type TalkMenu, talkMenuOpen, useMode } from "./menus";
export { type Asked, askNow, errorText, heldNode, heldOver, hold, trustBox, trusting } from "./send";

export const MAX_PROMPT = 20_000;

export const state = {
  who: "claude-code" as RequestAgent,
  models: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
  modes: { "claude-code": "manual", codex: "edits" } as Record<RequestAgent, RequestMode>,
  /** "" is the agent's own effort. */
  efforts: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
  /** Claude Code's Ultracode: while Ferlo runs, kept nowhere (Claude Code keeps it nowhere either). */
  ultracode: false,
  folder: null as string | null,
  /** The messages that did not go, each by the field it waits in: why, or the folder to trust first. */
  held: new Map<string, { agent: RequestAgent; why: string | null; asks: Asked | null }>(),
  /** The system's folder picker is open: the island's blur is not a click elsewhere. */
  picking: false,
  /** The last choices, taken once from the log. */
  seeded: false,
  /** The models new conversations start with, as last read: a new one in Settings › Inteligência reaches the fields. */
  seededModels: { "claude-code": "", codex: "" } as Record<RequestAgent, string>,
};

/** The reviewer as it comes (`Reviewer::default` in ferlo-core): nobody adjusted it. */
export const asItCame = (r: Reviewer): boolean =>
  [...r.looks].sort().join() === "logic,security,tests" && r.strictness === "normal" && r.model === "same" && r.instruction === "";

export let rerender: () => void = () => {
  /* Set by the island. */
};
export let sent: (id: string) => void = () => {
  /* Set by the island. */
};

export function setAskHooks(redraw: () => void, onSent: (id: string) => void): void {
  rerender = redraw;
  sent = onSent;
}

/**
 * Who holds the keyboard (ADR 0006: the island never takes it by itself):
 * a click that keeps the island open (#255), a field you clicked (a
 * notice's, #91; a reply's, #263). The island holds it
 * while one does, and gives it back once
 * none does: one giving it back never takes it from another.
 */
export type KeyHolder = "click" | "field";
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
  if (view.last.agent) state.who = view.last.agent;
  // One a click brought stays.
  state.folder ??= view.last.folder ?? folders[0] ?? null;
  const last = view.last;
  state.models = { "claude-code": last.claude_model, codex: last.codex_model };
  state.modes = { "claude-code": last.claude_mode ?? modesOf(view, "claude-code")[0] ?? "manual", codex: last.codex_mode ?? modesOf(view, "codex")[0] ?? "edits" };
  state.efforts = { "claude-code": last.claude_effort, codex: last.codex_effort };
}

/** The folders to pick from: the one picked, the log's, the agents' at work. */
export const foldersOf = (view: RequestsView | null, sessionFolders: string[]): string[] =>
  [...new Set([...(state.folder ? [state.folder] : []), ...(view?.folders ?? []), ...sessionFolders])];

/** Where what you write goes until you pick (19/12): the last agent that answered, and the folder. */
export function askChoice(view: RequestsView | null, sessionFolders: string[]): { who: RequestAgent; folder: string | null } {
  seed(view, foldersOf(view, sessionFolders));
  return { who: state.who, folder: state.folder };
}

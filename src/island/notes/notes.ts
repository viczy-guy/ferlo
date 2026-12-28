/**
 * Notas (20/12, 21/12): the Obsidian vault picked in Settings, inside the
 * island. Its folders, a search of names and text, the map of its [[links]],
 * your favorites and the vault's health (`health.ts`); a note opens in the side panel, read as in Obsidian or written
 * block by block, with the ObsidianBot's conversation about it at the left.
 * It is written only by Rust, over what was read (`src-tauri/src/notes.rs`),
 * which also keeps the hidden folders out. View state only: the vault is Rust's.
 */

import { t } from "../../shared/i18n";
import { api, type IslandPrefs, type NoteDoc, type VaultView } from "../../shared/ipc";
import { fieldText, fillField } from "../notices/field";
import { askBot, botConv, botEscape, errorWords as botError, setBotModel, showConv } from "./bot";
import { type HealthKit, setHealthPrefs } from "./health";
import { type DrawHooks, forgetPictures } from "./markdown";
import { state } from "./state";
import { botActions, refOf, search, since } from "./list";
import { leaveBlock } from "./edit";

export { notesItems } from "./list";
export { notePanel } from "./panel";

export interface NoteActions {
  redraw: () => void;
  toast: (text: string, back?: () => void) => void;
  /** Settings › Notas. */
  settings: () => void;
}

export const ASK = "notes ask";
export const EDIT = "notes edit";
/** Edição's toolbar: what goes before and after the caret, and its name. */
export const MARKS = [["B", "**", "**", "notes.md.bold"], ["•", "- ", "", "notes.md.list"], ["☐", "- [ ] ", "", "notes.md.task"], ["[[ ]]", "[[", "]]", "notes.md.link"], ["==", "==", "==", "notes.md.mark"], ["›", "> [!note] ", "", "notes.md.callout"]] as const;
export const SEARCH_MS = 160;
export const RENDER_MS = 220;

let inObsidian = false;
let loading = false;
let loadAgain = false;
export const unfolded = new Set<string>();

export const trail: string[] = [];
/** What is written and not saved yet, by note: kept while you look at another. */
export const drafts = new Map<string, { text: string; stamp: string; doc: NoteDoc }>();

/** Callouts folded, or opened, against how they are written: "path line". */
const flipped = new Set<string>();
export const settled = new Set<number>();

/** The ObsidianBot's conversation is in sight, not the notes. */
export const notesTalking = (): boolean => state.chatting && state.botOn;

export const redraw = (): void => state.actionsNow?.redraw();

/**
 * The preferences: another vault is read anew, and what was open or proposed
 * in the one before goes. The same one is read again too, once read: Rust
 * says a change of the hidden folders this way.
 */
export function setNotesPrefs(prefs: IslandPrefs): void {
  inObsidian = prefs.notes_obsidian;
  state.botOn = prefs.notes_bot;
  setHealthPrefs(prefs);
  if (!state.botOn) state.chatting = false;
  setBotModel(prefs.bot_model);
  if (prefs.notes_vault === state.vaultPath) {
    if (state.vault) void loadNotes();
    return;
  }
  state.vaultPath = prefs.notes_vault;
  forgetPictures();
  state.vault = null;
  state.hits = null;
  state.open = null;
  trail.length = 0;
  drafts.clear();
  state.editing = null;
  state.proposal = null;
  state.about = null;
  if (state.vaultPath) void loadNotes();
}

/** Told each time the vault is read, or could not be: a credential not seen before comes out of the island (21/12). */
let onRead: (view: VaultView) => void = () => undefined;
export function whenVaultRead(next: (view: VaultView) => void): void {
  onRead = next;
}

/** The vault read again (Rust reads only what changed); a note no longer in it (hidden, deleted) closes. */
export async function loadNotes(): Promise<void> {
  if (!state.vaultPath) return;
  if (loading) {
    loadAgain = true;
    return;
  }
  loading = true;
  const before = state.vault?.hidden.join("\n");
  try {
    state.vault = await api.notesView();
  } catch (why) {
    state.vault = { vault: null, notes: [], folders: [], recent: [], truncated: false, error: String(why), hidden: [] };
  }
  loading = false;
  const now = state.vault;
  onRead(now);
  // Other folders hidden: what was found or is open is asked for again, and Rust refuses what is hidden now.
  if (before !== undefined && before !== now.hidden.join("\n")) {
    if (state.hits !== null) search(fieldText(ASK));
    if (state.open) {
      const path = state.open.path;
      void api.notesRead(path).then((note) => {
        if (state.open?.path === path) state.open = note;
      }, () => {
        if (state.open?.path !== path) return;
        if (state.about?.path === path) state.about = null;
        shut();
        if (botConv() === null) state.chatting = false;
      }).finally(redraw);
    }
  }
  const listed = (path: string): boolean => now.truncated || now.notes.some((note) => note.path === path);
  if (state.about && !listed(state.about.path)) state.about = null;
  if (state.open && state.proposal === null && !listed(state.open.path)) {
    leaveBlock(false);
    forgetPictures();
    state.open = null;
    trail.length = 0;
    if (botConv() === null) state.chatting = false;
  }
  if (loadAgain) {
    loadAgain = false;
    void loadNotes();
  }
  redraw();
}

/** Another part asks for a guide (the alerts, the bot): the section is open already. */
window.addEventListener("ferlo:notes-view", (event) => {
  const detail: unknown = event instanceof CustomEvent ? event.detail : null;
  if (detail !== "health" && detail !== "favs") return;
  state.look = detail;
  state.chatting = false;
  state.hits = null;
  fillField(ASK, "", 0);
  redraw();
});

/** What the catalog tells of the folder of notes (27/12). */
export const vaultState = (): "none" | "reading" | "lost" | "ok" => (!state.vaultPath ? "none" : !state.vault ? "reading" : state.vault.error ? "lost" : "ok");
/** How many notes, for the sidebar. */
export const notesCount = (): number => state.vault?.notes.length ?? 0;
/** The vault's notes, as read (Ferlo's line finds one by its name, 23/12). */
export const vaultNotes = (): VaultView["notes"] => state.vault?.notes ?? [];

/** Off in Settings, the ObsidianBot reads nothing: Agents shows no line nor page of it. */
export const notesBotOn = (): boolean => state.botOn;

/** From the ObsidianBot's page in Agents: Notas opens on that conversation. */
export function openBotChat(id: number): void {
  if (!state.botOn) return;
  state.chatting = true;
  showConv(id);
}
/** "ferlo:bot-ask" (21/12): Notas shows the bot, in a new conversation, asking `text`. */
export function askFromAway(text: string, actions: NoteActions): void {
  if (!state.botOn) return;
  state.chatting = true;
  state.about = null;
  showConv(null);
  void askBot(text, null, botActions(actions));
}

/** The notes opened last, the newest first: what a task can be tied to (21/12). */
export const recentNotes = (): VaultView["notes"] => (state.vault?.recent ?? []).flatMap((at) => state.vault?.notes[at] ?? []);

export const errorWords = (code: string): string => {
  switch (code) {
    case "no-vault": return t("notes.err.noVault");
    case "invalid": return t("notes.err.invalid");
    case "changed": return t("notes.err.changed");
    case "too-big": return t("notes.err.tooBig");
    case "taken": return t("notes.err.taken");
    case "secret": return t("obsbot.err.secret");
    case "hidden": return t("notes.err.hidden");
    default: return botError(code);
  }
};

export const hooks: DrawHooks = {
  link: (path) => void openNote(path, true),
  url: (url) => {
    if (state.open) void api.notesOpen(state.open.path, url).catch((why: unknown) => fail(String(why)));
  },
  fold: {
    shut: (line, folded) => flipped.has(`${state.open?.path} ${line}`) !== folded,
    toggle: (line) => {
      const key = `${state.open?.path} ${line}`;
      if (!flipped.delete(key)) flipped.add(key);
      redraw();
    },
  },
};

export function fail(why: string): void {
  state.problem = errorWords(why);
  redraw();
}

/** Saúde's "Abrir": here, never in Obsidian, with the line in sight once drawn. */
function openAt(path: string, line: number): void {
  void openNote(path, false, undefined, true).then(() => window.requestAnimationFrame(() => {
    if (state.open?.path !== path) return;
    const body = document.querySelector<HTMLElement>(".side-panel .panel-body--note");
    const at = [...(body?.querySelectorAll<HTMLElement>("[data-from]") ?? [])].filter((node) => Number(node.dataset.from) <= line).at(-1);
    if (body && at) body.scrollTop += at.getBoundingClientRect().top - body.getBoundingClientRect().top - body.clientHeight / 3;
  }));
}

export const kitOf = (actions: NoteActions): HealthKit => ({
  redraw: actions.redraw,
  toast: actions.toast,
  fail,
  open: (path) => void openNote(path),
  openAt,
  reload: () => void loadNotes(),
  since,
  drafted: (path) => drafts.has(path),
  botOn: state.botOn,
});

/**
 * A note clicked (in the list, the map, a link, the bot's answer): in the
 * panel, with the bot's conversation about it at the left, or in Obsidian
 * when Settings say so. `linked`: from another note, which ‹ goes back to;
 * `change`, a change the bot proposed; `here`, never in Obsidian (‹, Recarregar).
 */
export async function openNote(path: string, linked = false, change?: number, here = false): Promise<void> {
  if (inObsidian && change === undefined && !here) {
    await api.notesOpen(path).catch((why: unknown) => fail(String(why)));
    return;
  }
  leaveBlock(false);
  if (state.open && state.open.path !== path) {
    keepDraft();
    if (linked) trail.push(state.open.path);
    else trail.length = 0;
  }
  state.problem = null;
  state.proposal = change ?? null;
  const from = state.vaultPath;
  try {
    const note = await api.notesRead(path);
    // Another vault meanwhile: the note read was the other's.
    if (state.vaultPath !== from) return;
    // Read again for each note opened, once it is read: a redraw meanwhile drew the last one's.
    if (state.open?.path !== path) forgetPictures();
    state.open = note;
    state.mode = drafts.has(path) ? "edit" : "read";
    // As in the plan (20/12): the conversation comes to the left, about this note while nothing is asked in it.
    if (state.botOn && !state.chatting) {
      state.chatting = true;
      showConv(null);
    }
    if (state.botOn && botConv() === null) state.about = note.secret ? null : refOf(note);
  } catch (why) {
    fail(String(why));
    return;
  }
  void loadNotes();
  redraw();
}

/** A draft that changes nothing is not kept. */
function keepDraft(): void {
  if (!state.open) return;
  const draft = drafts.get(state.open.path);
  if (draft && draft.text === state.open.text) drafts.delete(state.open.path);
}

/** × on the note: with nothing asked about it, the conversation goes too. */
export function closeNote(): void {
  shut();
  if (botConv() === null) {
    state.chatting = false;
    state.about = null;
  }
  redraw();
}

export function shut(): void {
  leaveBlock(false);
  keepDraft();
  forgetPictures();
  state.open = null;
  trail.length = 0;
  state.proposal = null;
  state.conflict = null;
  state.problem = null;
}

export function back(): void {
  const to = trail.pop();
  if (!to) return;
  leaveBlock(false);
  keepDraft();
  const at = trail.length;
  void openNote(to, true, undefined, true).then(() => {
    // The way back is not a way forward.
    trail.length = at;
  });
}

/** Esc: a menu, the block written, the open note, the conversation, then the search; `false` when none was. */
export function notesEscape(): boolean {
  if (botEscape()) {
    redraw();
    return true;
  }
  if (state.editing) {
    leaveBlock(true);
    return true;
  }
  if (state.open) {
    closeNote();
    return true;
  }
  if (state.chatting) {
    state.chatting = false;
    redraw();
    return true;
  }
  if (state.hits !== null) {
    state.hits = null;
    fillField(ASK, "", 0);
    redraw();
    return true;
  }
  return false;
}

/**
 * Notas (20/12, 21/12): the Obsidian vault picked in Settings, inside the
 * island. Its folders, a search of names and text, the map of its [[links]],
 * your favorites and the vault's health (`health.ts`); a note opens in the side panel, read as in Obsidian or written
 * block by block, with the ObsidianBot's conversation about it at the left.
 * It is written only by Rust, over what was read (`src-tauri/src/notes.rs`),
 * which also keeps the hidden folders out. View state only: the vault is Rust's.
 */

import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type IslandPrefs, type NoteBlock, type NoteDoc, type NoteHit, type NoteRef, type NoteView, type VaultView } from "../../shared/ipc";
import { attached, attaches, attachPut, attachReady, attachSent, withFiles } from "../attach/attach";
import { focusOnDraw, keepFocus } from "../history/history";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { panelSaved, sidePanel } from "../panel/panel";
import { nowHere } from "../tasks/store";
import { askBot, BOT_FIELD, type BotActions, botCard, botChat, convsNode, botConv, botEscape, botItems, errorWords as botError, focusBot, quickText, setBotModel, showConv } from "./bot";
import { graph, HUES } from "./graph";
import { favsGuide, type HealthKit, healthGuide, healthStrip, setHealthPrefs, star } from "./health";
import { block as drawBlock, type DrawHooks, drawDoc, forgetPictures, props as drawProps } from "./markdown";

export interface NoteActions {
  redraw: () => void;
  toast: (text: string, back?: () => void) => void;
  /** Settings › Notas. */
  settings: () => void;
}

const ASK = "notes ask";
const EDIT = "notes edit";
/** Edição's toolbar: what goes before and after the caret, and its name. */
const MARKS = [["B", "**", "**", "notes.md.bold"], ["•", "- ", "", "notes.md.list"], ["☐", "- [ ] ", "", "notes.md.task"], ["[[ ]]", "[[", "]]", "notes.md.link"], ["==", "==", "==", "notes.md.mark"], ["›", "> [!note] ", "", "notes.md.callout"]] as const;
const SEARCH_MS = 160;
const RENDER_MS = 220;

/** The vault picked, as the preferences say; none until one is. */
let vaultPath: string | null = null;
let inObsidian = false;
let botOn = true;
let vault: VaultView | null = null;
let loading = false;
let loadAgain = false;
let look: "convs" | "favs" | "folders" | "map" | "health" = "folders";
const unfolded = new Set<string>();
let hits: NoteHit[] | null = null;
let searchAt = 0;
let searchTimer: number | undefined;

/** The note in the panel, and the ones it came from by a link (‹). */
let open: NoteView | null = null;
const trail: string[] = [];
let mode: "read" | "edit" = "read";
/** What is written and not saved yet, by note: kept while you look at another. */
const drafts = new Map<string, { text: string; stamp: string; doc: NoteDoc }>();
/** The lines being written, in Edição: the block clicked. */
let editing: { from: number; to: number } | null = null;
let renderTimer: number | undefined;
/** Saving over a note changed on disk was refused: its path. */
let conflict: string | null = null;
let problem: string | null = null;
let working = false;

/** The conversation shown in place of the notes, and the note it is about ("Só sobre"). */
let chatting = false;
let about: NoteRef | null = null;
/** Callouts folded, or opened, against how they are written: "path line". */
const flipped = new Set<string>();
/** A change the bot proposed, shown in the panel: its question's id. */
let proposal: number | null = null;
const settled = new Set<number>();

/** The ObsidianBot's conversation is in sight, not the notes. */
export const notesTalking = (): boolean => chatting && botOn;

let actionsNow: NoteActions | null = null;
const redraw = (): void => actionsNow?.redraw();

/**
 * The preferences: another vault is read anew, and what was open or proposed
 * in the one before goes. The same one is read again too, once read: Rust
 * says a change of the hidden folders this way.
 */
export function setNotesPrefs(prefs: IslandPrefs): void {
  inObsidian = prefs.notes_obsidian;
  botOn = prefs.notes_bot;
  setHealthPrefs(prefs);
  if (!botOn) chatting = false;
  setBotModel(prefs.bot_model);
  if (prefs.notes_vault === vaultPath) {
    if (vault) void loadNotes();
    return;
  }
  vaultPath = prefs.notes_vault;
  forgetPictures();
  vault = null;
  hits = null;
  open = null;
  trail.length = 0;
  drafts.clear();
  editing = null;
  proposal = null;
  about = null;
  if (vaultPath) void loadNotes();
}

/** Told each time the vault is read, or could not be: a credential not seen before comes out of the island (21/12). */
let onRead: (view: VaultView) => void = () => undefined;
export function whenVaultRead(next: (view: VaultView) => void): void {
  onRead = next;
}

/** The vault read again (Rust reads only what changed); a note no longer in it (hidden, deleted) closes. */
export async function loadNotes(): Promise<void> {
  if (!vaultPath) return;
  if (loading) {
    loadAgain = true;
    return;
  }
  loading = true;
  const before = vault?.hidden.join("\n");
  try {
    vault = await api.notesView();
  } catch (why) {
    vault = { vault: null, notes: [], folders: [], recent: [], truncated: false, error: String(why), hidden: [] };
  }
  loading = false;
  const now = vault;
  onRead(now);
  // Other folders hidden: what was found or is open is asked for again, and Rust refuses what is hidden now.
  if (before !== undefined && before !== now.hidden.join("\n")) {
    if (hits !== null) search(fieldText(ASK));
    if (open) {
      const path = open.path;
      void api.notesRead(path).then((note) => {
        if (open?.path === path) open = note;
      }, () => {
        if (open?.path !== path) return;
        if (about?.path === path) about = null;
        shut();
        if (botConv() === null) chatting = false;
      }).finally(redraw);
    }
  }
  const listed = (path: string): boolean => now.truncated || now.notes.some((note) => note.path === path);
  if (about && !listed(about.path)) about = null;
  if (open && proposal === null && !listed(open.path)) {
    leaveBlock(false);
    forgetPictures();
    open = null;
    trail.length = 0;
    if (botConv() === null) chatting = false;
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
  look = detail;
  chatting = false;
  hits = null;
  fillField(ASK, "", 0);
  redraw();
});

/** What the catalog tells of the folder of notes (27/12). */
export const vaultState = (): "none" | "reading" | "lost" | "ok" => (!vaultPath ? "none" : !vault ? "reading" : vault.error ? "lost" : "ok");
/** How many notes, for the sidebar. */
export const notesCount = (): number => vault?.notes.length ?? 0;
/** The vault's notes, as read (Ferlo's line finds one by its name, 23/12). */
export const vaultNotes = (): VaultView["notes"] => vault?.notes ?? [];

/** Off in Settings, the ObsidianBot reads nothing: Agents shows no line nor page of it. */
export const notesBotOn = (): boolean => botOn;

/** From the ObsidianBot's page in Agents: Notas opens on that conversation. */
export function openBotChat(id: number): void {
  if (!botOn) return;
  chatting = true;
  showConv(id);
}
/** "ferlo:bot-ask" (21/12): Notas shows the bot, in a new conversation, asking `text`. */
export function askFromAway(text: string, actions: NoteActions): void {
  if (!botOn) return;
  chatting = true;
  about = null;
  showConv(null);
  void askBot(text, null, botActions(actions));
}

/** The notes opened last, the newest first: what a task can be tied to (21/12). */
export const recentNotes = (): VaultView["notes"] => (vault?.recent ?? []).flatMap((at) => vault?.notes[at] ?? []);

const errorWords = (code: string): string => {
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

const hooks: DrawHooks = {
  link: (path) => void openNote(path, true),
  url: (url) => {
    if (open) void api.notesOpen(open.path, url).catch((why: unknown) => fail(String(why)));
  },
  fold: {
    shut: (line, folded) => flipped.has(`${open?.path} ${line}`) !== folded,
    toggle: (line) => {
      const key = `${open?.path} ${line}`;
      if (!flipped.delete(key)) flipped.add(key);
      redraw();
    },
  },
};

function fail(why: string): void {
  problem = errorWords(why);
  redraw();
}

/** Saúde's "Abrir": here, never in Obsidian, with the line in sight once drawn. */
function openAt(path: string, line: number): void {
  void openNote(path, false, undefined, true).then(() => window.requestAnimationFrame(() => {
    if (open?.path !== path) return;
    const body = document.querySelector<HTMLElement>(".side-panel .panel-body--note");
    const at = [...(body?.querySelectorAll<HTMLElement>("[data-from]") ?? [])].filter((node) => Number(node.dataset.from) <= line).at(-1);
    if (body && at) body.scrollTop += at.getBoundingClientRect().top - body.getBoundingClientRect().top - body.clientHeight / 3;
  }));
}

const kitOf = (actions: NoteActions): HealthKit => ({
  redraw: actions.redraw,
  toast: actions.toast,
  fail,
  open: (path) => void openNote(path),
  openAt,
  reload: () => void loadNotes(),
  since,
  drafted: (path) => drafts.has(path),
  botOn,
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
  if (open && open.path !== path) {
    keepDraft();
    if (linked) trail.push(open.path);
    else trail.length = 0;
  }
  problem = null;
  proposal = change ?? null;
  const from = vaultPath;
  try {
    const note = await api.notesRead(path);
    // Another vault meanwhile: the note read was the other's.
    if (vaultPath !== from) return;
    // Read again for each note opened, once it is read: a redraw meanwhile drew the last one's.
    if (open?.path !== path) forgetPictures();
    open = note;
    mode = drafts.has(path) ? "edit" : "read";
    // As in the plan (20/12): the conversation comes to the left, about this note while nothing is asked in it.
    if (botOn && !chatting) {
      chatting = true;
      showConv(null);
    }
    if (botOn && botConv() === null) about = note.secret ? null : refOf(note);
  } catch (why) {
    fail(String(why));
    return;
  }
  void loadNotes();
  redraw();
}

/** A draft that changes nothing is not kept. */
function keepDraft(): void {
  if (!open) return;
  const draft = drafts.get(open.path);
  if (draft && draft.text === open.text) drafts.delete(open.path);
}

/** × on the note: with nothing asked about it, the conversation goes too. */
function closeNote(): void {
  shut();
  if (botConv() === null) {
    chatting = false;
    about = null;
  }
  redraw();
}

function shut(): void {
  leaveBlock(false);
  keepDraft();
  forgetPictures();
  open = null;
  trail.length = 0;
  proposal = null;
  conflict = null;
  problem = null;
}

function back(): void {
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
  if (editing) {
    leaveBlock(true);
    return true;
  }
  if (open) {
    closeNote();
    return true;
  }
  if (chatting) {
    chatting = false;
    redraw();
    return true;
  }
  if (hits !== null) {
    hits = null;
    fillField(ASK, "", 0);
    redraw();
    return true;
  }
  return false;
}

// ---------------------------------------------------------------------------
// The section

function search(query: string): void {
  window.clearTimeout(searchTimer);
  const at = ++searchAt;
  if (!query.trim()) {
    hits = null;
    redraw();
    return;
  }
  searchTimer = window.setTimeout(() => {
    void api.notesSearch(query).then((found) => {
      if (at !== searchAt) return;
      hits = found;
      redraw();
    }).catch(() => { /* The next key searches again. */ });
  }, SEARCH_MS);
}

/** A quick note ("anota: …", "+ Nota rápida"): written by Rust in the vault's Inbox, then opened. */
function quickNote(text: string, actions: NoteActions): void {
  if (working) return;
  working = true;
  void api.notesQuick(text, nowHere().slice(0, 16)).then((note) => {
    actions.toast(t("notes.quickSaved", note.title));
    return openNote(note.path);
  }).catch((why: unknown) => fail(String(why))).finally(() => {
    working = false;
  });
}

const refOf = (note: NoteRef): NoteRef => ({ path: note.path, title: note.title, folder: note.folder });

const botActions = (actions: NoteActions): BotActions => ({
  redraw: actions.redraw,
  open: (path, change) => void openNote(path, false, change),
  leave: () => {
    chatting = false;
    shut();
    actions.redraw();
  },
  show: () => {
    chatting = true;
  },
  about: () => about,
  forget: () => {
    about = null;
    actions.redraw();
  },
  beside: () => (open ? refOf(open) : null),
  fresh: () => {
    about = null;
    shut();
  },
  notes: () => [...(vault?.notes ?? [])].sort((a, b) => b.modified_ms - a.modified_ms),
  quick: (text) => quickNote(text, actions),
  map: () => {
    chatting = false;
    shut();
    look = "map";
    actions.redraw();
  },
  reload: () => void loadNotes(),
  // Its answers' addresses are only text: they open from the note that has them.
  hooks: { link: hooks.link },
  toast: actions.toast,
});

/** How long since: "agora", "há 3 h". */
function since(ms: number): string {
  const minutes = Math.max(0, Math.floor((Date.now() - ms) / 60_000));
  if (minutes < 1) return t("ago.now");
  if (minutes < 60) return t("ago.min", minutes);
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? t("ago.h", hours) : t("ago.day", Math.floor(hours / 24));
}

/** Each note's links, both ways, by its place in the vault: worked out once per read. */
const degrees = new WeakMap<VaultView, number[]>();
function linksOf(view: VaultView, at: number): number {
  let all = degrees.get(view);
  if (!all) {
    const counted = view.notes.map((note) => note.links.length);
    for (const note of view.notes) for (const to of note.links) if (counted[to] !== undefined) counted[to] += 1;
    degrees.set(view, counted);
    all = counted;
  }
  return all[at] ?? 0;
}

/** A folder's dot colour, as in its list and the map. */
function hueOf(folder: string): number {
  const at = vault?.folders.findIndex((one) => one.name === folder) ?? -1;
  return Math.max(at, 0) % HUES;
}

function noteRow(at: number): HTMLElement {
  const note = vault?.notes[at];
  if (!note || !vault) return el("span");
  const small = [t("notes.links", linksOf(vault, at)), since(note.modified_ms)];
  return rowOf(note, small.join(" · "));
}

/** One line: its name, then what is said about it (its links and when, or the line found). */
function rowOf(note: NoteRef & { secret?: boolean }, said: string, line?: string | null): HTMLElement {
  const go = keepFocus(button(`notes-row${open?.path === note.path ? " on" : ""}`, "", () => void openNote(note.path)), `note ${note.path}`);
  const small: string[] = [];
  if (drafts.has(note.path)) small.push(`✎ ${t("notes.draft")}`);
  if (note.secret) small.push(`🔒 ${t("notes.secret")}`);
  if (said) small.push(said);
  go.append(el("b", undefined, note.title), el("small", undefined, small.join(" · ")));
  if (line) go.append(el("span", "notes-row-line", line));
  return go;
}

function folders(view: VaultView): HTMLElement {
  const node = el("div", "notes-folders");
  view.folders.forEach((folder, i) => {
    const name = folder.name || view.vault || "/";
    const shut = !unfolded.has(folder.name);
    const head = keepFocus(button("notes-folder", "", () => {
      if (shut) unfolded.add(folder.name);
      else unfolded.delete(folder.name);
      redraw();
    }), `notes folder ${folder.name}`);
    head.setAttribute("aria-expanded", String(!shut));
    head.append(el("span", "notes-caret", shut ? "▸" : "▾"), el("span", `note-dot note-dot--${i % HUES}`), el("b", undefined, name), el("small", undefined, t("notes.count", folder.notes.length)));
    node.append(head);
    if (shut) return;
    const list = el("div", "notes-in");
    for (const at of folder.notes) list.append(noteRow(at));
    node.append(list);
  });
  return node;
}

function nothingYet(actions: NoteActions, why: string): HTMLElement[] {
  const none = el("div", "notes-none");
  none.append(el("b", undefined, why), el("p", undefined, t("notes.howToSet")), button("btn-neutral", t("notes.openSettings"), actions.settings));
  return [none];
}

/** "🔒 3 pastas escondidas pelo Ferlo: A, B e C · … · ajustar". */
function lockLine(view: VaultView, actions: NoteActions): HTMLElement {
  const node = el("p", "notes-lock");
  const names = view.hidden.map((name) => name.split("/").at(-1) ?? name);
  if (names.length === 0) node.append(`🔒 ${t("notes.hiddenFoot")} `);
  else {
    node.append(`🔒 ${t("notes.hiddenSome", names.length)}: `);
    names.forEach((name, i) => {
      if (i > 0) node.append(i === names.length - 1 ? ` ${t("notes.and")} ` : ", ");
      node.append(el("b", undefined, name));
    });
    node.append(` · ${t("notes.hiddenNever")} `);
  }
  node.append(button("notes-link", t("notes.adjust"), actions.settings));
  return node;
}

/** The section: its head, the bot's card, and the folders or the map; the bot's conversation instead, once open. */
export function notesItems(actions: NoteActions): HTMLElement[] {
  actionsNow = actions;
  const bot = botActions(actions);
  if (chatting && botOn) return botChat(bot);
  const head = el("div", "main-head");
  const words = el("div");
  words.append(el("h2", undefined, t("tabs.notes")), el("p", undefined, t("side.about.notes")));
  head.append(words);
  if (!vaultPath) return [head, ...nothingYet(actions, t("notes.noVault"))];
  if (vault?.error) return [head, ...nothingYet(actions, errorWords(vault.error))];
  const out: HTMLElement[] = [head];
  const go = (): void => {
    if (!attachReady(ASK, go)) return;
    const files = attached(ASK);
    const text = withFiles(ASK, fieldText(ASK));
    const quick = files.length > 0 ? null : quickText(text);
    if (!text.trim() || (!quick && !botOn)) return;
    hits = null;
    fillField(ASK, "", 0);
    if (quick) quickNote(quick, actions);
    else {
      // From the card, a question begins a conversation; "continuar" goes on with the last one.
      showConv(null);
      // Its files go to the conversation's own field: still there if this one does not go.
      attachSent(ASK, files);
      attachPut(BOT_FIELD, files);
      void askBot(text, null, bot, files);
    }
  };
  const ask = textField(ASK, {
    placeholder: t(botOn ? "notes.askPlace" : "notes.searchPlace"),
    label: t(botOn ? "notes.askPlace" : "notes.searchPlace"),
    max: 4_000,
    line: true,
    onInput: () => search(fieldText(ASK)),
    onSubmit: go,
    onEscape: () => {
      hits = null;
      fillField(ASK, "", 0);
      ask.blur();
      actions.redraw();
    },
  });
  // A quick note is written where you ask, "anota: …", as in the plan.
  head.append(keepFocus(button("notes-chipbtn", t("notes.quickNew"), () => {
    fillField(ASK, t("notes.quickAsk"), t("notes.quickAsk").length);
    actions.redraw();
  }), "notes quick new"));
  out.push(botOn ? botCard(ask, go, bot, attaches(ask, ASK)) : ask);
  if (problem && !open) out.push(el("p", "ask-error", problem));
  if (vault && hits === null && vault.notes.length > 0) {
    out.push(healthStrip(vault, () => {
      look = "health";
      actions.redraw();
    }));
  }
  for (const [path] of drafts) {
    const note = vault?.notes.find((one) => one.path === path);
    if (!note || open?.path === path) continue;
    const draft = button("notes-draft", "", () => void openNote(path, true, undefined, true));
    draft.append(el("span", undefined, "✎"), el("b", undefined, note.title), el("small", undefined, t("notes.draftWaits")), el("span", "notes-row-arrow", t("notes.goOn")));
    out.push(draft);
  }
  if (!vault) {
    out.push(el("p", "notes-empty", t("notes.loading")));
    return out;
  }
  if (hits !== null) {
    const list = el("div", "notes-hits");
    if (hits.length === 0) list.append(el("p", "notes-empty", t("notes.noHits")));
    for (const hit of hits) list.append(rowOf({ ...hit, secret: vault.notes.find((n) => n.path === hit.path)?.secret ?? false }, hit.folder, hit.line));
    out.push(el("div", "main-title", t("notes.found", hits.length)), list);
    return out;
  }
  const bar = el("div", "notes-bar");
  const views = el("div", "notes-seg");
  views.setAttribute("role", "group");
  for (const [id, key] of [["convs", "chats.tab"], ["favs", "notes.favs"], ["folders", "notes.folders"], ["map", "notes.map"], ["health", "notes.health"]] as const) {
    const pick = keepFocus(button(look === id ? "on" : "", t(key), () => {
      look = id;
      actions.redraw();
    }), `notes view ${id}`);
    pick.setAttribute("aria-pressed", String(look === id));
    views.append(pick);
  }
  const hint = { convs: "chats.hint", favs: "notes.favsHint", folders: "notes.foldersHint", map: "notes.mapHint", health: "notes.healthHint" } as const;
  bar.append(el("span", "ask-hint", t(hint[look])), views);
  out.push(bar);
  if (look === "convs") out.push(convsNode(bot));
  else if (vault.notes.length === 0) out.push(el("p", "notes-empty", t("notes.none")));
  else if (look === "folders") out.push(folders(vault));
  else if (look === "map") out.push(graph(vault, open?.path ?? null, (path) => void openNote(path)));
  else out.push(...(look === "favs" ? favsGuide : healthGuide)(vault, kitOf(actions)));
  out.push(lockLine(vault, actions));
  if (vault.truncated) out.push(el("p", "notes-foot", t("notes.truncated")));
  return out;
}

// ---------------------------------------------------------------------------
// The panel

const draftOf = (note: NoteView) => drafts.get(note.path);
const dirty = (note: NoteView): boolean => {
  const draft = draftOf(note);
  return draft !== undefined && draft.text !== note.text;
};

/** Edição: a draft from what was read (one line break kind: the field has only one). */
function startEditing(note: NoteView): void {
  if (drafts.has(note.path)) return;
  const text = note.text.replace(/\r\n?/g, "\n");
  drafts.set(note.path, { text, stamp: note.stamp, doc: note.doc });
  if (text !== note.text) void renderDraft(note.path);
}

async function renderDraft(path: string): Promise<void> {
  const draft = drafts.get(path);
  if (!draft) return;
  const text = draft.text;
  const doc = await api.notesRender(text).catch(() => null);
  if (doc && drafts.get(path)?.text === text) {
    draft.doc = doc;
    redraw();
  }
}

/** The lines `from`..`to` written in the field; `caret`: at the start or the end; `at`, where the block clicked was on screen. */
function startBlock(from: number, to: number, caret: "start" | "end", at?: number): void {
  if (!open) return;
  const draft = draftOf(open);
  if (!draft) return;
  dropField(EDIT);
  editing = { from, to };
  const text = draft.text.split("\n").slice(from, to + 1).join("\n");
  const field = fieldFor(open.path, text);
  fillField(EDIT, text, caret === "start" ? 0 : text.length);
  redraw();
  // The field opens where you clicked (21/12), not where the panel's scroll puts it.
  const scroller = at === undefined ? null : field.closest<HTMLElement>(".panel-body");
  if (scroller && at !== undefined && field.isConnected) scroller.scrollTop += field.getBoundingClientRect().top - at;
}

/** Out of the block: drawn again; `focus`, the keys back to it. */
function leaveBlock(focus: boolean): void {
  if (!editing) return;
  const was = editing;
  editing = null;
  dropField(EDIT);
  if (focus) focusOnDraw(`note block ${was.from}`);
  if (open) void renderDraft(open.path);
  redraw();
}

/** ↑ at the first line, ↓ at the last: the block before or after, once drawn anew. */
async function moveBlock(down: boolean): Promise<void> {
  if (!open || !editing) return;
  const path = open.path;
  const { from, to } = editing;
  editing = null;
  dropField(EDIT);
  await renderDraft(path);
  const draft = drafts.get(path);
  if (!draft || open?.path !== path) return;
  const ranges = blockRanges(draft.doc);
  const next = down ? ranges.find((range) => range.from > to) : ranges.filter((range) => range.to < from).at(-1);
  if (next) startBlock(next.from, next.to, down ? "start" : "end");
  else startBlock(from, to, down ? "end" : "start");
}

/** An H1 that is only the note's name: Obsidian shows the name above the text instead. */
const isName = (block: NoteBlock, title: string): boolean => block.kind === "heading" && block.level === 1 && block.spans.map((span) => span.text).join("").trim() === title;
const named = (doc: NoteDoc, title: string): NoteDoc => ({ ...doc, blocks: doc.blocks.filter(({ block }) => !isName(block, title)) });

const blockRanges = (doc: NoteDoc): { from: number; to: number }[] => [
  ...(doc.props_to !== null ? [{ from: 0, to: doc.props_to }] : []),
  ...doc.blocks.map(({ from, to }) => ({ from, to })),
];

function written(path: string, value: string): void {
  const draft = drafts.get(path);
  if (!draft || !editing) return;
  const lines = draft.text.split("\n");
  const next = value.split("\n");
  lines.splice(editing.from, editing.to - editing.from + 1, ...next);
  editing.to = editing.from + next.length - 1;
  draft.text = lines.join("\n");
  panelSaved(open ? !dirty(open) : true);
  window.clearTimeout(renderTimer);
  renderTimer = window.setTimeout(() => void renderDraft(path), RENDER_MS);
}

function fieldFor(path: string, value: string): HTMLTextAreaElement | HTMLInputElement {
  const node = textField(EDIT, {
    placeholder: t("notes.writePlace"),
    label: t("notes.write"),
    max: 1_048_576,
    value,
    onInput: () => written(path, node.value),
    onSubmit: () => void save(),
    onEscape: () => leaveBlock(true),
  }, true);
  if (node instanceof HTMLTextAreaElement) node.rows = Math.max(1, value.split("\n").length);
  if (!node.dataset.noteKeys) {
    node.dataset.noteKeys = "1";
    node.addEventListener("keydown", (event) => {
      if (!(event instanceof KeyboardEvent) || event.isComposing || event.keyCode === 229) return;
      const start = node.selectionStart ?? 0;
      const end = node.selectionEnd ?? 0;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void save();
      } else if (event.key === "Enter" && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey && start === end) {
        // As in Obsidian: a list goes on, an empty marker ends it.
        event.preventDefault();
        const sent = node.value;
        void api.notesEnter(sent, start).then(({ text, caret }) => {
          if (!node.isConnected || node.value !== sent) return;
          node.value = text;
          node.setSelectionRange(caret, caret);
          if (node instanceof HTMLTextAreaElement) node.rows = Math.max(1, text.split("\n").length);
          node.dispatchEvent(new Event("input"));
        });
      } else if (event.key === "ArrowUp" && start === end && !node.value.slice(0, start).includes("\n")) {
        event.preventDefault();
        void moveBlock(false);
      } else if (event.key === "ArrowDown" && start === end && !node.value.slice(end).includes("\n")) {
        event.preventDefault();
        void moveBlock(true);
      }
    });
    node.addEventListener("input", () => {
      if (node instanceof HTMLTextAreaElement) node.rows = Math.max(1, node.value.split("\n").length);
    });
  }
  node.classList.add("note-editor");
  return node;
}

/** ⌘S, Guardar: the draft over the note, if it is still what was read. */
async function save(): Promise<void> {
  if (!open || working) return;
  const note = open;
  const draft = draftOf(note);
  if (!draft || draft.text === note.text) return;
  working = true;
  window.clearTimeout(renderTimer);
  const text = draft.text;
  try {
    const now = await api.notesSave(note.path, text, draft.stamp);
    if (drafts.get(note.path)?.text === text) drafts.delete(note.path);
    else drafts.set(note.path, { ...draft, stamp: now.stamp });
    if (open?.path === note.path) {
      open = now;
      // Still in Edição: writing goes on from what was saved.
      if (mode === "edit") startEditing(now);
    }
    conflict = null;
    problem = null;
    panelSaved(true);
    void loadNotes();
  } catch (why) {
    if (String(why) === "changed") conflict = note.path;
    else problem = errorWords(String(why));
  }
  working = false;
  redraw();
}

/** The note as it is on disk now; what was written goes (after "Copiar a minha", if you want it). */
function reload(): void {
  if (!open) return;
  const path = open.path;
  drafts.delete(path);
  editing = null;
  dropField(EDIT);
  conflict = null;
  void openNote(path, true, undefined, true);
}

function discard(actions: NoteActions): void {
  if (!open) return;
  const draft = draftOf(open);
  const path = open.path;
  editing = null;
  dropField(EDIT);
  drafts.delete(path);
  mode = "read";
  if (draft) {
    actions.toast(t("notes.discarded"), () => {
      drafts.set(path, draft);
      if (open?.path === path) mode = "edit";
      actions.redraw();
    });
  }
  actions.redraw();
}

function check(note: NoteView, line: number): void {
  if (working) return;
  working = true;
  void api.notesCheck(note.path, line, note.stamp).then((now) => {
    if (open?.path === note.path) open = now;
  }, (why: unknown) => {
    if (String(why) === "changed") conflict = note.path;
    else problem = errorWords(String(why));
  }).finally(() => {
    working = false;
    redraw();
  });
}

function editBody(note: NoteView): HTMLElement[] {
  const draft = draftOf(note);
  if (!draft) return [];
  const out: HTMLElement[] = [];
  let placed = false;
  const editor = (): HTMLElement => {
    placed = true;
    const lines = draft.text.split("\n").slice(editing!.from, editing!.to + 1).join("\n");
    return fieldFor(note.path, lines);
  };
  const ranges = blockRanges(draft.doc);
  const top = drawProps(draft.doc);
  ranges.forEach((range, i) => {
    const inside = editing && range.from >= editing.from && range.to <= editing.to;
    if (editing && !placed && (inside || range.from > editing.to)) out.push(editor());
    if (inside) return;
    const isProps = i === 0 && draft.doc.props_to !== null;
    const shown = draft.doc.blocks[draft.doc.props_to !== null ? i - 1 : i];
    if (shown && isName(shown.block, note.title)) return;
    const drawn = isProps ? top ?? el("div", "note-props") : shown ? drawBlock(shown.block, range.from, hooks) : el("span");
    const wrap = keepFocus(el("div", "note-block"), `note block ${range.from}`);
    wrap.dataset.from = String(range.from);
    wrap.tabIndex = 0;
    wrap.setAttribute("role", "button");
    wrap.setAttribute("aria-label", t("notes.editBlock"));
    wrap.append(drawn);
    wrap.addEventListener("click", () => startBlock(range.from, range.to, "end", wrap.getBoundingClientRect().top));
    wrap.addEventListener("keydown", (event) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      event.stopPropagation();
      startBlock(range.from, range.to, "end");
    });
    out.push(wrap);
  });
  if (editing && !placed) out.push(editor());
  // A line to write after the last.
  out.push(keepFocus(button("note-more", t("notes.writeMore"), () => writeAtEnd(note)), "note more"));
  return out;
}

/** A new last line, written in the field. */
function writeAtEnd(note: NoteView): void {
  const draft = draftOf(note);
  if (!draft) return;
  if (draft.text.split("\n").at(-1)?.trim()) draft.text += "\n";
  const last = draft.text.split("\n").length - 1;
  startBlock(last, last, "end");
}

/** Edição's toolbar: Markdown around what is picked in the block written, or on a new last line. */
function toolbar(note: NoteView): HTMLElement[] {
  const bar = el("div", "note-tools");
  bar.setAttribute("role", "toolbar");
  for (const [label, before, after, name] of MARKS) {
    const mark = button("note-tool", label, () => {
      if (!editing) writeAtEnd(note);
      const field = fieldFor(note.path, "");
      const start = field.selectionStart ?? field.value.length;
      const end = field.selectionEnd ?? start;
      const text = `${field.value.slice(0, start)}${before}${field.value.slice(start, end)}${after}${field.value.slice(end)}`;
      fillField(EDIT, text, end + before.length);
      written(note.path, text);
      redraw();
    });
    // The field keeps the keys and what is picked in it.
    mark.addEventListener("mousedown", (event) => event.preventDefault());
    mark.title = t(name);
    mark.setAttribute("aria-label", t(name));
    bar.append(mark);
  }
  return [bar, el("p", "note-tools-hint", t("notes.editHint"))];
}

function proposalOf(note: NoteView) {
  if (proposal === null || settled.has(proposal)) return null;
  const item = botItems().find((one) => one.id === proposal);
  return item?.change && item.change.path === note.path ? item.change : null;
}

function diffBody(change: NonNullable<ReturnType<typeof proposalOf>>): HTMLElement[] {
  const node = el("div", "note-diff");
  for (const line of change.diff) {
    const row = el("div", `note-diff-line note-diff-line--${line.change}`);
    row.append(el("span", "note-diff-mark", line.change === "added" ? "+" : line.change === "removed" ? "−" : " "), el("span", undefined, line.text || " "));
    node.append(row);
  }
  return [node];
}


/** "Menções vinculadas": the notes that link here, each with its folder's dot. */
function backlinks(note: NoteView): HTMLElement {
  const node = el("div", "note-backlinks");
  node.append(el("div", "note-backlinks-head", `${t("notes.backlinks")} · ${note.backlinks.length}`));
  for (const from of note.backlinks) {
    const go = keepFocus(button("note-backlink", "", () => void openNote(from.path, true)), `note back ${from.path}`);
    go.append(el("span", `note-dot note-dot--${hueOf(from.folder)}`), el("span", undefined, from.title), el("small", undefined, from.folder));
    node.append(go);
  }
  return node;
}

/** The open note in the side panel; `null` with none. */
export function notePanel(actions: NoteActions): HTMLElement | null {
  actionsNow = actions;
  const note = open;
  if (!note) return null;
  const change = proposalOf(note);
  const draft = draftOf(note);
  const title = el("b", "note-title");
  title.append(star(note, kitOf(actions), "panel"), el("span", `note-dot note-dot--${hueOf(note.folder)}`), note.title);
  const bar = el("div", "note-bar");
  const body: HTMLElement[] = [];
  const crumb = el("div", "note-crumb", `${note.folder || vault?.vault || ""} / `);
  crumb.append(el("span", undefined, note.title));
  const sheet = (...inside: HTMLElement[]): HTMLElement => {
    const node = el("div", "note-sheet");
    node.append(crumb, el("div", "note-doc-title", note.title), ...inside);
    return node;
  };
  if (note.secret) {
    const warn = el("div", "note-secret");
    warn.setAttribute("role", "note");
    warn.append(el("b", undefined, `🔒 ${t("notes.secretTitle")}`), el("span", undefined, t(note.secret.critical ? "notes.secretCritical" : "notes.secretAbout", note.secret.line + 1)));
    body.push(warn);
  }
  if (conflict === note.path) {
    const box = el("div", "note-conflict");
    box.setAttribute("role", "alert");
    const mine = draft?.text ?? "";
    box.append(el("b", undefined, t("notes.conflict")), el("span", undefined, t("notes.conflictAbout")), button("btn-neutral", t("notes.reload"), reload), button("btn-text", t("notes.copyMine"), () => {
      void copy(mine).then((done) => done && actions.toast(t("notes.copied")));
    }));
    body.push(box);
  }
  if (problem) body.push(el("p", "ask-error", problem));
  if (change) {
    bar.append(el("span", "note-bar-words", t("obsbot.proposes")), button("btn-allow", t("obsbot.accept"), () => {
      if (working) return;
      working = true;
      const id = proposal;
      const from = vaultPath;
      void api.notesSave(note.path, change.text, change.stamp).then((now) => {
        if (id !== null) settled.add(id);
        if (vaultPath === from && open?.path === note.path) open = now;
        actions.toast(t("obsbot.accepted", note.title));
        void loadNotes();
      }, (why: unknown) => {
        if (String(why) === "changed") conflict = note.path;
        else problem = errorWords(String(why));
      }).finally(() => {
        working = false;
        actions.redraw();
      });
    }), button("btn-neutral", t("obsbot.undo"), () => {
      if (proposal !== null) settled.add(proposal);
      actions.redraw();
    }));
    body.push(...diffBody(change));
  } else {
    const doc = draft?.doc ?? note.doc;
    const seg = el("div", "notes-seg");
    seg.setAttribute("role", "group");
    seg.setAttribute("aria-label", t("notes.mode"));
    for (const [id, key] of [["read", "notes.read"], ["edit", "notes.edit"]] as const) {
      const pick = keepFocus(button(mode === id ? "on" : "", t(key), () => {
        if (id === "edit") startEditing(note);
        else leaveBlock(false);
        mode = id;
        actions.redraw();
      }), `note mode ${id}`);
      pick.setAttribute("aria-pressed", String(mode === id));
      seg.append(pick);
    }
    bar.append(seg);
    if (mode === "edit" && draft) body.push(...toolbar(note), sheet(...editBody(note)));
    // Leitura shows what is written, saved or not; a checkbox writes only with nothing waiting.
    else body.push(sheet(...drawDoc(named(doc, note.title), draft ? hooks : { ...hooks, check: (line) => check(note, line) })));
    body.push(el("div", "note-status", t("notes.counts", note.backlinks.length, doc.words, doc.chars)));
    if (note.backlinks.length > 0 && mode === "read") body.push(backlinks(note));
  }
  const foot: HTMLElement[] = [];
  if (mode === "edit" && draft && !change) {
    const keep = button("btn-allow", t("notes.save"), () => void save());
    keep.disabled = working || !dirty(note);
    foot.push(keep, button("btn-neutral", t("notes.discard"), () => discard(actions)));
  }
  // "Falar desta nota": the conversation about it, when it is not already.
  if (botOn && !change && !note.secret && about?.path !== note.path) {
    foot.push(keepFocus(button("btn-neutral", t("obsbot.talk"), () => {
      about = refOf(note);
      chatting = true;
      focusBot();
      actions.redraw();
    }), "note talk"));
  }
  return sidePanel({
    key: `note ${note.path}`,
    label: t("notes.panel"),
    title,
    where: `${note.folder || vault?.vault || ""} · ${t("notes.edited", since(vault?.notes.find((one) => one.path === note.path)?.modified_ms ?? Date.now()))}`,
    saved: !dirty(note),
    ...(trail.length > 0 ? { back } : {}),
    open: { label: t("notes.inObsidian"), go: () => void api.notesOpen(note.path).catch((why: unknown) => fail(String(why))) },
    close: closeNote,
    bar,
    body,
    look: "note",
    foot,
  }, actions.redraw);
}

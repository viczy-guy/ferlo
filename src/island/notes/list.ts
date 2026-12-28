import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type NoteRef, type VaultView } from "../../shared/ipc";
import { attached, attaches, attachPut, attachReady, attachSent, withFiles } from "../attach/attach";
import { keepFocus } from "../history/history";
import { fieldText, fillField, textField } from "../notices/field";
import { nowHere } from "../tasks/store";
import { askBot, BOT_FIELD, type BotActions, botCard, botChat, convsNode, quickText, showConv } from "./bot";
import { graph, HUES } from "./graph";
import { favsGuide, healthGuide, healthStrip } from "./health";
import { ASK, drafts, errorWords, fail, hooks, kitOf, loadNotes, type NoteActions, openNote, redraw, SEARCH_MS, shut, unfolded } from "./notes";
import { state } from "./state";

// ---------------------------------------------------------------------------
// The section

export function search(query: string): void {
  window.clearTimeout(state.searchTimer);
  const at = ++state.searchAt;
  if (!query.trim()) {
    state.hits = null;
    redraw();
    return;
  }
  state.searchTimer = window.setTimeout(() => {
    void api.notesSearch(query).then((found) => {
      if (at !== state.searchAt) return;
      state.hits = found;
      redraw();
    }).catch(() => { /* The next key searches again. */ });
  }, SEARCH_MS);
}

/** A quick note ("anota: …", "+ Nota rápida"): written by Rust in the vault's Inbox, then opened. */
function quickNote(text: string, actions: NoteActions): void {
  if (state.working) return;
  state.working = true;
  void api.notesQuick(text, nowHere().slice(0, 16)).then((note) => {
    actions.toast(t("notes.quickSaved", note.title));
    return openNote(note.path);
  }).catch((why: unknown) => fail(String(why))).finally(() => {
    state.working = false;
  });
}

export const refOf = (note: NoteRef): NoteRef => ({ path: note.path, title: note.title, folder: note.folder });

export const botActions = (actions: NoteActions): BotActions => ({
  redraw: actions.redraw,
  open: (path, change) => void openNote(path, false, change),
  leave: () => {
    state.chatting = false;
    shut();
    actions.redraw();
  },
  show: () => {
    state.chatting = true;
  },
  about: () => state.about,
  forget: () => {
    state.about = null;
    actions.redraw();
  },
  beside: () => (state.open ? refOf(state.open) : null),
  fresh: () => {
    state.about = null;
    shut();
  },
  notes: () => [...(state.vault?.notes ?? [])].sort((a, b) => b.modified_ms - a.modified_ms),
  quick: (text) => quickNote(text, actions),
  map: () => {
    state.chatting = false;
    shut();
    state.look = "map";
    actions.redraw();
  },
  reload: () => void loadNotes(),
  // Its answers' addresses are only text: they open from the note that has them.
  hooks: { link: hooks.link },
  toast: actions.toast,
});

/** How long since: "agora", "há 3 h". */
export function since(ms: number): string {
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
export function hueOf(folder: string): number {
  const at = state.vault?.folders.findIndex((one) => one.name === folder) ?? -1;
  return Math.max(at, 0) % HUES;
}

function noteRow(at: number): HTMLElement {
  const note = state.vault?.notes[at];
  if (!note || !state.vault) return el("span");
  const small = [t("notes.links", linksOf(state.vault, at)), since(note.modified_ms)];
  return rowOf(note, small.join(" · "));
}

/** One line: its name, then what is said about it (its links and when, or the line found). */
function rowOf(note: NoteRef & { secret?: boolean }, said: string, line?: string | null): HTMLElement {
  const go = keepFocus(button(`notes-row${state.open?.path === note.path ? " on" : ""}`, "", () => void openNote(note.path)), `note ${note.path}`);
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
  state.actionsNow = actions;
  const bot = botActions(actions);
  if (state.chatting && state.botOn) return botChat(bot);
  const head = el("div", "main-head");
  const words = el("div");
  words.append(el("h2", undefined, t("tabs.notes")), el("p", undefined, t("side.about.notes")));
  head.append(words);
  if (!state.vaultPath) return [head, ...nothingYet(actions, t("notes.noVault"))];
  if (state.vault?.error) return [head, ...nothingYet(actions, errorWords(state.vault.error))];
  const out: HTMLElement[] = [head];
  const go = (): void => {
    if (!attachReady(ASK, go)) return;
    const files = attached(ASK);
    const text = withFiles(ASK, fieldText(ASK));
    const quick = files.length > 0 ? null : quickText(text);
    if (!text.trim() || (!quick && !state.botOn)) return;
    state.hits = null;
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
    placeholder: t(state.botOn ? "notes.askPlace" : "notes.searchPlace"),
    label: t(state.botOn ? "notes.askPlace" : "notes.searchPlace"),
    max: 4_000,
    line: true,
    onInput: () => search(fieldText(ASK)),
    onSubmit: go,
    onEscape: () => {
      state.hits = null;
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
  out.push(state.botOn ? botCard(ask, go, bot, attaches(ask, ASK)) : ask);
  if (state.problem && !state.open) out.push(el("p", "ask-error", state.problem));
  if (state.vault && state.hits === null && state.vault.notes.length > 0) {
    out.push(healthStrip(state.vault, () => {
      state.look = "health";
      actions.redraw();
    }));
  }
  for (const [path] of drafts) {
    const note = state.vault?.notes.find((one) => one.path === path);
    if (!note || state.open?.path === path) continue;
    const draft = button("notes-draft", "", () => void openNote(path, true, undefined, true));
    draft.append(el("span", undefined, "✎"), el("b", undefined, note.title), el("small", undefined, t("notes.draftWaits")), el("span", "notes-row-arrow", t("notes.goOn")));
    out.push(draft);
  }
  if (!state.vault) {
    out.push(el("p", "notes-empty", t("notes.loading")));
    return out;
  }
  if (state.hits !== null) {
    const list = el("div", "notes-hits");
    if (state.hits.length === 0) list.append(el("p", "notes-empty", t("notes.noHits")));
    for (const hit of state.hits) list.append(rowOf({ ...hit, secret: state.vault.notes.find((n) => n.path === hit.path)?.secret ?? false }, hit.folder, hit.line));
    out.push(el("div", "main-title", t("notes.found", state.hits.length)), list);
    return out;
  }
  const bar = el("div", "notes-bar");
  const views = el("div", "notes-seg");
  views.setAttribute("role", "group");
  for (const [id, key] of [["convs", "chats.tab"], ["favs", "notes.favs"], ["folders", "notes.folders"], ["map", "notes.map"], ["health", "notes.health"]] as const) {
    const pick = keepFocus(button(state.look === id ? "on" : "", t(key), () => {
      state.look = id;
      actions.redraw();
    }), `notes view ${id}`);
    pick.setAttribute("aria-pressed", String(state.look === id));
    views.append(pick);
  }
  const hint = { convs: "chats.hint", favs: "notes.favsHint", folders: "notes.foldersHint", map: "notes.mapHint", health: "notes.healthHint" } as const;
  bar.append(el("span", "ask-hint", t(hint[state.look])), views);
  out.push(bar);
  if (state.look === "convs") out.push(convsNode(bot));
  else if (state.vault.notes.length === 0) out.push(el("p", "notes-empty", t("notes.none")));
  else if (state.look === "folders") out.push(folders(state.vault));
  else if (state.look === "map") out.push(graph(state.vault, state.open?.path ?? null, (path) => void openNote(path)));
  else out.push(...(state.look === "favs" ? favsGuide : healthGuide)(state.vault, kitOf(actions)));
  out.push(lockLine(state.vault, actions));
  if (state.vault.truncated) out.push(el("p", "notes-foot", t("notes.truncated")));
  return out;
}

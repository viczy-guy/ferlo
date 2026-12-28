/**
 * The code beside a conversation (25/12): the file its agent is changing as
 * it changes it, then what changed since the last commit, and your own edit
 * of it. It opens on your click alone. Git is asked when it opens and when a
 * step ends, never on a clock. One element while it is open: the island
 * drawn again takes it in as it is, so nothing you read or type moves.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type FolderFile, type FolderLook, type FolderShown, type HistoryEntry, type HistoryHunk, type TerminalResume } from "../../shared/ipc";
import { startTerminal, terminalAt, terminalDrawn, terminalHost, terminalState, typeInTerminal, endTerminal } from "../box/terminal";
import { codeLines, fileParts } from "../history/code";
import { morph } from "../history/morph";
import { dirsColumn, type Dirs } from "./dirs";
import { editor, type Editor } from "./editor";
import { freshLines, isHere } from "./lines";
import { pullOf, pullScreen, pullWord } from "./pr";

/** The conversation it is beside, as it is at this moment. */
export interface Source {
  agent: TerminalResume["agent"];
  id: string;
  folder: string;
  entries: readonly HistoryEntry[];
  /** What it writes now, not in its file yet. */
  writing: HistoryEntry | null;
  busy: boolean;
}

interface Edit extends Editor {
  /** What the file said when you opened it. */
  was: string;
  /** Leaving with something unsaved: what goes on once you say. */
  ask: (() => void) | null;
  /** The file changed under it: what it says now, and yours against it. */
  stale: { now: string; hunks: HistoryHunk[]; more: number; seen: boolean } | null;
  failed: string | null;
  /** On its way to the file; `again`, saved once more after it. */
  saving: boolean;
  again: boolean;
}

interface Side {
  from: () => Source | null;
  key: string;
  path: string;
  /** Goes where its agent goes, until you scroll or pick a file. */
  follow: boolean;
  list: boolean;
  look: FolderLook | null;
  lookFailed: string | null;
  file: FolderShown | null;
  fileFailed: string | null;
  /** The file's change as it is written, until Git says it. */
  live: { path: string; hunks: HistoryHunk[] } | null;
  /** The folder's files, for its column; read once, and again on another branch. */
  tree: { files: string[]; more: number } | null;
  treeFailed: string | null;
  /** The branch it was asked on; `null` until it is. */
  treeOn: string | null;
  edit: Edit | null;
  /** The pull request's screen, in the code's place. */
  pull: ReturnType<typeof pullScreen> | null;
  leavePull: () => void;
  said: string | null;
  term: boolean;
  /** What a click types in the terminal once it is this folder's. */
  typing: string | null;
  /** The steps ended when it was last read, to read it again only then. */
  seen: string;
  /** Readings asked: only the last one's answer is taken. */
  asked: number;
  /** Those not answered yet. */
  reading: number;
}

const EDITS: ReadonlySet<string> = new Set(["edited", "created", "deleted"]);
/** Wider than the other panels: code has long lines; the folders' column besides. */
const CODE_W = 640;
const DIRS_W = 200;

let side: Side | null = null;
/** The conversation is hidden: the panel has all the room. */
let full = false;
/** The folders' column shows. */
let dirsOn = true;
const DIRS_KEPT = "ferlo.code.dirs";
let redraw: () => void = () => { /* Set as it opens. */ };
/** Edits left unsaved with their conversation closed: there when their file opens again. */
const drafts = new Map<string, Edit>();
const draftKey = (key: string, path: string): string => `${key} ${path}`;

/** A click on a file in the conversation. */
export function openCode(path: string, from: () => Source | null, draw: () => void): void {
  const now = from();
  if (!now?.id) return;
  redraw = draw;
  const key = `${now.agent} ${now.id}`;
  if (side?.key === key) {
    leaveCode(() => show(path));
    return;
  }
  codeGone();
  dirsOn = dirsKept();
  side = { from, key, path, follow: false, list: false, look: null, lookFailed: null, file: null, fileFailed: null, live: null, tree: null, treeFailed: null, treeOn: null, edit: null, pull: null, leavePull: () => undefined, said: null, term: false, typing: null, seen: "", asked: 0, reading: 0 };
  show(path);
  redraw();
}

/** "Criar PR": its screen, where the code is. */
export function openPull(from: () => Source | null, draw: () => void): void {
  const now = from();
  if (!now?.id) return;
  if (side?.key !== `${now.agent} ${now.id}`) openCode("", from, draw);
  leaveCode(() => {
    const at = side;
    if (!at) return;
    const back = (): void => {
      at.pull = null;
      // Opened straight on it: the first file it changed.
      const first = ownFiles(at)[0] ?? at.look?.files[0]?.path;
      if (at.path) void read(at);
      else if (first) show(first);
      else close();
      redraw();
    };
    at.pull = pullScreen(now.agent, now.id, { redraw, screen: () => undefined, file: (path) => {
      at.pull = null;
      show(path);
      redraw();
    } }, back, () => side === at && at.pull !== null);
    at.leavePull = back;
    at.follow = false;
    redraw();
  });
}

/** A conversation opened again: the edit you left in it is there. */
export function reopenDraft(from: () => Source | null, draw: () => void): void {
  const now = from();
  const key = now ? `${now.agent} ${now.id} ` : "";
  const left = now?.id ? [...drafts.keys()].find((k) => k.startsWith(key)) : undefined;
  if (left) openCode(left.slice(key.length), from, draw);
}

/** Another conversation, or none: it goes, an unsaved edit kept. */
export function codeGone(): void {
  if (side?.edit && isDirty(side.edit)) {
    side.edit.ask = null;
    drafts.set(draftKey(side.key, side.path), side.edit);
  }
  side = null;
  full = false;
  parts = null;
}

/** How much wider the island is for it. */
export const codeWidth = (): number => (dirsOn && !side?.pull ? CODE_W + DIRS_W : CODE_W);
/** The conversation gives it all the room, until "Conversation" there. */
export function hideTalk(): void {
  full = true;
  redraw();
}

/** Whether the column showed the last time: it does until you hide it. */
function dirsKept(): boolean {
  try {
    return localStorage.getItem(DIRS_KEPT) !== "off";
  } catch {
    return true;
  }
}

/** Your click on ‹, or on "Folders". */
function showDirs(on: boolean): void {
  dirsOn = on;
  try {
    localStorage.setItem(DIRS_KEPT, on ? "on" : "off");
  } catch {
    // Kept for this run only.
  }
  redraw();
}

export const codeOpen = (): boolean => side !== null;
export const pullShown = (): boolean => side !== null && side.pull !== null;
/** An edit in it is not saved: a click elsewhere does not fold the island. */
export const codeUnsaved = (): boolean => !!side?.edit && isDirty(side.edit);

/** `go`, once an unsaved edit has your word. */
export function leaveCode(go: () => void): void {
  const edit = side?.edit;
  if (!side || !edit) go();
  else if (isDirty(edit)) {
    edit.ask = go;
    paint();
    parts?.ask.querySelector("button")?.focus();
  } else {
    side.edit = null;
    go();
  }
}

/** Esc: its list, the question, the edit, then the panel. */
export function codeEscape(): boolean {
  if (!side) return false;
  if (side.pull) {
    side.leavePull();
    return true;
  }
  if (side.list) side.list = false;
  else if (side.edit?.ask) side.edit.ask = null;
  else {
    leaveCode(side.edit ? paint : close);
    return true;
  }
  paint();
  return true;
}

function close(): void {
  codeGone();
  redraw();
}

const isDirty = (edit: Edit): boolean => edit.pen.value !== edit.was;

function show(path: string): void {
  if (!side) return;
  const step = stepNow(side.from());
  Object.assign(side, { path, pull: null, follow: step?.what === path, list: false, file: null, fileFailed: null, live: step?.what === path ? liveOf(step) : null, said: null, edit: drafts.get(draftKey(side.key, path)) ?? null });
  drafts.delete(draftKey(side.key, path));
  void read(side);
  paint();
}

type Tool = Extract<HistoryEntry, { kind: "tool" }>;

/** The change it is at: being written, or waiting to go through. */
function stepNow(source: Source | null): Tool | null {
  if (!source?.busy) return null;
  const last = source.writing ?? source.entries.at(-1);
  return last?.kind === "tool" && last.ok === null && EDITS.has(last.did) && isHere(last.what) ? last : null;
}

const liveOf = (step: Tool): Side["live"] => (step.body?.kind === "diff" ? { path: step.what, hunks: step.body.hunks } : null);

/** Steps came, or a line of the one it writes: only what is different changes. */
export function codeTick(): void {
  const source = side?.from();
  if (!side || !source) return;
  const step = stepNow(source);
  if (step) {
    if (side.follow && !side.edit && step.what !== side.path) show(step.what);
    side.live = liveOf(step) ?? side.live;
  }
  readAgain(side);
  paint();
}

/** Steps ended since it was read: once more, and one at a time, for Git can be slow in a big folder. */
function readAgain(at: Side): void {
  if (at.reading === 0 && at.seen !== seenOf(at.from())) void read(at);
}

/** The last step ended too, not only how many: a long conversation lets go of its first ones. */
function seenOf(source: Source | null): string {
  // Reading changes nothing: only a step that may have.
  const ended = source?.entries.filter((e) => e.kind === "tool" && e.ok !== null && (EDITS.has(e.did) || e.did === "ran" || e.did === "used")) ?? [];
  const last = ended.at(-1);
  return `${source?.busy} ${ended.length} ${last?.id ?? last?.at}`;
}

/** What Git says of the folder, and the file shown. */
async function read(at: Side): Promise<void> {
  const source = at.from();
  if (!source) return;
  const asked = ++at.asked;
  at.reading++;
  const { path } = at;
  at.seen = seenOf(source);
  const [look, file] = await Promise.allSettled([api.projectLook(source.agent, source.id), api.projectFile(source.agent, source.id, path)]);
  at.reading--;
  if (side !== at || at.asked !== asked) return;
  at.look = look.status === "fulfilled" ? look.value : null;
  at.lookFailed = look.status === "fulfilled" ? null : String(look.reason);
  at.file = file.status === "fulfilled" ? file.value : null;
  at.fileFailed = file.status === "fulfilled" ? null : String(file.reason);
  // Git says it now, unless it is at it again.
  if (!stepNow(at.from())) at.live = null;
  readAgain(at);
  paint();
}

/** The folder's files, for the column shown. */
async function readTree(at: Side): Promise<void> {
  const source = at.from();
  const on = at.look?.branch ?? "";
  if (!source || !dirsOn || at.treeOn === on) return;
  at.treeOn = on;
  const [tree] = await Promise.allSettled([api.projectTree(source.agent, source.id)]);
  // Another branch since: that one's answer is on its way.
  if (at.treeOn !== on) return;
  at.tree = tree.status === "fulfilled" ? tree.value : null;
  at.treeFailed = tree.status === "fulfilled" ? null : failure(String(tree.reason));
  if (side === at) paint();
}

/** This conversation's files, in the order it first changed them. */
function ownFiles(at: Side): string[] {
  const own = new Set<string>();
  const source = at.from();
  for (const e of source?.entries ?? []) if (e.kind === "tool" && EDITS.has(e.did) && e.ok !== false && isHere(e.what)) own.add(e.what);
  const now = stepNow(source);
  if (now) own.add(now.what);
  // Put back as it was, or in a commit: it is no longer a change.
  const changed = at.look && new Set(at.look.files.map((f) => f.path));
  return [...own].filter((path) => !changed || changed.has(path) || path === now?.what);
}

interface Parts {
  node: HTMLElement;
  dirs: Dirs;
  head: HTMLElement;
  bar: HTMLElement;
  pick: HTMLElement;
  ask: HTMLElement;
  list: HTMLElement;
  view: HTMLElement;
  foot: HTMLElement;
  slot: HTMLElement;
  /** What `view` was drawn from. */
  drawn: unknown;
}
let parts: Parts | null = null;

/** The panel, for the island to put beside the conversation; `null` when it is shut. */
export function codePanel(): HTMLElement | null {
  if (!side) return null;
  codeTick();
  return parts?.node ?? null;
}

/** The island drew it: the terminal in it takes its size. */
export function codeDrawn(): void {
  if (side?.term && isMine(side)) terminalDrawn(false);
}
/** The terminal is in it: the keys may be the shell's. */
export const codeTerminal = (): boolean => side?.term === true && isMine(side);

function build(): Parts {
  const part = (name: string): HTMLElement => el("div", name);
  const node = el("section", "side-panel code-panel side-panel--new");
  node.setAttribute("aria-label", t("code.label"));
  const dirs = dirsColumn({ open: (path) => leaveCode(() => show(path)), hide: () => showDirs(false), leave: () => void codeEscape() });
  const made: Parts = { node, dirs, head: part("panel-head"), bar: part("code-bar"), pick: part("code-pick"), ask: part("code-asks"), list: part("code-list"), view: part("code-view"), foot: part("code-term"), slot: part("code-shell"), drawn: undefined };
  made.view.dataset.scroll = "code view";
  // Your scroll: it stops going where its agent goes.
  made.view.addEventListener("wheel", () => {
    if (side) side.follow = false;
  }, { passive: true });
  made.ask.setAttribute("role", "status");
  const main = part("code-main");
  main.append(made.head, made.bar, made.pick, made.ask, made.list, made.view, made.foot, made.slot);
  node.append(dirs.node, main);
  node.addEventListener("animationend", () => node.classList.remove("side-panel--new"), { once: true });
  return made;
}

/** A button that stays the same one while the panel is drawn again. */
function key<T extends HTMLElement>(node: T, name: string, title = ""): T {
  node.dataset.focus = `code ${name}`;
  if (title) {
    node.title = title;
    if (!/[a-z]/i.test(node.textContent ?? "")) node.setAttribute("aria-label", title);
  }
  return node;
}

function paint(): void {
  const at = side;
  if (!at) return;
  parts ??= build();
  const p = parts;
  p.node.classList.toggle("side-panel--full", full);
  p.dirs.node.hidden = !dirsOn || at.pull !== null;
  if (at.pull) {
    at.pull.draw();
    fill(p.head, pullHead(at, at.pull.title()));
    for (const part of [p.bar, p.pick, p.ask, p.list, p.foot, p.slot]) part.hidden = true;
    if (p.drawn !== at.pull) p.view.replaceChildren(at.pull.node);
    p.drawn = at.pull;
    p.view.className = "code-view code-view--pull";
    return;
  }
  p.view.classList.remove("code-view--pull");
  if (dirsOn) {
    // Git says the branch first: the files are read once, on it.
    if (at.look || at.lookFailed) void readTree(at);
    p.dirs.draw({ name: folderName(at), path: at.path, tree: at.tree, failed: at.treeFailed, look: at.look });
  }
  const step = stepNow(at.from());
  const live = step?.what === at.path;
  fill(p.head, headOf(at, live));
  fill(p.bar, barOf(at, live));
  fill(p.pick, at.edit ? [] : pickOf(at, step));
  fill(p.ask, askOf(at));
  fill(p.list, at.list && !at.edit ? listOf(at) : []);
  drawView(at, p);
  drawTerm(at, p);
}

/** `part` with `nodes`, what is the same left where it is; empty, it takes no room. */
function fill(part: HTMLElement, nodes: (HTMLElement | string)[]): void {
  const fresh = part.cloneNode(false) as HTMLElement;
  fresh.append(...nodes);
  fresh.hidden = nodes.length === 0;
  morph(part, fresh, false);
}

function headOf(at: Side, live: boolean): HTMLElement[] {
  const { dir, name } = fileParts(at.path);
  const words = el("div", "panel-words");
  words.append(el("b", undefined, name), el("small", undefined, dir || at.from()?.folder || ""));
  words.title = at.path;
  const out: HTMLElement[] = [words];
  // What is hidden comes back from here.
  if (!dirsOn) out.unshift(key(button("panel-open", t("code.dirsShow"), () => showDirs(true)), "dirs show", t("code.dirsShowWhat")));
  if (full) {
    out.unshift(key(button("panel-open", t("code.talkShow"), () => {
      full = false;
      redraw();
    }), "talk show", t("code.talkShowWhat")));
  }
  if (!at.edit) {
    const pen = key(button("panel-open", t("code.edit"), () => void startEdit(at)), `edit ${at.path}`, t(live ? "code.editNow" : at.file && !at.file.editable ? "code.editNot" : "code.editWhat"));
    pen.disabled = live || !at.file?.editable;
    out.push(pen, key(button("panel-icon", "↗", () => {
      const source = at.from();
      if (source) api.projectOpen(source.agent, source.id, at.path).catch((error: unknown) => say(at, String(error)));
    }), `out ${at.path}`, t("code.open")));
  }
  const alone = full && !dirsOn;
  const wide = key(button("panel-icon", alone ? "⤡" : "⤢", () => {
    full = !alone;
    dirsOn = alone;
    redraw();
  }), "full", t(alone ? "code.around" : "code.alone"));
  wide.setAttribute("aria-pressed", String(alone));
  out.push(wide, key(button("panel-icon", "×", () => leaveCode(close)), "close", t("panel.close")));
  return out;
}

/** "‹ Código · Criar PR · web": over the pull request's screen. */
function pullHead(at: Side, title: string): HTMLElement[] {
  const words = el("div", "panel-words");
  words.append(el("b", undefined, title), el("small", undefined, folderName(at)));
  return [
    key(button("panel-open", t("pull.back"), at.leavePull), "pull back"),
    words,
    key(button("panel-icon", "×", () => leaveCode(close)), "close", t("panel.close")),
  ];
}

const folderName = (at: Side): string => at.from()?.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? "";
const entryOf = (at: Side): FolderFile | undefined => at.look?.files.find((f) => f.path === at.path);

/** Its branch, whether it is in the next commit, and how much it changed; or that you are at it. */
function barOf(at: Side, live: boolean): HTMLElement[] {
  const out: HTMLElement[] = [];
  if (at.look?.branch) {
    const branch = el("span", "code-branch", `⎇ ${at.look.branch}`);
    branch.title = t("code.branch");
    out.push(branch);
  }
  const { edit } = at;
  if (edit) {
    const save = key(button("btn-allow", t("code.save"), () => void saveEdit(at, edit)), `save ${at.path}`, "⌘S / Ctrl+S");
    save.disabled = !isDirty(edit);
    out.push(el("span", "code-state code-state--mine", t("code.editing")), el("span", "rail-gap"), key(button("btn-neutral", t("code.cancel"), () => leaveCode(paint)), "drop"), save);
    return out;
  }
  if (live) {
    const now = el("span", "code-state code-state--now");
    now.append(el("i", "turn-spin"), t("code.now"));
    return [...out, now];
  }
  const file = entryOf(at);
  if (!file) {
    const source = at.from();
    const sent = source ? pullOf(source.agent, source.id, at.path) : null;
    if (at.look && at.file) out.push(sent ? el("span", "code-state code-state--yes", t("pull.sent", sent)) : el("span", "code-state", t("code.same")));
    return out;
  }
  const word = t(`code.staged.${file.staged}`);
  const { add } = file;
  const state = add ? key(button(`code-state code-state--${file.staged}`, word, () => typeHere(at, add)), `add ${at.path} ${file.staged}`) : el("span", `code-state code-state--${file.staged}`, word);
  state.title = t(`code.staged.${file.staged}.why`);
  out.push(state, el("span", "rail-gap"), el("small", undefined, t(file.state === "new" ? "code.new" : file.state === "gone" ? "code.gone" : "code.since")), ...counts(file));
  return out;
}

const counts = ({ added, removed }: FolderFile): HTMLElement[] => [...(added ? [el("span", "hist-add", `+${added}`)] : []), ...(removed ? [el("span", "hist-del", `−${removed}`)] : [])];

/** ‹ Arquivo 2 de 4 ▾ ›, and where its agent is when it is elsewhere. */
function pickOf(at: Side, step: Tool | null): HTMLElement[] {
  const own = ownFiles(at);
  const nth = own.indexOf(at.path);
  const go = (by: number): (() => void) => () => {
    const to = own[nth + by];
    if (to) leaveCode(() => show(to));
  };
  const back = key(button("panel-icon", "‹", go(-1)), `prev ${own[nth - 1]}`, t("code.prev"));
  back.disabled = nth <= 0;
  const on = key(button("panel-icon", "›", go(1)), `next ${own[nth + 1]}`, t("code.next"));
  on.disabled = nth < 0 || nth === own.length - 1;
  const others = at.look ? at.look.files.length + at.look.more : own.length;
  const list = key(button("code-nth", `${nth < 0 ? t("code.changed", others) : t("code.nth", nth + 1, own.length)} ${at.list ? "▴" : "▾"}`, () => {
    at.list = !at.list;
    paint();
  }), "list");
  list.setAttribute("aria-expanded", String(at.list));
  const out: HTMLElement[] = [back, list, on];
  if (step && step.what !== at.path) {
    out.push(key(button("code-there", t("code.heIsAt", fileParts(step.what).name), () => show(step.what)), `there ${step.what}`));
  }
  const source = at.from();
  if (source && !source.busy && at.look && at.look.files.length > 0) {
    const pr = key(button("btn-neutral code-pr", pullWord(source.agent, source.id), () => openPull(at.from, redraw)), "pull open");
    out.push(pr);
  }
  return out;
}

/** What it has to say or to ask. */
function askOf(at: Side): HTMLElement[] {
  const { edit } = at;
  const line = (text: string, ...buttons: HTMLElement[]): HTMLElement => {
    const node = el("div", "code-ask-line");
    node.append(el("span", undefined, text), ...buttons);
    return node;
  };
  if (edit?.stale) {
    const { stale } = edit;
    return [line(t("code.stale"), key(button("btn-neutral", t(stale.seen ? "code.staleBack" : "code.staleSee"), () => {
      stale.seen = !stale.seen;
      paint();
    }), `stale see ${stale.seen} ${at.path}`), key(button("btn-neutral", t("code.staleTheirs"), () => endEdit(at)), "stale theirs"), key(button("btn-allow", t("code.staleMine"), () => {
      // As it is by this click: it may have changed once more.
      edit.was = edit.stale?.now ?? stale.now;
      edit.stale = null;
      void saveEdit(at, edit);
    }), `stale mine ${at.path}`))];
  }
  if (edit?.ask) {
    return [line(t("code.unsaved"), key(button("btn-allow", t("code.save"), () => void saveEdit(at, edit)), `ask save ${at.path}`), key(button("btn-neutral", t("code.drop"), () => endEdit(at)), "ask drop"), key(button("btn-neutral", t("code.keep"), () => {
      edit.ask = null;
      paint();
      edit.pen.focus();
    }), `ask keep ${at.path}`))];
  }
  if (edit?.failed) return [line(failure(edit.failed))];
  if (at.said) return [line(at.said)];
  if (at.lookFailed) return [line(failure(at.lookFailed), ...(at.lookFailed === "failed" ? [key(button("btn-neutral", t("code.again"), () => {
    at.treeOn = null;
    void read(at);
  }), "again")] : []))];
  return [];
}

function say(at: Side, code: string): void {
  at.said = failure(code);
  paint();
}

/** A code from Rust, in words. */
function failure(code: string): string {
  switch (code) {
    case "no-git": return t("code.err.noGit");
    case "not-repo": return t("code.err.notRepo");
    case "own-programs": return t("code.err.ownPrograms");
    case "no-file": return t("code.err.noFile");
    case "not-text": return t("code.editNot");
    case "read-only": return t("code.err.readOnly");
    case "gone": return t("ask.term.gone");
    case "no-folder": return t("ask.term.noFolder");
    case "no-app": return t("code.err.noApp");
    case "unsupported": return t("code.err.unsupported");
    default: return t("code.err.failed");
  }
}

/** The files it changed, then the folder's other changes. */
function listOf(at: Side): HTMLElement[] {
  const own = ownFiles(at);
  const files = new Map(at.look?.files.map((f) => [f.path, f]));
  const row = (path: string): HTMLElement => {
    const file = files.get(path);
    const { dir, name } = fileParts(path);
    const node = key(button(`code-row${path === at.path ? " on" : ""}`, "", () => leaveCode(() => show(path))), `row ${path}`, path);
    const dot = el("i", `code-dot code-dot--${file?.staged ?? "none"}`);
    if (file) dot.title = t(`code.staged.${file.staged}`);
    node.append(dot, el("span", "rail-file", name), el("small", undefined, dir), ...(file && file.state !== "edited" ? [el("em", undefined, t(file.state === "new" ? "code.new" : "code.gone"))] : []), el("span", "rail-gap"), ...(file ? counts(file) : []));
    return node;
  };
  const group = (title: string, paths: string[]): HTMLElement[] => (paths.length > 0 ? [el("small", "code-group", title), ...paths.map(row)] : []);
  const others = [...files.keys()].filter((path) => !own.includes(path));
  const out = [...group(t("code.own"), own), ...group(t("code.others"), others)];
  if (at.look && at.look.more > 0) out.push(el("small", "code-group", t("code.moreFiles", at.look.more)));
  return out.length > 0 ? out : [el("small", "code-group", t("code.none"))];
}

/** The lines: drawn again only when they are others. */
function drawView(at: Side, p: Parts): void {
  const live = at.live?.path === at.path ? at.live : null;
  const { edit } = at;
  const from: unknown = edit ? (edit.stale?.seen ? edit.stale : edit) : live ? live.hunks : at.fileFailed ?? at.file;
  if (p.drawn === from) return;
  const same = p.view.dataset.path === at.path;
  const top = same ? p.view.scrollTop : 0;
  p.drawn = from;
  p.view.dataset.path = at.path;
  p.view.classList.toggle("code-view--edit", from === edit && edit !== null);
  if (edit && from === edit) {
    p.view.replaceChildren(edit.node);
    return;
  }
  const hunks = edit?.stale?.hunks ?? live?.hunks ?? at.file?.hunks ?? [];
  const more = edit?.stale?.more ?? (live ? 0 : at.file?.more ?? 0);
  const roll = el("div", "code-roll");
  roll.append(...codeLines(hunks));
  const said = live || edit ? null : at.fileFailed ? failure(at.fileFailed) : at.file?.binary ? t("code.binary") : at.file && hunks.length === 0 ? t("code.empty") : !at.file ? t("convs.readingOne") : null;
  p.view.replaceChildren(...(said === null ? [roll] : [el("p", "tab-none", said)]), ...(more > 0 ? [el("p", "tab-none", t("code.cut", more))] : []));
  p.view.scrollTop = live && at.follow ? p.view.scrollHeight : top;
}

async function startEdit(at: Side): Promise<void> {
  const source = at.from();
  if (!source || at.edit) return;
  const { path } = at;
  // Which lines are new since the last commit, by what is on screen.
  const fresh = freshLines(at.file?.changed ? at.file.hunks : []);
  try {
    const text = await api.projectText(source.agent, source.id, path);
    if (side !== at || at.path !== path || at.edit) return;
    const made = editor(text, fresh, t("code.editOf", fileParts(path).name), {
      typed: () => {
        edit.failed = null;
        paint();
      },
      save: () => {
        // The panel open now: it may have come back in another.
        if (side?.edit === edit && isDirty(edit)) void saveEdit(side, edit);
      },
      leave: () => leaveCode(paint),
    });
    const edit: Edit = { ...made, was: text, ask: null, stale: null, failed: null, saving: false, again: false };
    Object.assign(at, { edit, follow: false, list: false, said: null });
    paint();
    edit.pen.setSelectionRange(0, 0);
    edit.pen.focus({ preventScroll: true });
  } catch (error) {
    say(at, String(error));
  }
}

/** Yours goes: the file stays as it is. */
function endEdit(at: Side): void {
  const go = at.edit?.ask;
  at.edit = null;
  void read(at);
  paint();
  go?.();
}

async function saveEdit(at: Side, edit: Edit): Promise<void> {
  const source = at.from();
  if (!source) return;
  if (edit.saving) {
    edit.again = true;
    return;
  }
  const text = edit.pen.value;
  edit.saving = true;
  edit.again = false;
  try {
    const saved = await api.projectSave(source.agent, source.id, at.path, edit.was, text);
    if (saved.kind === "changed") {
      edit.stale = { ...saved, seen: false };
      edit.ask = null;
    } else edit.was = text;
  } catch (error) {
    edit.failed = String(error);
    edit.ask = null;
  }
  edit.saving = false;
  const saved = !isDirty(edit);
  // Left meanwhile: saved, there is no draft to come back to.
  if (saved) for (const [key, draft] of drafts) if (draft === edit) drafts.delete(key);
  const now = side;
  if (now?.edit !== edit) return;
  if (saved) {
    now.said = t("code.saved");
    endEdit(now);
    return;
  }
  // Typed while it was saved: it goes on.
  if (edit.again && !edit.stale && !edit.failed) void saveEdit(now, edit);
  paint();
}

const isMine = (at: Side): boolean => {
  const there = terminalAt();
  return there !== null && `${there.agent} ${there.id}` === at.key;
};
const isLive = (): boolean => terminalState() === "starting" || terminalState() === "on";

/** "Terminal · pasta web": your shell, in this folder, from your click. */
function drawTerm(at: Side, p: Parts): void {
  const line = key(button("code-term-line", `${at.term ? "▾" : "▸"} ${t("code.term", folderName(at))}`, () => {
    at.term = !at.term;
    at.typing = null;
    if (at.term) begin(at);
    paint();
    if (at.term && isMine(at)) terminalDrawn(true);
  }), "term");
  line.setAttribute("aria-expanded", String(at.term));
  const nodes: HTMLElement[] = [line];
  if (at.term && isLive() && !isMine(at)) {
    const ask = el("div", "code-ask-line");
    ask.append(el("span", undefined, t("code.termBusy")), key(button("btn-neutral", t("ask.term.keep"), () => {
      at.term = false;
      at.typing = null;
      paint();
    }), "term keep"), key(button("btn-allow", t("code.termSwap"), () => {
      endTerminal();
      begin(at);
      paint();
      terminalDrawn(true);
    }), "term swap"));
    nodes.push(ask);
  } else if (at.term && !isLive()) {
    const again = el("div", "code-ask-line");
    again.append(el("span", undefined, t(terminalState() === "failed" ? "ask.term.failed" : "ask.term.ended")), key(button("btn-allow", t("ask.term.again"), () => {
      begin(at);
      paint();
      terminalDrawn(true);
    }), "term again"));
    nodes.push(again);
  }
  fill(p.foot, nodes);
  const host = at.term && isMine(at) ? terminalHost() : null;
  p.slot.hidden = host === null;
  if (host && host.parentElement !== p.slot) {
    host.classList.remove("ask-term--big");
    p.slot.replaceChildren(host);
  }
}

/** Your shell starts in this folder, unless one runs; what a click typed waits for it. */
function begin(at: Side): void {
  const source = at.from();
  if (!source) return;
  if (!isLive()) startTerminal(redraw, null, { agent: source.agent, id: source.id });
  if (at.typing !== null && isMine(at)) {
    typeInTerminal(at.typing);
    at.typing = null;
  }
}

/** `text` in this folder's terminal, for you to read and press Enter: never run from here. */
function typeHere(at: Side, text: string): void {
  at.term = true;
  at.typing = text;
  begin(at);
  paint();
  if (isMine(at)) terminalDrawn(true);
}

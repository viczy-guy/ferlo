/**
 * The ObsidianBot (18/12, 20/12, 21/12), inside Notas: its face, its card,
 * its conversations and where you ask. Rust picks the notes it reads (never
 * a hidden one, never one with a credential) and keeps the conversations, in
 * memory only; a change it proposes opens in the note's panel, where only
 * your Aceitar writes it. "anota: …" is a quick note, written by Rust.
 * Some questions Rust answers with no AI (21/12): the credentials and the
 * empty notes, which Saúde shows; tags and moves, written or moved only on
 * your Permitir, for the notes you left marked. Tags go your way too (22/12):
 * what you wrote, or write when it asks how. Since 23/12 it reads the notes
 * it needs (masked) and proposes any change to the vault: each shown with
 * what changes, a note to delete in red, done by Rust on your Permitir.
 */

import { button, el, shape, sheets } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, BOT_MODELS, type BotDone, type BotItem, type BotModel, type BotOp, type BotStep, type NoteListed, type NoteRef, type OrganizeWay, type Attached } from "../../shared/ipc";
import { CRYSTAL, CRYSTAL_SIDE, CRYSTAL_TOP } from "../critter/faces";
import { attached, attachedNode, attachError, attaches, attachReady, attachSent, withFiles } from "../attach/attach";
import { keepFocus } from "../history/history";
import { did } from "../jira/jira";
import { agentIcon } from "../notch";
import { fieldText, fillField, textField } from "../notices/field";
import { chatList } from "../talk/chats";
import { type DrawHooks, drawDoc } from "./markdown";

export const BOT_FIELD = "obsbot";
const FIELD = BOT_FIELD;
const FIND = "obsbot find";
const MAX_ASK = 4_000;
/** Asks the card and the hello offer. */
const CHIPS = ["obsbot.chip.organize", "obsbot.chip.secrets", "obsbot.chip.open", "obsbot.chip.move", "obsbot.chip.review", "obsbot.chip.merge"] as const;
/** Changed lines of a proposed change shown, at most. */
const MAX_DIFF_SHOWN = 40;
const WAYS: OrganizeWay[] = ["subject", "kind", "project"];
const NOTE_CHIPS = ["obsbot.chip.summary", "obsbot.chip.todo"] as const;
/** "anota: …", "nota rápida: …": a quick note, not a question. */
const QUICK = /^(?:anotar?|nota r[áa]pida|note)\s*:\s*([\s\S]+)$/i;

let items: BotItem[] = [];
let sending = false;
let error: string | null = null;
let wantKeys = false;
/** The conversation shown; none: a new one, made by its first question. */
let conv: number | null = null;
let menu: "find" | "hist" | "model" | null = null;
let model: BotModel = "sonnet";
/** Its tags and moves: the notes you unmarked, by question; the ones you said no to; the one being written. */
const unmarked = new Map<number, Set<string>>();
const declined = new Set<number>();
/** The changes shown whole ("Mostrar tudo"), by question, change and step. */
const expanded = new Set<string>();
let allowing: number | null = null;

export interface BotActions {
  redraw: () => void;
  /** A note opened in the panel; `change`, with the change it proposed. */
  open: (path: string, change?: number) => void;
  /** Back to the notes. */
  leave: () => void;
  /** A question went: the conversation shows. */
  show: () => void;
  /** The note it is asked about ("Só sobre"); none: the whole vault. */
  about: () => NoteRef | null;
  forget: () => void;
  /** The note open beside the conversation. */
  beside: () => NoteRef | null;
  /** Another conversation: nothing asked about, nothing open beside it (not drawn yet). */
  fresh: () => void;
  /** The vault's notes, the last changed first. */
  notes: () => NoteListed[];
  /** "anota: …". */
  quick: (text: string) => void;
  /** "Ver no mapa ›": the notes' map, the conversation closed. */
  map: () => void;
  /** The vault read again: tags written, notes moved. */
  reload: () => void;
  hooks: DrawHooks;
  /** A note at the bottom, with an undo. */
  toast: (say: string, back?: () => void) => void;
}

/** Its face, drawn here (not Obsidian's logo): a crystal whose antennas are two notes of the map. */
export function botFace(size: number, thinks = false): HTMLElement {
  const eye = (x: number): SVGElement => shape("rect", { x, y: 16.6, width: 2.9, height: 5.2, rx: 1.45 });
  return sheets(`bot-face obs-face${thinks ? " bot-thinks" : ""}`, "0 0 32 32", size,
    [
      shape("path", { class: "obs-mast", d: "M12.5 9L8.5 3.6M19.5 9L23.5 3.6" }),
      shape("path", { class: "obs-body", d: CRYSTAL }),
      shape("path", { class: "obs-top", d: CRYSTAL_TOP }),
      shape("path", { class: "obs-side", d: CRYSTAL_SIDE }),
      shape("rect", { class: "obs-screen", x: 8, y: 14.4, width: 16, height: 9.6, rx: 4.8 }),
    ],
    ["bot-lights", shape("circle", { class: "obs-light-a", cx: 8.2, cy: 3.2, r: 2.2 })],
    ["bot-lights", shape("circle", { class: "obs-light-b", cx: 23.8, cy: 3.2, r: 2.2 })],
    ["obs-eyes bot-eyes", eye(11.4), eye(17.7)],
  );
}

/** What Rust says now; how the last one ended when it just did, for its sound. */
export function setBot(view: BotItem[]): "done" | "failed" | null {
  const was = items.at(-1);
  items = view;
  // Deleted, or gone with the vault: the next question begins a new one.
  if (conv !== null && !items.some((item) => item.conv === conv)) conv = null;
  const now = items.at(-1);
  if (was?.state === "reading" && now?.id === was.id && now.state !== "reading") return now.state;
  return null;
}

/** The model picked in Settings (or on its chip). */
export function setBotModel(picked: BotModel): void {
  model = picked;
}

/** Every conversation's questions, oldest first. */
export const botItems = (): BotItem[] => items;
export const botBusy = (): boolean => items.at(-1)?.state === "reading";
/** It answers in the conversation on screen, not in another. */
export const botAnswering = (): boolean => shown().some((item) => item.state === "reading");
const shown = (): BotItem[] => (conv === null ? [] : items.filter((item) => item.conv === conv));

interface BotConv { id: number; title: string; at_ms: number; star: boolean }

/** Its conversations, the last asked first: each named by its first question. */
export function botConvs(): BotConv[] {
  const all = new Map<number, BotConv>();
  for (const item of items) {
    const one = all.get(item.conv);
    if (one) one.at_ms = item.at_ms;
    else all.set(item.conv, { id: item.conv, title: item.ask, at_ms: item.at_ms, star: item.star });
  }
  return [...all.values()].sort((a, b) => b.at_ms - a.at_ms);
}

/** The conversation shown: one of them, or a new one (`null`). */
export function showConv(id: number | null): void {
  conv = id;
  menu = null;
  wantKeys = true;
}

export const botConv = (): number | null => conv;

/** Esc: an open menu first. */
export function botEscape(): boolean {
  if (!menu) return false;
  menu = null;
  return true;
}

export function errorWords(code: string): string {
  switch (code) {
    case "busy": return t("obsbot.err.busy");
    case "invalid": return t("obsbot.err.invalid");
    case "secret": return t("obsbot.err.secret");
    case "off": return t("obsbot.err.off");
    case "again": return t("obsbot.err.again");
    case "hidden": return t("notes.err.hidden");
    case "no-vault": return t("notes.err.noVault");
    case "timeout": return t("obsbot.err.timeout");
    case "missing-agent": return t("ask.err.missing", "Claude Code");
    case "closing": return t("ask.err.closing");
    case "closed": return t("chats.closed");
    case "": return t("obsbot.err.silent");
    default: return attachError(code) ?? code;
  }
}

/** "anota: …": the quick note's text; none for a question. */
export const quickText = (text: string): string | null => QUICK.exec(text.trim())?.[1] ?? null;

/** Asks it, in the conversation shown; `note`, the note it is about. "anota: …" is a quick note instead. */
export async function askBot(text: string, note: NoteRef | null, actions: BotActions, files: Attached[] = []): Promise<void> {
  const quick = quickText(text);
  if (quick && files.length === 0) {
    actions.quick(quick);
    if (fieldText(FIELD) === text) fillField(FIELD, "", 0);
    return;
  }
  if (sending || botBusy() || !text.trim()) return;
  sending = true;
  error = null;
  menu = null;
  actions.show();
  actions.redraw();
  try {
    conv = await api.obsbotAsk(text, note?.path ?? null, "", conv, files);
    attachSent(FIELD, files);
    if (fieldText(FIELD).trim() === text.trim()) fillField(FIELD, "", 0);
  } catch (why) {
    error = String(why);
  }
  sending = false;
  actions.redraw();
}

const refs = (all: NoteRef[], actions: BotActions): HTMLElement => {
  const node = el("div", "obs-used");
  for (const note of all) node.append(button("note-chip note-chip--go", note.title, () => actions.open(note.path)));
  return node;
};

/** A line of its own words; `parts` with what is in bold. */
const say = (...parts: (string | Node)[]): HTMLElement => {
  const node = el("p");
  node.append(...parts);
  return node;
};
const bold = (text: string): HTMLElement => el("b", undefined, text);

/** Notas › Saúde (the vault's health), the conversation closed. */
function health(actions: BotActions): void {
  actions.leave();
  window.dispatchEvent(new CustomEvent("ferlo:notes-view", { detail: "health" }));
}

/** Its Permitir: what you left marked, written or moved by Rust. */
const allow = (item: BotItem, paths: string[], actions: BotActions): void => write(item, () => api.obsbotAllow(item.id, paths), actions);

/** One write at a time. */
function write(item: BotItem, work: () => Promise<void>, actions: BotActions): void {
  if (allowing !== null) return;
  allowing = item.id;
  error = null;
  actions.redraw();
  void work().then(actions.reload, (why: unknown) => {
    error = String(why);
  }).finally(() => {
    allowing = null;
    actions.redraw();
  });
}

/** A box to mark, by `key`: a note's path, or a change's place in the list. */
function markBox(item: BotItem, key: string, actions: BotActions): HTMLInputElement {
  const off = unmarked.get(item.id) ?? new Set<string>();
  const box = keepFocus(el("input"), `obsbot mark ${item.id} ${key}`);
  box.type = "checkbox";
  box.checked = !off.has(key);
  box.addEventListener("change", () => {
    if (box.checked) off.delete(key);
    else off.add(key);
    unmarked.set(item.id, off);
    actions.redraw();
  });
  return box;
}

/** A note to mark: its name, its folder, and what is said beside it. */
function markRow(item: BotItem, note: NoteRef, beside: HTMLElement, actions: BotActions): HTMLElement {
  const row = el("label", "obs-org-row");
  row.append(markBox(item, note.path, actions), el("b", undefined, note.title), el("small", undefined, note.folder), beside);
  return row;
}

const marked = (item: BotItem, notes: NoteRef[]): string[] => {
  const off = unmarked.get(item.id);
  return notes.filter((note) => !off?.has(note.path)).map((note) => note.path);
};

/** "Mudaram desde que li…": the ones it left as they were. */
const leftLine = (done: BotDone, key: "obsbot.org.left" | "obsbot.move.left" | "obsbot.ops.left" | "obsbot.back.left"): HTMLElement[] =>
  done.left.length === 0 ? [] : [el("p", "obs-hero-hint", t(key, done.left.map((note) => note.title).join(", ")))];

/** "🔒 Fora: …": the notes with a credential, never read for tags. */
const outLine = (out: number): HTMLElement[] => (out === 0 ? [] : [el("p", "obs-hero-hint", t("obsbot.org.out", out))]);

/** The three ways as shortcuts; what you write next is the way too (Rust takes it). */
function waysRow(item: BotItem, actions: BotActions): HTMLElement[] {
  const chips = el("div", "obs-chips");
  // The way it read in what you asked: started only by your click (more notes go to the AI).
  const suggest = item.organize?.suggest;
  const pick = (way: OrganizeWay | "suggest") => () => {
    error = null;
    void api.obsbotOrganize(item.id, way, "").catch((why: unknown) => {
      error = String(why);
    }).finally(actions.redraw);
  };
  if (suggest && typeof suggest === "object") chips.append(button("obs-chip on", `«${suggest.yours}»`, pick("suggest")));
  for (const way of WAYS) chips.append(button(suggest === way ? "obs-chip on" : "obs-chip", t(`obsbot.org.way.${way}`), pick(way)));
  // Picked by the AI: what you write next is a question, not the way.
  return item.organize?.picked ? [chips] : [chips, el("p", "obs-hero-hint", t("obsbot.org.yoursHint"))];
}

/** "organiza minhas notas com tags": how, then the tags it proposes, then what was written. */
function organizeNode(item: BotItem, actions: BotActions): HTMLElement[] {
  const org = item.organize;
  if (!org) return [];
  if (item.state === "reading") return did([{ text: t("obsbot.org.reading"), ok: null }]);
  if (declined.has(item.id)) return [say(t("obsbot.org.no"))];
  if (org.done) {
    return [say(`✓ ${t("obsbot.org.done", org.done.done)}`), ...leftLine(org.done, "obsbot.org.left"), button("btn-neutral obs-change", `${t("obsbot.org.map")} ›`, actions.map)];
  }
  if (org.untagged === 0) return [say(t("obsbot.org.none")), ...outLine(org.out)];
  if (org.way === null || item.state === "failed") {
    return [say(bold(t("obsbot.org.found", org.untagged)), ". ", t("obsbot.org.how")), ...outLine(org.out), ...waysRow(item, actions)];
  }
  if (org.proposed.length === 0) return [say(t("obsbot.org.nothing")), ...waysRow(item, actions)];
  const list = el("div", "obs-org");
  for (const one of org.proposed) {
    const tags = el("span", "obs-org-end");
    for (const tag of one.tags) tags.append(el("span", "note-tag", `+ #${tag}`));
    list.append(markRow(item, one, tags, actions));
  }
  const paths = marked(item, org.proposed);
  const yes = button("btn-allow", t("obsbot.org.allow", paths.length), () => allow(item, paths, actions));
  yes.disabled = paths.length === 0 || allowing !== null;
  const buttons = el("div", "obs-org-buttons");
  buttons.append(yes, button("btn-neutral", t("obsbot.org.other"), () => {
    error = null;
    void api.obsbotOrganize(item.id, "", "").catch((why: unknown) => {
      error = String(why);
    }).finally(actions.redraw);
  }), button("btn-neutral", t("obsbot.no"), () => {
    declined.add(item.id);
    actions.redraw();
  }));
  const way = org.way;
  const head = typeof way === "string"
    ? say(`${t(`obsbot.org.way.${way}`)}: ${t("obsbot.org.propose")}`)
    : say(`${t("obsbot.org.understood")} `, bold(way.yours), `. ${t("obsbot.org.readPropose")}`);
  return [head, ...outLine(org.out), list, el("p", "obs-hero-hint", t("obsbot.org.where")), buttons];
}

/** "move as notas de X para Y": which and where, then what moved. */
function moveNode(item: BotItem, actions: BotActions): HTMLElement[] {
  const moves = item.moves;
  if (!moves) return [say(t("obsbot.move.which"))];
  if (declined.has(item.id)) return [say(t("obsbot.move.no"))];
  const to = bold(moves.to);
  if (moves.done) return [say(`✓ ${t("obsbot.move.done")} `, to, `. ${t("obsbot.move.onlyAllowed")}`), ...leftLine(moves.done, "obsbot.move.left")];
  const from = moves.from || t("obsbot.move.top");
  const ask = say(t("obsbot.move.may", moves.notes.length), " ", bold(from), ` ${t("obsbot.move.to")} `, to, moves.new ? ` ${t("obsbot.move.new")}` : "", `? ${t("obsbot.move.links")}`);
  const list = el("div", "obs-org");
  for (const note of moves.notes) list.append(markRow(item, note, el("span", "obs-org-end", `${note.folder || t("obsbot.move.top")} → ${moves.to}`), actions));
  const paths = marked(item, moves.notes);
  const yes = button("btn-allow", t("obsbot.allow"), () => allow(item, paths, actions));
  yes.disabled = paths.length === 0 || allowing !== null;
  const buttons = el("div", "obs-org-buttons");
  buttons.append(yes, button("btn-neutral", t("obsbot.no"), () => {
    declined.add(item.id);
    actions.redraw();
  }));
  return [ask, list, buttons];
}

type Line = { change: "same" | "added" | "removed"; text: string };

/** What a change adds and takes away: only those lines, "⋯" between apart ones; past a few, every one on "Mostrar tudo" (Rust caps them all). */
function diffNode(lines: Line[], key: string, actions: BotActions): HTMLElement[] {
  const node = el("div", "note-diff");
  const changed = lines.map((line, at) => ({ line, at })).filter(({ line }) => line.change !== "same");
  const all = expanded.has(key);
  let last = -1;
  for (const { line, at } of all ? changed : changed.slice(0, MAX_DIFF_SHOWN)) {
    if (last >= 0 && at > last + 1) node.append(el("div", "note-diff-line", "⋯"));
    const row = el("div", `note-diff-line note-diff-line--${line.change}`);
    row.append(el("span", "note-diff-mark", line.change === "added" ? "+" : "−"), el("span", undefined, line.text || " "));
    node.append(row);
    last = at;
  }
  if (changed.length <= MAX_DIFF_SHOWN) return [node];
  const toggle = keepFocus(button("btn-text obs-op-all", all ? t("obsbot.ops.less") : t("obsbot.ops.more", changed.length - MAX_DIFF_SHOWN), () => {
    if (all) expanded.delete(key);
    else expanded.add(key);
    actions.redraw();
  }), `obsbot all ${key}`);
  toggle.setAttribute("aria-expanded", String(all));
  return [node, toggle];
}

const added = (text: string): Line[] => text.replace(/\n$/, "").split("\n").map((one): Line => ({ change: "added", text: one }));

/** One step on disk, as it will be: a note's new text whole, a change as its lines, a delete in red. `key`, which one. */
function stepNode(step: BotStep, key: string, actions: BotActions): HTMLElement[] {
  switch (step.step) {
    case "folder": return [el("p", "obs-op-step", `📁 ${t("obsbot.ops.folder", step.path)}`)];
    case "new": return [el("p", "obs-op-step", t("obsbot.ops.new", step.path)), ...diffNode(added(step.text), key, actions)];
    case "over": return [el("p", "obs-op-step", t("obsbot.ops.over", step.path)), ...diffNode(step.diff, key, actions)];
    case "append": return [el("p", "obs-op-step", t("obsbot.ops.append", step.path)), ...diffNode(added(step.more), key, actions)];
    case "rename": return [el("p", "obs-op-step", `${step.path} → ${step.to}`)];
    case "trash": return [el("p", "obs-op-step obs-op-trash", `🗑 ${t("obsbot.ops.trash", step.path)}`)];
  }
}

/** A change it proposes: marked to go, unless it cannot be done (then why). */
function opNode(item: BotItem, op: BotOp, at: number, actions: BotActions): HTMLElement {
  const node = el("div", op.kind === "trash" ? "obs-op obs-op--trash" : "obs-op");
  const head = el("label", "obs-org-row");
  if (op.refused === null) head.append(markBox(item, String(at), actions));
  head.append(el("b", undefined, t(`obsbot.op.${op.kind}`)), el("small", undefined, op.path));
  node.append(head);
  if (op.refused !== null) node.append(el("p", "obs-hero-hint", t(`obsbot.ops.refused.${op.refused}`)));
  else op.steps.forEach((step, n) => node.append(...stepNode(step, `${item.id} ${at} ${n}`, actions)));
  return node;
}

/** The changes it proposes (23/12): each before and after, then what your Permitir did. */
function changesNode(item: BotItem, actions: BotActions): HTMLElement[] {
  const changes = item.changes;
  if (!changes || changes.ops.length === 0 || item.state !== "done") return [];
  if (changes.done) return [say(`✓ ${t("obsbot.ops.done", changes.done.done)}`), ...leftLine(changes.done, "obsbot.ops.left")];
  if (declined.has(item.id)) return [say(t("obsbot.ops.no"))];
  const list = el("div", "obs-org");
  changes.ops.forEach((op, at) => list.append(opNode(item, op, at, actions)));
  const off = unmarked.get(item.id);
  const can = changes.ops.flatMap((op, at) => (op.refused === null ? [String(at)] : []));
  if (can.length === 0) return [list];
  const keys = can.filter((key) => !off?.has(key));
  const yes = button("btn-allow", t("obsbot.ops.allow", keys.length), () => allow(item, keys, actions));
  yes.disabled = keys.length === 0 || allowing !== null;
  const buttons = el("div", "obs-org-buttons");
  buttons.append(yes, button("btn-neutral", t("obsbot.no"), () => {
    declined.add(item.id);
    actions.redraw();
  }));
  return [el("p", "obs-hero-hint", t("obsbot.ops.head")), list, buttons];
}

/** What you allowed, taken back with your Desfazer; the ones left can be tried again. */
function backNode(item: BotItem, actions: BotActions): HTMLElement[] {
  const out = item.undone ? [say(`↩ ${t("obsbot.back.done", item.undone.done)}`), ...leftLine(item.undone, "obsbot.back.left")] : [];
  if (item.back === 0) return out;
  const undo = keepFocus(button("btn-neutral obs-change", t("obsbot.back.undo", item.back), () => write(item, () => api.obsbotUndo(item.id), actions)), `obsbot back ${item.id}`);
  undo.disabled = allowing !== null;
  return [...out, undo];
}

/** What Rust answered with no AI: never a credential's value. */
function hereNode(item: BotItem, actions: BotActions): HTMLElement[] {
  switch (item.kind) {
    case "secrets": {
      const { critical, sensitive } = item.secrets ?? { critical: 0, sensitive: 0 };
      if (critical + sensitive === 0) return [say(t("obsbot.sec.none"))];
      return [say(`${t("obsbot.sec.checked")} `, bold(t("obsbot.sec.critical", critical)), ` ${t("obsbot.sec.sensitive", sensitive)} ${t("obsbot.sec.never")}`), button("btn-neutral obs-change", `${t("obsbot.sec.open")} ›`, () => health(actions))];
    }
    case "empty":
      return [say(t("obsbot.empty.where")), button("btn-neutral obs-change", `${t("obsbot.empty.open")} ›`, () => health(actions))];
    case "organize": return organizeNode(item, actions);
    case "move": return moveNode(item, actions);
    default: return [];
  }
}

function itemNode(item: BotItem, actions: BotActions): HTMLElement {
  const node = el("div", "jira-item");
  const mine = el("div", "jira-mine");
  if (item.note) mine.append(el("small", "obs-about", t("obsbot.aboutNote", item.note.title)));
  mine.append(...attachedNode(item.files), el("div", "jira-you obs-you", item.ask));
  const said = el("div", "jira-said");
  const bot = el("div", "jira-bot");
  bot.append(botFace(24, item.state === "reading"), said);
  node.append(mine, bot);
  if (item.kind !== "ask" && item.kind !== "review") {
    said.append(...hereNode(item, actions), ...backNode(item, actions));
    if (item.state === "failed") said.append(el("div", "ask-error", errorWords(item.error ?? "")));
    return node;
  }
  const steps: { text: string; ok: boolean | null }[] = [
    ...item.read.map((note) => ({ text: t("obsbot.read", note.title), ok: true })),
    ...item.skipped.map((note) => ({ text: t("obsbot.skipped", note.title), ok: false })),
  ];
  if (item.read.length === 0 && item.state !== "failed") steps.push({ text: t("obsbot.noneFound"), ok: false });
  if (item.state === "reading") steps.push({ text: t("obsbot.thinking"), ok: null });
  said.append(...did(steps));
  if (item.state === "done") said.append(...drawDoc(item.said, actions.hooks));
  if (item.state === "done" && !item.from_notes) said.append(el("p", "obs-hero-hint", t("obsbot.notFromNotes")));
  if (item.used.length > 0) said.append(refs(item.used, actions));
  const change = item.change;
  // Kept from before Ferlo opened (23/12): what it proposed is not there any more.
  if (item.before) said.append(el("p", "obs-hero-hint", item.before === "dropped" ? t("chats.dropped") : t("chats.didNotes", item.before.done)));
  if (change) said.append(button("btn-neutral obs-change", t("obsbot.seeChange", change.title), () => actions.open(change.path, item.id)));
  said.append(...changesNode(item, actions), ...backNode(item, actions));
  if (item.state === "failed") said.append(el("div", "ask-error", errorWords(item.error ?? "")));
  return node;
}

/** A chip that asks at once; `fresh`, in a new conversation. */
const chip = (text: string, note: NoteRef | null, actions: BotActions, fresh = false): HTMLElement =>
  button("obs-chip", text, () => {
    if (fresh) showConv(null);
    void askBot(text, note, actions);
  });

/** The model, picked here as in Settings › Inteligência: it holds from the next question. */
function modelPick(actions: BotActions): HTMLElement[] {
  const pick = keepFocus(button(`obs-model${menu === "model" ? " on" : ""}`, "", () => {
    menu = menu === "model" ? null : "model";
    actions.redraw();
  }), "obsbot model");
  pick.append(agentIcon("claude-code"), el("b", undefined, t(`ai.model.${model}`)), " ▾");
  pick.title = t("obsbot.model");
  pick.setAttribute("aria-expanded", String(menu === "model"));
  if (menu !== "model") return [pick];
  const list = el("div", "obs-menu obs-menu--up");
  for (const one of BOT_MODELS) {
    const row = button(one === model ? "on" : "", t(`ai.model.${one}`), () => {
      menu = null;
      model = one;
      wantKeys = true;
      actions.redraw();
      void api.aiSetBotModel(one).catch(() => actions.redraw());
    });
    row.setAttribute("aria-pressed", String(one === model));
    list.append(row);
  }
  return [pick, list];
}

/** Where you write: the field, the model and ↑. */
function box(field: HTMLElement, go: () => void, actions: BotActions, plus: HTMLElement): HTMLElement {
  const node = el("div", "obs-box");
  const send = keepFocus(button("obs-send", "↑", go), `send ${field.dataset.focus ?? ""}`);
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = sending || botBusy();
  const pick = el("span", "obs-pick");
  pick.append(...modelPick(actions));
  node.append(plus, field, pick, send);
  return node;
}

/** The card at the top of Notas: who it is, the field to ask or search, and what to ask. */
export function botCard(field: HTMLElement, go: () => void, actions: BotActions, files: ReturnType<typeof attaches>): HTMLElement {
  const node = el("div", "obs-card");
  const words = el("div", "obs-card-words");
  const hi = el("p", "obs-hi");
  hi.append(el("b", undefined, t("obsbot.hello")), " ", t("obsbot.what"));
  const chips = el("div", "obs-chips");
  const last = botConvs()[0];
  if (last) {
    chips.append(button("obs-chip on", t("obsbot.goOn", last.title), () => {
      showConv(last.id);
      actions.show();
      actions.redraw();
    }));
  }
  for (const key of CHIPS.slice(0, last ? 2 : 3)) chips.append(chip(t(key), null, actions, true));
  words.append(hi, ...files.strip, box(field, go, actions, files.plus), chips);
  if (error) words.append(el("p", "ask-error", errorWords(error)));
  node.append(botFace(50, botBusy()), words);
  return node;
}

const fold = (text: string): string => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

/** "Abrir nota ▾": a note of the vault, found by its name. */
function findMenu(actions: BotActions): HTMLElement {
  const list = el("div", "obs-menu obs-menu--find");
  const rows = el("div", "obs-menu-rows");
  const fill = (): void => {
    const looked = fold(fieldText(FIND).trim());
    const found = actions.notes().filter((note) => fold(note.title).includes(looked)).slice(0, 8);
    rows.replaceChildren(...found.map((note) => button("", note.title, () => {
      menu = null;
      actions.open(note.path);
    })));
    if (found.length === 0) rows.append(el("div", "obs-menu-none", t("notes.noHits")));
  };
  const find = textField(FIND, {
    placeholder: t("obsbot.which"),
    label: t("obsbot.which"),
    max: 200,
    line: true,
    onInput: fill,
    onSubmit: () => rows.querySelector("button")?.click(),
    onEscape: () => {
      menu = null;
      actions.redraw();
    },
  }, true);
  fill();
  list.append(find, rows);
  return list;
}

/** Its conversations (23/12): each opened, starred or deleted, with Desfazer. */
export function convsNode(actions: BotActions): HTMLElement {
  const all = botConvs();
  if (all.length === 0) return el("p", "jira-note", t("chats.none"));
  return chatList("obsbot", all.map((one) => ({
    ...one,
    on: one.id === conv,
    stuck: undefined,
    open: () => {
      actions.fresh();
      showConv(one.id);
      actions.show();
      actions.redraw();
    },
    setStar: (on) => void api.obsbotStar(one.id, on),
    remove: () => {
      if (items.some((item) => item.conv === one.id && item.state === "reading")) actions.toast(errorWords("busy"));
      else void api.obsbotClear(one.id).then(() => actions.toast(t("talk.chats.deleted"), () => void api.obsbotUndelete()));
    },
  })));
}

/** "Conversas ▾": the same ones, over the thread. */
function convsMenu(actions: BotActions): HTMLElement {
  const list = el("div", "obs-menu obs-menu--convs");
  list.append(convsNode(actions));
  return list;
}

/** A head's chip that opens its menu. */
function menuChip(which: "find" | "hist", label: string, actions: BotActions): HTMLElement {
  const node = el("span", "obs-pick");
  const open = keepFocus(button(`obs-head-chip${menu === which ? " on" : ""}`, `${label} ▾`, () => {
    menu = menu === which ? null : which;
    if (menu === "find") fillField(FIND, "", 0);
    actions.redraw();
  }), `obsbot ${which}`);
  open.setAttribute("aria-expanded", String(menu === which));
  node.append(open);
  if (menu === which) node.append(which === "find" ? findMenu(actions) : convsMenu(actions));
  return node;
}

/** The conversation, at the left of Notas: its head, the thread, where you ask. */
export function botChat(actions: BotActions): HTMLElement[] {
  const head = el("div", "obs-chat-head");
  const back = keepFocus(button("obs-back", `‹ ${t("obsbot.back")}`, actions.leave), "obsbot back");
  const line = el("div", "obs-chat-line");
  const words = el("div", "obs-chat-words");
  const name = botConvs().find((one) => one.id === conv)?.title;
  words.append(el("b", undefined, "ObsidianBot"), el("small", undefined, name ?? t("obsbot.newConv")));
  const fresh = keepFocus(button("obs-round", "+", () => {
    error = null;
    actions.fresh();
    showConv(null);
    actions.redraw();
  }), "obsbot new");
  fresh.title = t("obsbot.new");
  fresh.setAttribute("aria-label", t("obsbot.new"));
  line.append(botFace(34, botBusy()), words, menuChip("find", t("obsbot.openNote"), actions), fresh, menuChip("hist", t("obsbot.convs"), actions));
  head.append(back, line);
  const thread = el("div", "obs-thread");
  thread.setAttribute("role", "log");
  const now = shown();
  if (now.length > 0) thread.append(...now.map((item) => itemNode(item, actions)));
  else thread.append(hello(actions));
  return [head, thread, composer(actions, now.length > 0)];
}

/** Nothing asked yet: who it is, or the note it talks about, and what to ask. */
function hello(actions: BotActions): HTMLElement {
  const beside = actions.beside();
  // What a question is about wins over what is open beside: it is what goes.
  const about = actions.about() ?? beside;
  const node = el("div", "obs-hero");
  const hi = el("p", "obs-hi");
  if (about) hi.append(t("obsbot.aboutThis"), " ", el("b", undefined, about.title), el("br"), t("obsbot.whatToKnow"));
  else hi.append(el("b", undefined, t("obsbot.hello")), el("br"), t("obsbot.what"));
  node.append(botFace(beside ? 64 : 84, botBusy()), hi);
  if (beside) node.append(el("p", "obs-hero-hint", t("obsbot.besideHint")));
  else if (!about) {
    const notes = actions.notes();
    const today = new Date().setHours(0, 0, 0, 0);
    node.append(el("p", "obs-hero-hint", t("obsbot.today", notes.filter((note) => note.modified_ms >= today).length, notes.length)));
    const can = el("p", "obs-hero-hint");
    can.append(`${t("obsbot.can")} `, bold(t("obsbot.allow")), ".");
    node.append(can);
  }
  const chips = el("div", "obs-chips");
  for (const key of about ? NOTE_CHIPS : CHIPS) chips.append(chip(t(key), about, actions));
  node.append(chips);
  return node;
}

function composer(actions: BotActions, asked: boolean): HTMLElement {
  const node = el("div", "obs-compose");
  const about = actions.about();
  const beside = actions.beside();
  const go = (): void => {
    if (attachReady(FIELD, go)) void askBot(withFiles(FIELD, fieldText(FIELD)), actions.about(), actions, attached(FIELD));
  };
  const text = textField(FIELD, {
    placeholder: t("obsbot.place"),
    label: t("obsbot.place"),
    max: MAX_ASK,
    onInput: () => undefined,
    onSubmit: go,
    onEscape: () => text.blur(),
    enterSends: true,
  }, wantKeys);
  wantKeys = false;
  if (text instanceof HTMLTextAreaElement) text.rows = 1;
  text.dataset.focus = "obsbot field";
  if (beside && asked) {
    const chips = el("div", "obs-chips");
    chips.append(chip(t("obsbot.chip.summary"), about, actions));
    node.append(chips);
  }
  if (about) {
    const ctx = el("span", "obs-ctx");
    const see = button("obs-ctx-note", about.title, () => actions.open(about.path));
    see.title = t("obsbot.seeNote");
    const off = button("obs-ctx-off", "×", actions.forget);
    off.setAttribute("aria-label", t("obsbot.forget"));
    ctx.append(el("span", undefined, t("obsbot.onlyAbout")), see, off);
    node.append(ctx);
  }
  if (error) node.append(el("div", "ask-error", errorWords(error)));
  const files = attaches(text, FIELD);
  node.append(...files.strip, box(text, go, actions, files.plus), el("div", "obs-hint", t(beside && about?.path === beside.path ? "obsbot.hintNote" : "obsbot.hint")));
  return node;
}

/** "Falar desta nota": the keys go to where you ask. */
export function focusBot(): void {
  wantKeys = true;
}

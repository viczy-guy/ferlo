/**
 * A conversation in turns (25/12): what you asked, and all it did for it in
 * one piece. While it works, its last words over one window that shows the
 * code or the command of now; once done, a line that opens its steps, the
 * answer, and the files it changed.
 */

import { button, copy, el } from "../../shared/dom";
import { language, t } from "../../shared/i18n";
import type { HistoryEntry, HistoryPlan } from "../../shared/ipc";
import { drawDoc } from "../notes/markdown";
import { isHere } from "../code/lines";
import { codeOpen } from "../code/panel";
import { codeLines, fileParts, tint } from "./code";
import { comeIn, morph } from "./morph";

type Entry<K extends HistoryEntry["kind"]> = Extract<HistoryEntry, { kind: K }>;
type Tool = Entry<"tool">;
type Act = Tool | Entry<"helper">;

interface Turn {
  /** The same while the conversation grows. */
  key: string;
  you: Entry<"you"> | null;
  steps: HistoryEntry[];
}

/** What it does now; `null` once it stopped. */
export interface Work {
  /** Said when no step says it: "thinking", "waits for you". */
  doing: string;
  /** That goes first: it waits for you, or its turn. */
  held: boolean;
  /** When it began (ms), when known. */
  since: number;
  /** What it writes at this moment, not in the conversation's file yet. */
  writing: HistoryEntry | null;
  plan: HistoryPlan | null;
}

export interface TurnActs {
  /** A part unfolded or folded: drawn again in place. */
  redraw: () => void;
  url: (url: string) => void;
  /** A file beside the conversation (25/12); none before the conversation has its place. */
  beside?: (path: string) => void;
  /** "Criar PR" on what it changed last (25/12). */
  pull?: { word: string; go: () => void } | undefined;
  /** A button drawn anew keeps the keys. */
  keep: <T extends HTMLElement>(node: T, key: string) => T;
}

const EDITS: ReadonlySet<string> = new Set(["edited", "created", "deleted"]);
/** A box's lines before "more"; the window's. */
const BOX = 9;
const WINDOW = 8;
/** A turn with more steps shows them shut: open, they are thousands of pieces to draw. */
const MANY = 12;
const FILES = 6;

/** What you unfolded, or folded back; and how many times, to know a drawing is old. */
const unfolded = new Set<string>();
let folds = 0;
/** The turns as drawn: one that is over is never drawn twice. */
const drawn = new Map<string, { turn: Turn; folds: number; said: string; pull: string; node: HTMLElement }>();
let last: { entries: readonly HistoryEntry[]; turns: Turn[] } | null = null;

/** Another conversation: nothing of the last one stays. */
export function forgetTurns(): void {
  unfolded.clear();
  drawn.clear();
  last = null;
}

function split(entries: readonly HistoryEntry[]): Turn[] {
  if (last?.entries === entries) return last.turns;
  const turns: Turn[] = [];
  const keys = new Set<string>();
  entries.forEach((entry, i) => {
    if (entry.kind === "you" || turns.length === 0) {
      const named = `turn ${entry.at ?? i}`;
      const key = keys.has(named) ? `${named} ${i}` : named;
      keys.add(key);
      turns.push({ key, you: entry.kind === "you" ? entry : null, steps: [] });
    }
    if (entry.kind !== "you") turns.at(-1)?.steps.push(entry);
  });
  last = { entries, turns };
  return turns;
}

/** The conversation's turns, each the node it was while nothing in it changed. `work`: the last one is still at it. */
export function turnNodes(entries: readonly HistoryEntry[], work: Work | null, acts: TurnActs): HTMLElement[] {
  const turns = split(entries);
  const known = drawn.size > 0;
  // Only where it changed files last: the pull request takes all of them.
  const changedLast = lastAt(turns, (turn) => turn.steps.some((step) => step.kind === "tool" && EDITS.has(step.did) && step.ok !== false && isHere(step.what)));
  const nodes = turns.map((turn, i) => {
    const live = i === turns.length - 1 ? work : null;
    const had = drawn.get(turn.key);
    const pull = i === changedLast && !work ? acts.pull : undefined;
    const word = pull?.word ?? "";
    if (!live && had?.turn === turn && had.folds === folds && had.pull === word && had.said !== "") return had.node;
    const said = live ? "" : `${language()} ${folds} ${acts.beside !== undefined} ${word} ${JSON.stringify(turn)}`;
    if (had && said !== "" && had.said === said) {
      had.turn = turn;
      return had.node;
    }
    const fresh = el("section", "turn");
    if (turn.you) fresh.append(yours(turn.you));
    fresh.append(...(live ? working(turn, live, acts) : over(turn, { ...acts, pull })));
    if (had) morph(had.node, fresh, true);
    else if (known && i === turns.length - 1) comeIn(fresh);
    const node = had?.node ?? fresh;
    drawn.set(turn.key, { turn, folds, said, pull: word, node });
    return node;
  });
  const here = new Set(turns.map((turn) => turn.key));
  for (const key of drawn.keys()) if (!here.has(key)) drawn.delete(key);
  return nodes;
}

/** The last one that fits, or -1 (`findLastIndex`, newer than the oldest WebKit it runs on). */
function lastAt<T>(list: readonly T[], fits: (one: T) => boolean): number {
  let i = list.length - 1;
  while (i >= 0 && !fits(list[i]!)) i--;
  return i;
}
const isSaid = (step: HistoryEntry): boolean => step.kind === "agent";
const isAct = (step: HistoryEntry): step is Act => step.kind === "tool" || step.kind === "helper";
const isOpen = (key: string, byItself = false): boolean => unfolded.has(key) !== byItself;

function toggle(key: string, acts: TurnActs): () => void {
  return () => {
    if (!unfolded.delete(key)) unfolded.add(key);
    folds++;
    acts.redraw();
  };
}

/** "22 s", "3 min 05 s", "1 h 12 min". */
export function spent(ms: number): string {
  const secs = Math.max(1, Math.round(ms / 1000));
  const two = (n: number): string => String(n).padStart(2, "0");
  if (secs < 60) return `${secs} s`;
  if (secs < 3600) return `${Math.floor(secs / 60)} min ${two(secs % 60)} s`;
  return `${Math.floor(secs / 3600)} h ${two(Math.floor(secs / 60) % 60)} min`;
}

/** From your words to its last ones; 0 when the times are not known. */
function took({ you, steps }: Turn): number {
  const end = steps.at(-1);
  const ms = Date.parse(end?.end ?? end?.at ?? "") - Date.parse(you?.at ?? steps[0]?.at ?? "");
  return Number.isFinite(ms) ? Math.max(0, ms) : 0;
}

function yours({ text, image }: Entry<"you">): HTMLElement {
  const node = el("div", "hist-you");
  node.dataset.key = "you";
  if (text) node.append(el("p", undefined, text));
  if (image) node.append(el("p", "hist-image", t("convs.image")));
  return node;
}

/** Done, or stopped: the line that opens its steps, the answer, the files. */
function over(turn: Turn, acts: TurnActs): HTMLElement[] {
  const { steps, key } = turn;
  const did = steps.filter(isAct);
  // Only words: each of them is an answer.
  const answer = did.length > 0 ? lastAt(steps, isSaid) : -1;
  const out: HTMLElement[] = [];
  if (did.length > 0) {
    const stuck = steps.at(-1)?.kind === "error";
    const open = isOpen(key);
    const ms = took(turn);
    const line = acts.keep(button("turn-sum", "", toggle(key, acts)), `${key} sum`);
    line.dataset.key = "sum";
    line.dataset.in = "";
    line.setAttribute("aria-expanded", String(open));
    const n = did.length;
    line.append(mark(!stuck), ` ${t(stuck ? "turn.stopped" : "turn.worked", ms ? spent(ms) : "", n)} `, arrow(open));
    out.push(line);
    if (open) out.push(rail(steps.filter((s, i) => i !== answer && (isAct(s) || s.kind === "agent")), key, did.length <= MANY, acts));
  }
  steps.forEach((step, i) => {
    if (step.kind === "agent" && (did.length === 0 || i === answer)) out.push(words(step, i === answer || i === steps.length - 1 ? "said" : `said ${i}`, false, acts));
  });
  const files = changed(did, key, acts);
  if (files) out.push(files);
  for (const step of steps) {
    if (step.kind === "pull") {
      const node = el("div", "hist-tool hist-pull", `↗ ${t("convs.opened", step.number)} `);
      node.append(el("span", undefined, step.repo));
      out.push(node);
    } else if (step.kind === "error") out.push(el("div", "hist-error", `✗ ${step.text}`));
  }
  return out;
}

/** At it: its last words, and one window with what it does now. */
function working(turn: Turn, work: Work, acts: TurnActs): HTMLElement[] {
  const { steps, key } = turn;
  const writing = isNews(work.writing, steps) ? work.writing : null;
  const all = writing ? [...steps, writing] : steps;
  const did = all.filter(isAct);
  const said = all[lastAt(all, isSaid)];
  const now = did.at(-1);
  const busy = writing ?? (now && now.ok === null ? now : null);
  const out: HTMLElement[] = [];
  if (said?.kind === "agent") out.push(words(said, "said", said === writing, acts));
  const box = el("div", `turn-live${now ? "" : " turn-live--bare"}`);
  box.dataset.key = "live";
  box.dataset.in = "";
  // Many times a second: not for a reader to say each.
  box.setAttribute("aria-live", "off");
  const head = el("div", "turn-head");
  head.append(el("i", "turn-spin"), el("b", "turn-doing", !work.held && busy ? doing(busy) : work.doing));
  // Already beside, it says itself where this one is.
  if (now?.kind === "tool" && now === busy && EDITS.has(now.did) && !codeOpen()) head.append(...besideButton(now.what, acts));
  if (Number.isFinite(work.since)) head.append(el("small", undefined, spent(Date.now() - work.since)));
  box.append(head);
  if (now) {
    const view = el("div", "turn-window");
    const shown = now.kind === "helper" ? helpersAt(did) : windowBox(now, now === writing);
    shown.dataset.key = `at ${did.length} ${now.id ?? ""}`;
    shown.dataset.in = "";
    view.append(shown);
    box.append(view);
    const foot = planLine(work.plan, work.since);
    const ended = did.filter((s) => s.ok !== null).length;
    if (ended > 0) {
      const open = isOpen(key);
      const more = acts.keep(button("hist-link turn-more", `${t("turn.done", ended)} `, toggle(key, acts)), `${key} sum`);
      more.append(arrow(open));
      more.setAttribute("aria-expanded", String(open));
      foot.push(more);
    }
    if (foot.length > 0) {
      const line = el("div", "turn-foot");
      line.append(...foot);
      box.append(line);
    }
  }
  out.push(box);
  if (now && isOpen(key)) out.push(rail(all.filter((s) => s !== said && s !== writing && (s.kind === "agent" || (isAct(s) && s.ok !== null))), key, did.length <= MANY, acts));
  return out;
}

/** What it writes is not in the conversation yet: by its id, or its words. */
function isNews(writing: HistoryEntry | null, steps: readonly HistoryEntry[]): writing is HistoryEntry {
  if (!writing) return false;
  if (writing.id !== undefined) return !steps.some((s) => s.id === writing.id);
  if (writing.kind !== "agent") return true;
  const said = steps[lastAt(steps, isSaid)];
  return said?.kind !== "agent" || !said.text.startsWith(writing.text.slice(0, 80));
}

/** "Editando cart.ts", "Rodar os testes", "Escrevendo". */
function doing(step: HistoryEntry): string {
  switch (step.kind) {
    case "tool": {
      if (step.did === "ran" && step.say) return step.say;
      const what = EDITS.has(step.did) || step.did === "read" ? fileParts(step.what).name : step.what;
      return `${t(`turn.doing.${step.did}`)} ${what}`.trim();
    }
    case "helper": return `${t("convs.helpersRunning", 1)}: ${step.name}`;
    default: return t("turn.writing");
  }
}

/** The plan's steps as it last left them, when they are this turn's: a bar each, and the one of now. */
function planLine(plan: HistoryPlan | null, since: number): HTMLElement[] {
  if (!plan || !(Date.parse(plan.at ?? "") >= since)) return [];
  const bars = el("span", "turn-plan");
  bars.append(...plan.todos.map(({ state, text }) => {
    const bar = el("i", `turn-bar turn-bar--${state}`);
    bar.title = text;
    return bar;
  }));
  const now = plan.todos.find((todo) => todo.state === "now") ?? plan.todos.find((todo) => todo.state === "waiting");
  bars.setAttribute("role", "img");
  bars.setAttribute("aria-label", t("turn.plan", plan.todos.filter((todo) => todo.state === "done").length, plan.todos.length));
  return [bars, el("span", "turn-step", now?.text ?? "")];
}

/** The window's inside: the last lines while they are written, else from the first change; a command and what it printed. */
function windowBox(step: Tool, writing: boolean): HTMLElement {
  const { body } = step;
  if (body?.kind === "diff") {
    const lines = codeLines(body.hunks);
    return code(writing ? lines.slice(-WINDOW) : lines.slice(firstChange(lines)).slice(0, WINDOW), writing ? "code-box code-box--end" : "code-box");
  }
  if (body?.kind === "out") return printed(step, body.lines.slice(body.command === null ? 0 : -WINDOW).slice(0, WINDOW));
  const bones = el("div", "turn-bones");
  bones.append(el("i"), el("i"), el("i"));
  return bones;
}

const firstChange = (lines: readonly HTMLElement[]): number => Math.max(0, lines.findIndex((line) => line.matches(".code-line--in, .code-line--out")) - 1);

function code(lines: readonly HTMLElement[], name = "code-box"): HTMLElement {
  const node = el("div", name);
  const roll = el("div", "code-roll");
  roll.append(...lines);
  node.append(roll);
  return node;
}

/** "$ npm test", then its lines, or that they come at its end. */
function printed(step: Tool, lines: readonly string[]): HTMLElement {
  const node = el("div", "code-box code-box--out");
  const roll = el("div", "code-roll");
  if (step.body?.kind === "out" && step.body.command !== null) {
    const asked = el("div", "code-ask");
    asked.append(el("b", undefined, "$ "), step.body.command);
    roll.append(asked);
  }
  if (step.ok === null) roll.append(el("div", "code-wait", t("turn.outputAtEnd")));
  else roll.append(...lines.map((line) => el("div", undefined, line)));
  node.append(roll);
  return node;
}

/** The helpers it called together: each with what it was asked. */
function helpersAt(did: readonly Act[]): HTMLElement {
  const from = lastAt(did, (s) => s.kind !== "helper") + 1;
  const node = el("div", "turn-helpers");
  for (const helper of did.slice(from)) if (helper.kind === "helper") node.append(helperLine(helper));
  return node;
}

function helperLine(helper: Entry<"helper">): HTMLElement {
  const node = el("div", "hist-helper");
  const said = [helper.ask, helper.steps === null ? "" : t("convs.steps", helper.steps)].filter(Boolean).join(" · ");
  node.append(helper.ok === null ? el("i", "turn-dot") : mark(helper.ok), el("b", undefined, helper.name), el("span", "hist-ask", said));
  return node;
}

const mark = (ok: boolean): HTMLElement => el("b", ok ? "hist-ok" : "hist-no", ok ? "✓" : "✗");
const arrow = (open: boolean): HTMLElement => el("i", "turn-arrow", open ? "▾" : "▸");

/** Every step, one under the other: changes and commands open, readings in a row as one line. */
function rail(steps: readonly HistoryEntry[], key: string, open: boolean, acts: TurnActs): HTMLElement {
  const node = el("div", "rail");
  node.dataset.key = "rail";
  node.dataset.in = "";
  const reads = (s: HistoryEntry | undefined): s is Tool => s?.kind === "tool" && (s.did === "read" || s.did === "searched") && s.ok === true && s.asked === null;
  for (let i = 0; i < steps.length; i++) {
    const step = steps[i]!;
    let to = i;
    while (reads(steps[to]) && reads(steps[to + 1])) to++;
    const at = `${key} ${step.id ?? i}`;
    const item = el("div", `rail-item rail-item--${step.kind === "agent" ? "say" : isAct(step) && step.ok === false ? "bad" : "ok"}`);
    item.dataset.key = at;
    if (to > i) {
      const many = steps.slice(i, to + 1).filter((s) => reads(s));
      const shown = isOpen(`${at} many`);
      const line = acts.keep(button("rail-head", "", toggle(`${at} many`, acts)), `${at} many`);
      line.setAttribute("aria-expanded", String(shown));
      line.append(el("b", undefined, `${[...new Set(many.map((s) => t(`convs.did.${s.did}`)))].join(", ")} · ${t("convs.steps", many.length)}`), arrow(shown));
      item.append(line);
      if (shown) many.forEach((s, n) => item.append(...stepOf(s, `${at} ${n}`, false, acts)));
      i = to;
    } else if (step.kind === "tool") item.append(...stepOf(step, at, open, acts));
    else if (step.kind === "helper") item.append(helperLine(step));
    else if (step.kind === "agent") item.append(words(step, "said", null, acts));
    node.append(item);
  }
  return node;
}

/** One step: its line, and under it what it did. */
function stepOf(step: Tool, at: string, open: boolean, acts: TurnActs): HTMLElement[] {
  const out: HTMLElement[] = [];
  if (step.asked !== null) {
    const asked = el("div", `hist-asked${step.asked ? "" : " no"}`);
    asked.append(mark(step.asked), ` ${t(step.asked ? "convs.allowed" : "convs.refused")}`);
    out.push(asked);
  }
  const { body } = step;
  const shown = body !== undefined && isOpen(at, open && (body.kind === "diff" || body.command !== null));
  const head = body ? acts.keep(button("rail-head", "", toggle(at, acts)), at) : el("div", "rail-head");
  if (body) head.setAttribute("aria-expanded", String(shown));
  if (EDITS.has(step.did) || step.did === "read") {
    const { dir, name } = fileParts(step.what);
    head.append(el("b", undefined, t(`convs.did.${step.did}`)), el("span", "rail-file", name), el("small", undefined, dir));
  } else head.append(el("b", undefined, step.did === "ran" && step.say ? step.say : t(`convs.did.${step.did}`)), el("code", undefined, step.what));
  head.append(el("span", "rail-gap"), ...counts(step.added, step.removed));
  if (body) head.append(arrow(shown));
  out.push(head);
  if (body && shown) out.push(boxOf(step, at, acts));
  if (step.error) out.push(el("div", "hist-error", step.error));
  return out;
}

const counts = (added: number, removed: number): HTMLElement[] => [...(added > 0 ? [el("span", "hist-add", `+${added}`)] : []), ...(removed > 0 ? [el("span", "hist-del", `−${removed}`)] : [])];

/** What a step did, its first lines (a command's last), and a click for the rest. */
function boxOf(step: Tool, at: string, acts: TurnActs): HTMLElement {
  const { body } = step;
  const all = isOpen(`${at} all`);
  let node: HTMLElement;
  let rest: number;
  if (body?.kind === "diff") {
    const lines = codeLines(body.hunks);
    const from = all ? 0 : firstChange(lines);
    const shown = all ? lines : lines.slice(from, from + BOX);
    rest = lines.length - shown.length;
    node = code(shown);
  } else {
    const lines = body?.lines ?? [];
    const shown = all ? lines : body?.command === null ? lines.slice(0, BOX) : lines.slice(-BOX);
    rest = lines.length - shown.length;
    node = printed(step, shown);
  }
  const foot = el("div", "code-foot");
  if (rest > 0 || all) foot.append(acts.keep(button("hist-link", all ? t("turn.less") : t("turn.more", rest), toggle(`${at} all`, acts)), `${at} all`));
  // Past what is kept of a step: only that there was more.
  if (EDITS.has(step.did)) foot.append(...besideButton(step.what, acts));
  if (body && body.more > 0 && (all || rest === 0)) foot.append(el("small", undefined, t("turn.cut", body.more)));
  if (foot.childNodes.length > 0) node.append(foot);
  return node;
}

/** "Abrir ao lado ›": the whole file, where it is of the conversation's folder. */
function besideButton(path: string, acts: TurnActs): HTMLElement[] {
  const { beside } = acts;
  return beside && isHere(path) ? [acts.keep(button("hist-link turn-beside", t("code.beside"), () => beside(path)), `beside ${path}`)] : [];
}

/** The files it changed in this turn, all its changes to each together. */
function changed(did: readonly Act[], key: string, acts: TurnActs): HTMLElement | null {
  const files = new Map<string, { added: number; removed: number; did: Tool["did"] }>();
  for (const step of did) {
    if (step.kind !== "tool" || !EDITS.has(step.did) || step.ok === false) continue;
    const known = files.get(step.what);
    // Made in this turn, then changed: it is still new.
    files.set(step.what, { added: (known?.added ?? 0) + step.added, removed: (known?.removed ?? 0) + step.removed, did: known?.did === "created" && step.did === "edited" ? "created" : step.did });
  }
  if (files.size === 0) return null;
  const sum = [...files.values()].reduce((all, f) => ({ added: all.added + f.added, removed: all.removed + f.removed }), { added: 0, removed: 0 });
  const node = el("div", "turn-files");
  node.dataset.key = "files";
  node.dataset.in = "";
  const head = el("div", "turn-files-head");
  head.append(el("b", undefined, t("turn.files", files.size)), ...counts(sum.added, sum.removed));
  const { beside } = acts;
  const first = [...files.keys()].find(isHere);
  if (beside && first !== undefined) head.append(el("span", "rail-gap"), acts.keep(button("btn-neutral turn-changes", t("code.changes"), () => beside(first)), `${key} changes ${first}`));
  const { pull } = acts;
  if (pull && first !== undefined) head.append(acts.keep(button("btn-neutral turn-changes", pull.word, pull.go), `${key} pull ${pull.word}`));
  node.append(head);
  const all = isOpen(`${key} files`);
  const most = Math.max(...[...files.values()].map((f) => f.added + f.removed), 1);
  for (const [path, file] of [...files].slice(0, all ? undefined : FILES)) {
    const { dir, name } = fileParts(path);
    const row = beside && isHere(path) ? acts.keep(button("turn-file", "", () => beside(path)), `${key} ${path}`) : el("div", "turn-file");
    row.title = path;
    const bar = el("span", "turn-file-bar");
    bar.style.setProperty("--in", `${(file.added / most) * 100}%`);
    bar.style.setProperty("--out", `${(file.removed / most) * 100}%`);
    bar.append(el("i"), el("i"));
    const word = file.did === "edited" ? [] : [el("em", undefined, t(file.did === "created" ? "turn.new" : "turn.gone"))];
    row.append(el("span", "rail-file", name), el("small", undefined, dir), ...word, el("span", "rail-gap"), ...counts(file.added, file.removed), bar);
    node.append(row);
  }
  if (files.size > FILES) node.append(acts.keep(button("hist-link turn-files-more", all ? t("turn.less") : t("turn.moreFiles", files.size - FILES), toggle(`${key} files`, acts)), `${key} files`));
  return node;
}

/** What it said: read as Markdown, its code in colors with a "Copy"; `writing`: a mark where it goes on; `null`: among its steps, on its own. */
function words(step: Entry<"agent">, key: string, writing: boolean | null, acts: TurnActs): HTMLElement {
  const node = el("div", "hist-agent");
  node.dataset.key = key;
  const parts = step.said ? drawDoc(step.said, { link: () => undefined, url: acts.url }) : [el("p", undefined, step.text)];
  node.append(...parts.map((part) => (part.matches("pre.note-code") ? listing(part, writing === true) : part)));
  if (writing) (node.lastElementChild ?? node).append(el("i", "turn-caret"));
  else if (writing === false) {
    const foot = el("div", "turn-acts");
    foot.append(copyButton(step.text));
    node.append(foot);
  }
  return node;
}

/** A piece of code in an answer: its language, and "Copy". */
function listing(pre: HTMLElement, writing: boolean): HTMLElement {
  const text = pre.textContent ?? "";
  const node = el("div", "code-box code-box--said");
  const head = el("div", "code-lang", pre.dataset.lang ?? "");
  if (!writing) head.append(copyButton(text));
  const roll = el("div", "code-roll");
  for (const line of text.split("\n")) {
    const row = el("div");
    row.append(...tint(line));
    if (!line) row.append(" ");
    roll.append(row);
  }
  node.append(head, roll);
  return node;
}

function copyButton(text: string): HTMLButtonElement {
  const node = button("hist-link turn-copy", t("splash.copy"), () => {
    void copy(text).then((went) => {
      if (!went) return;
      node.textContent = t("splash.copied");
      window.setTimeout(() => {
        node.textContent = t("splash.copy");
      }, 1_500);
    });
  });
  return node;
}

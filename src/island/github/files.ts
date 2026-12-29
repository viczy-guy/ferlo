/**
 * The changed files of a pull request (#324), all of them one under the
 * other as on GitHub: each with its lines, in one column or side by side,
 * and "Seen", which folds it; on a line, the "+" that says something there. What does not show whole here is seen on
 * GitHub, on your click.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { HistoryHunk } from "../../shared/ipc";
import { codeText, fileParts } from "../history/code";
import { keepFocus } from "../history/history";
import { hunkTitle, type Line, numbered, paired, placeOf } from "./lines";
import { type LineNotes, MAX_NOTES, noteNode, onLine } from "./notes";
import { ghIcon, sizeWords } from "./page";
import { filesOf, left, type Piece, saw, type Seen } from "./seen";

export interface FilesParts {
  /** The pull request's, one account's. */
  key: string;
  all: Piece[];
  seen: Seen;
  /** The ones folded, by path. */
  folded: Set<string>;
  /** "Review changes ▾", at the end of its bar. */
  review: HTMLElement[];
  /** What it says on their lines; none, nothing can be said. */
  notes: LineNotes | null;
  /** Its files on GitHub. */
  there: () => Promise<void>;
  redraw: () => void;
}

interface Card {
  piece: Piece;
  node: HTMLElement;
  fold: HTMLButtonElement;
  seen: HTMLButtonElement;
  /** A new commit changed it since you saw it. */
  changed: HTMLElement;
  code: HTMLElement | null;
  body: HTMLElement;
  /** The "+", one for all its lines: on the one the pointer, or the keys, are at. */
  plus: HTMLButtonElement;
  /** The notes drawn between its lines. */
  noted: HTMLElement[];
}

/** Two columns, until Ferlo quits. */
let split = false;
/** What the review under way says on lines, as last drawn. */
let notes: LineNotes | null = null;
/** The files drawn last: a redraw (any agent's event) puts the same nodes back. */
let drawn: { key: string; node: HTMLElement; cards: Card[]; watch: IntersectionObserver } | null = null;

/** As `.gh-line`'s height in pull.css: the room of the lines not drawn yet. */
const LINE_PX = 20;

export function filesView(parts: FilesParts): HTMLElement[] {
  const { all, seen, redraw } = parts;
  notes = parts.notes;
  const key = JSON.stringify([parts.key, split, all.map(({ mark }) => mark)]);
  if (drawn?.key !== key) {
    drawn?.watch.disconnect();
    drawn = draw(key, parts);
  }
  const { node, cards } = drawn;
  for (const card of cards) {
    show(card, parts);
    showNotes(card);
  }
  const done = filesOf(all) - left(all, seen);
  const bar = el("div", "gh-filesbar");
  const meter = el("span", "gh-meter");
  const full = el("i");
  full.style.width = `${(done / Math.max(1, filesOf(all))) * 100}%`;
  meter.append(full);
  const looks = el("span", "gh-seg");
  looks.setAttribute("role", "group");
  looks.setAttribute("aria-label", t("gh.look"));
  for (const two of [false, true]) {
    const one = keepFocus(button(split === two ? "on" : "", t(two ? "gh.split" : "gh.unified"), () => {
      split = two;
      redraw();
    }), `pull split ${two}`);
    one.setAttribute("aria-pressed", String(split === two));
    looks.append(one);
  }
  bar.append(el("span", "gh-grow gh-dim", t("gh.sawFiles", done, filesOf(all))), meter, looks, ...parts.review);
  const both = el("div", "gh-files");
  // Moved to its new place, what had the keys in it loses them.
  const { activeElement: had } = document;
  both.append(tree(parts, node, cards), node);
  if (had instanceof HTMLButtonElement && node.contains(had)) {
    queueMicrotask(() => {
      if (had.isConnected && document.activeElement === document.body) had.focus({ preventScroll: true });
    });
  }
  return [bar, both];
}

function draw(key: string, parts: FilesParts): NonNullable<typeof drawn> {
  const node = el("div", "gh-diffs");
  node.dataset.scroll = `gh files ${parts.key}`;
  // One that changed since you saw it comes open.
  for (const piece of parts.all) if (saw(parts.seen, piece) === "changed") parts.folded.delete(piece.path);
  const cards = parts.all.map((piece) => made(piece, node, parts));
  // Only the lines near what is in sight are drawn: a big one has tens of thousands.
  const watch = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      const card = isIntersecting ? cards.find(({ code }) => code === target) : undefined;
      if (!card?.code) continue;
      watch.unobserve(target);
      const before = card.node.offsetHeight;
      fill(card);
      showNotes(card);
      // Taller or shorter than its room, over what is in sight: that stays still.
      if (card.node.offsetTop + before < node.scrollTop) node.scrollTop += card.node.offsetHeight - before;
    }
  }, { root: node, rootMargin: "800px 0px" });
  for (const card of cards) {
    // One being written in: at once, or its field would lose the keys meanwhile.
    if (notes?.all.some(({ writing, mark }) => writing && mark === card.piece.mark)) fill(card);
    else if (card.code) watch.observe(card.code);
  }
  node.append(...cards.map((card) => card.node));
  return { key, node, cards, watch };
}

/** Its lines, in place of their room. */
function fill(card: Card): void {
  if (!card.code) return;
  card.code.style.minHeight = "";
  card.code.replaceChildren(...lines(card.piece.file?.hunks ?? []));
  plusAt(card, card.code.querySelector(COMMENTABLE));
}

/** A line that a comment can be on. */
const COMMENTABLE = ".gh-line[data-at]";

/** The "+" goes to that line's number. */
function plusAt({ plus }: Card, row: Element | null | undefined): void {
  const [side, line] = row?.getAttribute("data-at")?.split(" ") ?? [];
  if (!row || !line || row.contains(plus)) return;
  plus.setAttribute("aria-label", onLine(side === "was" ? "was" : "is", Number(line)));
  [...row.querySelectorAll(".gh-no")].at(-1)?.append(plus);
}

/** Each note under its line, once the lines are drawn; one on a line of before is told by the review. */
function showNotes(card: Card): void {
  for (const node of card.noted) node.remove();
  card.plus.hidden = notes === null || notes.still;
  card.plus.disabled = notes?.full === true;
  card.plus.title = card.plus.disabled ? t("gh.notesFull", MAX_NOTES) : "";
  const { piece, code } = card;
  card.noted = (notes?.all ?? []).flatMap((note) => {
    const row = note.path === piece.path && note.mark === piece.mark ? code?.querySelector(`[data-at="${note.side} ${note.line}"]`) : null;
    if (!row || !notes) return [];
    const node = noteNode(note, notes);
    (row.closest(".gh-pair") ?? row).after(node);
    return [node];
  });
}

/** The "+" of a file: it follows the pointer and, with the keys on it, ↑ and ↓. */
function plusOf(piece: Piece): HTMLButtonElement {
  const plus = button("gh-plus", "+", () => {
    const [side, line] = plus.closest(COMMENTABLE)?.getAttribute("data-at")?.split(" ") ?? [];
    if (piece.file && line) notes?.write({ path: piece.path, name: piece.file.path, mark: piece.mark, side: side === "was" ? "was" : "is", line: Number(line) });
  });
  return plus;
}

function follows(card: Card, code: HTMLElement): void {
  code.addEventListener("pointerover", ({ target }) => {
    if (document.activeElement !== card.plus && target instanceof Element) plusAt(card, target.closest(COMMENTABLE));
  });
  card.plus.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    event.stopPropagation();
    const rows = [...code.querySelectorAll(COMMENTABLE)];
    const row = rows[rows.findIndex((one) => one.contains(card.plus)) + step];
    if (!row) return;
    plusAt(card, row);
    card.plus.focus({ preventScroll: true });
    row.scrollIntoView({ block: "nearest" });
  });
}

/** Folded or open, seen or not. */
function show(card: Card, { seen, folded }: Pick<FilesParts, "seen" | "folded">): void {
  const { piece } = card;
  const state = saw(seen, piece);
  const shut = folded.has(piece.path);
  card.node.classList.toggle("gh-file--shut", shut);
  card.body.hidden = shut;
  card.fold.textContent = shut ? "▸" : "▾";
  card.fold.setAttribute("aria-expanded", String(!shut));
  card.seen.classList.toggle("on", state === true);
  card.seen.setAttribute("aria-pressed", String(state === true));
  // What GitHub alone shows whole counts once opened there.
  card.seen.disabled = !piece.here && state !== true;
  card.seen.title = card.seen.disabled ? t("gh.seeThere") : "";
  card.changed.hidden = state !== "changed";
}

function made(piece: Piece, pane: HTMLElement, { seen, folded, there, redraw }: FilesParts): Card {
  const { file, path } = piece;
  const name = file ? file.path : t("gh.rest", piece.count);
  const node = el("article", "gh-file");
  const head = el("div", "gh-filehead");
  const turn = (shut: boolean): void => {
    if (shut) folded.add(path);
    else folded.delete(path);
    show(card, { seen, folded });
    // Folded from the middle of it: the next one comes up, never one far below.
    if (shut && node.offsetTop < pane.scrollTop) pane.scrollTop = node.offsetTop;
    redraw();
  };
  const fold = button("gh-fold", "▾", () => turn(!card.body.hidden));
  fold.setAttribute("aria-label", `${t("gh.fold")} · ${name}`);
  const mark = button("gh-seen", t("gh.seen"), () => {
    const on = saw(seen, piece) !== true;
    if (on) seen.set(path, piece.mark);
    else seen.delete(path);
    turn(on);
  });
  mark.setAttribute("aria-label", `${t("gh.seen")} · ${name}`);
  head.append(fold, el("code", "gh-grow", name), ...(file && file.added + file.removed > 0 ? [sizeWords(file.added, file.removed)] : []), mark);
  const body = el("div");
  const changed = el("p", "gh-note", t("gh.changed"));
  body.append(changed);
  if (file?.was) body.append(el("p", "gh-note gh-dim", t("gh.was", file.was)));
  if (!piece.here) {
    const note = el("div", "gh-note gh-there");
    note.append(el("p", "gh-grow", why(piece)), button("btn-neutral", `${t("gh.there")} ↗`, () => {
      // Only once it opened there does it count as seen.
      void there().then(() => {
        seen.set(path, piece.mark);
        redraw();
      }, () => { /* Still to be seen. */ });
    }));
    body.append(note);
  }
  let code: HTMLElement | null = null;
  if (file && file.hunks.length > 0) {
    code = el("div", "gh-code");
    code.style.minHeight = `${file.hunks.reduce((n, hunk) => n + hunk.lines.length + 1, 0) * LINE_PX}px`;
    body.append(code);
  }
  node.append(head, body);
  const card: Card = { piece, node, fold, seen: mark, changed, code, body, plus: plusOf(piece), noted: [] };
  if (code) follows(card, code);
  return card;
}

/** Why it is seen on GitHub, and counts there. */
function why({ file }: Piece): string {
  if (!file) return t("gh.restText");
  if (file.hunks.length === 0) return t(file.was && file.added + file.removed === 0 ? "gh.renamed" : "gh.tooBig");
  return file.more > 0 ? t("gh.cut", file.more) : t("gh.hidden");
}

const TONES = { "+": " gh-line--in", "-": " gh-line--out", " ": "" } as const;

function lines(hunks: readonly HistoryHunk[]): HTMLElement[] {
  return hunks.flatMap((hunk) => {
    const all = numbered(hunk);
    const number = (n: number | null): HTMLElement => el("i", "gh-no", n === null ? "" : String(n));
    const words = ({ sign, at }: Line): HTMLElement[] => [el("i", "gh-sign", sign === "-" ? "−" : sign), codeText(hunk.lines, at)];
    const line = (one: Line | null, ...nodes: HTMLElement[]): HTMLElement => {
      const node = el("div", one ? `gh-line${TONES[one.sign]}` : "gh-line gh-line--none");
      const at = one && placeOf(one);
      if (at) node.dataset.at = `${at.side} ${at.line}`;
      if (one) node.append(...nodes, ...words(one));
      return node;
    };
    const rows = !split ? all.map((one) => line(one, number(one.was), number(one.is))) : paired(all).map(([was, is]) => {
      const pair = el("div", "gh-pair");
      pair.append(line(was, number(was?.was ?? null)), line(is, number(is?.is ?? null)));
      return pair;
    });
    return [el("div", "gh-hunk", hunkTitle(hunk)), ...rows];
  });
}

/** The files by folder, at the left: a click goes to one. */
function tree({ all, seen, folded, redraw }: FilesParts, pane: HTMLElement, cards: Card[]): HTMLElement {
  const list = el("nav", "gh-tree");
  list.dataset.scroll = "gh tree";
  list.setAttribute("aria-label", t("gh.files"));
  let folder: string | null = null;
  for (const piece of all) {
    const { file } = piece;
    const { dir, name } = fileParts(file?.path ?? "");
    if (file && dir !== folder) {
      folder = dir;
      const line = el("div", "gh-dir");
      const words = el("span", "gh-grow", dir.replace(/[/\\]$/, "") || "/");
      words.title = dir;
      line.append(ghIcon("dir"), words);
      list.append(line);
    }
    const state = saw(seen, piece);
    const leaf = keepFocus(button("gh-leaf", "", () => {
      folded.delete(piece.path);
      redraw();
      const card = cards.find((one) => one.piece.path === piece.path);
      if (card) pane.scrollTop = card.node.offsetTop;
    }), `pull file ${piece.path}`);
    leaf.title = file?.path ?? "";
    leaf.append(ghIcon("file"), el("span", "gh-grow", file ? name : t("gh.rest", piece.count)), el("i", `gh-${state === true ? "passing" : state ? "pending" : "dim"}`, state === true ? "✓" : state ? "●" : "○"));
    leaf.setAttribute("aria-label", `${file ? file.path : t("gh.rest", piece.count)} · ${t(state === true ? "gh.isSeen" : "gh.unseen")}`);
    list.append(leaf);
  }
  return list;
}

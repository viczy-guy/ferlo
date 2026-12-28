/**
 * A pull request beside its list (28/12): its summary, its changes file by
 * file, its Actions and its conversation, read from GitHub through Rust when
 * it opens and again when it changes there. Opening a file is seeing it; what
 * does not show whole here is seen on GitHub, on your click. Everything is
 * drawn as plain text.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type Checks, type PullCheck, type PullRequest, type PullSaid, type PullWhole } from "../../shared/ipc";
import { codeLines, fileParts } from "../history/code";
import { keepFocus } from "../history/history";
import { dropField, fieldText, textField } from "../notices/field";
import { sidePanel } from "../panel/panel";
import { MAC } from "../window/fit";
import { face } from "./faces";
import { waited } from "./reviews";
import { filesOf, left, nextPiece, type Piece, pieces } from "./seen";

/** How much wider the open island grows with one beside its list. */
export const PULL_W = 520;
/** As Rust checks the words (`ferlo_core::suggestion::MAX_TEXT`). */
const MAX_WORDS = 2000;

type Tab = "sum" | "files" | "checks" | "talk";

/** One as read, and where you are in it. */
interface Open {
  key: string;
  login: string;
  url: string;
  id: string;
  tab: Tab;
  /** The file shown, by its path (`Piece.path`). */
  file: string | null;
  /** Alterações was clicked: its first file opens once read. */
  first: boolean;
  whole: PullWhole | null;
  /** What GitHub said of it when it was last asked for: another, and it is read again. */
  version: string;
  reading: boolean;
  failed: string | null;
  sending: boolean;
  unsent: string | null;
}

/** The last ones opened: one opened again shows at once, and is read again. */
const opened = new Map<string, Open>();
const KEPT = 5;
/**
 * What you saw of each, by account and pull request: a file's mark.
 * shortcut: in memory, never pruned (a line per file opened); on disk if seeing them again after a restart ever bothers.
 */
const saw = new Map<string, Set<string>>();
/** The one shown. */
let now: Open | null = null;

/** What an approval needs: the commit read, all of whose files you saw. */
export interface SeenAll {
  head: string;
  marks: string[];
  /** Refused: it is read again. */
  again: () => void;
}

export interface Parts {
  /** The account it is read as; none, only what its row already knew. */
  login: string | null;
  /** Resumo, before and after its author's words. */
  over: HTMLElement[];
  under: HTMLElement[];
  /** `seen`: what an approval needs, or none yet; `count`, how many files are left. */
  foot: (seen: SeenAll | null, count: HTMLElement) => HTMLElement[];
  /** Whether it waits for your review: only then the files left are counted. */
  asked: boolean;
  open: (url: string) => void;
  close: () => void;
  redraw: () => void;
}

/** Its summary first, whichever tab was left open: a robot's stop is there. */
export function showSummary(): void {
  if (now) now.tab = "sum";
}

const seenOf = ({ key }: Open): Set<string> => {
  const set = saw.get(key) ?? new Set<string>();
  saw.set(key, set);
  return set;
};

/** None open any more: the next one opens anew. */
export function pullGone(): void {
  now = null;
}

const sayKey = (key: string): string => `pull say ${key}`;

function openOne(pull: PullRequest, login: string | null): Open {
  const key = `${(login ?? "").toLowerCase()} ${pull.url} ${pull.node_id ?? ""}`;
  if (now?.key === key) return now;
  const kept = opened.get(key);
  opened.delete(key);
  const anew = { tab: "sum", file: null, first: false, version: "", failed: null } as const;
  // The same one, never a copy: a read or a comment under way ends on it.
  now = kept ? Object.assign(kept, anew) : { key, login: login ?? "", url: pull.url, id: pull.node_id ?? "", whole: null, reading: false, sending: false, unsent: null, ...anew };
  opened.set(key, now);
  for (const old of opened.keys()) {
    if (opened.size <= KEPT) break;
    opened.delete(old);
    // Its reply stays only while it has words.
    if (fieldText(sayKey(old)).trim() === "") dropField(sayKey(old));
  }
  return now;
}

/** Reads it when it opens, and when GitHub says it changed; what was read stays in sight meanwhile. */
function read(open: Open, pull: PullRequest, redraw: () => void): void {
  const version = `${pull.updated_at} ${pull.checks}`;
  if (open.reading || open.version === version) return;
  open.version = version;
  open.reading = true;
  void api.githubPull(open.login, open.url, open.id).then(
    (whole) => {
      open.whole = whole;
      open.failed = null;
    },
    (why: unknown) => {
      open.failed = String(why);
    },
  ).finally(() => {
    open.reading = false;
    redraw();
  });
}

function look(open: Open, piece: Piece): void {
  open.file = piece.path;
  if (piece.here) seenOf(open).add(piece.mark);
}

export function pullBeside(pull: PullRequest, parts: Parts): HTMLElement {
  const { redraw } = parts;
  const open = openOne(pull, parts.login);
  const readable = open.login !== "" && open.id !== "";
  if (readable) read(open, pull, redraw);
  const again = (): void => {
    open.version = "";
    redraw();
  };
  const { whole } = open;
  const all = whole ? pieces(whole) : [];
  if (open.first && whole) {
    open.first = false;
    const piece = nextPiece(all, undefined, seenOf(open));
    if (piece) look(open, piece);
  }
  const missing = left(all, seenOf(open));
  const count = el("span", `beside-count${whole && missing === 0 ? " beside-count--all" : ""}`);
  if (parts.asked && readable) count.textContent = !whole ? t(open.failed ? "beside.unread" : "beside.reading") : missing > 0 ? t("beside.left", missing, filesOf(all)) : t("beside.all");
  const ready = whole && all.length > 0 && missing === 0 ? { head: whole.head, marks: all.map(({ mark }) => mark), again } : null;
  const place = [pull.repo, pull.author_name ?? pull.author, whole && `${whole.from} → ${whole.into}`];
  return sidePanel({
    key: `pull ${open.key}`,
    label: t("beside.label"),
    title: el("b", undefined, `#${pull.number} ${pull.title}`),
    where: place.filter(Boolean).join(" · "),
    open: { label: t("merge.open"), go: () => parts.open(pull.url) },
    close: parts.close,
    bar: readable ? tabs(open, all, pull, redraw) : undefined,
    look: `beside panel-body--beside-${open.tab}`,
    body: open.tab === "sum" ? summary(open, pull, parts, readable) : !whole ? [waiting(open, again)] : open.tab === "files" ? changes(open, all, pull, parts) : open.tab === "checks" ? checks(whole, pull, parts) : talk(open, whole, pull, parts, again),
    foot: parts.foot(ready, count),
  }, redraw);
}

const SIGNS: Record<Checks, string> = { passing: "✓", failing: "✗", pending: "●", none: "–" };

function tabs(open: Open, all: Piece[], pull: PullRequest, redraw: () => void): HTMLElement {
  const bar = el("div", "beside-tabs");
  bar.setAttribute("role", "group");
  bar.setAttribute("aria-label", t("beside.label"));
  const { whole } = open;
  const files = whole ? filesOf(all) : pull.files;
  const words: [Tab, string][] = [
    ["sum", t("beside.sum")],
    ["files", files > 0 ? `${t("beside.files")} · ${files}` : t("beside.files")],
    ["checks", pull.checks === "none" ? "Actions" : `Actions ${SIGNS[pull.checks]}`],
    ["talk", whole && whole.talk.length > 0 ? `${t("beside.talk")} · ${whole.talk.length + whole.talk_more}` : t("beside.talk")],
  ];
  for (const [tab, name] of words) {
    const on = open.tab === tab;
    const node = keepFocus(button(`beside-tab${on ? " on" : ""}`, name, () => {
      open.tab = tab;
      open.first = tab === "files" && open.file === null;
      redraw();
    }), `pull tab ${tab}`);
    node.setAttribute("aria-pressed", String(on));
    bar.append(node);
  }
  return bar;
}

/** Being read, or it could not be. */
function waiting(open: Open, again: () => void): HTMLElement {
  if (open.failed === null || open.reading) return el("p", "tab-none", t("beside.reading"));
  const node = el("div", "beside-failed");
  node.append(el("p", "box-error", t("beside.failed", fromRust(open.failed))), button("btn-neutral", t("ana.again"), again));
  return node;
}

function summary(open: Open, pull: PullRequest, parts: Parts, readable: boolean): HTMLElement[] {
  const words: HTMLElement[] = [];
  if (open.whole) {
    const box = el("section", "beside-box");
    const who = pull.author_name ?? pull.author;
    box.append(el("small", undefined, who ? t("beside.wrote", who) : t("beside.wroteNobody")), el("p", undefined, open.whole.body || t("beside.noBody")));
    words.push(box, button("btn-neutral beside-start", `${t("beside.seeFiles")} ›`, () => {
      open.tab = "files";
      open.first = open.file === null;
      parts.redraw();
    }));
  } else if (readable) words.push(waiting(open, () => {
    open.version = "";
    parts.redraw();
  }));
  return [...parts.over, ...words, ...parts.under];
}

/** The code drawn last: a redraw (any agent's event) puts the same node back, and where it was scrolled to the side. */
let coded: { key: string; node: HTMLElement; side: number } | null = null;

function code(open: Open, piece: Piece, hunks: NonNullable<Piece["file"]>["hunks"]): HTMLElement {
  // Two pull requests may leave a file the same from different ones.
  const key = `${open.key} ${piece.mark}`;
  if (coded?.key !== key) {
    const node = el("div", "code-view");
    node.dataset.scroll = `pull code ${key}`;
    const roll = el("div", "code-roll");
    roll.append(...codeLines(hunks));
    node.append(roll);
    const made = { key, node, side: 0 };
    node.addEventListener("scroll", () => {
      if (node.isConnected) made.side = node.scrollLeft;
    });
    coded = made;
  }
  const { node, side } = coded;
  queueMicrotask(() => {
    node.scrollLeft = side;
  });
  return node;
}

function changes(open: Open, all: Piece[], pull: PullRequest, parts: Parts): HTMLElement[] {
  const seen = seenOf(open);
  const at = all.find(({ path }) => path === open.file);
  const go = (piece: Piece): void => {
    look(open, piece);
    parts.redraw();
  };
  const list = el("div", "beside-files");
  list.dataset.scroll = "pull files";
  for (const piece of all) {
    const { file } = piece;
    const { dir, name } = fileParts(file?.path ?? "");
    const done = seen.has(piece.mark);
    const row = keepFocus(button(`beside-file${piece === at ? " on" : ""}`, "", () => go(piece)), `pull file ${piece.path}`);
    row.className = `beside-file${piece === at ? " on" : ""}`;
    row.title = file?.path ?? "";
    const words = el("span", "beside-grow");
    words.append(el("b", undefined, file ? name : t("beside.rest", piece.count)), el("small", undefined, file ? dir.replace(/[/\\]$/, "") : "GitHub"));
    row.append(el("i", done ? "beside-ok" : "beside-dim", done ? "✓" : "○"), words, ...(file && file.added + file.removed > 0 ? [size(file.added, file.removed)] : []));
    row.setAttribute("aria-label", `${file ? file.path : t("beside.rest", piece.count)} · ${t(done ? "beside.seen" : "beside.unseen")}`);
    if (piece === at) row.setAttribute("aria-current", "true");
    list.append(row);
  }
  const right = el("div", "beside-right");
  if (at) right.append(...shown(open, at, pull, parts, go));
  const next = nextPiece(all, at, seen);
  if (next) right.append(keepFocus(button("btn-neutral beside-start", `${t(at ? "beside.next" : "beside.start")} ›`, () => go(next)), "pull next"));
  return [list, right];
}

const size = (added: number, removed: number): HTMLElement => {
  const node = el("span", "beside-size");
  node.append(el("i", "beside-ok", `+${added}`), " ", el("i", "beside-bad", `−${removed}`));
  return node;
};

/** The file open: its lines, and what of it only GitHub shows. */
function shown(open: Open, at: Piece, pull: PullRequest, parts: Parts, go: (piece: Piece) => void): HTMLElement[] {
  const { file } = at;
  const seen = seenOf(open);
  const out: HTMLElement[] = [el("div", "beside-path", file ? file.path : t("beside.rest", at.count))];
  if (file?.was) out.push(el("p", "beside-note", t("beside.was", file.was)));
  if (!at.here) {
    const why = !file ? t("beside.restText") : file.hunks.length === 0 ? t(file.was && file.added + file.removed === 0 ? "beside.renamed" : "beside.tooBig") : file.more > 0 ? t("beside.cut", file.more) : t("beside.hidden");
    const note = el("div", "beside-there");
    note.append(el("p", undefined, why), button("btn-neutral", `${t("beside.there")} ↗`, () => {
      seen.add(at.mark);
      parts.open(`${pull.url}/files`);
      parts.redraw();
    }));
    out.push(note);
  } else if (!seen.has(at.mark)) {
    // A commit came while it was open: seen again on your click, never by itself.
    const note = el("div", "beside-there");
    note.append(el("p", undefined, t("beside.changed")), button("btn-neutral", t("beside.saw"), () => go(at)));
    out.push(note);
  }
  if (file && file.hunks.length > 0) out.push(code(open, at, file.hunks));
  return out;
}

const minutes = (ms: number): string => t("box.took", Math.floor(ms / 60_000));

/** "passed in 3 min", "running · 2 min ago". */
function checkWords(check: PullCheck, state: Checks): string {
  const ms = check.started && check.ended ? Date.parse(check.ended) - Date.parse(check.started) : NaN;
  if (state === "pending") return [t("beside.running"), waited(check.started)].filter(Boolean).join(" · ");
  const known = Number.isFinite(ms) && ms >= 0;
  if (state === "failing") return known ? t("beside.failedIn", minutes(ms)) : t("beside.didFail");
  return known ? t("beside.passedIn", minutes(ms)) : t("beside.passed");
}

function checks(whole: PullWhole, pull: PullRequest, parts: Parts): HTMLElement[] {
  if (whole.checks.length === 0) return [el("p", "tab-none", t("beside.noChecks"))];
  // Their states as the list has them, read every few seconds.
  const live = new Map((pull.check_runs ?? []).map(({ name, state }) => [name, state]));
  const rows = whole.checks.map((check) => {
    const state = live.get(check.name) ?? check.state;
    const row = el("div", "beside-row");
    const words = el("span", "beside-grow");
    words.append(el("b", undefined, check.name), el("small", undefined, checkWords(check, state)));
    row.append(el("i", `beside-sign beside-sign--${state}`, SIGNS[state]), words);
    const { url } = check;
    if (url) {
      const go = button("btn-text", `${t("beside.run")} ↗`, () => parts.open(url));
      go.setAttribute("aria-label", `${t("beside.run")} · ${check.name}`);
      row.append(go);
    }
    return row;
  });
  return [...rows, ...more(whole.checks_more, `${pull.url}/checks`, null)];
}

/** What stays on GitHub only; `go`, the way there. */
function more(count: number, url: string, go: ((url: string) => void) | null): HTMLElement[] {
  if (count === 0) return [];
  const words = t("beside.more", count);
  return [go ? button("btn-text beside-start", `${words} ↗`, () => go(url)) : el("p", "tab-none", words)];
}

function said(one: PullSaid, parts: Parts): HTMLElement {
  const row = el("div", `beside-row beside-said${one.resolved ? " beside-said--resolved" : ""}`);
  const words = el("div", "beside-grow");
  const top = el("div", "beside-by");
  top.append(el("b", undefined, one.by), el("small", undefined, waited(one.at)));
  if (one.voted) top.append(el("span", `pr-chip tone-${one.voted === "approved" ? "green" : "amber"}`, t(one.voted === "approved" ? "github.approved" : "github.changes")));
  if (one.resolved) top.append(el("span", "pr-chip tone-gray", t("beside.resolved")));
  const { url } = one;
  if (url) {
    const go = button("btn-text", "↗", () => parts.open(url));
    go.title = t("merge.open");
    go.setAttribute("aria-label", `${t("merge.open")} · ${one.by}`);
    top.append(go);
  }
  words.append(top);
  if (one.file) words.append(el("code", undefined, one.line ? `${one.file}:${one.line}` : one.file));
  if (one.text) words.append(el("p", undefined, one.text));
  words.append(...(one.replies ?? []).map((reply) => said(reply, parts)));
  row.append(face(one.bot ? `${one.by}[bot]` : one.by, "box-face", one.by), words);
  return row;
}

function talk(open: Open, whole: PullWhole, pull: PullRequest, parts: Parts, again: () => void): HTMLElement[] {
  const key = sayKey(open.key);
  const send = button("btn-allow", open.sending ? t("review.sending") : t("reply.send", MAC), () => void go());
  const written = (): boolean => fieldText(key).trim() !== "";
  const go = async (): Promise<void> => {
    if (open.sending || !written()) return;
    open.sending = true;
    open.unsent = null;
    parts.redraw();
    try {
      await api.githubComment(open.login, open.url, open.id, fieldText(key));
      dropField(key);
    } catch (why) {
      open.unsent = String(why);
    }
    open.sending = false;
    again();
  };
  const field = textField(key, {
    placeholder: t("reply.reply"),
    label: t("beside.say"),
    max: MAX_WORDS,
    onInput: () => {
      send.disabled = open.sending || !written();
    },
    onSubmit: () => void go(),
    onEscape: () => field.blur(),
  });
  field.readOnly = open.sending;
  send.disabled = open.sending || !written();
  const foot = el("div", "box-buttons");
  foot.append(el("small", undefined, t("reply.as", open.login)), send);
  return [
    ...more(whole.talk_more, pull.url, parts.open),
    ...(whole.talk.length > 0 ? whole.talk.map((one) => said(one, parts)) : [el("p", "tab-none", t("beside.noTalk"))]),
    field,
    ...(open.unsent ? [el("p", "box-error", t("review.failed", fromRust(open.unsent)))] : []),
    foot,
  ];
}

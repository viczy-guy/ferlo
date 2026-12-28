/**
 * A Jira card or a Confluence page beside the JiraBot (20/12), read whole
 * with the same connector and drawn as each app shows it (21/12): Leitura
 * shows it; Edição opens the text of every block it can change at once,
 * with a toolbar that writes their Markdown. What would go is shown whole,
 * and goes only after your Permitir, while it is still as you saw it (Rust
 * checks both). The JiraBot's rewrite comes here as a proposal, its new
 * lines marked: Aceitar puts it in, it never goes by itself. One with a
 * credential not changed yet (21/12) comes from Rust masked: a strip over it
 * says where, and Edição stays off until "Já troquei" (editing would show or
 * overwrite the value). View state only: the cards and pages are Rust's.
 */

import { button, el } from "../../shared/dom";
import { diffView } from "../../shared/diff-view";
import { t } from "../../shared/i18n";
import { api, type DiffLine, type JiraAlert, type JiraBlock, type JiraDoc, type JiraDocs, type JiraItem, type JiraLine, type JiraProposal } from "../../shared/ipc";
import { alertsAt, alertSpot, alertWhat, markDone, setAlertHooks } from "./alerts";
import { setFavToast, starButton } from "./favs";
import { waited } from "../github/reviews";
import { keepFocus } from "../history/history";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { panelSaved, sidePanel } from "../panel/panel";
import { type Draft, same } from "./draft";
import { face } from "./face";
import { shaped, type Tool } from "./shape";
import { errorWords } from "./words";

const MAX_BLOCK = 20_000;
const MAX_TITLE = 255;
/** Words read in a minute, for a page's "N min de leitura". */
const READ_WPM = 200;
/** Texts drawn as they would be, kept until there are more. */
const MAX_DRAWN = 40;
/** What Rust puts in place of a credential's value (`cortex_core::notes::secrets::MASK`). */
const MASK = "••••••••";
const masks = new WeakMap<JiraDoc, boolean>();
/** Its title or text still holds a credential, shown masked: never edited from here, "Já troquei" or not (`alerts::editable`). */
function holdsMask(doc: JiraDoc): boolean {
  let holds = masks.get(doc);
  if (holds === undefined) {
    holds = JSON.stringify([doc.title, doc.blocks]).includes(MASK);
    masks.set(doc, holds);
  }
  return holds;
}

let docs: JiraDoc[] = [];
let work: JiraDocs["work"] = null;
/** The card or page open beside, by its id. */
let shown: string | null = null;
/** Your edits, by card or page, until they go or you undo them. */
const drafts = new Map<string, Draft>();
/** The cards and pages in Edição, by id. */
const writing = new Set<string>();
/** The field the toolbar just wrote in: the keys go to it once drawn, at its caret. */
let focusNext: { key: string; caret: number } | null = null;
/** The fields drawn for the cards and pages, by key: all of one go when it is left. */
const madeFields = new Set<string>();
/** What the panel asks before it goes. */
let asking: { doc: string; ticket: string; diff: DiffLine[] } | null = null;
/** Why it did not go, or could not be shown. */
let failed: string | null = null;
/** What you clicked while another card or page was being read: it opens beside next (22/12). */
let waiting: string | null = null;
/** The newest open: an older one that answers late, or one you closed meanwhile, shows nothing. */
let opening = 0;
const forgetOpen = (): void => {
  waiting = null;
  opening++;
};
/** How it was before what you sent, for Desfazer. */
const before = new Map<string, Draft>();
/** The JiraBot's proposals: by card or page, the newest; the ones seen, and the ones you answered. */
const proposals = new Map<string, JiraProposal>();
const seenProposals = new Set<string>();
/** The questions whose "open" was done: each opens once. */
const seenOpens = new Set<number>();
const answered = new Set<string>();
/** A text as Rust would make it, by card or page and text: `null` while asked, its refusal when it cannot be. */
const drawn = new Map<string, JiraBlock[] | string | null>();
let redraw = (): void => undefined;
let goJira = (): void => undefined;
/** When each card or page was opened beside, by id: "Últimos que você abriu", in memory only. */
const opened = new Map<string, number>();
/** Opened from an alert: once drawn, the panel goes to the masked value. */
let toSpot = false;

export function setDocHooks(rerender: () => void, go: () => void, toast: (say: string, back?: () => void) => void): void {
  redraw = rerender;
  goJira = go;
  setAlertHooks(rerender, toast);
  setFavToast(toast);
}

/** The cards and pages Rust holds, as it sent them (masked where it masks). */
export const docsNow = (): readonly JiraDoc[] => docs;

/** The cards and pages opened beside, the last first, with when. */
export function recentDocs(): { doc: JiraDoc; at: number }[] {
  return docs.flatMap((doc) => {
    const at = opened.get(doc.id);
    return at === undefined ? [] : [{ doc, at }];
  }).sort((a, b) => b.at - a.at);
}

const docKey = (kind: string, site: string, key: string): string => `${kind}:${site}:${key}`;
const shownDoc = (): JiraDoc | undefined => docs.find((d) => d.id === shown);
const texts = (doc: JiraDoc): string[] => doc.blocks.map((b) => b.text);
const asRead = (doc: JiraDoc): Draft => ({ title: doc.title, texts: texts(doc) });
const draftOf = (doc: JiraDoc): Draft => drafts.get(doc.id) ?? asRead(doc);
const proposalKey = (p: JiraProposal): string => `${docKey(p.kind, p.site, p.key)} ${p.title ?? ""} ${p.texts.join("\n\n")}`;
const isCard = (doc: JiraDoc): boolean => doc.kind === "card";
const fieldKey = (id: string, at: number): string => `jira doc ${id} ${at}`;
const titleKey = (id: string): string => `jira doc ${id} title`;
const detail = (doc: JiraDoc, name: string): string | undefined => doc.fields.find(([n]) => n === name)?.[1];
const initials = (name: string): string => name.split(/\s+/).filter(Boolean).map((w) => w[0] ?? "").join("").slice(0, 2).toUpperCase();
const running = (w: JiraDocs["work"]): boolean => w !== null && (w.state === "reading" || w.state === "asking" || w.state === "changing");

/** Its own words, "Jira" or "Confluence". */
const whereOf = (doc: JiraDoc): string => t(isCard(doc) ? "jira.doc.jira" : "conf.name");

export function setJiraDocs(view: JiraDocs): void {
  const was = work;
  docs = view.docs;
  work = view.work;
  if (waiting !== null && !running(work)) {
    const url = waiting;
    waiting = null;
    // After this snapshot is taken in: it may draw.
    window.setTimeout(() => void openDoc(url), 0);
  }
  // What you sent ended: gone, your edit is what it is now (how it was stays, for Desfazer).
  if (was?.send && was.state === "changing" && work?.send && work.state !== "changing") {
    if (work.made === true) {
      drafts.delete(work.doc);
      leave(work.doc);
      return;
    }
    before.delete(work.doc);
    // Changed since you saw it: what is there now, read again.
    if (work.error === "changed") {
      drafts.delete(work.doc);
      dropFields(work.doc);
    }
    failed = work.error === "changed" ? t("jira.doc.changed") : `${t("jira.doc.notSent")}${work.error ? ` ${refusal(work.error)}` : ""}`;
  }
}

/** The JiraBot's rewrites: each one new opens its card or page beside; so does what you asked it to open (21/12). */
export function seeProposals(items: JiraItem[], dropped: (item: JiraItem) => boolean = () => false): void {
  const last = items.at(-1);
  // Once it answered: not a page it named on the way, nor one of a run that failed; nor for a line since dropped.
  if (last?.open && last.state === "done" && !seenOpens.has(last.id)) {
    seenOpens.add(last.id);
    if (!dropped(last)) void openDoc(last.open, false);
  }
  for (const item of items) {
    for (const p of item.proposals) {
      const key = proposalKey(p);
      if (seenProposals.has(key)) continue;
      seenProposals.add(key);
      proposals.set(docKey(p.kind, p.site, p.key), p);
      if (item === items.at(-1) && !dropped(item)) {
        const url = p.kind === "card" ? `https://${p.site}/browse/${p.key}` : `https://${p.site}/wiki/pages/viewpage.action?pageId=${p.key}`;
        void openDoc(url, false);
      }
    }
  }
}

/**
 * A link of the conversation, or of a card: beside, when it is a card or page
 * of yours; else in the browser. `clicked`: yours, so the island opens on it;
 * a proposal only shows where you look.
 */
export async function openDoc(url: string, clicked = true): Promise<void> {
  const mine = ++opening;
  if (clicked) waiting = null;
  // Read before (a recent one, 22/12): beside at once, read again behind it.
  const known = clicked ? docs.find((doc) => doc.url === url) : undefined;
  if (known) {
    shown = known.id;
    opened.set(known.id, Date.now());
    failed = null;
    goJira();
    redraw();
  }
  try {
    const id = await api.jiraDocOpen(url);
    if (mine !== opening) return;
    shown = id;
    opened.set(id, Date.now());
    failed = null;
    if (clicked) goJira();
  } catch (error) {
    if (mine !== opening) return;
    const code = String(error);
    // Another one still being read: this one opens beside once it ends, never in the browser (22/12).
    if (code === "busy") {
      if (clicked) waiting = url;
    } else if (clicked && !known) await api.jiraOpen(url).catch(() => { /* Not a site of yours anymore: nothing opens. */ });
  }
  redraw();
}

/** An alert's card or page, beside, at its masked value. */
export function openAt(alert: JiraAlert): void {
  toSpot = false;
  const before = shown;
  void openDoc(alert.url).then(() => {
    // Shown now, or being read: the spot once it is drawn; not one that opened in the browser instead.
    toSpot = (shown !== null && shown !== before) || docs.some((doc) => doc.id === shown && doc.url === alert.url);
    redraw();
  });
}

/** Called once the island drew it: opened from an alert, the panel shows the masked value. */
export function docDrawn(root: Element): void {
  if (!toSpot || !root.querySelector(".side-panel .doc-blocks")) return;
  // No mark: changed meanwhile, drawn from its top.
  toSpot = false;
  root.querySelector(".side-panel .doc-mask")?.scrollIntoView({ block: "center" });
}

/** Esc: the question, then Edição, then the panel. */
export function closeDoc(): boolean {
  if (shown === null) return false;
  if (asking) asking = null;
  else if (writing.has(shown)) leave(shown);
  else {
    shown = null;
    forgetOpen();
  }
  return true;
}

/** The JiraBot's proposal for this one, not answered yet. */
function proposalOf(doc: JiraDoc): JiraProposal | null {
  const p = proposals.get(doc.id);
  return p && !answered.has(proposalKey(p)) ? p : null;
}

/** The card or page open beside, to ask the JiraBot about it: its chip's words and what goes. */
export function docAsk(): { chip: string; ask: string } | null {
  const doc = shownDoc();
  if (!doc || proposalOf(doc)) return null;
  return isCard(doc) ? { chip: t("jira.ctx.card"), ask: t("jira.ctx.cardAsk", doc.key) } : { chip: t("jira.ctx.page"), ask: t("jira.ctx.pageAsk", doc.title, doc.url) };
}

/** A credential's value, as Rust masked it: a mark of its own, never the value. */
function maskNode(): HTMLElement {
  const node = el("span", "doc-mask", `🔐 ${MASK}`);
  node.title = t("jira.alerts.masked");
  return node;
}

/** A text with Rust's masks drawn as marks. */
function masked(text: string): (string | HTMLElement)[] {
  return text.split(MASK).flatMap((part, at) => (at === 0 ? [part] : [maskNode(), part])).filter((part) => part !== "");
}

/** A line's pieces: a link opens beside too. */
function pieces(line: JiraLine): HTMLElement[] {
  return line.pieces.map((piece) => {
    if (piece.url) {
      const url = piece.url;
      const link = button("jira-link", piece.text, () => void openDoc(url));
      link.title = url;
      return link;
    }
    const node = el(piece.code ? "code" : piece.strong ? "b" : "span");
    node.append(...masked(piece.text));
    return node;
  });
}

function lineNode(tag: "p" | "li", line: JiraLine): HTMLElement {
  const node = el(tag);
  node.append(...pieces(line));
  return node;
}

/** Confluence's panels, each with its sign. */
const PANEL_SIGN: Record<string, string> = { info: "ℹ", note: "✎", warning: "⚠", error: "⊘", success: "✓" };

/** One block, as Jira or Confluence draws it. */
function blockNode(block: JiraBlock): HTMLElement {
  switch (block.kind) {
    case "heading": {
      const node = el(`h${Math.min(Math.max(block.level, 1), 4) + 1}` as "h2", "doc-h");
      for (const line of block.lines) node.append(...pieces(line));
      return node;
    }
    case "bullets":
    case "numbers": {
      const list = el(block.kind === "bullets" ? "ul" : "ol");
      list.append(...block.lines.map((line) => lineNode("li", line)));
      return list;
    }
    case "code": {
      const pre = el("pre", "doc-code");
      const code = el("code");
      code.append(...masked(block.lines.map((l) => l.pieces.map((p) => p.text).join("")).join("\n")));
      pre.append(code);
      return pre;
    }
    case "table": {
      const table = el("table", "doc-table");
      block.rows.forEach((row, at) => {
        const tr = el("tr");
        tr.append(...row.map((cell) => {
          const node = el(at === 0 ? "th" : "td");
          node.append(...masked(cell));
          return node;
        }));
        table.append(tr);
      });
      return table;
    }
    case "rule":
      return el("hr");
    case "media":
      return el("p", "jira-note", t("jira.doc.media"));
    case "panel": {
      const kind = block.label && block.label in PANEL_SIGN ? block.label : "info";
      const node = el("div", `doc-box doc-box--${kind}`);
      const words = el("div");
      words.append(...block.lines.map((line) => lineNode("p", line)));
      node.append(el("span", "doc-box-sign", PANEL_SIGN[kind]), words);
      return node;
    }
    default: {
      const node = el(block.kind === "quote" ? "blockquote" : "div");
      if (block.label && block.kind !== "quote") node.append(el("b", "doc-box-label", block.label));
      node.append(...block.lines.map((line) => lineNode("p", line)));
      return node;
    }
  }
}

/** `draft` as Rust would make it, asked once per text; the JiraBot's (`bot`), with what the Markdown it reads leaves out put back. */
function drawnAs(doc: JiraDoc, draft: Draft, bot: boolean): JiraBlock[] | string | null {
  const key = `${doc.id}\u0000${bot}\u0000${draft.title}\u0000${draft.texts.join("\u0000")}`;
  if (!drawn.has(key)) {
    if (drawn.size >= MAX_DRAWN) drawn.clear();
    drawn.set(key, null);
    void api.jiraDocChange(doc.id, draft.title, draft.texts, true, bot).then(
      (made) => drawn.set(key, made.blocks),
      (error: unknown) => drawn.set(key, refusal(String(error))),
    ).finally(redraw);
  }
  return drawn.get(key) ?? null;
}

/**
 * Its text as `draft` has it: a block it kept drawn as read, a new one as
 * Rust would make it, marked with `mark` (your change, or the JiraBot's).
 */
function textNodes(doc: JiraDoc, draft: Draft, mark: string, bot: boolean): HTMLElement[] {
  if (draft.texts.length === 0) return [el("p", "jira-note", t("jira.doc.empty"))];
  if (draft.texts.every((text, at) => doc.blocks[at]?.text === text) && draft.texts.length === doc.blocks.length) return doc.blocks.map(blockNode);
  // Each block read, by its text, taken once.
  const pool = new Map<string, JiraBlock[]>();
  for (const block of doc.blocks) pool.set(block.text, [...(pool.get(block.text) ?? []), block]);
  const take = (text: string): JiraBlock | undefined => pool.get(text)?.shift();
  const marked = (node: HTMLElement): HTMLElement => {
    const box = el("div", mark);
    box.append(node);
    return box;
  };
  const made = drawnAs(doc, draft, bot);
  if (!Array.isArray(made)) {
    // Being made, or it cannot be: its words as written.
    return draft.texts.map((text) => {
      const kept = take(text);
      return kept ? blockNode(kept) : marked(el("p", "doc-raw", text || t("jira.doc.removed")));
    });
  }
  return made.map((block) => {
    const kept = take(block.text);
    return kept ? blockNode(kept) : marked(blockNode(block));
  });
}

/** A field as tall as its text, as the ask box grows: measured once it is drawn, detached it has no height. */
function grow(field: HTMLTextAreaElement | HTMLInputElement): void {
  if (!(field instanceof HTMLTextAreaElement) || !field.isConnected) return;
  field.style.height = "auto";
  field.style.height = `${field.scrollHeight}px`;
}

/** Edição: every block it can change as its Markdown, the others as they are. */
function fieldNodes(doc: JiraDoc, draft: Draft): HTMLElement[] {
  const all = draft.texts.length > 0 ? draft.texts : [""];
  return all.map((text, at) => {
    const block = doc.blocks[at];
    if (block && block.text === text && !block.editable) {
      const node = blockNode(block);
      node.classList.add("doc-fixed");
      node.title = t("jira.doc.cannot");
      return node;
    }
    const key = fieldKey(doc.id, at);
    const field: HTMLTextAreaElement | HTMLInputElement = textField(key, {
      placeholder: t("jira.doc.blockPlace"),
      label: t("jira.doc.block"),
      max: MAX_BLOCK,
      value: text,
      onInput: () => {
        grow(field);
        edit(doc, (d) => { d.texts[at] = fieldText(key); });
      },
      onSubmit: () => undefined,
      onEscape: () => field.blur(),
    }, focusNext?.key === key);
    madeFields.add(key);
    // Drawn with the keys at its end: the caret goes back where the toolbar left it.
    if (focusNext?.key === key) {
      fillField(key, field.value, focusNext.caret);
      focusNext = null;
    }
    field.classList.add("doc-field");
    field.dataset.doc = doc.id;
    field.dataset.at = String(at);
    if (field instanceof HTMLTextAreaElement) field.rows = 1;
    // Once this redraw has put it in the page (a frame may not come while the island is hidden).
    setTimeout(() => grow(field), 0);
    return field;
  });
}

/** Out of Edição, its fields forgotten: opened again, they show the draft. */
function leave(id: string): void {
  writing.delete(id);
  dropFields(id);
}

function dropFields(id: string): void {
  for (const key of madeFields) {
    if (!key.startsWith(`jira doc ${id} `)) continue;
    dropField(key);
    madeFields.delete(key);
  }
}

/** It can be changed here now: not while what you sent goes, so nothing typed then is lost. */
function changeable(doc: JiraDoc): boolean {
  return doc.editable && !(work?.doc === doc.id && work.send && work.state === "changing");
}

function edit(doc: JiraDoc, change: (draft: Draft) => void): void {
  const draft = draftOf(doc);
  const next = { title: draft.title, texts: [...draft.texts] };
  const dirty = drafts.has(doc.id);
  change(next);
  if (same(next, asRead(doc))) drafts.delete(doc.id);
  else drafts.set(doc.id, next);
  panelSaved(!drafts.has(doc.id));
  // Its Permitir was of the draft before: it goes with it; "Mandar" lights up or goes out.
  if (asking?.doc === doc.id || dirty !== drafts.has(doc.id)) {
    if (asking?.doc === doc.id) asking = null;
    redraw();
  }
}

/** The toolbar: each tool, what it shows (B and I as themselves) and what it is called. */
const TOOLS = [
  ["b", null, "jira.doc.tool.b"],
  ["i", null, "jira.doc.tool.i"],
  ["h", "jira.doc.tool.h", "jira.doc.tool.h"],
  ["ul", "jira.doc.tool.ul", "jira.doc.tool.ul"],
  ["table", "jira.doc.tool.table", "jira.doc.tool.table"],
  ["panel", "jira.doc.tool.panel", "jira.doc.tool.panelAbout"],
] as const;

/** A tool pressed: on the field with the keys, or at the end of the text. */
function format(doc: JiraDoc, tool: Tool): void {
  const active = document.activeElement;
  const draft = draftOf(doc);
  let at = draft.texts.length;
  let value = "";
  let start = 0;
  let end = 0;
  if (active instanceof HTMLTextAreaElement && active.dataset.doc === doc.id) {
    at = Number(active.dataset.at);
    value = active.value;
    start = active.selectionStart;
    end = active.selectionEnd;
  } else {
    // A new block at the end; the words of the last one, when it can change.
    const last = draft.texts.length - 1;
    const block = doc.blocks[last];
    if (last >= 0 && !(block && block.text === draft.texts[last] && !block.editable) && tool !== "table" && tool !== "panel") {
      at = last;
      value = draft.texts[last] ?? "";
      start = end = value.length;
    }
  }
  const made = shaped(tool, value, start, end, { bold: t("jira.doc.new.bold"), italic: t("jira.doc.new.italic"), column: t("jira.doc.new.column"), panel: t("jira.doc.new.panel") });
  const key = fieldKey(doc.id, at);
  fillField(key, made.text, made.caret);
  focusNext = { key, caret: made.caret };
  edit(doc, (d) => { d.texts[at] = made.text; });
  redraw();
}

/** Leitura | Edição, and in Edição the toolbar; with a credential not changed yet, Edição stays off. */
function modesNode(doc: JiraDoc, why: string | null): HTMLElement {
  const secret = why !== null;
  const now = writing.has(doc.id) && !secret;
  const row = el("div", "doc-modes");
  const seg = el("div", "doc-seg");
  seg.setAttribute("role", "group");
  seg.setAttribute("aria-label", t("jira.doc.mode"));
  for (const [on, words] of [[false, "jira.doc.read"], [true, "jira.doc.write"]] as const) {
    const pick = keepFocus(button(`doc-seg-b${now === on ? " on" : ""}`, t(words), () => {
      if (on) writing.add(doc.id);
      else leave(doc.id);
      redraw();
    }), `jira doc mode ${doc.id} ${on}`);
    pick.setAttribute("aria-pressed", String(now === on));
    if (on && why !== null) {
      pick.disabled = true;
      pick.title = why;
    }
    seg.append(pick);
  }
  row.append(seg);
  if (why !== null) row.append(el("span", "doc-modes-note", why));
  if (!now) return row;
  const tools = el("div", "doc-tools");
  tools.setAttribute("role", "toolbar");
  tools.setAttribute("aria-label", t("jira.doc.tools"));
  for (const [tool, shownWords, about] of TOOLS) {
    const node = button(`doc-tool doc-tool--${tool}`, shownWords ? t(shownWords) : tool.toUpperCase(), () => format(doc, tool));
    // The field keeps the keys and its selection.
    node.addEventListener("mousedown", (event) => event.preventDefault());
    node.title = t(about);
    node.setAttribute("aria-label", t(about));
    tools.append(node);
  }
  row.append(tools);
  return row;
}

/** Its name in the page: a field in Edição. */
function titleNode(doc: JiraDoc, draft: Draft, className: string, open: boolean, mark: string | null): HTMLElement {
  if (!open) {
    const node = el("h1", className, draft.title);
    if (mark && draft.title !== doc.title) node.classList.add(mark);
    return node;
  }
  const key = titleKey(doc.id);
  madeFields.add(key);
  const field = textField(key, {
    placeholder: doc.title,
    label: t("jira.doc.title"),
    max: MAX_TITLE,
    line: true,
    value: draft.title,
    onInput: () => edit(doc, (d) => { d.title = fieldText(key); }),
    onSubmit: () => field.blur(),
    onEscape: () => field.blur(),
  });
  field.classList.add(className, "doc-title-field");
  return field;
}

function avatar(name: string, className = "doc-av"): HTMLElement {
  const node = el("span", className, initials(name));
  node.setAttribute("aria-hidden", "true");
  return node;
}

function commentNodes(doc: JiraDoc): HTMLElement[] {
  return doc.comments.map((note) => {
    const node = el("div", "doc-com");
    const words = el("div");
    const head = el("div", "doc-com-head");
    head.append(el("b", undefined, note.who), el("small", undefined, waited(note.at) || note.at.slice(0, 10)));
    words.append(head, ...note.lines.map((line) => lineNode("p", line)));
    node.append(avatar(note.who || "?"), words);
    return node;
  });
}

function crumb(...parts: (string | null | undefined)[]): HTMLElement {
  const all = parts.filter((p): p is string => Boolean(p));
  const node = el("div", "doc-crumb", all.slice(0, -1).map((p) => `${p} › `).join(""));
  node.append(el("span", undefined, all.at(-1) ?? ""));
  return node;
}

/** A priority's arrow, as Jira draws it. */
function priorityNode(name: string): HTMLElement {
  const node = el("span", "doc-pri");
  const up = /high|alta|crít|crit|urgent|block/i.test(name);
  const down = /low|baixa|trivial/i.test(name);
  node.append(el("i", up ? "up" : down ? "down" : "mid", up ? "↑" : down ? "↓" : "="), name);
  return node;
}

/** A card as Jira shows it: path, title, the description and the activity at the left; its state and details at the right. */
function cardBody(doc: JiraDoc, text: HTMLElement[], title: HTMLElement): HTMLElement {
  const node = el("div", "doc-issue");
  const main = el("div", "doc-imain");
  const tabs = el("div", "doc-tabs");
  const history = button("doc-tab", t("jira.doc.history"), () => void api.jiraOpen(doc.url).catch(() => { /* Not a site of yours anymore. */ }));
  history.title = t("jira.doc.historyAbout");
  tabs.append(el("span", "doc-tab on", t("jira.doc.commentsTab")), history);
  const comments = commentNodes(doc);
  main.append(el("div", "doc-lbl", t("jira.doc.description")), ...text, el("div", "doc-lbl", t("jira.doc.activity")), tabs, ...(comments.length > 0 ? comments : [el("p", "doc-none", t("jira.doc.noComments"))]));
  const side = el("aside", "doc-idet");
  if (doc.status) {
    const status = el("span", `doc-loz doc-loz--${doc.tone ?? "gray"}`, `${doc.status} ▾`);
    status.title = t("jira.doc.statusAbout");
    side.append(status);
  }
  side.append(el("div", "doc-ideth", t("jira.doc.details")));
  for (const [name, value] of doc.fields) {
    const row = el("div", "doc-irow");
    const shownValue = el("span");
    if (name === "assignee" || name === "reporter") {
      const who = el("span", "doc-who");
      who.append(avatar(value, "doc-av doc-av--small"), value);
      shownValue.append(who);
    } else if (name === "priority") shownValue.append(priorityNode(value));
    else if (name === "labels") shownValue.append(...value.split(", ").map((label) => el("span", "doc-label", label)));
    else shownValue.append(value);
    row.append(el("span", undefined, fieldWord(name)), shownValue);
    side.append(row);
  }
  const cols = el("div", "doc-icols");
  cols.append(main, side);
  node.append(crumb(doc.place, doc.key), title, cols);
  return node;
}

/** A page as Confluence shows it: path, title, byline, "Nesta página", the text, its labels and comments. */
function pageBody(doc: JiraDoc, text: HTMLElement[], title: HTMLElement, open: boolean): HTMLElement {
  const node = el("div", "doc-page");
  const author = detail(doc, "author");
  const updated = detail(doc, "updated");
  const words = doc.blocks.reduce((n, b) => n + b.text.split(/\s+/).filter(Boolean).length, 0);
  const by = el("div", "doc-by");
  const said = el("span");
  if (author) said.append(`${t("conf.by")} `, el("b", undefined, author), " · ");
  said.append([updated && waited(updated) ? t("conf.updated", waited(updated)) : "", t("conf.minutes", Math.max(1, Math.round(words / READ_WPM)))].filter(Boolean).join(" · "));
  if (author) by.append(avatar(author));
  by.append(said);
  node.append(crumb(doc.place, doc.title), title, by);
  const body = el("div", `doc-cfbody${open ? " doc-cfbody--open" : ""}`);
  body.append(...text);
  const headings = [...body.querySelectorAll<HTMLElement>(".doc-h")];
  if (!open && headings.length > 0) {
    const toc = el("nav", "doc-toc");
    toc.setAttribute("aria-label", t("conf.toc"));
    toc.append(el("b", undefined, t("conf.toc")));
    for (const heading of headings) {
      toc.append(button("doc-toc-link", heading.textContent ?? "", () => heading.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" })));
    }
    node.append(toc);
  }
  node.append(body);
  const labels = detail(doc, "labels");
  if (labels) {
    const row = el("div", "doc-labels");
    row.append(el("span", undefined, t("conf.labels")), ...labels.split(", ").map((label) => el("span", "doc-label", label)));
    node.append(row);
  }
  if (doc.comments.length > 0) {
    const coms = el("div", "doc-coms");
    coms.append(el("div", "doc-coms-head", t("jira.doc.comments", doc.comments.length)), ...commentNodes(doc));
    node.append(coms);
  }
  return node;
}

/** The question before it goes: exactly what changes, and where. */
async function ask(doc: JiraDoc): Promise<void> {
  failed = null;
  const draft = draftOf(doc);
  try {
    const { ticket, diff } = await api.jiraDocChange(doc.id, draft.title, draft.texts, false, false);
    // Edited while it was asked: an answer of a draft that is no more.
    if (!same(draftOf(doc), draft)) return;
    asking = { doc: doc.id, ticket, diff };
  } catch (error) {
    failed = refusal(String(error));
  }
  redraw();
}

function refusal(code: string): string {
  switch (code) {
    case "not-editable": return t("jira.doc.cannot");
    case "too-long": return t("jira.doc.tooLong");
    case "nothing": return t("jira.doc.nothing");
    case "secret": return t("jira.doc.masked");
    default: return errorWords(code);
  }
}

async function send(doc: JiraDoc): Promise<void> {
  if (!asking) return;
  const { ticket } = asking;
  asking = null;
  const now = draftOf(doc);
  try {
    // How it was, for Desfazer, once it went.
    before.set(doc.id, asRead(doc));
    drafts.set(doc.id, now);
    await api.jiraDocSend(ticket);
  } catch (error) {
    before.delete(doc.id);
    failed = errorWords(String(error));
  }
  redraw();
}

/** The JiraBot's rewrite of this one, marked in the page: Desfazer or Aceitar. */
function proposalBar(doc: JiraDoc, p: JiraProposal, proposed: Draft): HTMLElement {
  const key = proposalKey(p);
  const made = drawnAs(doc, proposed, true);
  const bar = el("div", "doc-live-bar");
  bar.append(face(18), el("span", undefined, typeof made === "string" ? made : t("jira.doc.proposed")));
  const no = button("btn-neutral", t("jira.doc.dismiss"), () => {
    answered.add(key);
    redraw();
  });
  bar.append(no);
  // Read only, or one it cannot be: it is shown and goes no further.
  if (changeable(doc) && Array.isArray(made)) bar.append(button("btn-allow", t("jira.doc.accept"), () => {
    answered.add(key);
    leave(doc.id);
    edit(doc, (d) => {
      d.title = proposed.title;
      d.texts = made.map((block) => block.text);
    });
    redraw();
  }));
  return bar;
}

/** How it was before what you sent, asked to go back. One it cannot be (a table or panel you added reads back as one only Jira or Confluence change): it stays as it is, and says why. */
async function undo(doc: JiraDoc, was: Draft): Promise<void> {
  before.delete(doc.id);
  dropFields(doc.id);
  drafts.set(doc.id, was);
  await ask(doc);
  if (asking?.doc !== doc.id) drafts.delete(doc.id);
  redraw();
}

/** What goes, and the question before it. */
function footNodes(doc: JiraDoc): HTMLElement[] {
  const where = whereOf(doc);
  if (!doc.editable) return [el("p", "jira-note", t("jira.doc.readOnly"))];
  if (work?.doc === doc.id && work.send && work.state === "changing") {
    const node = el("p", "jira-note doc-going");
    node.append(face(18, "thinks"), t("jira.doc.sending", where));
    return [node];
  }
  if (asking?.doc === doc.id) {
    const box = el("div", "box-confirm doc-ask");
    const question = t("jira.doc.ask", isCard(doc) ? doc.key : doc.title, where);
    box.append(el("b", undefined, question), diffView(asking.diff));
    const buttons = el("div", "box-buttons");
    const no = button("btn-text", t("jira.doc.no"), () => {
      asking = null;
      redraw();
    });
    const yes = button("btn-allow", t("jira.doc.allow"), () => void send(doc));
    for (const node of [no, yes]) node.setAttribute("aria-label", `${node.textContent ?? ""} · ${question}`);
    buttons.append(no, yes);
    box.append(buttons);
    return [box];
  }
  const out: HTMLElement[] = [];
  if (failed) out.push(el("p", "box-error", failed));
  const dirty = drafts.has(doc.id);
  const go = button("btn-allow doc-send", t("jira.doc.send", where), () => void ask(doc));
  go.disabled = !dirty;
  const reset = button("btn-neutral", t("jira.doc.reset"), () => {
    drafts.delete(doc.id);
    dropFields(doc.id);
    failed = null;
    redraw();
  });
  reset.disabled = !dirty;
  out.push(go, reset);
  const was = before.get(doc.id);
  if (!dirty && was && work?.doc === doc.id && work.made === true) {
    out.push(el("span", "jira-note", t("jira.doc.sent", where)), button("btn-text", t("jira.doc.undo"), () => void undo(doc, was)));
  }
  out.push(el("span", "doc-only", t("jira.doc.onlyAllow", where)));
  return out;
}

/** The card or page open beside the JiraBot; `null` when none is. */
export function jiraPanel(): HTMLElement | null {
  if (shown === null) return null;
  const id = shown;
  const doc = shownDoc();
  const close = (): void => {
    leave(id);
    shown = null;
    asking = null;
    forgetOpen();
    redraw();
  };
  const [kind, , key] = id.split(":");
  const card = kind === "card";
  if (!doc) {
    // Being read, or it could not be.
    const reading = work?.doc === id && work.state === "reading";
    const note = el("div", "doc-reading");
    note.append(face(40, reading ? "thinks" : "sad"), el("p", undefined, reading ? t("jira.doc.reading", key ?? "") : t("jira.doc.unread")));
    return sidePanel({ key: `jira ${id}`, label: t(card ? "jira.doc.label" : "conf.label"), title: el("b", undefined, key ?? ""), where: t(card ? "jira.doc.jira" : "conf.name"), close, body: [note] }, redraw);
  }
  // A credential not changed yet: shown masked, its proposal and Edição wait for "Já troquei".
  const found = alertsAt(doc.url);
  const why = found.length > 0 ? t("jira.alerts.noEdit") : holdsMask(doc) ? t("jira.doc.masked") : null;
  const secret = why !== null;
  const p = secret ? null : proposalOf(doc);
  const proposed: Draft | null = p && { title: p.title ?? doc.title, texts: p.texts };
  const open = !proposed && !secret && changeable(doc) && writing.has(doc.id);
  if (writing.has(doc.id) && !open) leave(doc.id);
  // An edit kept from before is not drawn over the mask: it has the value.
  const draft = proposed ?? (secret ? asRead(doc) : draftOf(doc));
  const mark = proposed ? "doc-live" : "doc-mine";
  const text = open ? fieldNodes(doc, draft) : textNodes(doc, draft, mark, proposed !== null);
  const blocks = el("div", "doc-blocks");
  blocks.append(...text);
  const name = el("b", "doc-head-title");
  if (card) name.append(el("span", "doc-key", doc.key), " ");
  else name.append("📄 ");
  name.append(doc.title);
  const head = el("span", "doc-head");
  head.append(starButton({ url: doc.url, key: doc.key, title: doc.title, page: !card }), name);
  const assignee = detail(doc, "assignee");
  const where = card
    ? [t("jira.doc.jira"), doc.status, assignee && t("jira.doc.with", assignee)].filter(Boolean).join(" · ")
    : [t("conf.name"), doc.place].filter(Boolean).join(" · ");
  const title = titleNode(doc, draft, card ? "doc-ititle" : "doc-ptitle", open, proposed ? mark : null);
  return sidePanel({
    key: `jira ${doc.id}`,
    label: t(card ? "jira.doc.label" : "conf.label"),
    title: head,
    where,
    saved: doc.editable ? !drafts.has(doc.id) : undefined,
    open: { label: t(card ? "jira.doc.open" : "conf.open"), go: () => void api.jiraOpen(doc.url).catch(() => { /* Not a site of yours anymore. */ }) },
    close,
    bar: p && proposed ? proposalBar(doc, p, proposed) : changeable(doc) ? modesNode(doc, why) : undefined,
    body: [...(secret ? [spotNode(found)] : []), card ? cardBody(doc, [blocks], title) : pageBody(doc, [blocks], title, open)],
    look: card ? "jira" : "confluence",
    foot: proposed ? undefined : footNodes(doc),
  }, redraw);
}

/** Over a card or page with a credential: what and where, never the value, and "Já troquei". */
function spotNode(found: JiraAlert[]): HTMLElement {
  const [first] = found;
  const tone = found.some((a) => a.critical) ? "red" : "amber";
  const node = el("div", `doc-spot doc-spot--${tone}`);
  if (!first) return node;
  node.append(
    el("span", "jira-level", t(first.critical ? "jira.alerts.critical" : "jira.alerts.sensitive")),
    el("span", "doc-spot-text", t("jira.alerts.spot", alertWhat(first), alertSpot(first))),
    button("btn-neutral", t("jira.alerts.done"), () => markDone(first)),
  );
  return node;
}

function fieldWord(name: string): string {
  switch (name) {
    case "assignee": return t("jira.field.assignee");
    case "reporter": return t("jira.doc.reporter");
    case "priority": return t("jira.field.priority");
    case "issuetype": return t("jira.field.issuetype");
    // As Jira calls them now, the same word as a page's.
    case "labels": return t("conf.labels");
    default: return name;
  }
}

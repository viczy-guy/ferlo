/**
 * A note drawn as Obsidian shows it (20/12): what `cortex_core::notes::markdown`
 * read, block by block, with `el()` only. A [[link]] opens its note, an
 * address its page, a checkbox writes its mark.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type NoteBlock, type NoteDoc, type NoteSpan } from "../../shared/ipc";

export interface DrawHooks {
  /** A [[link]] clicked: the note it opens. */
  link: (path: string) => void;
  /** An address clicked; left out, it is only text. */
  url?: (url: string) => void;
  /** A checkbox clicked, at its line; left out, it is only shown. */
  check?: (line: number) => void;
  /** A callout folded by its ▾, at its line (`folded`: as written); left out, it stays open. */
  fold?: { shut: (line: number, folded: boolean) => boolean; toggle: (line: number) => void };
}

/** A callout's icon, as Obsidian draws its kinds. */
const CALLOUT: Record<string, string> = { note: "✎", info: "ℹ", tip: "✦", success: "✓", done: "✓", question: "?", warning: "⚠", caution: "⚠", attention: "⚠", danger: "⊘", error: "⊘", bug: "⊘", example: "≡", quote: "❝", abstract: "≡", summary: "≡", todo: "☐" };

/** A property's icon by its name or value, as Obsidian shows its kinds. */
function propIcon(name: string, values: string[]): string {
  if (/^tags?$/i.test(name)) return "#";
  if (/^alias(es)?$/i.test(name)) return "↪";
  return values.length > 0 && values.every((value) => ISO_DAY.test(value)) ? "▦" : "≡";
}
const ISO_DAY = /^(\d{4})-(\d\d)-(\d\d)$/;

/**
 * The open note's pictures, by path (21/12): drawn again (a step of an
 * agent, a block clicked in Edição), the same node comes back at its size.
 * A new node, empty until read, made the note shorter for a moment: the
 * panel lost its place and a block clicked opened far below.
 */
const pictures = new Map<string, { nodes: HTMLImageElement[]; url: string | null } | "missing">();
/** A note with more shows the rest by name: each is up to 5 MB, kept as text. */
const MAX_PICTURES = 60;
/** Read one after the other, from the top: a note full of them opens without a stall. */
let reads: Promise<void> = Promise.resolve();
/** Bumped when another note or vault opens: what was being read for the last one is dropped. */
let readTurn = 0;
/** Handed out in this draw: a picture twice in a note gets a copy. */
const handed = new Set<HTMLImageElement>();

/** Another note or vault: its pictures are not the last one's, even at the same path. */
export function forgetPictures(): void {
  pictures.clear();
  readTurn++;
}

function pictureNode(path: string, target: string, url: string | null, missing: () => HTMLElement): HTMLImageElement {
  const img = el("img", "note-image note-image--loading");
  img.alt = target;
  img.title = target;
  img.decoding = "async";
  img.addEventListener("load", () => img.classList.remove("note-image--loading"), { once: true });
  // Read but not a picture WebKit can draw (cut short): its name, as for one not there.
  img.addEventListener("error", () => {
    const kept = pictures.get(path);
    if (!img.getAttribute("src") || kept === "missing" || !kept?.nodes.includes(img)) return;
    pictures.set(path, "missing");
    for (const node of kept.nodes) node.replaceWith(missing());
  }, { once: true });
  if (url) img.src = url;
  return img;
}

function picture(path: string, target: string, missing: () => HTMLElement): HTMLElement {
  let kept = pictures.get(path);
  if (kept === "missing") return missing();
  if (!kept) {
    if (pictures.size >= MAX_PICTURES) return missing();
    const mine: { nodes: HTMLImageElement[]; url: string | null } = { nodes: [], url: null };
    kept = mine;
    pictures.set(path, mine);
    const turn = readTurn;
    reads = reads.then(() => {
      if (turn !== readTurn) return undefined;
      return api.notesImage(path).then((url) => {
        if (turn !== readTurn) return;
        mine.url = url;
        for (const node of mine.nodes) node.src = url;
      }, () => {
        if (turn !== readTurn) return;
        pictures.set(path, "missing");
        for (const node of mine.nodes) node.replaceWith(missing());
      });
    });
  }
  let node = kept.nodes.find((one) => !handed.has(one));
  if (!node) {
    node = pictureNode(path, target, kept.url, missing);
    kept.nodes.push(node);
  }
  if (handed.size === 0) queueMicrotask(() => handed.clear());
  handed.add(node);
  return node;
}

export function spans(all: NoteSpan[], hooks: DrawHooks): (HTMLElement | string)[] {
  return all.map((span) => {
    switch (span.style) {
      case "bold": return el("strong", undefined, span.text);
      case "italic": return el("em", undefined, span.text);
      case "code": return el("code", undefined, span.text);
      case "mark": return el("mark", undefined, span.text);
      case "strike": return el("s", undefined, span.text);
      case "tag": return el("span", "note-tag", span.text);
      case "link": {
        const to = span.to;
        if (!to) {
          const none = el("span", "note-link note-link--none", span.text);
          none.title = t("notes.noSuchNote");
          return none;
        }
        return button("note-link", span.text, () => hooks.link(to));
      }
      case "url": {
        const { to } = span;
        const open = hooks.url;
        if (!to || !open) return span.text;
        const go = button("note-url", span.text, () => open(to));
        go.title = to;
        return go;
      }
      default: return span.text;
    }
  });
}

/** The properties at the top (front matter), as Obsidian lists them: tags as #tags, a day as dd/mm/yyyy. */
export function props(doc: NoteDoc): HTMLElement | null {
  if (doc.props.length === 0) return null;
  const node = el("div", "note-props");
  node.append(el("div", "note-props-head", t("notes.props")));
  for (const prop of doc.props) {
    const line = el("div", "note-prop");
    const values = el("span", "note-prop-values");
    const tags = /^tags?$/i.test(prop.name);
    const pills = tags || /^alias(es)?$/i.test(prop.name);
    if (pills) for (const value of prop.values) values.append(el("span", tags ? "note-tag" : "note-chip", tags ? `#${value.replace(/^#/, "")}` : value));
    else values.append(prop.values.map((value) => value.replace(ISO_DAY, "$3/$2/$1")).join(", "));
    const name = el("span", "note-prop-name");
    name.append(el("i", undefined, propIcon(prop.name, prop.values)), prop.name);
    line.append(name, values);
    node.append(line);
  }
  return node;
}

export function block(shown: NoteBlock, from: number, hooks: DrawHooks): HTMLElement {
  switch (shown.kind) {
    case "heading": {
      const level = Math.min(Math.max(shown.level, 1), 6) as 1 | 2 | 3 | 4 | 5 | 6;
      const node = el(`h${level}`, "note-h");
      node.append(...spans(shown.spans, hooks));
      return node;
    }
    case "item": {
      const node = el("div", `note-item${shown.task ? " note-item--done" : ""}`);
      node.style.setProperty("--depth", String(shown.depth));
      if (shown.task !== null) {
        const check = hooks.check;
        const box = button(`note-check${shown.task ? " on" : ""}`, shown.task ? "✓" : "", () => check?.(from));
        box.setAttribute("role", "checkbox");
        box.setAttribute("aria-checked", String(shown.task));
        box.setAttribute("aria-label", t("notes.check"));
        box.disabled = !check;
        node.append(box);
      } else node.append(el("span", "note-mark", shown.number ?? "•"));
      const text = el("span", "note-item-text");
      text.append(...spans(shown.spans, hooks));
      node.append(text);
      return node;
    }
    case "quote": {
      const kind = shown.callout?.toLowerCase().replace(/[^a-z-]/g, "") ?? "";
      const node = el("blockquote", `note-quote${shown.callout !== null ? ` note-callout note-callout--${kind}` : ""}`);
      if (shown.callout !== null) {
        const fold = hooks.fold;
        const shut = fold?.shut(from, shown.folded) ?? false;
        const title = el("b");
        title.append(...(shown.title.length > 0 ? spans(shown.title, hooks) : [kind.charAt(0).toUpperCase() + kind.slice(1)]));
        const head = fold ? button("note-callout-title", "", () => fold.toggle(from)) : el("div", "note-callout-title");
        head.append(el("span", "note-callout-icon", CALLOUT[kind] ?? CALLOUT.note ?? ""), title, el("span", "note-callout-caret", shut ? "▸" : "▾"));
        if (fold) head.setAttribute("aria-expanded", String(!shut));
        node.append(head);
        if (shut) return node;
      }
      for (const line of shown.lines) {
        const p = el("p");
        p.append(...spans(line, hooks));
        node.append(p);
      }
      return node;
    }
    case "code": {
      const node = el("pre", "note-code");
      if (shown.lang) node.dataset.lang = shown.lang;
      node.append(el("code", undefined, shown.text));
      return node;
    }
    case "table": {
      const wrap = el("div", "note-table");
      const table = el("table");
      shown.rows.forEach((cells, at) => {
        const tr = el("tr");
        for (const cell of cells) {
          const td = el(at === 0 ? "th" : "td");
          td.append(...spans(cell, hooks));
          tr.append(td);
        }
        table.append(tr);
      });
      wrap.append(table);
      return wrap;
    }
    case "rule": return el("hr", "note-rule");
    case "embed": {
      const to = shown.to;
      return to ? button("note-embed", `↳ ${shown.target}`, () => hooks.link(to)) : el("p", "note-embed note-link--none", `↳ ${shown.target}`);
    }
    case "image": {
      // As in Obsidian (21/12): the picture itself; one the vault has not, its name.
      const missing = (): HTMLElement => el("p", "note-embed note-link--none", `↳ ${shown.target}`);
      if (shown.to === null) return missing();
      return picture(shown.to, shown.target, missing);
    }
    default: {
      const node = el("p", "note-p");
      node.append(...spans(shown.spans, hooks));
      return node;
    }
  }
}

/** The whole note, read. */
export function drawDoc(doc: NoteDoc, hooks: DrawHooks): HTMLElement[] {
  const top = props(doc);
  return [...(top ? [top] : []), ...doc.blocks.map((shown) => {
    const node = block(shown.block, shown.from, hooks);
    // Where it starts in the note: a line is brought into sight by it (21/12).
    node.dataset.from = String(shown.from);
    return node;
  })];
}

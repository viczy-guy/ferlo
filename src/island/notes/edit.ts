import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type NoteBlock, type NoteDoc, type NoteView } from "../../shared/ipc";
import { focusOnDraw, keepFocus } from "../history/history";
import { dropField, fillField, textField } from "../notices/field";
import { panelSaved } from "../panel/panel";
import { botItems } from "./bot";
import { block as drawBlock, props as drawProps } from "./markdown";
import { drafts, EDIT, errorWords, hooks, loadNotes, MARKS, type NoteActions, openNote, redraw, RENDER_MS, settled } from "./notes";
import { state } from "./state";
import { hueOf } from "./list";

// ---------------------------------------------------------------------------
// The panel

export const draftOf = (note: NoteView) => drafts.get(note.path);
export const dirty = (note: NoteView): boolean => {
  const draft = draftOf(note);
  return draft !== undefined && draft.text !== note.text;
};

/** Edição: a draft from what was read (one line break kind: the field has only one). */
export function startEditing(note: NoteView): void {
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
  if (!state.open) return;
  const draft = draftOf(state.open);
  if (!draft) return;
  dropField(EDIT);
  state.editing = { from, to };
  const text = draft.text.split("\n").slice(from, to + 1).join("\n");
  const field = fieldFor(state.open.path, text);
  fillField(EDIT, text, caret === "start" ? 0 : text.length);
  redraw();
  // The field opens where you clicked (21/12), not where the panel's scroll puts it.
  const scroller = at === undefined ? null : field.closest<HTMLElement>(".panel-body");
  if (scroller && at !== undefined && field.isConnected) scroller.scrollTop += field.getBoundingClientRect().top - at;
}

/** Out of the block: drawn again; `focus`, the keys back to it. */
export function leaveBlock(focus: boolean): void {
  if (!state.editing) return;
  const was = state.editing;
  state.editing = null;
  dropField(EDIT);
  if (focus) focusOnDraw(`note block ${was.from}`);
  if (state.open) void renderDraft(state.open.path);
  redraw();
}

/** ↑ at the first line, ↓ at the last: the block before or after, once drawn anew. */
async function moveBlock(down: boolean): Promise<void> {
  if (!state.open || !state.editing) return;
  const path = state.open.path;
  const { from, to } = state.editing;
  state.editing = null;
  dropField(EDIT);
  await renderDraft(path);
  const draft = drafts.get(path);
  if (!draft || state.open?.path !== path) return;
  const ranges = blockRanges(draft.doc);
  const next = down ? ranges.find((range) => range.from > to) : ranges.filter((range) => range.to < from).at(-1);
  if (next) startBlock(next.from, next.to, down ? "start" : "end");
  else startBlock(from, to, down ? "end" : "start");
}

/** An H1 that is only the note's name: Obsidian shows the name above the text instead. */
const isName = (block: NoteBlock, title: string): boolean => block.kind === "heading" && block.level === 1 && block.spans.map((span) => span.text).join("").trim() === title;
export const named = (doc: NoteDoc, title: string): NoteDoc => ({ ...doc, blocks: doc.blocks.filter(({ block }) => !isName(block, title)) });

const blockRanges = (doc: NoteDoc): { from: number; to: number }[] => [
  ...(doc.props_to !== null ? [{ from: 0, to: doc.props_to }] : []),
  ...doc.blocks.map(({ from, to }) => ({ from, to })),
];

function written(path: string, value: string): void {
  const draft = drafts.get(path);
  if (!draft || !state.editing) return;
  const lines = draft.text.split("\n");
  const next = value.split("\n");
  lines.splice(state.editing.from, state.editing.to - state.editing.from + 1, ...next);
  state.editing.to = state.editing.from + next.length - 1;
  draft.text = lines.join("\n");
  panelSaved(state.open ? !dirty(state.open) : true);
  window.clearTimeout(state.renderTimer);
  state.renderTimer = window.setTimeout(() => void renderDraft(path), RENDER_MS);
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
export async function save(): Promise<void> {
  if (!state.open || state.working) return;
  const note = state.open;
  const draft = draftOf(note);
  if (!draft || draft.text === note.text) return;
  state.working = true;
  window.clearTimeout(state.renderTimer);
  const text = draft.text;
  try {
    const now = await api.notesSave(note.path, text, draft.stamp);
    if (drafts.get(note.path)?.text === text) drafts.delete(note.path);
    else drafts.set(note.path, { ...draft, stamp: now.stamp });
    if (state.open?.path === note.path) {
      state.open = now;
      // Still in Edição: writing goes on from what was saved.
      if (state.mode === "edit") startEditing(now);
    }
    state.conflict = null;
    state.problem = null;
    panelSaved(true);
    void loadNotes();
  } catch (why) {
    if (String(why) === "changed") state.conflict = note.path;
    else state.problem = errorWords(String(why));
  }
  state.working = false;
  redraw();
}

/** The note as it is on disk now; what was written goes (after "Copiar a minha", if you want it). */
export function reload(): void {
  if (!state.open) return;
  const path = state.open.path;
  drafts.delete(path);
  state.editing = null;
  dropField(EDIT);
  state.conflict = null;
  void openNote(path, true, undefined, true);
}

export function discard(actions: NoteActions): void {
  if (!state.open) return;
  const draft = draftOf(state.open);
  const path = state.open.path;
  state.editing = null;
  dropField(EDIT);
  drafts.delete(path);
  state.mode = "read";
  if (draft) {
    actions.toast(t("notes.discarded"), () => {
      drafts.set(path, draft);
      if (state.open?.path === path) state.mode = "edit";
      actions.redraw();
    });
  }
  actions.redraw();
}

export function check(note: NoteView, line: number): void {
  if (state.working) return;
  state.working = true;
  void api.notesCheck(note.path, line, note.stamp).then((now) => {
    if (state.open?.path === note.path) state.open = now;
  }, (why: unknown) => {
    if (String(why) === "changed") state.conflict = note.path;
    else state.problem = errorWords(String(why));
  }).finally(() => {
    state.working = false;
    redraw();
  });
}

export function editBody(note: NoteView): HTMLElement[] {
  const draft = draftOf(note);
  if (!draft) return [];
  const out: HTMLElement[] = [];
  let placed = false;
  const editor = (): HTMLElement => {
    placed = true;
    const lines = draft.text.split("\n").slice(state.editing!.from, state.editing!.to + 1).join("\n");
    return fieldFor(note.path, lines);
  };
  const ranges = blockRanges(draft.doc);
  const top = drawProps(draft.doc);
  ranges.forEach((range, i) => {
    const inside = state.editing && range.from >= state.editing.from && range.to <= state.editing.to;
    if (state.editing && !placed && (inside || range.from > state.editing.to)) out.push(editor());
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
  if (state.editing && !placed) out.push(editor());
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
export function toolbar(note: NoteView): HTMLElement[] {
  const bar = el("div", "note-tools");
  bar.setAttribute("role", "toolbar");
  for (const [label, before, after, name] of MARKS) {
    const mark = button("note-tool", label, () => {
      if (!state.editing) writeAtEnd(note);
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

export function proposalOf(note: NoteView) {
  if (state.proposal === null || settled.has(state.proposal)) return null;
  const item = botItems().find((one) => one.id === state.proposal);
  return item?.change && item.change.path === note.path ? item.change : null;
}

export function diffBody(change: NonNullable<ReturnType<typeof proposalOf>>): HTMLElement[] {
  const node = el("div", "note-diff");
  for (const line of change.diff) {
    const row = el("div", `note-diff-line note-diff-line--${line.change}`);
    row.append(el("span", "note-diff-mark", line.change === "added" ? "+" : line.change === "removed" ? "−" : " "), el("span", undefined, line.text || " "));
    node.append(row);
  }
  return [node];
}


/** "Menções vinculadas": the notes that link here, each with its folder's dot. */
export function backlinks(note: NoteView): HTMLElement {
  const node = el("div", "note-backlinks");
  node.append(el("div", "note-backlinks-head", `${t("notes.backlinks")} · ${note.backlinks.length}`));
  for (const from of note.backlinks) {
    const go = keepFocus(button("note-backlink", "", () => void openNote(from.path, true)), `note back ${from.path}`);
    go.append(el("span", `note-dot note-dot--${hueOf(from.folder)}`), el("span", undefined, from.title), el("small", undefined, from.folder));
    node.append(go);
  }
  return node;
}

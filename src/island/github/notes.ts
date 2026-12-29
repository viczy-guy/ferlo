/**
 * What you say on lines of a pull request's changed files (#324): each one
 * under its line, kept with the review it goes in, which is what sends it
 * (`approve.ts`).
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { ReviewNote } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { fieldText, textField } from "../notices/field";
import { MAC } from "../window/fit";
import { face } from "./faces";

export interface LineNote extends ReviewNote {
  /** The file's path as it may be shown, and its mark when you wrote: another now, and the line may be another. */
  name: string;
  mark: string;
  /** Its field is open; `text`, what it said before, "" for a new one. */
  writing: boolean;
  /** Its field takes the keys once drawn: your click opened it. */
  focus: boolean;
}

/** The notes of the review under way, as its account. */
export interface LineNotes {
  login: string;
  /** What tells its fields from another review's. */
  key: string;
  all: readonly LineNote[];
  /** On its way to GitHub: nothing changes. */
  sending: boolean;
  /** Opens the field of a line, with the note it has. */
  write: (at: Pick<LineNote, "path" | "side" | "line" | "name" | "mark">) => void;
  put: (note: LineNote) => void;
  /** As it was before its field opened; a new one goes. */
  cancel: (note: LineNote) => void;
  drop: (note: LineNote) => void;
}

/** What it says now, put or not. */
export const noteWords = (key: string, note: LineNote): string => (note.writing ? fieldText(noteField(key, note)) : note.text);

/** As Rust checks the words (`ferlo_core::suggestion::MAX_TEXT`). */
const MAX_WORDS = 2000;

export const noteField = (key: string, { path, side, line }: Pick<LineNote, "path" | "side" | "line">): string => `note:${key} ${side} ${line} ${path}`;

export function noteNode(note: LineNote, notes: LineNotes): HTMLElement {
  const key = noteField(notes.key, note);
  const node = el("div", "gh-linenote");
  const box = el("div", "gh-card");
  const act = (className: string, words: string, does: (note: LineNote) => void): HTMLButtonElement => {
    const one = keepFocus(button(className, words, () => does(note)), `${words} ${key}`);
    one.disabled = notes.sending;
    return one;
  };
  if (!note.writing) {
    const head = el("div", "gh-cardhead");
    head.append(el("b", undefined, notes.login), el("span", "gh-tag", t("gh.withReview")), el("span", "gh-grow"), act("btn-text", t("ag.edit"), notes.write), act("btn-text", t("rules.remove"), notes.drop));
    box.append(head, el("p", undefined, note.text));
    node.append(face(notes.login, "box-face"), box);
    return node;
  }
  const put = act("btn-allow", t("gh.put"), notes.put);
  const empty = (): boolean => fieldText(key).trim() === "";
  const field = textField(key, {
    placeholder: t("gh.sayLine"),
    label: t("gh.onLine", note.line),
    max: MAX_WORDS,
    value: note.text,
    onInput: () => {
      put.disabled = empty();
    },
    onSubmit: () => {
      if (!empty()) notes.put(note);
    },
    // With new words in it, only the keys leave it.
    onEscape: () => (fieldText(key) === note.text ? notes.cancel(note) : field.blur()),
  }, note.focus);
  if (note.focus) requestAnimationFrame(() => node.scrollIntoView({ block: "nearest" }));
  note.focus = false;
  put.disabled = empty();
  put.title = t("reply.send", MAC);
  const foot = el("div", "gh-row gh-end");
  foot.append(act("btn-neutral", t("common.cancel"), notes.cancel), put);
  box.append(field, foot);
  node.append(box);
  return node;
}

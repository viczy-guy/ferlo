/**
 * Your edit of a file (25/12): the whole file as it is now, nothing of what
 * went, a green mark by the lines that are new. What you type is a plain
 * text field's, over the same lines in colors.
 */

import { el } from "../../shared/dom";
import { tint } from "../history/code";
import { columns, sameEnds } from "./lines";

export interface Editor {
  node: HTMLElement;
  pen: HTMLTextAreaElement;
}

/** `fresh`: the lines, from 1, new since the last commit. */
export function editor(text: string, fresh: ReadonlySet<number>, label: string, on: { typed: () => void; save: () => void; leave: () => void }): Editor {
  const node = el("div", "code-edit");
  node.dataset.scroll = "code edit";
  const pane = el("div", "code-edit-pane");
  const page = el("div", "code-edit-page");
  page.setAttribute("aria-hidden", "true");
  const pen = document.createElement("textarea");
  pen.className = "code-pen";
  pen.wrap = "off";
  pen.spellcheck = false;
  pen.autocapitalize = "off";
  pen.setAttribute("autocorrect", "off");
  pen.setAttribute("aria-label", label);
  pen.value = text;
  let shown = text.split("\n");
  // One by one: a call takes only so many arguments.
  shown.forEach((line, i) => page.append(row(line, fresh.has(i + 1))));
  const numbers = el("div", "code-edit-numbers");
  numbers.setAttribute("aria-hidden", "true");
  const measure = (): void => {
    // The lines out of sight are not laid out: how wide they are is worked out.
    pane.style.setProperty("--wide", String(shown.reduce((most, line) => Math.max(most, columns(line)), 0)));
    numbers.textContent = shown.map((_, i) => i + 1).join("\n");
  };
  measure();
  // Only the lines typed in are drawn anew.
  const paint = (): void => {
    const lines = pen.value.split("\n");
    const { head, tail } = sameEnds(shown, lines);
    const as = lines.length === shown.length;
    const next = page.children[shown.length - tail] ?? null;
    for (let n = shown.length - tail - head; n > 0; n--) page.children[head]?.remove();
    for (const line of lines.slice(head, lines.length - tail)) page.insertBefore(row(line, true), next);
    shown = lines;
    if (as) pane.style.setProperty("--wide", String(Math.max(Number(pane.style.getPropertyValue("--wide")), ...lines.slice(head, lines.length - tail).map(columns))));
    else measure();
  };
  pen.addEventListener("input", () => {
    paint();
    on.typed();
  });
  const step = shown.some((line) => line.startsWith("\t")) ? "\t" : "  ";
  pen.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (event.key === "s" && (event.metaKey || event.ctrlKey)) on.save();
    // By the browser's own way of typing, so its undo knows it.
    else if (event.key === "Tab" && !event.shiftKey) document.execCommand("insertText", false, step);
    else if (event.key === "Escape") on.leave();
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  pane.append(numbers, page, pen);
  node.append(pane);
  return { node, pen };
}

function row(line: string, fresh: boolean): HTMLElement {
  const node = el("div", `code-edit-line${fresh ? " code-edit-line--new" : ""}`);
  node.append(...tint(line));
  if (!line) node.append(" ");
  return node;
}

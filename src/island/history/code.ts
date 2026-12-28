/**
 * Code in a conversation (25/12): a change's lines with their numbers and
 * what changed inside each, in light colors by a rule per line.
 */

import { el } from "../../shared/dom";
import type { HistoryHunk } from "../../shared/ipc";

// shortcut: one rule per line for every language; a comment or a text over many lines is not known. A real highlighter if it ever misleads.
const PARTS = /(\/\/.*|\/\*.*|^\s*#.*)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`)|\b(resource|variable|module|output|import|export|from|const|let|var|function|return|new|void|string|number|boolean|if|else|for|while|switch|case|break|continue|try|catch|throw|class|interface|extends|type|enum|async|await|fn|pub|use|struct|impl|match|mut|def|self|in|of|true|false|null|None)\b|\b(\d[\d_.]*)\b|\b([a-zA-Z_]\w*)(?=\()/g;
const KINDS = ["note", "string", "word", "number", "call"] as const;
/** A longer line stays plain. */
const MAX_TINT = 500;

/** A line in its colors. */
export function tint(line: string): (HTMLElement | string)[] {
  if (line.length > MAX_TINT) return [line];
  const out: (HTMLElement | string)[] = [];
  let at = 0;
  for (const found of line.matchAll(PARTS)) {
    if (found.index > at) out.push(line.slice(at, found.index));
    out.push(el("i", `code-${KINDS[found.slice(1).findIndex((part) => part !== undefined)] ?? "note"}`, found[0]));
    at = found.index + found[0].length;
  }
  if (at < line.length) out.push(line.slice(at));
  return out;
}

/** The line this one replaced, or was replaced by: the same place in as many lines out as in. */
function twin(lines: readonly string[], i: number): string | null {
  const sign = lines[i]?.[0];
  if (sign !== "+" && sign !== "-") return null;
  let from = i;
  while (lines[from - 1]?.[0] === sign) from--;
  let to = i;
  while (lines[to + 1]?.[0] === sign) to++;
  const many = to - from + 1;
  const start = sign === "-" ? to + 1 : from - many;
  const other = sign === "-" ? "+" : "-";
  for (let n = 0; n < many; n++) if (lines[start + n]?.[0] !== other) return null;
  if (lines[sign === "-" ? start + many : start - 1]?.[0] === other) return null;
  return lines[start + i - from]?.slice(1) ?? null;
}

/** A changed line, what is different from its twin marked. */
function inside(text: string, other: string | null): (HTMLElement | string)[] {
  if (other === null || other === text) return tint(text);
  const most = Math.min(text.length, other.length);
  let head = 0;
  while (head < most && text[head] === other[head]) head++;
  let tail = 0;
  while (tail < most - head && text.at(-1 - tail) === other.at(-1 - tail)) tail++;
  // Hardly anything in common: the whole line is the change.
  if (head + tail < text.length / 3 || head + tail === text.length) return tint(text);
  return [...tint(text.slice(0, head)), el("mark", undefined, text.slice(head, text.length - tail)), ...tint(text.slice(text.length - tail))];
}

/** The words of a change's line `i`, in their colors, what changed inside it marked. */
export function codeText(lines: readonly string[], i: number): HTMLElement {
  const text = el("span", "code-text");
  text.append(...inside(lines[i]?.slice(1) ?? "", twin(lines, i)));
  return text;
}

/** A change's lines, one number each: where it is now, or was. */
export function codeLines(hunks: readonly HistoryHunk[]): HTMLElement[] {
  return hunks.flatMap(({ old, new: now, lines }, nth) => {
    const known = old > 0 || now > 0;
    let was = old;
    let is = now;
    const out = lines.map((line, i) => {
      const sign = line[0] === "+" || line[0] === "-" ? line[0] : " ";
      const node = el("div", `code-line${sign === "+" ? " code-line--in" : sign === "-" ? " code-line--out" : ""}`);
      const number = sign === "-" ? was++ : is++;
      if (sign === " ") was++;
      node.append(el("i", "code-no", known ? String(number) : ""), el("i", "code-sign", sign === "-" ? "−" : sign), codeText(lines, i));
      return node;
    });
    return nth > 0 ? [el("div", "code-gap", "⋯"), ...out] : out;
  });
}

/** "src/shop/" and "cart.ts". */
export function fileParts(path: string): { dir: string; name: string } {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1;
  return { dir: path.slice(0, cut), name: path.slice(cut) };
}

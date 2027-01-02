/**
 * What you wrote with your own hands in a field, and what was put there for
 * you or pasted (a reviewer's points, a guide's opening, an answer's words, a
 * file's path): only the first may ask for a pull request (`requests_start`'s
 * `typed`). In doubt a line is not yours: the agent then asks.
 */

import type { Attached } from "../../shared/ipc";

/** The lines put in each field, by the field. */
const given = new Map<string, Set<string>>();
/** What you wrote of each request sent in this run, and its files, by its id: put back in a field, it is still yours. */
const wrote = new Map<string, { typed: string; files: Attached[] }>();
/** As many words in a row as in a line put there: it is that line, changed. */
const RUN = 3;

const linesOf = (text: string): string[] => text.split("\n").map((line) => line.trim()).filter(Boolean);
const wordsOf = (text: string): string[] => text.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const spaced = (words: readonly string[]): string => ` ${words.join(" ")} `;

/** `text` was put in `field`; `yours`, the part of it you had written elsewhere. */
export function putIn(field: string, text: string, yours = ""): void {
  const own = new Set(linesOf(yours));
  const lines = given.get(field) ?? new Set();
  for (const line of linesOf(text)) if (!own.has(line)) lines.add(line);
  given.set(field, lines);
}

/** `line` without `piece`, where it stands as words of its own. */
function without(line: string, piece: string): string {
  let out = line;
  for (let at = out.indexOf(piece); at >= 0; at = out.indexOf(piece, at + 1)) {
    const around = `${out[at - 1] ?? " "}${out[at + piece.length] ?? " "}`;
    if (!/[\p{L}\p{N}]/u.test(around)) out = `${out.slice(0, at)} ${out.slice(at + piece.length)}`;
  }
  return out;
}

/** Of `text`, sent from `field`, what you wrote. */
export function typedIn(field: string, text: string): string {
  const lines = given.get(field);
  if (!lines) return text;
  const pieces = [...lines].sort((a, b) => b.length - a.length);
  const put = pieces.map((piece) => spaced(wordsOf(piece)));
  return text.split("\n").flatMap((line) => {
    if (!line.trim()) return [""];
    const rest = pieces.reduce(without, line).trim();
    const words = wordsOf(rest);
    const theirs = (some: readonly string[]): boolean => some.length > 0 && put.some((piece) => piece.includes(spaced(some)));
    const changed = words.some((_, i) => i + RUN <= words.length && theirs(words.slice(i, i + RUN)));
    return !rest || changed || theirs(words) ? [] : [rest];
  }).join("\n");
}

/** The field is empty again. */
export const emptied = (field: string): boolean => given.delete(field);

export const wroteIt = (request: string, typed: string, files: Attached[]): unknown => wrote.set(request, { typed, files });
export const wroteOf = (request: string): { typed: string; files: Attached[] } => wrote.get(request) ?? { typed: "", files: [] };

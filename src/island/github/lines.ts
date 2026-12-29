/**
 * A change's lines, each with its number before and after; and the same side
 * by side, what went out beside what came in. Pure: `check-reviews`.
 */

import type { HistoryHunk } from "../../shared/ipc";

export interface Line {
  sign: "+" | "-" | " ";
  /** Its number before, and after; none where it was not, or for the diff's own words. */
  was: number | null;
  is: number | null;
  /** Its place in the hunk. */
  at: number;
}

export function numbered({ old, new: now, lines }: HistoryHunk): Line[] {
  let was = old;
  let is = now;
  return lines.map((line, at) => {
    switch (line[0]) {
      case "+":
        return { sign: "+", was: null, is: is++, at };
      case "-":
        return { sign: "-", was: was++, is: null, at };
      // "\ No newline at end of file".
      case "\\":
        return { sign: " ", was: null, is: null, at };
      default:
        return { sign: " ", was: was++, is: is++, at };
    }
  });
}

/** Where a comment on it goes: as it was, for one taken out; none on the diff's own words. */
export function placeOf({ sign, was, is }: Line): { side: "was" | "is"; line: number } | null {
  if (sign === "-") return was === null ? null : { side: "was", line: was };
  return is === null ? null : { side: "is", line: is };
}

/** What went out at the left, what came in at the right, line by line; what stayed at both. */
export function paired(lines: readonly Line[]): [Line | null, Line | null][] {
  const out: [Line | null, Line | null][] = [];
  for (let i = 0; i < lines.length;) {
    const line = lines[i]!;
    if (line.sign === " ") {
      out.push([line, line]);
      i++;
      continue;
    }
    const gone: Line[] = [];
    const come: Line[] = [];
    while (lines[i]?.sign === "-") gone.push(lines[i++]!);
    while (lines[i]?.sign === "+") come.push(lines[i++]!);
    for (let n = 0; n < Math.max(gone.length, come.length); n++) out.push([gone[n] ?? null, come[n] ?? null]);
  }
  return out;
}

/** "@@ -8,5 +8,6 @@", as Git writes it. */
export function hunkTitle(hunk: HistoryHunk): string {
  const lines = numbered(hunk);
  const count = (side: "was" | "is"): number => lines.filter((line) => line[side] !== null).length;
  return `@@ -${hunk.old},${count("was")} +${hunk.new},${count("is")} @@`;
}

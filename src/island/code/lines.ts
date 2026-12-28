/** What the code beside a conversation works out from lines: no page here, so `scripts/check-code.mjs` runs it. */

/** A path of the conversation's own folder: only one of those opens. */
export const isHere = (path: string): boolean => path !== "" && !/^(?:[/\\~]|[A-Za-z]:)/.test(path);

/** The lines a change put in, by their number in the file as it is now. */
export function freshLines(hunks: readonly { new: number; lines: readonly string[] }[]): Set<number> {
  const fresh = new Set<number>();
  for (const { new: from, lines } of hunks) {
    let n = from;
    for (const line of lines) {
      if (line.startsWith("-")) continue;
      if (line.startsWith("+")) fresh.add(n);
      n++;
    }
  }
  return fresh;
}

/** How many columns a line takes, at most: a tab is two, and so is a wide letter or an emoji. */
export const columns = (line: string): number => line.length + (line.match(/[\t\u1100-\uffff]/g)?.length ?? 0);

/** How many lines are the same at the start and at the end: what is between them is drawn anew. */
export function sameEnds(was: readonly string[], now: readonly string[]): { head: number; tail: number } {
  const most = Math.min(was.length, now.length);
  let head = 0;
  while (head < most && now[head] === was[head]) head++;
  let tail = 0;
  while (tail < most - head && now.at(-1 - tail) === was.at(-1 - tail)) tail++;
  return { head, tail };
}

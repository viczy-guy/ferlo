/**
 * What of a pull request you saw: each file by its mark, which a new commit
 * changes only on the files it changes. Approve… waits for all of them, and
 * Rust checks the same (`ferlo_core::review::whole`). Pure: `check-reviews`.
 */

import type { PullFile, PullWhole } from "../../shared/ipc";

/** One of its files, or all of the ones past those Ferlo reads, together. */
export interface Piece {
  /** Its whole path, never shown; "" for the ones together. */
  path: string;
  mark: string;
  /** How many files it is. */
  count: number;
  /** All of it shows here: opened, it is seen. Else GitHub shows it. */
  here: boolean;
  file?: PullFile;
}

export function pieces({ files, rest }: Pick<PullWhole, "files" | "rest">): Piece[] {
  const all: Piece[] = files.map((file) => ({ path: file.key, mark: file.mark, count: 1, here: file.whole, file }));
  if (rest) all.push({ path: "", mark: rest.mark, count: rest.count, here: false });
  return all;
}

export const filesOf = (all: readonly Piece[]): number => all.reduce((n, { count }) => n + count, 0);

/** How many files are left to see. */
export const left = (all: readonly Piece[], seen: ReadonlySet<string>): number => filesOf(all.filter(({ mark }) => !seen.has(mark)));

/** Where "Next file" leads from `at`: the next one not seen, round to the first; all seen, the one below; none at the end. */
export function nextPiece(all: readonly Piece[], at: Piece | undefined, seen: ReadonlySet<string>): Piece | undefined {
  const from = at ? all.indexOf(at) + 1 : 0;
  const after = all.slice(from);
  return [...after, ...all.slice(0, from)].find((piece) => piece !== at && !seen.has(piece.mark)) ?? after[0];
}

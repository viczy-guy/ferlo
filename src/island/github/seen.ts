/**
 * What of a pull request you saw: each file by its mark, which a new commit
 * changes only on the files it changes. Approve waits for all of them, and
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
  /** All of it shows here, to be marked as seen. Else GitHub shows it. */
  here: boolean;
  file?: PullFile;
}

/** The files you marked, by path: the mark each had then. */
export type Seen = Map<string, string>;

export function pieces({ files, rest }: Pick<PullWhole, "files" | "rest">): Piece[] {
  const all: Piece[] = files.map((file) => ({ path: file.key, mark: file.mark, count: 1, here: file.whole, file }));
  if (rest) all.push({ path: "", mark: rest.mark, count: rest.count, here: false });
  return all;
}

export const filesOf = (all: readonly Piece[]): number => all.reduce((n, { count }) => n + count, 0);

/** Seen as it is now; "changed", as it was before a commit changed it. */
export function saw(seen: Seen, { path, mark }: Piece): boolean | "changed" {
  const was = seen.get(path);
  return was === mark || (was !== undefined && "changed");
}

/** How many files are left to see. */
export const left = (all: readonly Piece[], seen: Seen): number => filesOf(all.filter((piece) => saw(seen, piece) !== true));

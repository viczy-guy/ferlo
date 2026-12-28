/** A conversation's folder as a tree of its files' paths: no page here, so `scripts/check-code.mjs` runs it. */

export interface Folder {
  dirs: Map<string, Folder>;
  files: string[];
}

/** A line of the column: a folder ("infra/aws/" with its names in `label`), or a file. */
export type Row =
  | { kind: "dir"; path: string; label: string[]; deep: number; on: boolean }
  | { kind: "file"; path: string; name: string; deep: number };

/** Lines drawn, at most: past it, the search finds the rest. */
export const MOST_ROWS = 1200;

export function folderOf(paths: Iterable<string>): Folder {
  const top: Folder = { dirs: new Map(), files: [] };
  for (const path of paths) {
    const names = path.split("/");
    const name = names.pop() ?? "";
    let at = top;
    for (const dir of names) {
      let next = at.dirs.get(dir);
      if (!next) at.dirs.set(dir, (next = { dirs: new Map(), files: [] }));
      at = next;
    }
    at.files.push(name);
  }
  return top;
}

/** The folders a path is in, from the top: "a/", "a/b/". */
export const foldersTo = (path: string): string[] => [...path.matchAll(/\//g)].map(({ index }) => path.slice(0, index + 1));

const order = new Intl.Collator(undefined, { numeric: true });

/** What the column shows with the folders `open`: folders first, by name; one that holds only another is one line with it. */
export function rowsOf(top: Folder, open: ReadonlySet<string>): Row[] {
  const rows: Row[] = [];
  const level = (folder: Folder, at: string, deep: number): void => {
    for (const name of [...folder.dirs.keys()].sort(order.compare)) {
      if (rows.length >= MOST_ROWS) return;
      let inner = folder.dirs.get(name);
      if (!inner) continue;
      const label = [name];
      while (inner.files.length === 0 && inner.dirs.size === 1) {
        for (const [next, only] of inner.dirs) {
          label.push(next);
          inner = only;
        }
      }
      const path = `${at}${label.join("/")}/`;
      const on = open.has(path);
      rows.push({ kind: "dir", path, label, deep, on });
      if (on) level(inner, path, deep + 1);
    }
    for (const name of [...folder.files].sort(order.compare)) {
      if (rows.length >= MOST_ROWS) return;
      rows.push({ kind: "file", path: at + name, name, deep });
    }
  };
  level(top, "", 0);
  return rows;
}

/** The files with `word` in their path, those with it in their name first. */
export function found(paths: Iterable<string>, word: string): string[] {
  const seek = word.toLowerCase();
  const [named, placed]: [string[], string[]] = [[], []];
  for (const path of paths) {
    const at = path.toLowerCase().lastIndexOf(seek);
    if (at >= 0) (at > path.lastIndexOf("/") ? named : placed).push(path);
  }
  return [...named, ...placed];
}

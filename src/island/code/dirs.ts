/**
 * The project's folders, to the left of the code (25/12): every file but
 * those Git ignores, read once as it opens; what Git says changed since then
 * is in its colors, and new files come with it. Nothing watches the folder.
 */

import { button, el, shape } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { FolderFile, FolderLook } from "../../shared/ipc";
import { fileParts } from "../history/code";
import { morph } from "../history/morph";
import { folderOf, foldersTo, found, MOST_ROWS, rowsOf, type Folder } from "./tree";

/** What the column is drawn from. */
export interface Now {
  /** The folder's own name. */
  name: string;
  /** The file open beside it. */
  path: string;
  tree: { files: readonly string[]; more: number } | null;
  /** Why there is none, in words. */
  failed: string | null;
  look: FolderLook | null;
}

export interface Dirs {
  node: HTMLElement;
  draw: (now: Now) => void;
}

/** Files a search shows, at most. */
const FOUND = 200;

/** What a file is, by its ending: a sign and its color (code.css). */
const KINDS: Record<string, [string, string]> = {
  ts: ["TS", "call"], tsx: ["TS", "call"], js: ["JS", "number"], jsx: ["JS", "number"], mjs: ["JS", "number"], json: ["{}", "number"],
  yml: ["Y", "word"], yaml: ["Y", "word"], toml: ["T", "word"], tf: ["TF", "word"], md: ["M", "note"], css: ["#", "call"], html: ["<>", "number"],
  rs: ["RS", "number"], py: ["PY", "string"], sh: ["$", "string"], sql: ["SQ", "string"], go: ["GO", "call"], java: ["J", "number"],
};

const drawing = (on: boolean): SVGElement => shape("svg", { viewBox: "0 0 16 16", "aria-hidden": "true", class: "dirs-folder" }, shape("path", { d: on ? "M1.5 3.5h4l1.5 1.5h6.5v1.5H4L1.5 12.5zM4.4 7.3h11L13 13H2z" : "M1.5 3.5h4.2L7.2 5h7.3v8h-13z" }));

export function dirsColumn(on: { open: (path: string) => void; hide: () => void; leave: () => void }): Dirs {
  const node = el("nav", "code-dirs");
  node.setAttribute("aria-label", t("code.dirs"));
  const head = el("div", "dirs-head");
  const title = el("b");
  const hide = button("panel-icon", "‹", on.hide);
  hide.title = t("code.dirsHide");
  hide.setAttribute("aria-label", hide.title);
  hide.dataset.focus = "code dirs hide";
  head.append(title, hide);
  const seek = el("input", "dirs-seek");
  seek.type = "text";
  seek.placeholder = t("code.find");
  seek.setAttribute("aria-label", t("code.findWhat"));
  seek.autocomplete = "off";
  seek.spellcheck = false;
  const list = el("div", "dirs-list");
  list.dataset.scroll = "code dirs";
  node.append(head, seek, list);

  /** The folders open: yours, and those the file open is in. */
  const opened = new Set<string>();
  let now: Now | null = null;
  let files: string[] = [];
  let top: Folder = folderOf([]);
  let changed = new Map<string, FolderFile>();
  /** The folders with something not in the next commit yet. */
  let waiting = new Set<string>();

  const file = (path: string, name: string, pad: number, dir = ""): HTMLElement => {
    const one = button(`dirs-row${path === now?.path ? " on" : ""}`, "", () => on.open(path));
    one.dataset.focus = `code dirs ${path}`;
    one.title = path;
    one.style.paddingLeft = `${pad}px`;
    const [sign, color] = KINDS[name.split(".").at(-1)?.toLowerCase() ?? ""] ?? ["·", "note"];
    const kind = el("span", `dirs-kind code-${color}`, sign);
    kind.setAttribute("aria-hidden", "true");
    const is = changed.get(path);
    const words = el("span", `dirs-name${is ? ` dirs-name--${is.state}` : ""}`, name);
    if (dir) words.append(el("small", undefined, dir));
    one.append(kind, words);
    if (is) {
      const dot = el("i", `code-dot code-dot--${is.staged}`);
      dot.title = `${t(is.state === "new" ? "code.new" : "code.edited")} · ${t(`code.staged.${is.staged}`)}`;
      one.append(dot);
    }
    return one;
  };

  const rows = (): HTMLElement[] => {
    const note = (text: string): HTMLElement => el("small", "code-group", text);
    if (now?.failed) return [note(now.failed)];
    if (!now?.tree) return [note(t("convs.readingOne"))];
    const word = seek.value.trim();
    const more = now.tree.more > 0 ? [note(t("code.treeMore", now.tree.more))] : [];
    if (word) {
      const some = found(files, word);
      return [
        ...some.slice(0, FOUND).map((path) => file(path, fileParts(path).name, 12, fileParts(path).dir)),
        ...(some.length === 0 ? [note(t("code.findNone"))] : some.length > FOUND ? [note(t("code.moreFiles", some.length - FOUND))] : []),
        ...more,
      ];
    }
    const all = rowsOf(top, opened);
    const out = all.map((row) => {
      if (row.kind === "file") return file(row.path, row.name, 26 + row.deep * 12);
      const one = button("dirs-row", "", () => {
        if (!opened.delete(row.path)) opened.add(row.path);
        paint();
      });
      one.dataset.focus = `code dirs ${row.path}`;
      one.title = row.path;
      one.setAttribute("aria-expanded", String(row.on));
      one.style.paddingLeft = `${10 + row.deep * 12}px`;
      const words = el("span", "dirs-name");
      row.label.forEach((name, i) => words.append(...(i > 0 ? [el("i", undefined, "/")] : []), name));
      one.append(el("span", "dirs-arrow", row.on ? "▾" : "▸"), drawing(row.on), words);
      if (!row.on && waiting.has(row.path)) {
        const dot = el("i", "code-dot code-dot--no");
        dot.title = t("code.dirsWaiting");
        one.append(dot);
      }
      return one;
    });
    return [...out, ...(all.length >= MOST_ROWS ? [note(t("code.treeCut"))] : []), ...(files.length === 0 ? [note(t("code.treeNone"))] : []), ...more];
  };

  const paint = (): void => {
    const fresh = list.cloneNode(false) as HTMLElement;
    fresh.append(...rows());
    morph(list, fresh, false);
  };
  seek.addEventListener("input", () => {
    paint();
    list.scrollTop = 0;
  });
  seek.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    if (!seek.value) return on.leave();
    seek.value = "";
    paint();
  });

  return {
    node,
    draw: (next) => {
      const was = now;
      now = next;
      if (was && was.path === next.path && was.tree === next.tree && was.look === next.look && was.failed === next.failed) return;
      title.textContent = next.name;
      title.title = next.name;
      if (was?.tree !== next.tree || was?.look !== next.look) {
        const said = next.look?.files ?? [];
        changed = new Map(said.map((f) => [f.path, f]));
        waiting = new Set(said.filter((f) => f.staged !== "yes").flatMap((f) => foldersTo(f.path)));
        files = [...new Set([...(next.tree?.files ?? []), ...changed.keys()])].filter((path) => changed.get(path)?.state !== "gone");
        top = folderOf(files);
      }
      // The file open is in sight, once: then the column is yours.
      const seen = was?.path === next.path && was.tree === next.tree;
      if (!seen) for (const dir of foldersTo(next.path)) opened.add(dir);
      paint();
      if (!seen) list.querySelector(".on")?.scrollIntoView({ block: "nearest" });
    },
  };
}

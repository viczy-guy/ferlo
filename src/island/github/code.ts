/**
 * The code of a repository (#324), as GitHub shows it: a branch's folders,
 * a file, a README. Only to be read.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type CodeEntry, type CodeLast, type RepoCode } from "../../shared/ipc";
import { codeText } from "../history/code";
import { focusOnDraw, keepFocus } from "../history/history";
import { drawDoc } from "../notes/markdown";
import { face } from "./faces";
import { aboutSide, cloneMenu, commits, counts, fileField, foundFiles, frontBack, frontHead, frontLeft } from "./front";
import { ghBox, ghIcon, stateSign } from "./page";
import { areaNow, chipsOf, follow, load, type Read, readOf, repoPage, visitNow, waiting } from "./repos";
import { waited } from "./reviews";

type Part = Pick<CodeEntry, "name" | "shown">;
/** Of which repository, its branch (none, its own) and the path open, folder by folder; none, its root. */
let of = "";
let branch: string | null = null;
let parts: Part[] = [];
let choosing = false;

const codes = new Map<string, Read<RepoCode>>();
const lasts = new Map<string, Read<CodeLast[]>>();
const CODE_MS = 60_000;
/** As Rust asks them (`ferlo_core::code::MAX_LASTS`). */
const MAX_LASTS = 60;
/** A file's lines and a README, drawn once: a redraw (any agent's event) puts the same node back. */
const drawn = new WeakMap<RepoCode, HTMLElement>();

/** Esc: what is open on the first page closes, then the list of branches, then the folder above. */
export function codeBack(): boolean {
  if (areaNow() !== "code") return false;
  if (frontBack()) return true;
  if (choosing) choosing = false;
  else if (parts.length > 0) parts = parts.slice(0, -1);
  else return false;
  return true;
}

export function codePage(open: (url: string) => void, redraw: () => void): HTMLElement {
  return repoPage((name, login) => {
    const now = `${visitNow()} ${name}`;
    if (of !== now) {
      branch = null;
      parts = [];
      choosing = false;
      frontLeft();
    }
    of = now;
    return { key: `${branch ?? ""}:${pathNow()}`, body: body(name, login, open, redraw) };
  }, open, redraw);
}

const pathNow = (): string => parts.map((part) => part.name).join("/");

function body(name: string, login: string, open: (url: string) => void, redraw: () => void): HTMLElement[] {
  const path = pathNow();
  const key = `${login} ${name} ${branch ?? ""}:${path}`;
  const read = readOf(codes, key);
  const from = branch;
  const ask = (): Promise<RepoCode> => api.githubCode(login, name, from, path);
  const go = (to: Part[]): void => {
    parts = to;
    frontLeft();
    // At the root there is none above.
    focusOnDraw(to.length > 0 ? "code up" : "code branch");
    redraw();
  };
  const bar = el("div", "gh-row gh-codebar");
  follow(`code ${key}`, bar, read, ask, () => CODE_MS, redraw);
  const { data } = read;
  if (data && data.branches.length > 0) {
    const pick = keepFocus(button("btn-neutral gh-branch", `${data.branch} ${choosing ? "▴" : "▾"}`, () => {
      choosing = !choosing;
      redraw();
    }), "code branch");
    pick.prepend(ghIcon("branch", "dim"));
    pick.setAttribute("aria-expanded", String(choosing));
    pick.setAttribute("aria-label", `${t("gh.fact.branch")}: ${data.branch}`);
    bar.append(pick);
  }
  bar.append(...where(name, go));
  const to = (file: string): void => go(file.split("/").map((one) => ({ name: one, shown: one })));
  if (data && !path) bar.append(...counts(name, data, open));
  bar.append(el("span", "gh-grow"));
  if (data?.commit && !path) bar.append(fileField(name, login, data, redraw, to));
  if (!path) bar.append(cloneMenu(name, open, redraw));
  else if (data && data.at.kind !== "gone") bar.append(keepFocus(button("btn-neutral", `${t("gh.there")} ↗`, () => open(data.url)), "code there"));
  const chips = data && choosing ? [chipsOf("code branch", data.branches, data.branch, (one) => {
    branch = one;
    choosing = false;
    focusOnDraw("code branch");
    redraw();
  }), ...(data.branch_count > data.branches.length ? [el("small", "gh-dim", t("gc.latest", data.branches.length))] : [])] : [];
  const found = data && !path ? foundFiles(name, login, data, to, redraw) : null;
  const main = data
    ? [bar, ...(read.failed ? [el("p", "box-error", t("gh.failed", fromRust(read.failed)))] : []), ...chips, ...(found ? [found] : inside(name, login, data, go, open, redraw))]
    : [bar, waiting(read, "code again", () => load(read, ask), redraw)];
  if (path) return main;
  const two = el("div", "gh-two"), left = el("div", "gh-main");
  left.append(...main);
  two.append(left, aboutSide(name, login, !found && data?.at.kind === "folder" && data.at.readme !== undefined, open, redraw));
  return [...frontHead(name, login, redraw), two];
}

/** "site / src / cupom": each folder above, a click away. */
function where(name: string, go: (to: Part[]) => void): HTMLElement[] {
  if (parts.length === 0) return [];
  const node = el("nav", "gh-crumbs");
  node.setAttribute("aria-label", t("gc.where"));
  [name.split("/").at(-1) ?? name, ...parts.map((part) => part.shown)].forEach((part, i) => {
    if (i > 0) node.append(el("i", "gh-dim", "/"));
    if (i === parts.length) {
      const here = el("b", undefined, part);
      here.setAttribute("aria-current", "page");
      node.append(here);
    } else node.append(keepFocus(button("btn-text gh-link", part, () => go(parts.slice(0, i))), i === parts.length - 1 ? "code up" : `code up ${i}`));
  });
  return [node];
}

function inside(name: string, login: string, data: RepoCode, go: (to: Part[]) => void, open: (url: string) => void, redraw: () => void): HTMLElement[] {
  const { at } = data;
  if (at.kind === "gone") return [el("p", "gh-none", t(data.branch_count > 0 ? "gc.gone" : "gc.empty"))];
  if (at.kind === "file") return [file(data, at)];
  const list = ghBox(data.commit ? [...commitLine(data.commit), ...(parts.length === 0 ? [commits(name, data, open)] : [])] : []);
  const known = new Map((lastsOf(name, login, data, at.entries, list, redraw) ?? []).map((one) => [one.name, one]));
  const rows = at.entries.map((one) => {
    const row = keepFocus(button("gh-run", "", () => go([...parts, one])), `code ${pathNow()}/${one.name}`);
    row.className = "gh-run gh-entry";
    row.title = one.shown;
    // Another repository's: nothing of it is here.
    row.disabled = one.kind === "module";
    const last = known.get(one.name);
    row.append(ghIcon(one.kind === "file" ? "file" : "dir", "dim"), el("span", "gh-name", one.shown), el("small", "gh-grow", one.kind === "module" ? t("gc.module") : last?.title ?? ""), el("small", undefined, last ? waited(last.at) : ""));
    return row;
  });
  list.append(...rows, ...(at.more > 0 ? [el("p", "gh-none", t("gc.more", at.more))] : []));
  list.classList.add("gh-entries");
  return [list, ...(at.readme ? [readme(data, at.readme)] : [])];
}

/** Each entry's last commit comes after the list: GitHub looks for them one by one. A commit's never change: asked until they come. */
function lastsOf(name: string, login: string, { oid }: RepoCode, entries: CodeEntry[], node: HTMLElement, redraw: () => void): CodeLast[] | null {
  const path = pathNow();
  const key = `${login} ${name} ${oid}:${path}`;
  const read = readOf(lasts, key);
  const names = entries.filter(({ kind }) => kind !== "module").slice(0, MAX_LASTS).map((one) => one.name);
  if (!read.data && oid && names.length > 0) follow(`lasts ${key}`, node, read, () => api.githubCodeLasts(login, name, oid, path, names), () => null, redraw);
  return read.data;
}

function commitLine({ by, title, state, sha, at }: NonNullable<RepoCode["commit"]>): (Node | string)[] {
  return [face(by || "?", "box-face"), el("b", undefined, by), el("span", "gh-grow gh-dim", title), ...stateSign(state), el("code", "gh-sha", sha), el("small", undefined, waited(at))];
}

function once(data: RepoCode, make: () => HTMLElement): HTMLElement {
  const node = drawn.get(data) ?? make();
  drawn.set(data, node);
  return node;
}

function readme(data: RepoCode, doc: Parameters<typeof drawDoc>[0]): HTMLElement {
  return once(data, () => {
    const words = el("div", "gh-readme");
    words.append(...drawDoc(doc, { link: () => undefined }));
    return ghBox([ghIcon("file"), el("b", undefined, "README")], words);
  });
}

function file(data: RepoCode, { hunks, more, size, there }: Extract<RepoCode["at"], { kind: "file" }>): HTMLElement {
  return once(data, () => {
    const lines = hunks.flatMap((hunk) => hunk.lines.map((_, i) => {
      const line = el("div", "gh-line");
      line.append(el("i", "gh-no", String(hunk.new + i)), codeText(hunk.lines, i));
      return line;
    }));
    const code = el("div", "gh-code gh-code--file");
    code.append(...lines);
    const head = there ? [] : [el("span", "gh-grow gh-dim", `${t("gc.lines", lines.length + more)} · ${t("gc.size", size)}`)];
    const none = there ? [el("p", "gh-none", t(there === "binary" ? "gc.binary" : "gc.tooBig"))] : lines.length === 0 ? [el("p", "gh-none", t("gc.nothing"))] : [code];
    return ghBox(there ? [el("span", "gh-grow gh-dim", t("gc.size", size))] : head, ...none, ...(more > 0 ? [el("p", "gh-none", t("gc.cut", more))] : []));
  });
}

/**
 * What the areas of the GitHub section share (#324): which one is on, the
 * repository shown, its page, and how what GitHub says of it is read. The
 * repositories are the ones your pull requests and notices are of.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { focusOnDraw, keepFocus } from "../history/history";
import { isle } from "../state";
import { shownAccounts } from "./github";
import { ghPage, ghTabs } from "./page";
import { LATER, watch, watched } from "./watch";

export type Area = "code" | "pulls" | "actions";
let area: Area = "pulls";
/** The repository shown, and whether the others are. */
let repo: string | null = null;
let choosing = false;

export interface Read<T> {
  data: T | null;
  failed: string | null;
  reading: boolean;
}
const KEPT = 10;

export const areaNow = (): Area => area;
export function toArea(to: Area): void {
  area = to;
}

/** Shows that repository, once it is in sight. */
export function toRepo(name: string): boolean {
  if (!repos().has(name)) return false;
  repo = name;
  choosing = false;
  return true;
}

/** Esc: the others close first. */
export function closeRepos(): boolean {
  const was = choosing;
  choosing = false;
  return was;
}

/** "loja/site" and 7, of a run's page; without a number, its repository's Actions. */
export function placeOf(url: string): { repo: string; run: number | null } | null {
  const [, name, id] = /^https:\/\/github\.com\/([^/]+\/[^/]+)\/actions(?:\/runs\/(\d+))?/.exec(url) ?? [];
  return name ? { repo: name, run: id ? Number(id) : null } : null;
}

export const accounts = () => (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []);

/** The repositories in sight, each with the first account that sees it: what Rust reads (`ferlo_core::runs::has_repo`). */
function repos(): Map<string, string> {
  const all = new Map<string, string>();
  for (const { login, state, summary } of accounts()) {
    if (state !== "ok") continue;
    const told = summary.notices.filter((n) => n.kind === "action").map((n) => placeOf(n.url)?.repo);
    const pulls = [...summary.mine, ...summary.review_requests, ...(summary.hidden ?? []), ...summary.approved_merged];
    for (const name of [...told, ...pulls.map((pull) => pull.repo)]) if (name && !all.has(name)) all.set(name, login);
  }
  return all;
}

export function readOf<T>(all: Map<string, Read<T>>, key: string): Read<T> {
  const kept = all.get(key) ?? { data: null, failed: null, reading: false };
  all.delete(key);
  all.set(key, kept);
  for (const old of [...all.keys()].slice(0, -KEPT)) all.delete(old);
  return kept;
}

/** Whether what was read changed. */
export async function load<T>(read: Read<T>, ask: () => Promise<T>): Promise<boolean> {
  if (read.reading) return false;
  const was = JSON.stringify([read.data, read.failed]);
  read.reading = true;
  try {
    const got = await ask();
    // The same again: what was drawn of it stays, a selection in it too.
    if (JSON.stringify(got) !== JSON.stringify(read.data)) read.data = got;
    read.failed = null;
  } catch (why) {
    read.failed = String(why);
  }
  read.reading = false;
  return JSON.stringify([read.data, read.failed]) !== was;
}

/** Reads it at once, then again while it is in sight, every `beat` ms; `null`, never again. */
export function follow<T>(key: string, node: HTMLElement, read: Read<T>, ask: () => Promise<T>, beat: (data: T) => number | null, redraw: () => void): void {
  // What was read of it was let go, and its next turn is far.
  if (watched(key) && !read.data && !read.failed) void load(read, ask).then((news) => {
    if (news) redraw();
  });
  watch(key, node, async () => {
    if (await load(read, ask)) redraw();
    return read.failed || !read.data ? LATER : beat(read.data);
  }, 0);
}

/** What a repository's area shows: its page's key, whether its parts scroll apart, whether the areas are on top. */
export interface RepoPage {
  key: string;
  still?: boolean;
  inside?: boolean;
  body: HTMLElement[];
}

/** The page of the repository picked, as the area on draws it. */
export function repoPage(draw: (name: string, login: string) => RepoPage, redraw: () => void): HTMLElement {
  const all = repos();
  // None at all: the account did not answer now, and the one picked waits for it.
  if (all.size > 0 && !(repo && all.has(repo))) repo = all.keys().next().value ?? null;
  const nav = areaTabs(redraw);
  const login = repo ? all.get(repo) : undefined;
  if (!repo || !login) return ghPage({ key: `gh ${area} none`, buttons: [], body: [nav, el("p", "gh-none", t("gh.noRepo"))] });
  const name = repo;
  const change = keepFocus(button("btn-neutral", `${t("gh.switch")} ${choosing ? "▴" : "▾"}`, () => {
    choosing = !choosing;
    redraw();
  }), "gh repos");
  change.setAttribute("aria-expanded", String(choosing));
  const { key, still, inside, body } = draw(name, login);
  const chips = choosing ? [chipsOf("gh repo", [...all.keys()], name, (one) => {
    repo = one;
    choosing = false;
    focusOnDraw("gh repos");
    redraw();
  })] : [];
  return ghPage({ key: `gh ${area} ${name} ${key}`, repo: name, buttons: all.size > 1 ? [change] : [], still, body: [...(inside ? [] : [nav]), ...chips, ...body] });
}

/** One of many: a chip each. */
export function chipsOf(key: string, all: readonly string[], on: string, pick: (one: string) => void): HTMLElement {
  const chips = el("div", "gh-row");
  for (const one of all) {
    const chip = keepFocus(button(`gh-chip${one === on ? " on" : ""}`, one, () => pick(one)), `${key} ${one}`);
    chip.setAttribute("aria-pressed", String(one === on));
    chips.append(chip);
  }
  return chips;
}

/** On top of each. */
export function areaTabs(redraw: () => void): HTMLElement {
  return ghTabs<Area>(t("gh.areas"), "gh area", [["code", t("gh.code")], ["pulls", t("gh.pulls")], ["actions", "Actions"]], area, (to) => {
    area = to;
    redraw();
  });
}

/** While it is read, or why it could not be. */
export function waiting(read: Read<unknown>, key: string, ask: () => Promise<boolean>, redraw: () => void): HTMLElement {
  const node = el("div", "gh-none");
  if (!read.failed || read.reading) node.append(el("p", undefined, t("gh.reading")));
  else node.append(el("p", "box-error", t("gh.failed", fromRust(read.failed))), keepFocus(button("btn-neutral", t("ana.again"), () => {
    void ask().then(redraw);
    redraw();
  }), key));
  return node;
}

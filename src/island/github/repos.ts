/**
 * What the areas of the GitHub section share (#324): where you are (the
 * repositories, your pull requests, or inside one repository), a
 * repository's page, and how what GitHub says of it is read.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type RepoAbout, type RepoNow } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { isle } from "../state";
import { shownAccounts } from "./github";
import { ghIcon, ghPage, ghTabs } from "./page";
import { LATER, watch, watched } from "./watch";

export type Home = "repos" | "mine";
let home: Home = "repos";
/** The repository you are in, and the account it is read as. */
export type Area = "code" | "pulls" | "actions";
let inside: { name: string; login: string } | null = null;
let area: Area = "code";
/** Goes up at each entry into one: a folder or a run open in it is of that visit. */
let visit = 0;

export interface Read<T> {
  data: T | null;
  failed: string | null;
  reading: boolean;
}
const KEPT = 10;

export const accounts = () => (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []);

export const homeNow = (): Home => home;
/** The one you are in; `null` outside of any. */
export function repoNow(): { name: string; login: string } | null {
  // Its account is gone: signed out, or hidden in Settings.
  if (inside && !accounts().some(({ login }) => login === inside?.login)) inside = null;
  return inside;
}
export const visitNow = (): number => visit;
export const areaNow = (): Area | null => (repoNow() ? area : null);

export function toHome(to: Home): void {
  inside = null;
  home = to;
}
export function toRepo(name: string, login: string, to: Area): void {
  inside = { name, login };
  area = to;
  visit++;
}

/** Esc: out of the repository; `false`, you are in none. */
export function leaveRepo(): boolean {
  if (!repoNow()) return false;
  toHome("repos");
  return true;
}

/** "loja/site" and 7, of a run's page; without a number, its repository's Actions. */
export function placeOf(url: string): { repo: string; run: number | null } | null {
  const [, name, id] = /^https:\/\/github\.com\/([^/]+\/[^/]+)\/actions(?:\/runs\/(\d+))?/.exec(url) ?? [];
  return name ? { repo: name, run: id ? Number(id) : null } : null;
}

/** The first account whose pull requests or notices are of that repository (`ferlo_core::runs::has_repo`): what is written to GitHub goes only there. */
export function toldBy(name: string, as?: string): string | null {
  for (const { login, state, summary } of accounts()) {
    if (state !== "ok" || (as !== undefined && as !== login)) continue;
    const told = summary.notices.filter((n) => n.kind === "action").map((n) => placeOf(n.url)?.repo);
    const pulls = [...summary.mine, ...summary.review_requests, ...(summary.hidden ?? []), ...summary.approved_merged];
    if ([...told, ...pulls.map((pull) => pull.repo)].includes(name)) return login;
  }
  return null;
}

/** How each repository stood when last asked, and when that was; `null`, GitHub did not say. */
const stands = new Map<string, { now: RepoNow | null; at: number }>();
const STAND_MS = 60_000;
/** As Rust asks them (`ferlo_core::repos::MAX_NOWS`). */
const MAX_NOWS = 30;
let asking = false;

export const standOf = (login: string, name: string): RepoNow | null => stands.get(`${login} ${name}`)?.now ?? null;

/** Its own list says it better. */
export function toldPulls(login: string, name: string, pulls: number): void {
  const now = standOf(login, name);
  if (now) now.pulls = pulls;
}

/** Asks how these stand, the ones not known or known for a minute; the rest of them once those answered. */
export function askStands(login: string, names: string[], redraw: () => void): void {
  const due = names.filter((name) => Date.now() - (stands.get(`${login} ${name}`)?.at ?? 0) >= STAND_MS).slice(0, MAX_NOWS);
  if (asking || due.length === 0) return;
  asking = true;
  void api.githubRepoNows(login, due).catch((): RepoNow[] => []).then((all) => {
    for (const name of due) stands.set(`${login} ${name}`, { now: all.find((one) => one.name === name) ?? standOf(login, name), at: Date.now() });
    asking = false;
    redraw();
  });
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

const abouts = new Map<string, Read<RepoAbout>>();
/** What a repository is, as its first page last read it (#335). */
export const aboutRead = (login: string, name: string): Read<RepoAbout> => readOf(abouts, `${login} ${name}`);

/** GitHub's other pages of it, which open there; one it turned off is not there either. */
function pagesThere(name: string, login: string, open: (url: string) => void): HTMLElement[] {
  const about = aboutRead(login, name).data;
  const pages = [
    ["issue", "Issues", "issues", !about || about.issues !== undefined],
    ["table", "Projects", "projects", about?.projects ?? true],
    ["book", "Wiki", "wiki", about?.wiki ?? true],
    ["shield", t("gf.security"), "security", true],
    ["graph", "Insights", "pulse", true],
  ] as const;
  return pages.filter(([, , , on]) => on).map(([icon, words, page]) => {
    const node = keepFocus(button("btn-text gh-tab gh-tab--there", `${words} ↗`, () => open(`https://github.com/${name}/${page}`)), `gh there ${page}`);
    node.prepend(ghIcon(icon));
    if (page === "issues" && about?.issues) node.append(el("span", "gh-count", t("gf.n", about.issues)));
    return node;
  });
}

/** What a repository's area shows: its page's key, whether its parts scroll apart, whether the areas are on top. */
export interface RepoPage {
  key: string;
  still?: boolean;
  within?: boolean;
  body: HTMLElement[];
}

/** The page of the repository you are in, as the area on draws it. */
export function repoPage(draw: (name: string, login: string) => RepoPage, open: (url: string) => void, redraw: () => void): HTMLElement {
  const { name, login } = repoNow() ?? { name: "", login: "" };
  const { key, still, within, body } = draw(name, login);
  const tabs = ghTabs<Area>(t("gh.areas"), "gh area", [["code", t("gh.code"), null, "code"], ["pulls", t("gh.pulls"), standOf(login, name)?.pulls, "pull"], ["actions", "Actions", null, "play"]], area, (to) => {
    area = to;
    redraw();
  });
  tabs.append(el("i", "gh-sep"), ...pagesThere(name, login, open));
  return ghPage({
    key: `gh ${area} ${login} ${name} ${key}`,
    repo: name,
    back: keepFocus(button("btn-text gh-link", `‹ ${t("gr.repos")}`, () => {
      toHome("repos");
      redraw();
    }), "gh back"),
    buttons: [button("btn-neutral", `${t("merge.open")} ↗`, () => open(`https://github.com/${name}`))],
    still,
    stays: area === "pulls",
    body: [...(within ? [] : [tabs]), ...body],
  });
}

/** On top, outside of a repository; `yours`, how many pull requests are yours or ask for you. */
export function homeTabs(yours: number, redraw: () => void): HTMLElement {
  return ghTabs<Home>(t("gh.areas"), "gh home", [["repos", t("gr.repos")], ["mine", t("gr.yours"), yours || null]], home, (to) => {
    home = to;
    redraw();
  });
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

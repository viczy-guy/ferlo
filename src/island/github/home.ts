/**
 * Where the GitHub section opens (#333): the repositories of the account
 * you pick, with a search, the ones you pinned first and then the ones that
 * changed last. A click goes into one; its pull requests and its Actions
 * have a click of their own.
 */

import { button, el } from "../../shared/dom";
import { fromRust, language, t } from "../../shared/i18n";
import { api, type IslandPrefs, type RepoList, type RepoListed, type RepoPin } from "../../shared/ipc";
import { fold } from "../../shared/ui/kit";
import { keepFocus } from "../history/history";
import { fieldText, textField } from "../notices/field";
import { face } from "./faces";
import { ghBox, ghPage, stateSign } from "./page";
import { accounts, type Area, askStands, follow, homeTabs, load, type Read, readOf, standOf, toRepo, waiting } from "./repos";
import { waited } from "./reviews";
import { watch } from "./watch";

const FIELD = "gh find repository";
/** The account picked last, for the next time. */
const PICKED = "ferlo.github.account";
/** Rows shown at first, and more at each click: how each one stands is asked for it. */
const STEP = 30;
/** What comes before the rest (`github_repos`). */
const FIRST = 100;
const LIST_MS = 2 * 60_000;
const STANDS_MS = 60_000;

const lists = new Map<string, Read<RepoList>>();
let shown = STEP;
let pins: RepoPin[] = [];
let unpinned: string | null = null;

/** The preferences came: true when the pins changed. */
export function setPins(prefs: IslandPrefs): boolean {
  const changed = JSON.stringify(prefs.github_pins) !== JSON.stringify(pins);
  pins = prefs.github_pins;
  return changed;
}
export const isPinned = (login: string, repo: string): boolean => pins.some((pin) => pin.login === login && pin.repo === repo);

/** The one picked, while it is there; else the one `gh` uses. */
function accountNow(): string | null {
  const all = accounts();
  const picked = localStorage.getItem(PICKED);
  return (all.find(({ login }) => login === picked) ?? all.find(({ active }) => active) ?? all[0])?.login ?? null;
}

export function homePage(yours: number, open: (url: string) => void, redraw: () => void): HTMLElement {
  const login = accountNow();
  const nav = homeTabs(yours, redraw);
  if (!login) return ghPage({ key: "gh repos", buttons: [], body: [nav] });
  const read = readOf(lists, login);
  // The first 100 come in a second; an account with more shows them while the rest comes.
  const ask = async (): Promise<RepoList> => {
    if (!read.data) {
      const first = await api.githubRepos(login, false);
      if (first.repos.length >= first.total) return first;
      read.data = first;
      redraw();
    }
    return api.githubRepos(login, true);
  };
  const bar = el("div", "gh-row gh-find");
  bar.append(search(redraw), el("span", "gh-grow"), ...picker(login, redraw));
  const page = ghPage({
    key: `gh repos ${login}`,
    buttons: [button("btn-neutral", `${t("merge.open")} ↗`, () => open(`https://github.com/${login}?tab=repositories`))],
    stays: true,
    body: [nav, bar, ...(read.data ? found(login, read, read.data, redraw) : [waiting(read, "gh repos again", () => load(read, ask), redraw)])],
  });
  follow(`repos ${login}`, page, read, ask, () => LIST_MS, redraw);
  return page;
}

function search(redraw: () => void): HTMLElement {
  const again = (): void => {
    shown = STEP;
    redraw();
  };
  const field = textField(FIELD, {
    placeholder: t("gr.find"),
    label: t("gr.find"),
    max: 100,
    line: true,
    onInput: again,
    onSubmit: () => undefined,
    // Esc empties the search, then lets the keys go.
    onEscape: () => {
      if (field.value === "") field.blur();
      else {
        field.value = "";
        again();
      }
    },
  });
  return field;
}

/** Whose repositories; with one account, there is nothing to pick. */
function picker(on: string, redraw: () => void): HTMLElement[] {
  const all = accounts();
  if (all.length < 2) return [];
  const node = el("div", "gh-row gh-whose");
  node.setAttribute("role", "group");
  node.setAttribute("aria-label", t("gr.account"));
  node.append(el("span", "gh-dim", t("gr.account")));
  for (const { login } of all) {
    const chip = keepFocus(button(`gh-chip${login === on ? " on" : ""}`, "", () => {
      localStorage.setItem(PICKED, login);
      shown = STEP;
      unpinned = null;
      redraw();
    }), `gh account ${login}`);
    chip.append(face(login, "box-face"), login);
    chip.setAttribute("aria-pressed", String(login === on));
    node.append(chip);
  }
  return [node];
}

function found(login: string, read: Read<RepoList>, { repos, total }: RepoList, redraw: () => void): HTMLElement[] {
  const words = fieldText(FIELD).trim();
  const asked = fold(words).split(/\s+/);
  // Pinned from its own page: one GitHub does not list as yours is there too, by its name.
  const apart = pins.filter((pin) => pin.login === login && !repos.some(({ name }) => name === pin.repo)).map(({ repo }): RepoListed => ({ name: repo, private: false }));
  const all = [...repos, ...apart].filter(({ name, about }) => asked.every((word) => fold(`${name} ${about ?? ""}`).includes(word)));
  const pinned = all.filter(({ name }) => isPinned(login, name));
  const recent = all.filter(({ name }) => !isPinned(login, name));
  const rows = recent.slice(0, shown);
  const names = [...pinned, ...rows].map(({ name }) => name);
  const box = (title: string, many: number, list: RepoListed[]): HTMLElement => ghBox([el("b", undefined, title), el("span", "gh-dim", String(many))], ...list.map((one) => row(one, login, redraw)));
  const node = el("div", "gh-lists");
  if (read.failed) node.append(el("p", "box-error", t("gh.failed", fromRust(read.failed))));
  if (unpinned) node.append(el("p", "box-error", fromRust(unpinned)));
  if (pinned.length > 0) node.append(box(t("gr.pinned"), pinned.length, pinned));
  if (recent.length > 0) node.append(box(t("gr.recent"), recent.length, rows));
  if (all.length === 0) node.append(el("p", "gh-none", words ? t("gr.nothing", words) : t("gr.empty")));
  if (recent.length > rows.length) node.append(keepFocus(button("btn-neutral gh-more", t("gr.show", Math.min(STEP, recent.length - rows.length)), () => {
    shown += STEP;
    redraw();
  }), "gh repos more"));
  // Some are still to come, or only on GitHub: what is not found may be there.
  else if (total > repos.length) node.append(el("p", "gh-none", read.reading && repos.length <= FIRST ? t("gr.rest") : t("gh.more", total - repos.length)));
  askStands(login, names, redraw);
  watch(`stands ${login}`, node, () => {
    askStands(login, names, redraw);
    return Promise.resolve(STANDS_MS);
  }, STANDS_MS);
  return [node];
}

/** "há 3 dias"; past a month, the one it was in: "set. de 2025". */
export function whenOf(iso: string | undefined): string {
  // One that is no date is said as none.
  if (!iso || !(Date.now() - Date.parse(iso) >= 30 * 86_400_000)) return waited(iso);
  return new Intl.DateTimeFormat(language() === "pt" ? "pt-BR" : "en-GB", { month: "short", year: "numeric" }).format(Date.parse(iso));
}

const ACTIONS = { passing: "gr.actions", failing: "gr.failed", pending: "gr.running" } as const;

function row({ name, about, private: hidden, archived, language, pushed_at }: RepoListed, login: string, redraw: () => void): HTMLElement {
  const node = el("article", "gh-repo");
  const go = (to: Area) => (): void => {
    toRepo(name, login, to);
    redraw();
  };
  const link = (to: Area, className: string): HTMLButtonElement => {
    const made = keepFocus(button("", "", go(to)), `repo ${to} ${login} ${name}`);
    made.className = className;
    return made;
  };
  const on = isPinned(login, name);
  const star = keepFocus(button("", on ? "★" : "☆", () => {
    unpinned = null;
    void api.githubPin(login, name, !on).catch((why: unknown) => {
      unpinned = String(why);
      redraw();
    });
  }), `repo pin ${login} ${name}`);
  star.className = `gh-pin${on ? " on" : ""}`;
  star.title = t(on ? "gr.unpin" : "gr.pin");
  star.setAttribute("aria-label", `${star.title} · ${name}`);
  star.setAttribute("aria-pressed", String(on));

  const [owner = "", short = ""] = name.split("/");
  const words = el("span", "gh-grow");
  const top = el("span", "gh-row");
  const into = link("code", "gh-reponame");
  into.append(`${owner} / `, el("b", undefined, short));
  top.append(into);
  if (hidden) top.append(el("em", "gh-tag", t("gr.private")));
  if (archived) top.append(el("em", "gh-tag", t("gr.archived")));
  const you = accounts().find((one) => one.login === login)?.summary.review_requests.filter((pull) => pull.repo === name).length ?? 0;
  if (you > 0) top.append(el("em", "gh-tag gh-tag--you", t("gr.askYou", you)));
  words.append(top, ...(about ? [el("small", undefined, about)] : []));

  const speaks = el("span", "gh-lang");
  if (language) {
    const dot = el("i");
    // "#3178c6", checked in Rust.
    if (language.color) dot.style.background = language.color;
    speaks.append(dot, language.name);
  }
  const now = standOf(login, name);
  const pulls = el("span", "gh-repo-pulls gh-dim", now?.pulls === 0 ? t("gr.noPulls") : "");
  if (now && now.pulls > 0) {
    const some = link("pulls", "gh-repo-link");
    some.append(t("gr.pulls", now.pulls));
    pulls.append(some);
  }
  const runs = el("span", "gh-repo-runs");
  if (now && now.actions !== "none") {
    const some = link("actions", "gh-repo-link");
    some.append(...stateSign(now.actions), t(ACTIONS[now.actions]));
    runs.append(some);
  }
  node.append(star, words, speaks, pulls, runs, el("small", "gh-repo-when", whenOf(pushed_at)));
  return node;
}

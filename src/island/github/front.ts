/**
 * A repository's first page (#335), as GitHub's own: its name, the file to go
 * to, how to copy it, and what it is, beside its folders. Only to be read.
 */

import { button, copy, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type RepoCode, type RepoFiles } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { dropField, fieldText, textField } from "../notices/field";
import { face } from "./faces";
import { isPinned, whenOf } from "./home";
import { ghBox, ghIcon } from "./page";
import { aboutRead, follow, load, type Read, readOf, waiting } from "./repos";

const FIELD = "gh file";
/** Rows of what was found: past them, a longer word finds it sooner. */
const MAX_FOUND = 50;
const ABOUT_MS = 10 * 60_000;
/** Every file of the branch in sight; a big repository's are thousands, so of one alone. */
let files = new Map<string, Read<RepoFiles>>();
const WAYS = ["HTTPS", "SSH", "GitHub CLI"] as const;
let way: (typeof WAYS)[number] = "HTTPS";
let cloning = false;
let copied = "";
/** Why it could not be pinned. */
let unpinned: string | null = null;

/** Out of the first page: what was open or written in it goes. */
export function frontLeft(): void {
  cloning = false;
  unpinned = null;
  dropField(FIELD);
}

/** Esc: the ways to copy it close, then the search. */
export function frontBack(): boolean {
  if (!cloning && fieldText(FIELD) === "") return false;
  if (cloning) cloning = false;
  else dropField(FIELD);
  return true;
}

/** Its owner's face, its name, whether everyone sees it, and the pin. */
export function frontHead(name: string, login: string, redraw: () => void): HTMLElement[] {
  const [owner = "", short = ""] = name.split("/");
  const on = isPinned(login, name);
  const about = aboutRead(login, name).data;
  const node = el("div", "gh-row gh-front");
  const pin = keepFocus(button(`btn-neutral${on ? " gh-pinned" : ""}`, `${on ? "★" : "☆"} ${t(on ? "gf.pinned" : "gf.pin")}`, () => {
    unpinned = null;
    void api.githubPin(login, name, !on).catch((why: unknown) => {
      unpinned = String(why);
      redraw();
    });
  }), "front pin");
  pin.setAttribute("aria-pressed", String(on));
  node.append(face(owner, "box-face gh-owner"), el("h3", undefined, short), ...(about ? [el("em", "gh-tag", t(about.private ? "gr.private" : "gf.public"))] : []), el("span", "gh-grow"), pin);
  return [node, ...(unpinned ? [el("p", "box-error", fromRust(unpinned))] : [])];
}

const words = (): string[] => fieldText(FIELD).trim().toLowerCase().split(/\s+/).filter(Boolean);

/** The ones with every word in their path, the ones that have them in their own name first. */
function matches({ paths }: RepoFiles): string[] {
  const asked = words();
  const has = (text: string): boolean => asked.every((word) => text.includes(word));
  const found = paths.filter((path) => has(path.toLowerCase()));
  const named = found.filter((path) => has(path.slice(path.lastIndexOf("/") + 1).toLowerCase()));
  return [...new Set([...named, ...found])];
}

const filesOf = (name: string, login: string, commit: string): Read<RepoFiles> => readOf(files, `${login} ${name} ${commit}`);

/** "Go to file": any file of the branch, by a piece of its path. */
export function fileField(name: string, login: string, { oid }: RepoCode, redraw: () => void, go: (path: string) => void): HTMLElement {
  const field = textField(FIELD, {
    placeholder: t("gf.find"),
    label: t("gf.find"),
    max: 200,
    line: true,
    onInput: redraw,
    onSubmit: () => {
      const { data } = filesOf(name, login, oid);
      const first = data && words().length > 0 ? matches(data)[0] : undefined;
      if (first !== undefined) go(first);
    },
    // Esc empties the search, then lets the keys go.
    onEscape: () => {
      if (field.value === "") field.blur();
      else {
        field.value = "";
        redraw();
      }
    },
  });
  const box = el("label", "gh-goto");
  box.append(ghIcon("search", "dim"), field);
  return box;
}

/** What was found, in the place of the folders; `null` while nothing is looked for. Its files are asked for only then. */
export function foundFiles(name: string, login: string, { oid }: RepoCode, go: (path: string) => void, redraw: () => void): HTMLElement | null {
  if (words().length === 0) return null;
  const key = `${login} ${name} ${oid}`;
  if (!files.has(key)) files = new Map();
  const read = filesOf(name, login, oid);
  const ask = (): Promise<RepoFiles> => api.githubFiles(login, name, oid);
  if (!read.data) {
    const wait = waiting(read, "front files again", () => load(read, ask), redraw);
    // A commit's files never change: asked until they come.
    follow(`files ${key}`, wait, read, ask, () => null, redraw);
    return wait;
  }
  const all = matches(read.data);
  const rows = all.slice(0, MAX_FOUND).map((path) => {
    const row = keepFocus(button("", "", () => go(path)), `front file ${path}`);
    row.className = "gh-run gh-entry";
    row.title = path;
    const at = path.lastIndexOf("/") + 1;
    const where = el("span", "gh-grow");
    where.append(el("span", "gh-dim", path.slice(0, at)), el("b", undefined, path.slice(at)));
    row.append(ghIcon("file", "dim"), where);
    return row;
  });
  const notes = [
    ...(all.length === 0 ? [t("gf.nothing", fieldText(FIELD).trim())] : []),
    ...(all.length > rows.length ? [t("gf.more", all.length - rows.length)] : []),
    ...(read.data.cut ? [t("gf.cut")] : []),
  ];
  const box = ghBox([el("b", undefined, t("gf.found", all.length))], ...rows, ...notes.map((note) => el("p", "gh-none", note)));
  box.classList.add("gh-entries");
  return box;
}

/** The green button: the ways to copy it. */
export function cloneMenu(name: string, open: (url: string) => void, redraw: () => void): HTMLElement {
  const node = el("div", "gh-popper gh-clone");
  const pick = keepFocus(button("btn-allow", "", () => {
    cloning = !cloning;
    copied = "";
    redraw();
  }), "front code");
  pick.append(ghIcon("code"), `${t("gh.code")} ▾`);
  pick.setAttribute("aria-expanded", String(cloning));
  node.append(pick);
  if (!cloning) return node;
  const address = { HTTPS: `https://github.com/${name}.git`, SSH: `git@github.com:${name}.git`, "GitHub CLI": `gh repo clone ${name}` }[way];
  const ways = el("div", "gh-seg");
  for (const one of WAYS) {
    const pickOne = keepFocus(button(`btn-neutral${way === one ? " on" : ""}`, one, () => {
      way = one;
      copied = "";
      redraw();
    }), `front ${one}`);
    pickOne.setAttribute("aria-pressed", String(way === one));
    ways.append(pickOne);
  }
  const line = el("div", "gh-row gh-address");
  line.append(el("code", "gh-grow", address), keepFocus(button("btn-neutral", t(copied === address ? "gp.copied" : "gf.copy"), () => {
    void copy(address).then((done) => {
      if (done) copied = address;
      redraw();
    });
  }), "front copy"));
  const menu = el("section", "gh-pop gh-clonebox");
  menu.setAttribute("aria-label", t("gf.clone"));
  menu.append(el("b", undefined, t("gf.clone")), ways, line, keepFocus(button("btn-text gh-link", `${t("merge.open")} ↗`, () => open(`https://github.com/${name}`)), "front there"));
  node.append(menu);
  return node;
}

/** How many there are of something, a click away on GitHub. */
function many(key: string, icon: "branch" | "tag" | "history", n: number, word: string, go: () => void): HTMLElement {
  const node = keepFocus(button("btn-text gh-many", "", go), `front ${key}`);
  node.append(ghIcon(icon), el("b", undefined, t("gf.n", n)), word);
  return node;
}

/** The branches and the tags. */
export function counts(name: string, { branch_count, tags }: RepoCode, open: (url: string) => void): HTMLElement[] {
  return [
    many("branches", "branch", branch_count, t("gf.branches", branch_count), () => open(`https://github.com/${name}/branches`)),
    many("tags", "tag", tags, t("gf.tags", tags), () => open(`https://github.com/${name}/tags`)),
  ];
}

/** The commits of the branch in sight: `url`, the page of its folders. */
export function commits(name: string, { commits: all, url }: RepoCode, open: (url: string) => void): HTMLElement {
  const root = `https://github.com/${name}/`;
  return many("commits", "history", all, t("gf.commits", all), () => open(`${root}commits/${url.slice(`${root}tree/`.length)}`));
}

function part(title: string, count: string, ...inside: (HTMLElement | null)[]): HTMLElement {
  const node = el("section");
  const head = el("h3", undefined, title);
  if (count) head.append(" ", el("span", "gh-count", count));
  node.append(head, ...inside.filter((one) => one !== null));
  return node;
}

function fact(icon: Parameters<typeof ghIcon>[0], text: string, go?: () => void): HTMLElement {
  const node = go ? keepFocus(button("btn-text gh-fact", "", go), `front ${icon}`) : el("span", "gh-fact");
  node.append(ghIcon(icon), text);
  return node;
}

/** Beside the folders: what it is, its releases, who works on it and in what. `readme`: it is drawn under them. */
export function aboutSide(name: string, login: string, readme: boolean, open: (url: string) => void, redraw: () => void): HTMLElement {
  const side = el("aside", "gh-aside gh-about");
  side.setAttribute("aria-label", t("gf.about"));
  const read = aboutRead(login, name);
  const ask = () => api.githubAbout(login, name);
  follow(`about ${login} ${name}`, side, read, ask, () => ABOUT_MS, redraw);
  const about = read.data;
  if (!about) {
    side.append(waiting(read, "front about again", () => load(read, ask), redraw));
    return side;
  }
  const topics = el("div", "gh-row gh-topics");
  topics.append(...about.topics.map((topic) => el("span", "gh-topic", topic)));
  side.append(part(t("gf.about"), "",
    el("p", about.about ? undefined : "gh-dim", about.about ?? t("gf.noAbout")),
    about.topics.length > 0 ? topics : null,
    readme ? fact("book", "README", () => side.parentElement?.querySelector(".gh-readme")?.scrollIntoView({ block: "start", behavior: "smooth" })) : null,
    about.license ? fact("law", about.license) : null,
    fact("star", t("gf.stars", about.stars)),
    fact("eye", t("gf.watching", about.watching)),
    fact("fork", t("gf.forks", about.forks))));

  const { latest } = about;
  const release = latest ? fact("tag", [latest.name, whenOf(latest.at)].filter(Boolean).join(" · "), () => open(`https://github.com/${name}/releases`)) : el("p", "gh-dim", t("gf.noReleases"));
  side.append(part(t("gf.releases"), about.releases > 0 ? t("gf.n", about.releases) : "", release));

  const { people, languages } = about;
  if (people && people.logins.length > 0) {
    const faces = el("div", "gh-row gh-people");
    faces.setAttribute("role", "img");
    faces.setAttribute("aria-label", people.logins.join(", "));
    faces.append(...people.logins.map((who) => face(who, "box-face gh-person")));
    side.append(part(t("gf.people"), `${people.total}${people.more ? "+" : ""}`, faces));
  }
  if (languages.length > 0) {
    const bar = el("div", "gh-langbar"), names = el("div", "gh-row gh-langs");
    for (const { name: one, color, share } of [...languages, ...(about.others > 0 ? [{ name: t("gf.others"), color: undefined, share: about.others }] : [])]) {
      const piece = el("i"), dot = el("i"), line = el("span");
      piece.style.flexGrow = String(share);
      // "#3178c6", checked in Rust.
      if (color) piece.style.background = dot.style.background = color;
      line.append(dot, el("b", undefined, one), ` ${t("gf.share", share)}`);
      bar.append(piece);
      names.append(line);
    }
    side.append(part(t("gf.languages"), "", bar, names));
  }
  return side;
}

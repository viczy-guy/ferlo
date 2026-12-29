/**
 * The Actions of a repository (#324), as GitHub shows them: its workflows,
 * its latest runs, and a run's page with its jobs. The repositories are the
 * ones your pull requests and notices are of; the notice of a failed action
 * opens its run here.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type ActionRun, type PullCheck } from "../../shared/ipc";
import { focusOnDraw, keepFocus } from "../history/history";
import { isle } from "../state";
import { shownAccounts } from "./github";
import { jobsView } from "./jobs";
import { ghBox, ghPage, ghTabs, standClock, standSign, standWords } from "./page";
import { waited } from "./reviews";
import { LATER, watch } from "./watch";

export type Area = "pulls" | "actions";
let area: Area = "pulls";
/** The repository shown, whether the others are, its workflow picked, and the run open. */
let repo: string | null = null;
let choosing = false;
let workflow: string | null = null;
let run: number | null = null;

interface Read<T> {
  data: T | null;
  failed: string | null;
  reading: boolean;
}
type WholeRun = { run: ActionRun; jobs: PullCheck[] };
const lists = new Map<string, Read<ActionRun[]>>();
const runs = new Map<string, Read<WholeRun>>();
const KEPT = 10;
const LIST_MS = 15_000;
const RUN_MS = 5_000;

export const areaNow = (): Area => area;
export function toArea(to: Area): void {
  area = to;
}

/** "loja/site" and 7, of a run's page; without a number, its repository's Actions. */
function placeOf(url: string): { repo: string; run: number | null } | null {
  const [, name, id] = /^https:\/\/github\.com\/([^/]+\/[^/]+)\/actions(?:\/runs\/(\d+))?/.exec(url) ?? [];
  return name ? { repo: name, run: id ? Number(id) : null } : null;
}

const accounts = () => (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []);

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

/** Opens the run a notice tells of; `false` for a page that is no run of a repository in sight. */
export function openRun(url: string): boolean {
  const place = placeOf(url);
  if (!place || !repos().has(place.repo)) return false;
  area = "actions";
  if (repo !== place.repo) workflow = null;
  repo = place.repo;
  run = place.run;
  choosing = false;
  return true;
}

/** Esc: back from a run to its list, then to the pull requests. */
export function actionsBack(): boolean {
  if (area !== "actions") return false;
  if (choosing) choosing = false;
  else if (run !== null) run = null;
  else area = "pulls";
  return true;
}

function readOf<T>(all: Map<string, Read<T>>, key: string): Read<T> {
  const kept = all.get(key) ?? { data: null, failed: null, reading: false };
  all.delete(key);
  all.set(key, kept);
  for (const old of [...all.keys()].slice(0, -KEPT)) all.delete(old);
  return kept;
}

/** Whether what was read changed. */
async function load<T>(read: Read<T>, ask: () => Promise<T>): Promise<boolean> {
  const was = JSON.stringify([read.data, read.failed]);
  read.reading = true;
  try {
    read.data = await ask();
    read.failed = null;
  } catch (why) {
    read.failed = String(why);
  }
  read.reading = false;
  return JSON.stringify([read.data, read.failed]) !== was;
}

/** Reads it at once, then again while it is in sight and `goes`. */
function follow<T>(key: string, node: HTMLElement, read: Read<T>, ask: () => Promise<T>, goes: (data: T) => boolean, ms: number, redraw: () => void): void {
  watch(key, node, async () => {
    if (!read.reading && (await load(read, ask))) redraw();
    if (read.failed) return LATER;
    return read.data !== null && goes(read.data) ? ms : null;
  }, read.data ? ms : 0);
}

export function actionsPage(open: (url: string) => void, redraw: () => void): HTMLElement {
  const all = repos();
  if (!repo || !all.has(repo)) {
    repo = all.keys().next().value ?? null;
    workflow = run = null;
  }
  const nav = areaTabs(redraw);
  const login = repo ? all.get(repo) : undefined;
  if (!repo || !login) return ghPage({ key: "gh actions none", buttons: [], body: [nav, el("p", "gh-none", t("gh.noRepo"))] });
  const name = repo;
  const change = keepFocus(button("btn-neutral", `${t("gh.switch")} ${choosing ? "▴" : "▾"}`, () => {
    choosing = !choosing;
    redraw();
  }), "gh repos");
  change.setAttribute("aria-expanded", String(choosing));
  const chips = el("div", "gh-row");
  if (choosing) {
    for (const one of all.keys()) {
      const chip = keepFocus(button(`gh-chip${one === name ? " on" : ""}`, one, () => {
        if (one !== repo) workflow = run = null;
        repo = one;
        choosing = false;
        focusOnDraw("gh repos");
        redraw();
      }), `gh repo ${one}`);
      chip.setAttribute("aria-pressed", String(one === name));
      chips.append(chip);
    }
  }
  const body = run === null ? runList(name, login, redraw) : runPage(name, login, run, open, redraw);
  return ghPage({
    key: `gh actions ${name} ${run ?? ""}`,
    repo: name,
    buttons: all.size > 1 ? [change] : [],
    still: true,
    body: [...(run === null ? [nav] : []), ...(choosing ? [chips] : []), ...body],
  });
}

/** Pull requests and Actions, on top of the two. */
export function areaTabs(redraw: () => void): HTMLElement {
  return ghTabs<Area>(t("gh.areas"), "gh area", [["pulls", t("gh.pulls")], ["actions", "Actions"]], area, (to) => {
    area = to;
    redraw();
  });
}

function waiting(read: Read<unknown>, key: string, ask: () => Promise<boolean>, redraw: () => void): HTMLElement {
  const node = el("div", "gh-none");
  if (!read.failed || read.reading) node.append(el("p", undefined, t("gh.reading")));
  else node.append(el("p", "box-error", t("gh.failed", fromRust(read.failed))), keepFocus(button("btn-neutral", t("ana.again"), () => {
    void ask().then(redraw);
    redraw();
  }), key));
  return node;
}

/** "pull request #131, by bruno"; "on a schedule". */
function whyRan({ event, pull, by }: ActionRun): string {
  if (event === "schedule") return t("gh.onSchedule");
  const what = event === "workflow_dispatch" ? t("gh.byHand") : event.startsWith("pull_request") ? `pull request${pull ? ` #${pull}` : ""}` : event;
  return [what, by && t("gh.by", by)].filter(Boolean).join(", ");
}

function runList(name: string, login: string, redraw: () => void): HTMLElement[] {
  const read = readOf(lists, `${login} ${name}`);
  const ask = (): Promise<ActionRun[]> => api.githubRuns(login, name);
  const node = read.data ? el("div", "gh-files") : waiting(read, "gh runs again", () => load(read, ask), redraw);
  follow(`runs ${login} ${name}`, node, read, ask, () => true, LIST_MS, redraw);
  if (!read.data) return [node];
  const flows = [...new Set(read.data.map((one) => one.workflow))].sort((a, b) => a.localeCompare(b));
  const side = el("div", "gh-tree gh-jobs");
  side.dataset.scroll = `workflows ${name}`;
  side.append(el("small", "gh-group", t("gh.workflows")));
  for (const one of [null, ...flows]) {
    const leaf = keepFocus(button(`gh-leaf${workflow === one ? " on" : ""}`, "", () => {
      workflow = one;
      redraw();
    }), `workflow ${one ?? ""}`);
    if (workflow === one) leaf.setAttribute("aria-current", "true");
    leaf.append(el("span", "gh-grow", one ?? t("gh.everyWorkflow")));
    side.append(leaf);
  }
  const told = new Set(accounts().flatMap(({ summary }) => summary.notices.filter((n) => n.kind === "action").map((n) => n.url)));
  const rows = read.data.filter((one) => workflow === null || one.workflow === workflow).map((one) => {
    const row = keepFocus(button("gh-run", "", () => {
      run = one.id;
      redraw();
    }), `run ${one.id}`);
    row.className = "gh-run";
    const words = el("span", "gh-grow");
    const title = el("b", undefined, one.title || one.workflow);
    if (told.has(one.url)) title.append(el("em", "gh-tag gh-tag--told", t("gh.told")));
    const small = el("small");
    small.append(el("b", undefined, one.workflow), ` #${one.number}: ${whyRan(one)}`);
    words.append(title, small);
    const when = el("span", "gh-when", waited(one.started));
    when.append(...standClock(one));
    row.append(standSign(one), words, el("code", undefined, one.branch), when);
    return row;
  });
  const pane = el("div", "gh-diffs");
  pane.dataset.scroll = `runs ${name} ${workflow ?? ""}`;
  pane.append(...(read.failed ? [el("p", "box-error", t("gh.failed", fromRust(read.failed)))] : []), ghBox([el("b", undefined, t("gh.runs"))], ...(rows.length > 0 ? rows : [el("p", "gh-none", t("gh.noRunsHere"))])));
  node.append(side, pane);
  return [node];
}

function runPage(name: string, login: string, id: number, open: (url: string) => void, redraw: () => void): HTMLElement[] {
  const key = `${login} ${name} ${id}`;
  const read = readOf(runs, key);
  const ask = (): Promise<WholeRun> => api.githubRun(login, name, id);
  const again = (): void => void load(read, ask).then(redraw);
  const top = el("div", "gh-head");
  const line = el("div", "gh-row");
  const back = keepFocus(button("btn-text gh-link", "‹ Actions", () => {
    run = null;
    redraw();
  }), "gh runs back");
  line.append(back);
  top.append(line);
  const { data } = read;
  if (!data || data.run.state === "pending") follow(`run ${key}`, top, read, ask, (one) => one.run.state === "pending", RUN_MS, redraw);
  if (!data) return [top, waiting(read, "gh run again", () => load(read, ask), redraw)];
  const one = data.run;
  const title = el("h3", "gh-grow", `${one.title || one.workflow} `);
  title.append(el("span", "gh-dim", `${one.workflow} #${one.number}`));
  line.append(standSign(one), title);
  const facts = el("dl", "gh-facts");
  const fact = (label: string, ...value: (Node | string)[]): void => {
    const node = el("div");
    const says = el("dd");
    says.append(...value);
    node.append(el("dt", undefined, label), says);
    facts.append(node);
  };
  fact(t("gh.fact.by"), whyRan(one));
  fact(t("gh.fact.state"), standWords(one));
  const clock = standClock(one);
  if (clock.length > 0) fact(t("gh.fact.took"), ...clock);
  fact(t("gh.fact.branch"), el("code", undefined, one.branch));
  top.append(facts);
  return [top, jobsView({ key: `run ${key}`, login, repo: name, groups: [{ title: `${one.workflow} #${one.number}`, jobs: data.jobs }], open, again, redraw })];
}

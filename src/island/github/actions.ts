/**
 * The Actions of a repository (#324), as GitHub shows them: its workflows,
 * its latest runs, and a run's page with its jobs. The notice of a failed
 * action opens its run here.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type ActionRun, type PullCheck } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { jobsView } from "./jobs";
import { ghBox, standClock, standSign, standWords } from "./page";
import { accounts, areaNow, follow, load, placeOf, type Read, readOf, repoPage, toldBy, toRepo, visitNow, waiting } from "./repos";
import { waited } from "./reviews";
import { LATER, SOON } from "./watch";

/** Of which repository, its workflow picked, and the run open. */
let of = "";
let workflow: string | null = null;
let run: number | null = null;

type WholeRun = { run: ActionRun; jobs: PullCheck[] };
const lists = new Map<string, Read<ActionRun[]>>();
const runs = new Map<string, Read<WholeRun>>();
const LIST_MS = 15_000;

function change(name: string): void {
  const now = `${visitNow()} ${name}`;
  if (of !== now) workflow = run = null;
  of = now;
}

/** Opens the run a notice tells of; `false` for a page that is no run of a repository in sight. */
export function openRun(url: string): boolean {
  const place = placeOf(url);
  // As the account it was told to, when two see that repository.
  const told = accounts().find(({ state, summary }) => state === "ok" && summary.notices.some((n) => n.url === url));
  const login = place && (told?.login ?? toldBy(place.repo));
  if (!place || !login) return false;
  toRepo(place.repo, login, "actions");
  change(place.repo);
  run = place.run;
  return true;
}

/** Esc: back from a run to its list. */
export function actionsBack(): boolean {
  if (areaNow() !== "actions" || run === null) return false;
  run = null;
  return true;
}

export function actionsPage(open: (url: string) => void, redraw: () => void): HTMLElement {
  return repoPage((name, login) => {
    change(name);
    return { key: String(run ?? ""), still: true, within: run !== null, body: run === null ? runList(name, login, redraw) : runPage(name, login, run, open, redraw) };
  }, open, redraw);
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
  follow(`runs ${login} ${name}`, node, read, ask, () => LIST_MS, redraw);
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
  // One that ended may be run again, on GitHub too.
  follow(`run ${key}`, top, read, ask, (one) => (one.run.state === "pending" ? SOON : LATER), redraw);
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
  return [top, jobsView({ key: `run ${key}`, login, repo: name, groups: [{ title: `${one.workflow} #${one.number}`, jobs: data.jobs }], look: toldBy(name, login) === null, open, again, redraw })];
}

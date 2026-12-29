/**
 * What runs on a pull request, in its page (#324): the box in its
 * conversation, with Atlantis's card and every other check, and the line on
 * top of its other tabs. The facts come from GitHub through Rust.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { PullCheck, PullRequest, PullWhole } from "../../shared/ipc";
import { atlantisCard, running, timer } from "../atlantis/atlantis";
import { askedNow } from "../atlantis/act";
import { keepFocus } from "../history/history";
import type { BeltActions } from "./belt";
import type { JobGroup } from "./jobs";
import { ghIcon, standClock, standSign, standWords } from "./page";
import { words } from "./reviews";

/** Atlantis's own statuses: with its plan read, its card tells more. */
const isAtlantis = (check: PullCheck): boolean => !check.run && check.name.startsWith("atlantis/");

const failed = (check: PullCheck): boolean => check.state === "failing";
const goes = (check: PullCheck): boolean => check.state === "pending";
/** Everything but Atlantis, its merge's too. */
export const others = (whole: PullWhole, pull: PullRequest): PullCheck[] => [...whole.checks, ...whole.after].filter((check) => !(pull.plan && isAtlantis(check)));

/** GitHub's Actions of it, by run: the ones of its last commit, then its merge's. `known`, the runs there when it opened. */
export function runGroups(whole: PullWhole, known: Set<number>): JobGroup[] {
  const groups = new Map<string, JobGroup>();
  const add = (check: PullCheck, after: boolean): void => {
    const { run, job } = check;
    if (!run || job === undefined) return;
    const key = `${after} ${run.id}`;
    const name = `${run.workflow} #${run.number}`;
    const group = groups.get(key) ?? { title: after ? `${name} · ${t("gh.onAfter", whole.into)}` : name, fresh: !known.has(run.id), jobs: [] };
    group.jobs.push(check);
    groups.set(key, group);
  };
  for (const check of whole.after) add(check, true);
  for (const check of whole.checks) add(check, false);
  return [...groups.values()];
}

export interface RunningActions extends BeltActions {
  /** One of your own open pull requests, by its address. */
  mine: (url: string) => PullRequest | undefined;
  /** A check of GitHub's Actions, in its tab. */
  show: (check: PullCheck) => void;
  /** Atlantis's plan whole, in its tab. */
  toPlan: () => void;
  /** The box, in the conversation. */
  toBox: () => void;
}

const atlantisGoes = (pull: PullRequest): boolean => pull.plan !== null && (running(pull.plan) || askedNow(pull.url, pull.plan) !== null);

const planFailed = (pull: PullRequest): boolean => (pull.plan?.stage === "plan_failed" || pull.plan?.stage === "apply_failed") && !atlantisGoes(pull);

/** The box: open by itself while something runs or failed; `toggle`, your click. */
export function runningBox(whole: PullWhole, pull: PullRequest, known: Set<number>, shown: boolean | null, toggle: (open: boolean) => void, actions: RunningActions): { node: HTMLElement; open: boolean } | null {
  const rows = others(whole, pull);
  const { plan } = pull;
  if (rows.length === 0 && !plan) return null;
  const now = rows.filter(goes);
  const bad = rows.filter(failed);
  const names = (list: PullCheck[], atlantis: boolean): string => words([...(atlantis ? ["Atlantis"] : []), ...list.map(({ name }) => name)]);
  const going = now.length + Number(atlantisGoes(pull));
  const wrong = bad.length + Number(planFailed(pull));
  const more = whole.checks_more + whole.after_more;
  // One of those not read may have failed.
  const unsure = more > 0 && pull.checks !== "passing";
  const open = shown ?? going + wrong > 0;
  const passed = rows.length - now.length - bad.length;
  const say = wrong > 0 ? t("gh.someFailed", wrong) : going > 0 ? t("prs.going", going) : unsure ? t("gh.nChecks", rows.length + more) : t("gh.allPassed");
  const small = wrong > 0
    ? [names(bad, planFailed(pull)), going > 0 ? t("prs.going", going) : "", passed > 0 ? t("gh.alsoPassed", passed) : ""].filter(Boolean).join(" · ")
    : going > 0 ? names(now, atlantisGoes(pull)) : [rows.length > 0 ? t("gh.nChecks", rows.length + more) : "", plan ? "Atlantis" : ""].filter(Boolean).join(" · ");
  const node = el("section", "gh-card gh-runs");
  const head = keepFocus(button("gh-toggle", "", () => toggle(!open)), `runs ${pull.url}`);
  head.className = "gh-toggle";
  head.setAttribute("aria-expanded", String(open));
  const about = el("span", "gh-grow");
  about.append(el("b", undefined, say), el("small", undefined, small));
  head.append(standSign({ state: wrong > 0 ? "failing" : going > 0 ? "pending" : unsure ? pull.checks : "passing" }), about, el("i", "gh-dim", open ? "▴" : "▾"));
  node.append(head);
  if (!open) return { node, open };
  const inside = el("div", "gh-inside");
  if (plan) inside.append(atlantisCard({ pull, own: actions.mine(pull.url) !== undefined, merged: whole.state === "merged", order: 0, at: plan.at }, true, { open: actions.open, toggle: () => toggle(false), redraw: actions.redraw, writer: actions.writer, projects: actions.toPlan }));
  if (rows.length > 0) {
    const list = el("div", "gh-checks");
    for (const check of rows) list.append(checkRow(check, known, actions));
    if (more > 0) list.append(el("p", "gh-none", t("gh.more", more)));
    inside.append(list);
  }
  node.append(inside);
  return { node, open };
}

function checkRow(check: PullCheck, known: Set<number>, actions: RunningActions): HTMLElement {
  const row = el("div", "gh-check");
  const { run, job, url } = check;
  row.append(standSign(check), el("b", undefined, check.name), el("span", "gh-grow gh-dim", check.said ?? standWords(check)));
  if (run && !known.has(run.id)) row.append(el("em", "gh-tag gh-tag--new", t("gh.new")));
  row.append(...standClock(check));
  const go = job !== undefined && run
    ? keepFocus(button("btn-text gh-link", t(failed(check) ? "box.seeError" : "gh.see"), () => actions.show(check)), `check ${job}`)
    : url ? button("btn-text gh-link", `${t("gh.see")} ↗`, () => actions.open(url)) : null;
  if (go) {
    go.setAttribute("aria-label", `${go.textContent ?? ""} · ${check.name}`);
    row.append(go);
  }
  return row;
}

const MAX_CHIPS = 5;

/** On top of its other tabs: what runs, each a click away; once it ended while you looked (`ran`), how. */
export function runningLine(whole: PullWhole, pull: PullRequest, ran: boolean, actions: RunningActions): HTMLElement | null {
  const rows = others(whole, pull);
  const now = rows.filter(goes);
  const atlantis = atlantisGoes(pull);
  const count = now.length + Number(atlantis);
  if (count === 0) {
    if (!ran) return null;
    const bad = rows.filter(failed);
    const [first] = bad;
    const names = [...(planFailed(pull) ? ["Atlantis"] : []), ...bad.map(({ name }) => name)];
    const wrong = names.length > 0;
    const node = el("div", `gh-now gh-now--${wrong ? "bad" : "done"}`);
    node.append(ghIcon(wrong ? "failing" : "passing", wrong ? "failing" : "passing"), el("b", undefined, t("gh.ended")), el("span", "gh-grow gh-dim", wrong ? `${t("gh.someFailed", names.length)}: ${words(names)}` : t("gh.endedGood")));
    node.append(button("btn-neutral", t(wrong ? "box.seeError" : "gh.see"), () => (first?.job === undefined ? actions.toBox() : actions.show(first))));
    return node;
  }
  const node = el("div", "gh-now");
  node.append(el("b", undefined, t("prs.going", count)));
  const chip = (key: string, go: () => void, ...parts: (Node | string)[]): void => {
    const one = keepFocus(button("gh-chip gh-live", "", go), `live ${key}`);
    one.append(...parts);
    node.append(one);
  };
  if (atlantis) chip("atlantis", actions.toPlan, standSign({ state: "pending" }), el("b", undefined, "Atlantis"), ...(pull.plan?.live ? [timer(pull.plan.live.since)] : []));
  for (const check of now.slice(0, MAX_CHIPS)) chip(`${check.job ?? check.name}`, () => (check.job === undefined ? actions.toBox() : actions.show(check)), standSign(check), el("b", undefined, check.name), ...(check.waiting ? [el("span", "gh-dim", t("gh.queued"))] : standClock(check)));
  if (now.length > MAX_CHIPS) node.append(el("span", "gh-dim", `+${now.length - MAX_CHIPS}`));
  return node;
}

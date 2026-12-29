/**
 * GitHub's Actions, a job at a time (#324): the jobs at the left, by the run
 * they are of, and the one picked at the right with its steps and what each
 * wrote. GitHub gives a job's words only once it ended: until then its
 * steps are read again every few seconds. "Run again" asks first (ADR 0007).
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type JobStep, type JobWhole, type PullCheck } from "../../shared/ipc";
import { focusOnDraw, keepFocus } from "../history/history";
import { standClock, standSign, standWords } from "./page";
import { LATER, SOON, watch } from "./watch";

export interface JobGroup {
  title: string;
  /** It came while you were looking. */
  fresh?: boolean;
  jobs: PullCheck[];
}

export interface JobsView {
  /** Whose they are: what you picked is kept by it. */
  key: string;
  login: string;
  repo: string;
  groups: JobGroup[];
  /** Under the list. */
  note?: string;
  /** Only to be read: none is run again. */
  look?: boolean;
  open: (url: string) => void;
  /** Reads the list again. */
  again: () => void;
  redraw: () => void;
}

/** A job as read. */
interface Read {
  whole: JobWhole | null;
  /** The state its list gave when it was last asked for: one read a state. */
  asked: string;
  reading: boolean;
  failed: string | null;
  /** The steps open, by their place. */
  steps: Set<number>;
  /** The error is to be brought in sight. */
  jump: boolean;
  /** Times its words were asked for once it ended: GitHub takes a moment to have them. */
  tries: number;
}
/** By account, repository and job: what one account sees is not shown as another. */
const reads = new Map<string, Read>();
const keyOf = ({ login, repo }: JobsView, id: number): string => `${login} ${repo} ${id}`;
const KEPT = 12;
const LOG_TRIES = 6;
/** Something of it is still to come. */
const comes = ({ whole, tries }: Read): boolean => !whole || whole.state === "pending" || (whole.no_log !== undefined && tries < LOG_TRIES);
/** By list: the job you picked; run again, it has another id, in the same run and with the same name. */
const picked = new Map<string, { id: number; name: string; run?: number }>();
let rerun: { key: string; phase: "ask" | "sending" | "sent"; error?: string } | null = null;
/** What a step wrote, drawn once: every event on the island draws it all again. */
const logs = new WeakMap<JobStep, HTMLElement>();
/** GitHub takes a moment to put it in the queue: the list is read again after each. */
const QUEUE_MS = [3_000, 10_000];

export function pickJob(key: string, { job, name, run }: PullCheck): void {
  if (job !== undefined) picked.set(key, { id: job, name, run: run?.id });
}

function readOf(key: string): Read {
  const kept = reads.get(key) ?? { whole: null, asked: "", reading: false, failed: null, steps: new Set<number>(), jump: false, tries: 0 };
  reads.delete(key);
  reads.set(key, kept);
  for (const old of [...reads.keys()].slice(0, -KEPT)) reads.delete(old);
  return kept;
}

/** Whether what was read changed. */
async function load(id: number, read: Read, { login, repo }: JobsView): Promise<boolean> {
  const was = read.whole;
  read.reading = true;
  try {
    const whole = await api.githubJob(login, repo, id);
    read.failed = null;
    // Still going: only its states and clocks may have changed.
    if (was && whole.state === "pending" && JSON.stringify(was) === JSON.stringify(whole)) return false;
    read.whole = whole;
    if (whole.no_log) read.tries += 1;
    if (whole.state === "failing" && was?.state !== "failing") {
      const bad = whole.steps.findIndex((step) => step.state === "failing" && !step.odd);
      if (bad >= 0) read.steps.add(bad);
      read.jump = bad >= 0;
    }
  } catch (why) {
    read.failed = String(why);
  } finally {
    read.reading = false;
  }
  return true;
}

function current({ key, groups }: JobsView): PullCheck | undefined {
  const all = groups.flatMap(({ jobs }) => jobs);
  const mine = picked.get(key);
  const now = all.find(({ job }) => job === mine?.id)
    ?? all.find(({ name, run }) => name === mine?.name && run?.id === mine.run)
    ?? all.find(({ state }) => state === "failing")
    ?? all.find(({ state }) => state === "pending")
    ?? all[0];
  // It stays the one shown when another fails.
  if (now) pickJob(key, now);
  return now;
}

export function jobsView(view: JobsView): HTMLElement {
  const node = el("div", "gh-files");
  const now = current(view);
  const list = el("div", "gh-tree gh-jobs");
  list.dataset.scroll = `jobs ${view.key}`;
  for (const { title, fresh, jobs } of view.groups) {
    const head = el("small", "gh-group", title);
    if (fresh) head.append(el("em", "gh-tag gh-tag--new", t("gh.new")));
    list.append(head);
    for (const job of jobs) {
      const leaf = keepFocus(button(`gh-leaf${job === now ? " on" : ""}`, "", () => {
        pickJob(view.key, job);
        view.redraw();
      }), `job ${view.key} ${job.job}`);
      if (job === now) leaf.setAttribute("aria-current", "true");
      const name = el("span", "gh-grow", job.name);
      name.title = job.name;
      leaf.append(standSign(job), name, ...standClock(job));
      list.append(leaf);
    }
  }
  if (view.note) list.append(el("p", "gh-jobs-note", view.note));
  node.append(list, ...(now?.job === undefined ? [] : [pane(view, now, now.job)]));
  return node;
}

function pane(view: JobsView, check: PullCheck, id: number): HTMLElement {
  const key = keyOf(view, id);
  const read = readOf(key);
  const { redraw } = view;
  const { whole } = read;
  const node = el("section", "gh-diffs gh-dark");
  node.setAttribute("aria-label", check.name);
  node.dataset.scroll = `job ${id}`;
  // Its own answer goes first: the list may be a few seconds behind.
  const now = whole && (whole.state !== "pending" || check.state === "pending") ? whole : check;
  const again = (): void => void load(id, read, view).then(() => redraw());
  if (!read.reading && read.asked !== check.state && (!whole || (whole.state === "pending" && check.state !== "pending"))) {
    read.asked = check.state;
    again();
  }
  if (comes(read)) {
    watch(`job ${key}`, node, async () => {
      if (!comes(read)) return null;
      if (!read.reading && (await load(id, read, view))) redraw();
      return read.failed ? LATER : SOON;
    });
  }
  node.append(head(view, now, id, whole?.page ?? check.url));
  if (!whole) {
    const wait = el("div", "gh-none");
    if (read.failed && !read.reading) wait.append(el("p", "box-error", t("gh.failed", fromRust(read.failed))), button("btn-neutral", t("ana.again"), () => {
      again();
      redraw();
    }));
    else wait.append(el("p", undefined, t("gh.reading")));
    node.append(wait);
    return node;
  }
  whole.steps.forEach((step, i) => node.append(...stepRow(whole, step, read.steps, i, id, redraw)));
  if (read.jump) {
    read.jump = false;
    requestAnimationFrame(() => {
      const line = [...node.querySelectorAll(".gh-log--error")].at(-1);
      if (line && node.isConnected) node.scrollTop += line.getBoundingClientRect().bottom - node.getBoundingClientRect().bottom + 40;
    });
  }
  return node;
}

function head(view: JobsView, now: PullCheck, id: number, page: string | undefined): HTMLElement {
  const { redraw } = view;
  const node = el("div", "gh-row gh-jobhead");
  const words = el("span", "gh-grow");
  const small = el("small");
  if (now.waiting) small.append(t("gh.inQueue"));
  else {
    const clock = standClock(now);
    small.append(now.state === "pending" ? t("gh.runningFor") : clock.length > 0 ? `${standWords(now)} · ${t("gh.endedIn")}` : standWords(now), " ", ...clock);
  }
  words.append(el("b", undefined, now.name), small);
  node.append(words);
  const key = keyOf(view, id);
  const mine = rerun?.key === key ? rerun : null;
  if (mine?.phase === "ask") {
    const go = keepFocus(button("btn-allow", t("gh.rerunGo"), () => void send(view, id)), "rerun go");
    const no = button("btn-neutral", t("common.cancel"), () => {
      rerun = null;
      focusOnDraw("rerun ask");
      redraw();
    });
    node.append(el("span", mine.error ? "box-error" : "gh-dim", mine.error ? t("review.failed", fromRust(mine.error)) : t("gh.rerunAsk", view.login)), no, go);
  } else if (mine) node.append(el("span", "gh-pending", t(mine.phase === "sent" ? "gh.rerunSent" : "review.sending")));
  else if (now.state === "failing" && !view.look) {
    node.append(keepFocus(button("btn-neutral", t("gh.rerun"), () => {
      rerun = { key, phase: "ask" };
      focusOnDraw("rerun go");
      redraw();
    }), "rerun ask"));
  }
  if (page) node.append(button("btn-neutral", `${t(now.state === "pending" ? "gh.watch" : "merge.open")} ↗`, () => view.open(page)));
  return node;
}

async function send(view: JobsView, job: number): Promise<void> {
  if (rerun?.phase !== "ask") return;
  const mine: NonNullable<typeof rerun> = { key: keyOf(view, job), phase: "sending" };
  rerun = mine;
  view.redraw();
  try {
    await api.githubRerun(view.login, view.repo, job);
    mine.phase = "sent";
    for (const ms of QUEUE_MS) window.setTimeout(view.again, ms);
  } catch (why) {
    Object.assign(mine, { phase: "ask", error: String(why) });
  }
  view.redraw();
}

function stepRow(job: JobWhole, step: JobStep, opened: Set<number>, i: number, id: number, redraw: () => void): HTMLElement[] {
  const none = step.waiting === true || step.odd === "skipped";
  const on = opened.has(i) && !none;
  const row = keepFocus(button(`gh-step${none ? " gh-step--none" : ""}`, "", () => {
    if (on) opened.delete(i);
    else opened.add(i);
    redraw();
  }), `step ${id} ${i}`);
  row.disabled = none;
  row.setAttribute("aria-expanded", String(on));
  row.append(el("i", "gh-dim", none ? "" : on ? "▾" : "▸"), standSign(step), el("span", "gh-grow", step.name), ...standClock(step));
  if (!on) return [row];
  if (job.state === "pending") return [row, el("p", "gh-hint", t("gh.noLogYet"))];
  if (job.no_log) return [row, el("p", "gh-hint", fromRust(job.no_log))];
  if (step.lines.length === 0) return [row, el("p", "gh-hint", t("gh.noLines"))];
  const kept = logs.get(step) ?? log(step);
  logs.set(step, kept);
  return [row, kept];
}

function log({ lines, more }: JobStep): HTMLElement {
  const node = el("div", "gh-log");
  if (more > 0) node.append(el("p", "gh-hint", t("gh.linesLeft", more)));
  lines.forEach(({ text, kind }, i) => {
    const line = el("div", kind && `gh-log--${kind}`);
    line.append(el("i", undefined, String(more + i + 1)), text);
    node.append(line);
  });
  return node;
}

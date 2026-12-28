/**
 * Home (#305): what matters now, in three cards (21/12): the agenda, who
 * runs, what pull requests and Atlantis ask of you; what happened today is a
 * page a click below. Every line leads to its exact place. View helpers
 * only: the island says what there is and what a click does.
 */

import { button, el } from "../../shared/dom";
import { language, t } from "../../shared/i18n";
import type { DayEntry, PullRequest } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { agentIcon, atlantisIcon, prIcon, type Tone } from "../notch";
import type { Line } from "../pill/pill";
import { type Section, sectionIcon } from "../side/side";
import type { SeenTask } from "../tasks/store";
import { daysTo, minutesTo } from "../tasks/when";
import { dayWords } from "../tasks/words";
import { dueTone, midnight, span, today } from "./count";

/** The lines of what happened drawn at once; the rest, on a click. */
const SHOWN = 40;

type Area = DayEntry["area"];
/** What happened, of one area alone; until the island closes. */
let area: Area | null = null;
let all = false;
/** What happened is on its own page (19/12), until "‹ Home" or the island closes. */
let feed = false;

export const homeFeed = (): boolean => feed;
export function showFeed(on: boolean): void {
  feed = on;
}

/** The island closed: Home starts over. */
export function homeClosed(): void {
  area = null;
  all = false;
  feed = false;
}

const head = (title: string, say?: string): HTMLElement => {
  const words = el("div");
  words.append(el("h2", undefined, title), ...(say ? [el("p", undefined, say)] : []));
  const node = el("div", "main-head");
  node.append(words);
  return node;
};

/** "Good afternoon · 2 wait for you", and what Home is. */
export function homeHead(waiting: number, now: number): HTMLElement {
  const hour = new Date(now).getHours();
  return head(`${t(hour < 12 ? "home.morning" : hour < 18 ? "home.afternoon" : "home.evening")} · ${waiting > 0 ? t("home.waitFor", waiting) : t("home.allDone")}`, t("home.about"));
}

/** The day in one sentence, counted here. */
function daySays(entries: readonly DayEntry[], now: number): string {
  const { talks, pulls, steps } = today(entries, now);
  const parts = [talks && t("home.talks", talks), pulls && t("home.pulls", pulls), steps && t("home.steps", steps)].filter((p): p is string => Boolean(p));
  return parts.length === 0 ? t("home.quiet") : t("home.today", parts.length === 1 ? (parts[0] ?? "") : t("reviews.and", parts.slice(0, -1).join(", "), parts.at(-1) ?? ""));
}

/**
 * Claude Code's hooks are gone, or an older Ferlo's (19/12): its requests no
 * longer reach the island. `fix` leads to where they are put back, the change
 * reviewed first.
 */
const HEALTH = {
  deaf: ["home.deaf", "home.deafNote", "home.reconnect"],
  old: ["home.hooksOld", "home.hooksOldNote", "home.hooksUpdate"],
  link: ["home.linkDown", "home.linkDownNote", "home.linkTry"],
} as const;

/** Ferlo does not hear the agents: no hooks, old ones, or the link down (decision 51). */
export function healthBanner(kind: keyof typeof HEALTH, fix: () => void): HTMLElement {
  const [say, note, act] = HEALTH[kind];
  const node = el("div", "home-health");
  node.setAttribute("role", "status");
  const sign = el("span", "home-health-sign", "⚠");
  sign.setAttribute("aria-hidden", "true");
  const words = el("span", "home-words");
  words.append(el("b", undefined, t(say)), el("small", undefined, t(note)));
  node.append(sign, words, keepFocus(button("btn-allow", t(act), fix), "home health"));
  return node;
}

/** A card: its icon and name; `to`, a link to its section at the end of its head (only the agenda's, 21/12). */
function card(id: Section, title: string, body: HTMLElement[], to?: { name: string; go: () => void }): HTMLElement {
  const node = el("div", `home-card sec-${id}`);
  const name = el("div", "home-card-head");
  name.append(sectionIcon(id), el("b", undefined, title));
  if (to) name.append(keepFocus(button("btn-text home-card-to", `${to.name} ›`, to.go), `home card ${id}`));
  node.append(name, ...body);
  return node;
}

const none = (text: string): HTMLElement => el("p", "home-none", text);

/** The cards side by side. */
export function homeCards(cards: HTMLElement[]): HTMLElement {
  const grid = el("div", "home-cards");
  grid.append(...cards);
  return grid;
}

/** The agenda's lines: the next task, then the ones after it. */
export const AGENDA_SHOWN = 3;

export interface AgendaActions {
  open: (task: SeenTask) => void;
  done: (task: SeenTask) => void;
  /** An hour later. */
  later: (task: SeenTask) => void;
}

/** "ontem " before an hour not today; nothing today. */
const dayBefore = (day: string, now: string): string => (daysTo(day, now) === 0 ? "" : `${dayWords(day, now)} `);

/** The agenda: the next task large, how long until it in its color, Done and Put off under it, then the two after it. `tasks`: as `agenda` orders them. */
export function agendaCard(tasks: readonly (SeenTask & { at: string })[], now: string, go: () => void, actions: AgendaActions): HTMLElement {
  const [first, ...next] = tasks;
  const to = { name: t("tabs.tasks"), go };
  if (!first) return card("tasks", t("home.agenda"), [none(t("home.noAgenda"))], to);
  // Put off, it counts to then.
  const minutes = minutesTo({ ...first, day: first.at.slice(0, 10), time: first.at.slice(11) }, now) ?? 0;
  const far = span(minutes) ?? t("tasks.days", Math.round(Math.abs(minutes) / 1440));
  const due = keepFocus(button(`home-go home-due tone-${dueTone(minutes)}`, "", () => actions.open(first)), `agenda ${first.id}`);
  due.append(el("b", undefined, first.title), el("span", "home-left", t(minutes < 0 ? "home.lateBy" : "home.left", far)), el("small", undefined, t("home.at", dayBefore(first.at.slice(0, 10), now), first.at.slice(11))));
  const acts = el("div", "home-due-acts");
  acts.append(button("btn-allow", `✓ ${t("needs.done")}`, () => actions.done(first)), button("btn-neutral", t("home.later"), () => actions.later(first)));
  const rows = next.slice(0, AGENDA_SHOWN - 1).map((task) => {
    const row = keepFocus(button("home-go home-next", "", () => actions.open(task)), `agenda ${task.id}`);
    row.append(el("time", undefined, `${dayBefore(task.at.slice(0, 10), now)}${task.at.slice(11)}`), el("span", undefined, task.title));
    return row;
  });
  return card("tasks", t("home.agenda"), [due, acts, ...rows], to);
}

/** A conversation running, or waiting for you. */
export interface Run {
  key: string;
  /** Amber while it waits for you. */
  tone: Tone;
  critter: HTMLElement;
  say: string;
  small: string;
  open: () => void;
  /** It waits for you: where it is answered. */
  answer?: () => void;
}

const RUNS_SHOWN = 4;

/** Who runs now, each with its critter: who waits for you first, with Answer; `go`, all of them. */
export function runningCard(runs: readonly Run[], go: () => void): HTMLElement {
  const rows = runs.slice(0, RUNS_SHOWN).map((run) => {
    const row = el("div", `home-need home-run tone-${run.tone}`);
    row.dataset.run = run.key;
    const open = keepFocus(button("home-go", "", run.open), `run ${run.key}`);
    const words = el("span", "say-text");
    words.append(el("b", undefined, run.say), el("small", undefined, run.small));
    open.append(run.critter, words);
    row.append(open);
    if (run.answer) row.append(keepFocus(button("btn-allow home-answer", t("needs.answer"), run.answer), `run answer ${run.key}`));
    return row;
  });
  const more = runs.length - rows.length;
  return card("agents", t("home.runs", runs.length), rows.length === 0 ? [none(t("home.noRuns"))] : [...rows, ...(more > 0 ? [button("btn-text home-more", `${t("home.moreRuns", more)} ›`, go)] : [])]);
}

/** A plan or an apply going now on a pull request, as a line. */
export function planLine(pull: PullRequest, go: () => void): Line {
  return {
    key: pull.url,
    tone: "atlantis",
    parts: () => {
      const sign = el("span", "say-sign");
      sign.append(atlantisIcon());
      const words = el("span", "say-text");
      words.append(el("b", undefined, `${t(pull.plan?.stage === "applying" ? "atl.now.applying" : "atl.now.planning")} · #${pull.number}`), el("small", undefined, [pull.repo, pull.plan?.env].filter(Boolean).join(" · ")));
      return [sign, words];
    },
    act: t("tabs.atlantis"),
    go,
  };
}

const PULLS_SHOWN = 4;

/** What pull requests and Atlantis ask of you, the most urgent first; `open`, how many PRs there are; `go`, all of them. */
export function pullsCard(lines: readonly Line[], open: number, go: () => void): HTMLElement {
  const rows = lines.slice(0, PULLS_SHOWN).map(pullRow);
  const more = lines.length - rows.length;
  const all = open > 0 || more > 0 ? [button("btn-text home-more", `${more > 0 ? `+${more} · ` : ""}${t("home.openPulls", open)} ›`, go)] : [];
  return card("prs", t("home.prs"), [...(rows.length > 0 ? rows : [none(t("home.noPulls"))]), ...all]);
}

const title = (text: string, ...end: HTMLElement[]): HTMLElement => {
  const node = el("div", "main-title");
  node.append(el("span", undefined, text), ...end);
  return node;
};

/** A line that asks for you: in its color, it leads to where it is answered (21/12: only a faint ›). */
function pullRow(line: Line): HTMLElement {
  const row = el("div", `home-need tone-${line.tone}`);
  const go = keepFocus(button("home-go", "", line.go), `need ${line.key}`);
  go.append(...line.parts(true), el("span", "home-act", "›"));
  go.setAttribute("aria-label", `${go.querySelector("b")?.textContent ?? ""} · ${line.act}`);
  row.append(go);
  return row;
}

/** The way to what happened today, with how much of it is new. */
export function feedLink(news: number, redraw: () => void): HTMLElement {
  return keepFocus(button("btn-text home-feed", `${t("home.feed")}${news > 0 ? ` · ${t("home.news", news)}` : ""} ›`, () => {
    feed = true;
    redraw();
  }), "home feed");
}

export interface DayActions {
  /** Its exact place. */
  go: (entry: DayEntry) => void;
  /** Where that is: a section's name, or GitHub. */
  place: (entry: DayEntry) => string;
  seen: () => void;
  redraw: () => void;
}

const AREAS: Record<Area, "tabs.agents" | "tabs.prs" | "home.infra"> = { agents: "tabs.agents", prs: "tabs.prs", infra: "home.infra" };

/** What happened today, on its own page: the day in a sentence, then each thing, "‹ Home" back. `day`: all of it, for the sentence. */
export function happenedPage(day: readonly DayEntry[], entries: DayEntry[], seenMs: number, news: number, now: number, actions: DayActions): HTMLElement[] {
  const back = keepFocus(button("main-back", `‹ ${t("tabs.notices")}`, () => {
    feed = false;
    actions.redraw();
  }), "home back");
  return [back, head(t("home.happenedToday"), daySays(day, now)), ...happenedRows(entries, seenMs, news, now, actions)];
}

/** What happened, the newest first: the dot marks what came since you last looked. */
function happenedRows(entries: DayEntry[], seenMs: number, news: number, now: number, actions: DayActions): HTMLElement[] {
  const head = title(news > 0 ? t("home.news", news) : t("home.allSeen"), ...(news > 0 ? [button("btn-text home-seen", t("home.markSeen", news), actions.seen)] : []));
  if (entries.length === 0) return [head, el("p", "tab-none", t("home.nothing"))];
  const views = el("div", "convs-views");
  views.setAttribute("role", "group");
  views.setAttribute("aria-label", t("home.happened"));
  for (const one of [null, "agents", "prs", "infra"] as const) {
    const pick = keepFocus(button(`convs-view${area === one ? " on" : ""}`, one ? t(AREAS[one]) : t("home.all"), () => {
      area = one;
      actions.redraw();
    }), `home ${one ?? "all"}`);
    pick.setAttribute("aria-pressed", String(area === one));
    views.append(pick);
  }
  const listed = entries.filter((entry) => area === null || entry.area === area);
  const list = el("div", "home-rows home-rows--day");
  const start = midnight(now);
  for (const entry of listed.slice(0, all ? undefined : SHOWN)) {
    const row = keepFocus(button("home-day", "", () => actions.go(entry)), `day ${entry.key}`);
    const fresh = el("span", entry.came_ms > seenMs ? "home-new" : "home-new seen");
    if (entry.came_ms > seenMs) {
      fresh.setAttribute("role", "img");
      fresh.setAttribute("aria-label", t("reviews.newTag"));
    }
    const words = el("span", "home-words");
    words.append(el("b", undefined, entry.say), el("small", undefined, entry.place));
    const sign = entry.area === "infra" ? atlantisIcon() : entry.agent ? agentIcon(entry.agent) : prIcon();
    row.append(el("time", undefined, clock(entry.at_ms, start)), fresh, sign, words, el("span", "home-act", actions.place(entry)));
    list.append(row);
  }
  if (listed.length === 0) list.append(el("p", "tab-none", t("home.nothing")));
  const more = all ? 0 : listed.length - SHOWN;
  return [head, views, list, ...(more > 0 ? [button("btn-text", t("home.more", more), () => {
    all = true;
    actions.redraw();
  })] : [])];
}

/** "14:52"; from before today, the day: "yesterday". */
const clock = (ms: number, start: number): string =>
  ms >= start ? new Intl.DateTimeFormat(language() === "pt" ? "pt-BR" : "en-GB", { hour: "2-digit", minute: "2-digit" }).format(ms) : ms >= start - 86_400_000 ? t("home.yesterday") : t("home.before");

/**
 * J and K walk the lines, E marks the one you are on as done; ↵ is its own
 * click. Only after your click gave the island the keys, and never while
 * you write.
 */
export function homeKey(event: KeyboardEvent, root: HTMLElement): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey || event.isComposing) return false;
  if (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable]")) return false;
  const key = event.key.toLowerCase();
  const rows = [...root.querySelectorAll<HTMLElement>(".home-go, .task-go, .home-day")];
  const at = rows.findIndex((row) => row === document.activeElement);
  if (key === "e") {
    const x = rows[at]?.parentElement?.querySelector<HTMLElement>(":scope > .task-circle");
    if (!x || event.repeat) return false;
    x.click();
    return true;
  }
  if (key !== "j" && key !== "k") return false;
  const next = rows[key === "j" ? at + 1 : at < 0 ? 0 : at - 1];
  next?.focus();
  next?.scrollIntoView({ block: "nearest" });
  return next !== undefined;
}

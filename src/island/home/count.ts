/**
 * What Home counts of the day (#305): a sum made here, with no AI. Plain
 * logic, checked by `scripts/check-home.mjs`.
 */

import type { DayEntry, Task } from "../../shared/ipc";

/** Today's midnight, where you are. */
export function midnight(now: number): number {
  const day = new Date(now);
  day.setHours(0, 0, 0, 0);
  return day.getTime();
}

export interface Today {
  /** Agents' conversations that finished, each once. */
  talks: number;
  /** Pull requests something happened to, each once. */
  pulls: number;
  /** Plans and applies. */
  steps: number;
}

/** A page without its comment or its tab: a pull request told twice is one. */
const page = (url: string): string => url.replace(/[#?].*$/, "");

export function today(entries: readonly DayEntry[], now: number): Today {
  const from = midnight(now);
  const talks = new Set<string>();
  const pulls = new Set<string>();
  let steps = 0;
  for (const entry of entries) {
    if (entry.at_ms < from) continue;
    if (entry.area === "infra") steps += 1;
    else if (entry.area === "prs") pulls.add(page(entry.url ?? entry.key));
    else if (entry.tone === "green") talks.add(entry.session ?? entry.key);
  }
  return { talks: talks.size, pulls: pulls.size, steps };
}

/** What happened, the newest first, without what still waits for you: that has its own place, above. */
export const happenedNow = (entries: readonly DayEntry[], waiting: ReadonlySet<string>): DayEntry[] =>
  entries.filter((entry) => !waiting.has(entry.key)).reverse();

/** How many came since you last saw them. */
export const newsCount = (entries: readonly DayEntry[], seenMs: number): number => entries.filter((entry) => entry.came_ms > seenMs).length;

/** One more thing that happened: told again, it takes its new place. The oldest first. */
export function withEntry(entries: readonly DayEntry[], entry: DayEntry, max: number): DayEntry[] {
  const others = entries.filter((e) => e.key !== entry.key);
  const at = others.findIndex((e) => e.at_ms > entry.at_ms);
  return (at < 0 ? [...others, entry] : [...others.slice(0, at), entry, ...others.slice(at)]).slice(-max);
}

/** When a task is on the agenda: put off, then; else when it starts. "2026-12-16T14:05"; `null` without an hour. */
export const startsAt = (task: Pick<Task, "day" | "time" | "later">): string | null =>
  task.day && task.time ? task.later ?? `${task.day}T${task.time}` : null;

/** Home's agenda (19/12): the tasks with an hour, not done, the soonest first; one late comes before them all. */
export function agenda<T extends Pick<Task, "day" | "time" | "later" | "done">>(tasks: readonly T[]): (T & { at: string })[] {
  return tasks
    .flatMap((task) => {
      const at = task.done ? null : startsAt(task);
      return at ? [{ ...task, at }] : [];
    })
    .sort((a, b) => a.at.localeCompare(b.at));
}

/** How the next one is drawn: green, amber within the hour, red once it is past. */
export const dueTone = (minutes: number): "green" | "amber" | "red" => (minutes < 0 ? "red" : minutes < 60 ? "amber" : "green");

/** How far the next one is, as Home says it: "45 min", "8 h 12"; `null` from a day on, said in days. */
export function span(minutes: number): string | null {
  const away = Math.abs(minutes);
  if (away < 60) return `${away} min`;
  return away < 1440 ? `${Math.floor(away / 60)} h${away % 60 ? ` ${String(away % 60).padStart(2, "0")}` : ""}` : null;
}
